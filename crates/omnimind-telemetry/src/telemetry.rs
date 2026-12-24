// SPDX-License-Identifier: Apache-2.0
//! Telemetria **da máquina** compartilhada pelos substratos da onda 2
//! (`omnimind-ternary`, `omnimind-septenary` e `omnimind-vector`).
//!
//! Regra do repositório: cada máquina tem seu banco e a calibração vem da
//! própria máquina. Nada aqui lê `data/` do i5 nem baseline importado: só
//! fontes locais verificáveis.
//!
//! Fontes:
//! - CPU: `/proc/stat` (delta entre ciclos) → frações por campo
//!   (`user`, `system`, `iowait`, `irq`, `softirq`, `steal`, `busy`).
//! - RAM: `/proc/meminfo` (`MemTotal`, `MemAvailable`, `Cached`, `Dirty`).
//! - Carga: `/proc/loadavg` (1/5/15 min, running/total de processos).
//! - PSI: `/proc/pressure/cpu` e `/proc/pressure/memory` (`some avg10`).
//! - GPU: `nvidia-smi` (opcional; ausência vira `None` + motivo, nunca zero).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Quantidade de canais de máquina expostos como base do substrato ternário
/// (`D15`: 15 setores) e como insumo dos demais módulos.
pub const CHANNEL_COUNT: usize = 15;

/// Especificação de um canal de máquina (nome, unidade e origem).
#[derive(Debug, Clone, Copy)]
pub struct ChannelSpec {
    /// Nome canônico (usado em `metrics.json` e no DB).
    pub name: &'static str,
    /// Unidade física publicada.
    pub unit: &'static str,
    /// Origem verificável do valor.
    pub source: &'static str,
}

/// Os 15 canais de máquina lidos por ciclo.
pub const CHANNELS: [ChannelSpec; CHANNEL_COUNT] = [
    ChannelSpec {
        name: "cpu_busy",
        unit: "fraction_0_1",
        source: "/proc/stat (delta busy/total)",
    },
    ChannelSpec {
        name: "cpu_user",
        unit: "fraction_0_1",
        source: "/proc/stat (delta user+nice/total)",
    },
    ChannelSpec {
        name: "cpu_system",
        unit: "fraction_0_1",
        source: "/proc/stat (delta system/total)",
    },
    ChannelSpec {
        name: "cpu_iowait",
        unit: "fraction_0_1",
        source: "/proc/stat (delta iowait/total)",
    },
    ChannelSpec {
        name: "cpu_irq",
        unit: "fraction_0_1",
        source: "/proc/stat (delta irq/total)",
    },
    ChannelSpec {
        name: "cpu_softirq",
        unit: "fraction_0_1",
        source: "/proc/stat (delta softirq/total)",
    },
    ChannelSpec {
        name: "cpu_steal",
        unit: "fraction_0_1",
        source: "/proc/stat (delta steal/total)",
    },
    ChannelSpec {
        name: "mem_used",
        unit: "fraction_0_1",
        source: "/proc/meminfo ((MemTotal-MemAvailable)/MemTotal)",
    },
    ChannelSpec {
        name: "mem_available",
        unit: "fraction_0_1",
        source: "/proc/meminfo (MemAvailable/MemTotal)",
    },
    ChannelSpec {
        name: "mem_cached",
        unit: "fraction_0_1",
        source: "/proc/meminfo (Cached/MemTotal)",
    },
    ChannelSpec {
        name: "mem_dirty",
        unit: "fraction_0_1",
        source: "/proc/meminfo (Dirty/MemTotal)",
    },
    ChannelSpec {
        name: "load1_per_core",
        unit: "load_per_core",
        source: "/proc/loadavg (load1/cores)",
    },
    ChannelSpec {
        name: "load5_per_core",
        unit: "load_per_core",
        source: "/proc/loadavg (load5/cores)",
    },
    ChannelSpec {
        name: "pressure_cpu_some",
        unit: "fraction_0_1",
        source: "/proc/pressure/cpu some avg10/100",
    },
    ChannelSpec {
        name: "procs_blocked",
        unit: "count",
        source: "/proc/stat (procs_blocked)",
    },
];

/// Amostra bruta de CPU (jiffies acumulados da linha `cpu` de `/proc/stat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CpuTimes {
    /// Tempo em modo usuário (inclui `nice`).
    pub user: u64,
    /// Tempo em modo sistema.
    pub system: u64,
    /// Ocioso.
    pub idle: u64,
    /// Espera de I/O.
    pub iowait: u64,
    /// Interrupções de hardware.
    pub irq: u64,
    /// Interrupções de software.
    pub softirq: u64,
    /// Tempo roubado pelo hipervisor.
    pub steal: u64,
}

impl CpuTimes {
    fn parse(line: &str) -> Option<Self> {
        let mut fields = line.split_whitespace();
        if fields.next()? != "cpu" {
            return None;
        }
        let vals: Vec<u64> = fields.filter_map(|v| v.parse::<u64>().ok()).collect();
        if vals.len() < 4 {
            return None;
        }
        let at = |i: usize| vals.get(i).copied().unwrap_or(0);
        Some(Self {
            user: at(0) + at(1),
            system: at(2),
            idle: at(3),
            iowait: at(4),
            irq: at(5),
            softirq: at(6),
            steal: at(7),
        })
    }

    /// Total de jiffies contabilizados.
    pub fn total(&self) -> u64 {
        self.user + self.system + self.idle + self.iowait + self.irq + self.softirq + self.steal
    }
}

/// Delta de CPU entre duas amostras, já em frações de `[0,1]`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CpuDelta {
    /// Fração ocupada (1 - idle/total).
    pub busy: f64,
    /// Fração em modo usuário.
    pub user: f64,
    /// Fração em modo sistema.
    pub system: f64,
    /// Fração em espera de I/O.
    pub iowait: f64,
    /// Fração em interrupções de hardware.
    pub irq: f64,
    /// Fração em interrupções de software.
    pub softirq: f64,
    /// Fração roubada pelo hipervisor.
    pub steal: f64,
    /// Fração ociosa.
    pub idle: f64,
    /// Janela medida em jiffies.
    pub window_jiffies: u64,
}

impl CpuDelta {
    fn between(prev: CpuTimes, cur: CpuTimes) -> Option<Self> {
        let dt = cur.total().saturating_sub(prev.total());
        if dt == 0 {
            return None;
        }
        let frac = |a: u64, b: u64| (b.saturating_sub(a) as f64 / dt as f64).clamp(0.0, 1.0);
        let idle = frac(prev.idle, cur.idle);
        Some(Self {
            busy: (1.0 - idle).clamp(0.0, 1.0),
            user: frac(prev.user, cur.user),
            system: frac(prev.system, cur.system),
            iowait: frac(prev.iowait, cur.iowait),
            irq: frac(prev.irq, cur.irq),
            softirq: frac(prev.softirq, cur.softirq),
            steal: frac(prev.steal, cur.steal),
            idle,
            window_jiffies: dt,
        })
    }
}

/// Medidor de CPU com estado entre ciclos (a primeira amostra não tem delta).
#[derive(Debug, Default)]
pub struct CpuMeter {
    prev: Option<CpuTimes>,
}

impl CpuMeter {
    /// Lê `/proc/stat`; devolve `None` na primeira chamada (sem janela).
    ///
    /// Se os jiffies não avançaram desde a amostra anterior (intervalo muito
    /// curto), mantém a amostra antiga como referência para que o próximo
    /// delta cubra uma janela real, em vez de zerar a medição.
    pub fn sample(&mut self) -> Option<CpuDelta> {
        let text = fs::read_to_string("/proc/stat").ok()?;
        let cur = CpuTimes::parse(text.lines().next()?)?;
        match self.prev {
            Some(prev) if cur.total() > prev.total() => {
                self.prev = Some(cur);
                CpuDelta::between(prev, cur)
            }
            Some(_) => None,
            None => {
                self.prev = Some(cur);
                None
            }
        }
    }

    /// Descarta a amostra anterior (reinício de janela).
    pub fn reset(&mut self) {
        self.prev = None;
    }
}

/// Memória da máquina.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MemInfo {
    /// RAM total (MB).
    pub total_mb: f64,
    /// RAM disponível (MB).
    pub available_mb: f64,
    /// RAM livre (MB).
    pub free_mb: f64,
    /// Page cache (MB).
    pub cached_mb: f64,
    /// Páginas sujas (MB).
    pub dirty_mb: f64,
}

impl MemInfo {
    /// Fração usada em `[0,1]`.
    pub fn used_fraction(&self) -> f64 {
        if self.total_mb <= 0.0 {
            return 0.0;
        }
        ((self.total_mb - self.available_mb) / self.total_mb).clamp(0.0, 1.0)
    }

    /// Fração disponível em `[0,1]`.
    pub fn available_fraction(&self) -> f64 {
        if self.total_mb <= 0.0 {
            return 0.0;
        }
        (self.available_mb / self.total_mb).clamp(0.0, 1.0)
    }

    /// Fração em cache em `[0,1]`.
    pub fn cached_fraction(&self) -> f64 {
        if self.total_mb <= 0.0 {
            return 0.0;
        }
        (self.cached_mb / self.total_mb).clamp(0.0, 1.0)
    }

    /// Fração suja em `[0,1]`.
    pub fn dirty_fraction(&self) -> f64 {
        if self.total_mb <= 0.0 {
            return 0.0;
        }
        (self.dirty_mb / self.total_mb).clamp(0.0, 1.0)
    }
}

/// Carga do sistema (`/proc/loadavg`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoadAvg {
    /// Carga de 1 minuto.
    pub one: f64,
    /// Carga de 5 minutos.
    pub five: f64,
    /// Carga de 15 minutos.
    pub fifteen: f64,
    /// Processos em execução.
    pub running: u64,
    /// Total de processos/threads.
    pub total: u64,
}

/// Amostra de GPU (primeira GPU reportada pelo `nvidia-smi`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GpuSample {
    /// Utilização do SM em `%`.
    pub utilization_pct: f64,
    /// VRAM usada (MB).
    pub memory_used_mb: f64,
    /// VRAM total (MB).
    pub memory_total_mb: f64,
    /// Temperatura (°C).
    pub temperature_c: f64,
}

impl GpuSample {
    /// Fração de VRAM usada em `[0,1]`.
    pub fn memory_fraction(&self) -> f64 {
        if self.memory_total_mb <= 0.0 {
            return 0.0;
        }
        (self.memory_used_mb / self.memory_total_mb).clamp(0.0, 1.0)
    }
}

/// Telemetria consolidada de um ciclo.
#[derive(Debug, Clone)]
pub struct Telemetry {
    /// Instante da coleta (epoch seconds).
    pub ts: f64,
    /// Delta de CPU (None na primeira amostra).
    pub cpu: Option<CpuDelta>,
    /// Núcleos lógicos.
    pub cores: usize,
    /// Memória.
    pub mem: Option<MemInfo>,
    /// Carga.
    pub load: Option<LoadAvg>,
    /// PSI de CPU (`some avg10`, fração 0..1).
    pub pressure_cpu: Option<f64>,
    /// PSI de memória (`some avg10`, fração 0..1).
    pub pressure_mem: Option<f64>,
    /// Processos bloqueados (`/proc/stat: procs_blocked`).
    pub procs_blocked: Option<u64>,
    /// Fração de memória do cgroup (`memory.current/memory.max`, v2 com fallback v1).
    pub cgroup_mem_fraction: Option<f64>,
    /// GPU (quando `nvidia-smi` responde).
    pub gpu: Option<GpuSample>,
    /// Motivo explícito quando a GPU não foi lida.
    pub gpu_error: Option<String>,
}

impl Telemetry {
    /// `true` quando há pelo menos uma medida real da máquina.
    pub fn has_machine_data(&self) -> bool {
        self.cpu.is_some() || self.mem.is_some()
    }

    /// Valores dos 15 canais, `None` quando a fonte não existe nesta máquina.
    pub fn channel_values(&self) -> [Option<f64>; CHANNEL_COUNT] {
        let cores = self.cores.max(1) as f64;
        let mut v: [Option<f64>; CHANNEL_COUNT] = [None; CHANNEL_COUNT];
        if let Some(c) = self.cpu {
            v[0] = Some(c.busy);
            v[1] = Some(c.user);
            v[2] = Some(c.system);
            v[3] = Some(c.iowait);
            v[4] = Some(c.irq);
            v[5] = Some(c.softirq);
            v[6] = Some(c.steal);
        }
        if let Some(m) = self.mem {
            v[7] = Some(m.used_fraction());
            v[8] = Some(m.available_fraction());
            v[9] = Some(m.cached_fraction());
            v[10] = Some(m.dirty_fraction());
        }
        if let Some(l) = self.load {
            v[11] = Some((l.one / cores).clamp(0.0, 64.0));
            v[12] = Some((l.five / cores).clamp(0.0, 64.0));
        }
        v[13] = self.pressure_cpu;
        v[14] = self.procs_blocked.map(|b| b as f64);
        v
    }

    /// Nome dos canais indisponíveis neste ciclo.
    pub fn missing_channels(&self) -> Vec<&'static str> {
        self.missing_channels_with(&CHANNELS)
    }

    /// Projeta a máquina nas colunas de uma tabela de canais específica do
    /// substrato (8, 12 ou 20 canais), resolvendo cada nome canônico.
    ///
    /// É o que permite a `affect`/`bayesian`/`consciousness` manter seus
    /// esquemas de canais próprios sem duplicar a leitura de `/proc`: a
    /// máquina é lida uma vez por [`collect`] e o substrato só escolhe quais
    /// canais publica.
    pub fn project<const N: usize>(&self, channels: &[ChannelSpec; N]) -> [Option<f64>; N] {
        std::array::from_fn(|i| self.channel_value(channels[i].name))
    }

    /// Nomes dos canais de `channels` sem medida neste ciclo.
    pub fn missing_channels_with(&self, channels: &[ChannelSpec]) -> Vec<&'static str> {
        channels
            .iter()
            .filter(|spec| self.channel_value(spec.name).is_none())
            .map(|spec| spec.name)
            .collect()
    }

    /// Valor do canal canônico `name`, quando a máquina expõe essa medida.
    fn channel_value(&self, name: &str) -> Option<f64> {
        let cores = self.cores.max(1) as f64;
        match name {
            "cpu_busy" => self.cpu.map(|c| c.busy),
            "cpu_user" => self.cpu.map(|c| c.user),
            "cpu_system" => self.cpu.map(|c| c.system),
            "cpu_iowait" => self.cpu.map(|c| c.iowait),
            "cpu_irq" => self.cpu.map(|c| c.irq),
            "cpu_softirq" => self.cpu.map(|c| c.softirq),
            "cpu_steal" => self.cpu.map(|c| c.steal),
            "mem_used" => self.mem.map(|m| m.used_fraction()),
            "mem_available" => self.mem.map(|m| m.available_fraction()),
            "mem_cached" => self.mem.map(|m| m.cached_fraction()),
            "mem_dirty" => self.mem.map(|m| m.dirty_fraction()),
            "load1_per_core" => self.load.map(|l| (l.one / cores).clamp(0.0, 64.0)),
            "load5_per_core" => self.load.map(|l| (l.five / cores).clamp(0.0, 64.0)),
            "pressure_cpu_some" => self.pressure_cpu,
            "pressure_mem_some" => self.pressure_mem,
            "procs_blocked" => self.procs_blocked.map(|b| b as f64),
            "gpu_util_pct" => self.gpu.map(|g| g.utilization_pct.clamp(0.0, 100.0)),
            "gpu_mem_fraction" => self.gpu.map(|g| g.memory_fraction()),
            "gpu_temp_c" => self.gpu.map(|g| g.temperature_c.clamp(0.0, 150.0)),
            "cgroup_mem_fraction" => self.cgroup_mem_fraction,
            _ => None,
        }
    }

    /// Sinal composto de ativação da máquina em `[0,1]` (CPU, GPU, carga, PSI).
    ///
    /// Usado como entrada dos módulos; `None` se nenhuma das fontes existe.
    pub fn activation(&self) -> Option<f64> {
        let mut sum = 0.0;
        let mut weight = 0.0;
        if let Some(c) = self.cpu {
            sum += 0.45 * c.busy;
            weight += 0.45;
        }
        if let Some(g) = self.gpu {
            sum += 0.20 * (g.utilization_pct / 100.0).clamp(0.0, 1.0);
            weight += 0.20;
        }
        if let Some(l) = self.load {
            let cores = self.cores.max(1) as f64;
            sum += 0.20 * (l.one / cores).clamp(0.0, 1.0);
            weight += 0.20;
        }
        if let Some(p) = self.pressure_cpu {
            sum += 0.15 * p.clamp(0.0, 1.0);
            weight += 0.15;
        }
        if weight > 0.0 {
            Some((sum / weight).clamp(0.0, 1.0))
        } else {
            None
        }
    }
}

/// Coleta a telemetria da máquina; CPU usa o delta do [`CpuMeter`].
pub fn collect(meter: &mut CpuMeter) -> Telemetry {
    let cpu = meter.sample();
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let mem = read_meminfo();
    let load = read_loadavg();
    let pressure_cpu = read_pressure("cpu");
    let pressure_mem = read_pressure("memory");
    let procs_blocked = read_procs_blocked();
    let cgroup_mem_fraction = read_cgroup_mem();
    let (gpu, gpu_error) = read_gpu();
    Telemetry {
        ts: now_epoch(),
        cpu,
        cores,
        mem,
        load,
        pressure_cpu,
        pressure_mem,
        procs_blocked,
        cgroup_mem_fraction,
        gpu,
        gpu_error,
    }
}

fn read_meminfo() -> Option<MemInfo> {
    let text = fs::read_to_string("/proc/meminfo").ok()?;
    let mut total_kb = None;
    let mut avail_kb = None;
    let mut free_kb = Some(0.0);
    let mut cached_kb = Some(0.0);
    let mut dirty_kb = Some(0.0);
    for line in text.lines() {
        let mut it = line.split_whitespace();
        let key = it.next().unwrap_or_default();
        let val = it.next().and_then(|v| v.parse::<f64>().ok());
        match key {
            "MemTotal:" => total_kb = val,
            "MemAvailable:" => avail_kb = val,
            "MemFree:" => free_kb = val,
            "Cached:" => cached_kb = val,
            "Dirty:" => dirty_kb = val,
            _ => {}
        }
    }
    let total_kb = total_kb?;
    if total_kb <= 0.0 {
        return None;
    }
    let avail = avail_kb.unwrap_or(total_kb);
    Some(MemInfo {
        total_mb: total_kb / 1024.0,
        available_mb: avail / 1024.0,
        free_mb: free_kb.unwrap_or(0.0) / 1024.0,
        cached_mb: cached_kb.unwrap_or(0.0) / 1024.0,
        dirty_mb: dirty_kb.unwrap_or(0.0) / 1024.0,
    })
}

fn read_loadavg() -> Option<LoadAvg> {
    let text = fs::read_to_string("/proc/loadavg").ok()?;
    let parts: Vec<&str> = text.split_whitespace().collect();
    if parts.len() < 5 {
        return None;
    }
    let proc_field: Vec<&str> = parts[3].split('/').collect();
    if proc_field.len() != 2 {
        return None;
    }
    Some(LoadAvg {
        one: parts[0].parse().ok()?,
        five: parts[1].parse().ok()?,
        fifteen: parts[2].parse().ok()?,
        running: proc_field[0].parse().ok()?,
        total: proc_field[1].parse().ok()?,
    })
}

fn read_procs_blocked() -> Option<u64> {
    let text = fs::read_to_string("/proc/stat").ok()?;
    text.lines()
        .find_map(|line| line.strip_prefix("procs_blocked "))
        .and_then(|v| v.trim().parse::<u64>().ok())
}

fn read_pressure(kind: &str) -> Option<f64> {
    let text = fs::read_to_string(format!("/proc/pressure/{kind}")).ok()?;
    let line = text.lines().next()?;
    let avg10 = line
        .split_whitespace()
        .find_map(|f| f.strip_prefix("avg10="))?;
    let pct: f64 = avg10.parse().ok()?;
    Some((pct / 100.0).clamp(0.0, 1.0))
}

fn read_cgroup_mem() -> Option<f64> {
    let candidates = [
        ("/sys/fs/cgroup/memory.current", "/sys/fs/cgroup/memory.max"),
        (
            "/sys/fs/cgroup/memory/memory.usage_in_bytes",
            "/sys/fs/cgroup/memory/memory.limit_in_bytes",
        ),
    ];
    for (cur_path, max_path) in candidates {
        let Some(cur) = fs::read_to_string(cur_path)
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok())
        else {
            continue;
        };
        let Some(max) = fs::read_to_string(max_path)
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok())
        else {
            continue;
        };
        if max > 0.0 && max < 1e18 {
            return Some((cur / max).clamp(0.0, 1.0));
        }
    }
    None
}

/// Timeout de uma invocação de `nvidia-smi`. Um driver travado não pode
/// congelar a coleta: o processo é morto e a amostra vira erro explícito.
pub const GPU_TIMEOUT: Duration = Duration::from_secs(2);
/// TTL do cache de sucesso (curto: a GPU muda, mas não a cada ciclo).
pub const GPU_TTL: Duration = Duration::from_secs(10);
/// Backoff após falha/hang: evita re-tentar o driver em todo ciclo.
const GPU_FAILURE_BACKOFF: Duration = Duration::from_secs(20);

type GpuRead = (Option<GpuSample>, Option<String>);
type GpuCacheEntry = (Instant, GpuRead);

static GPU_CACHE: OnceLock<Mutex<HashMap<PathBuf, GpuCacheEntry>>> = OnceLock::new();

fn gpu_cache() -> &'static Mutex<HashMap<PathBuf, GpuCacheEntry>> {
    GPU_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn parse_gpu_output(stdout: &[u8]) -> Result<GpuSample, String> {
    let text = String::from_utf8_lossy(stdout);
    let Some(line) = text.lines().next() else {
        return Err("nvidia-smi: saída vazia".into());
    };
    let parts: Vec<&str> = line.split(',').map(str::trim).collect();
    if parts.len() < 4 {
        return Err(format!("nvidia-smi: linha inesperada {line:?}"));
    }
    let parse = |s: &str| s.parse::<f64>().ok();
    match (parse(parts[0]), parse(parts[1]), parse(parts[2]), parse(parts[3])) {
        (Some(u), Some(used), Some(total), Some(temp)) => Ok(GpuSample {
            utilization_pct: u,
            memory_used_mb: used,
            memory_total_mb: total,
            temperature_c: temp,
        }),
        _ => Err(format!("nvidia-smi: valores não numéricos {line:?}")),
    }
}

/// Executa `program` e captura saída, matando-o se passar de `timeout`.
///
/// `Command::output()` não tem timeout; sem isso, um driver GPU que para de
/// responder travaria todo ciclo (e, em cada daemon, todos os consumidores).
fn run_command_capture(
    program: &Path,
    args: &[&str],
    timeout: Duration,
) -> std::io::Result<std::process::Output> {
    let mut child = Command::new(program)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait()? {
            Some(_) => return child.wait_with_output(),
            None => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::TimedOut,
                        format!("{program:?} excedeu {}s", timeout.as_secs()),
                    ));
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

fn read_gpu_with_timeout(program: &Path, timeout: Duration) -> GpuRead {
    let args = [
        "--query-gpu=utilization.gpu,memory.used,memory.total,temperature.gpu",
        "--format=csv,noheader,nounits",
    ];
    match run_command_capture(program, &args, timeout) {
        Ok(out) if out.status.success() => match parse_gpu_output(&out.stdout) {
            Ok(gpu) => (Some(gpu), None),
            Err(err) => (None, Some(err)),
        },
        Ok(out) => (
            None,
            Some(format!(
                "{} exit {}: {}",
                program.display(),
                out.status.code().unwrap_or(-1),
                String::from_utf8_lossy(&out.stderr).trim()
            )),
        ),
        Err(err) if err.kind() == std::io::ErrorKind::TimedOut => {
            (None, Some(format!("{} excedeu {}s", program.display(), timeout.as_secs())))
        }
        Err(err) => (None, Some(format!("{} indisponível: {err}", program.display()))),
    }
}

fn gpu_cache_ttl(result: &GpuRead) -> Duration {
    if result.1.is_none() {
        GPU_TTL
    } else {
        GPU_FAILURE_BACKOFF
    }
}

/// Lê GPU com cache por binário: sucesso por `GPU_TTL`, falha por
/// `GPU_FAILURE_BACKOFF`. Sem isso, um `nvidia-smi` lento seria chamado a
/// cada ciclo por cada um dos 9 daemons consumidores.
fn read_gpu_cached(program: &Path) -> GpuRead {
    if let Ok(guard) = gpu_cache().lock() {
        if let Some((at, result)) = guard.get(program) {
            if at.elapsed() < gpu_cache_ttl(result) {
                return result.clone();
            }
        }
    }
    let result = read_gpu_with_timeout(program, GPU_TIMEOUT);
    if let Ok(mut guard) = gpu_cache().lock() {
        guard.insert(program.to_path_buf(), (Instant::now(), result.clone()));
        if guard.len() > 16 {
            guard.clear();
        }
    }
    result
}

/// Coleta GPU da máquina (com cache/backoff). Erro é explícito, nunca zero.
fn read_gpu() -> GpuRead {
    read_gpu_cached(Path::new("nvidia-smi"))
}

/// Epoch seconds.
pub fn now_epoch() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_real_machine_telemetry() {
        let mut meter = CpuMeter::default();
        let first = collect(&mut meter);
        assert!(first.cores >= 1);
        assert!(first.mem.is_some(), "sem /proc/meminfo");
        assert!(first.cpu.is_none(), "1ª amostra não tem delta");
        assert!(first.load.is_some(), "sem /proc/loadavg");
        std::thread::sleep(std::time::Duration::from_millis(120));
        let second = collect(&mut meter);
        let cpu = second.cpu.expect("delta de CPU");
        assert!((0.0..=1.0).contains(&cpu.busy));
        assert!((0.0..=1.0).contains(&cpu.user));
        assert!(second.has_machine_data());

        let values = second.channel_values();
        assert_eq!(values.len(), CHANNEL_COUNT);
        assert!(values[0].is_some(), "cpu_busy deveria ter valor");
        assert!(values[7].is_some(), "mem_used deveria ter valor");
        let blocked = second.procs_blocked.expect("procs_blocked de /proc/stat");
        assert!(blocked < 1_000_000, "procs_blocked implausível: {blocked}");
        assert_eq!(values[14].map(|v| v as u64), Some(blocked));
        assert!(second.activation().is_some());
    }

    #[test]
    fn cpu_delta_is_normalized() {
        let prev = CpuTimes {
            user: 100,
            system: 50,
            idle: 850,
            iowait: 20,
            irq: 0,
            softirq: 0,
            steal: 0,
        };
        let cur = CpuTimes {
            user: 150,
            system: 60,
            idle: 900,
            iowait: 30,
            irq: 5,
            softirq: 5,
            steal: 0,
        };
        let d = CpuDelta::between(prev, cur).expect("delta");
        assert!((d.user - 50.0 / 130.0).abs() < 1e-12);
        assert!((d.idle - 50.0 / 130.0).abs() < 1e-12);
        assert!((d.busy - 80.0 / 130.0).abs() < 1e-12);
        assert!((d.irq - 5.0 / 130.0).abs() < 1e-12);
        assert_eq!(d.window_jiffies, 130);
    }

    #[test]
    fn channel_specs_are_unique() {
        for i in 0..CHANNEL_COUNT {
            for j in (i + 1)..CHANNEL_COUNT {
                assert_ne!(CHANNELS[i].name, CHANNELS[j].name);
            }
        }
    }

    #[test]
    fn cgroup_fraction_is_real_or_absent() {
        match read_cgroup_mem() {
            Some(v) => assert!((0.0..=1.0).contains(&v), "fração de cgroup fora de [0,1]: {v}"),
            None => {} // sem cgroup v2/v1 limitado: ausência é legítima, não zero.
        }
    }

    #[test]
    fn gpu_parse_accepts_csv_row() {
        let gpu = parse_gpu_output(b"12, 1024, 4096, 45\n").expect("parse GPU");
        assert_eq!(gpu.utilization_pct, 12.0);
        assert_eq!(gpu.memory_used_mb, 1024.0);
        assert_eq!(gpu.memory_total_mb, 4096.0);
        assert_eq!(gpu.temperature_c, 45.0);
        assert!((gpu.memory_fraction() - 0.25).abs() < 1e-12);
        assert!(parse_gpu_output(b"").is_err(), "saída vazia não pode virar zero");
        assert!(parse_gpu_output(b"[N/A], 100, 200, 40\n").is_err(), "N/A não é numérico");
    }

    #[test]
    fn gpu_read_times_out_and_reports_error() {
        let dir = tempfile::tempdir().unwrap();
        let fake = dir.path().join("slow-nvidia-smi");
        std::fs::write(&fake, "#!/bin/sh\nsleep 30\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let started = Instant::now();
        let (gpu, err) = read_gpu_with_timeout(&fake, Duration::from_millis(300));
        assert!(gpu.is_none(), "hang não pode produzir amostra");
        assert!(err.is_some(), "hang deve reportar motivo");
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "timeout não respeitou: {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn gpu_cache_avoids_repeated_invocations() {
        let dir = tempfile::tempdir().unwrap();
        let counter = dir.path().join("calls");
        let fake_tmp = dir.path().join("nvidia-smi.tmp");
        let fake = dir.path().join("nvidia-smi");
        std::fs::write(
            &fake_tmp,
            format!("#!/bin/sh\necho x >> {}\nprintf '10, 100, 200, 40\\n'\n", counter.display()),
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&fake_tmp, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        std::fs::rename(&fake_tmp, &fake).unwrap();
        let first = read_gpu_cached(&fake);
        assert!(first.0.is_some(), "unexpected gpu read error: {:?}", first.1);
        let second = read_gpu_cached(&fake);
        assert_eq!(first, second, "cache devolve a mesma amostra");
        assert_eq!(
            std::fs::read_to_string(&counter).unwrap().lines().count(),
            1,
            "cache não deve reexecutar nvidia-smi dentro do TTL"
        );
    }

    #[test]
    fn gpu_missing_binary_reports_error_without_panicking() {
        let missing = PathBuf::from("/nonexistent/nvidia-smi-test");
        let (gpu, err) = read_gpu_with_timeout(&missing, Duration::from_secs(1));
        assert!(gpu.is_none());
        assert!(err.is_some(), "binário ausente deve reportar motivo");
    }
}
