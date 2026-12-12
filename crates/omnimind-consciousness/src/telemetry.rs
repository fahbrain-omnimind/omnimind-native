// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Telemetria **da máquina** para o serviço de consciência.
//!
//! Regra do repositório: cada máquina tem seu banco e a calibração vem da
//! própria máquina. Nada aqui lê `data/` do i5 nem baseline importado: só
//! fontes locais verificáveis.
//!
//! Fontes: `/proc/stat` (delta de CPU e `procs_blocked`), `/proc/meminfo`,
//! `/proc/loadavg`, `/proc/pressure/{cpu,memory}` e `nvidia-smi` opcional.

use std::fs;
use std::process::Command;

/// Quantidade de canais de máquina (também o número de módulos do workspace).
pub const CHANNEL_COUNT: usize = 12;

/// Especificação de um canal de máquina.
#[derive(Debug, Clone, Copy)]
pub struct ChannelSpec {
    /// Nome canônico.
    pub name: &'static str,
    /// Unidade publicada.
    pub unit: &'static str,
    /// Origem verificável.
    pub source: &'static str,
}

/// Os 12 canais de máquina lidos por ciclo.
pub const CHANNELS: [ChannelSpec; CHANNEL_COUNT] = [
    ChannelSpec { name: "cpu_busy", unit: "fraction_0_1", source: "/proc/stat (delta busy/total)" },
    ChannelSpec { name: "cpu_user", unit: "fraction_0_1", source: "/proc/stat (delta user+nice/total)" },
    ChannelSpec { name: "cpu_system", unit: "fraction_0_1", source: "/proc/stat (delta system/total)" },
    ChannelSpec { name: "cpu_iowait", unit: "fraction_0_1", source: "/proc/stat (delta iowait/total)" },
    ChannelSpec { name: "cpu_irq", unit: "fraction_0_1", source: "/proc/stat (delta irq+softirq/total)" },
    ChannelSpec { name: "mem_used", unit: "fraction_0_1", source: "/proc/meminfo ((MemTotal-MemAvailable)/MemTotal)" },
    ChannelSpec { name: "mem_available", unit: "fraction_0_1", source: "/proc/meminfo (MemAvailable/MemTotal)" },
    ChannelSpec { name: "mem_cached", unit: "fraction_0_1", source: "/proc/meminfo (Cached/MemTotal)" },
    ChannelSpec { name: "load1_per_core", unit: "load_per_core", source: "/proc/loadavg (load1/cores)" },
    ChannelSpec { name: "pressure_cpu_some", unit: "fraction_0_1", source: "/proc/pressure/cpu some avg10/100" },
    ChannelSpec { name: "pressure_mem_some", unit: "fraction_0_1", source: "/proc/pressure/memory some avg10/100" },
    ChannelSpec { name: "procs_blocked", unit: "count", source: "/proc/stat (procs_blocked)" },
];

/// Amostra bruta de CPU (jiffies acumulados).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CpuTimes {
    /// Usuário (inclui `nice`).
    pub user: u64,
    /// Sistema.
    pub system: u64,
    /// Ocioso.
    pub idle: u64,
    /// Espera de I/O.
    pub iowait: u64,
    /// IRQ de hardware.
    pub irq: u64,
    /// IRQ de software.
    pub softirq: u64,
    /// Tempo roubado.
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

    /// Total de jiffies.
    pub fn total(&self) -> u64 {
        self.user + self.system + self.idle + self.iowait + self.irq + self.softirq + self.steal
    }
}

/// Delta de CPU em frações de `[0,1]`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CpuDelta {
    /// Fração ocupada.
    pub busy: f64,
    /// Fração em usuário.
    pub user: f64,
    /// Fração em sistema.
    pub system: f64,
    /// Fração em espera de I/O.
    pub iowait: f64,
    /// Fração em IRQ (hard + soft).
    pub irq: f64,
    /// Fração roubada.
    pub steal: f64,
    /// Fração ociosa.
    pub idle: f64,
    /// Janela em jiffies.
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
            irq: (frac(prev.irq, cur.irq) + frac(prev.softirq, cur.softirq)).clamp(0.0, 1.0),
            steal: frac(prev.steal, cur.steal),
            idle,
            window_jiffies: dt,
        })
    }
}

/// Medidor de CPU com estado entre amostras.
#[derive(Debug, Default)]
pub struct CpuMeter {
    prev: Option<CpuTimes>,
}

impl CpuMeter {
    /// Lê `/proc/stat`; devolve `None` na primeira chamada (sem janela).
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

    /// Descarta a amostra anterior.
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
    /// Page cache (MB).
    pub cached_mb: f64,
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
}

/// Carga do sistema.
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

/// Amostra de GPU.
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

/// Telemetria consolidada de uma amostra.
#[derive(Debug, Clone)]
pub struct Telemetry {
    /// Instante da coleta.
    pub ts: f64,
    /// Delta de CPU (None na primeira amostra).
    pub cpu: Option<CpuDelta>,
    /// Núcleos lógicos.
    pub cores: usize,
    /// Memória.
    pub mem: Option<MemInfo>,
    /// Carga.
    pub load: Option<LoadAvg>,
    /// PSI de CPU.
    pub pressure_cpu: Option<f64>,
    /// PSI de memória.
    pub pressure_mem: Option<f64>,
    /// Processos bloqueados.
    pub procs_blocked: Option<u64>,
    /// GPU.
    pub gpu: Option<GpuSample>,
    /// Motivo da ausência de GPU.
    pub gpu_error: Option<String>,
}

impl Telemetry {
    /// `true` quando há pelo menos uma medida real.
    pub fn has_machine_data(&self) -> bool {
        self.cpu.is_some() || self.mem.is_some()
    }

    /// Valores dos 12 canais, `None` quando a fonte não existe.
    pub fn channel_values(&self) -> [Option<f64>; CHANNEL_COUNT] {
        let cores = self.cores.max(1) as f64;
        let mut v: [Option<f64>; CHANNEL_COUNT] = [None; CHANNEL_COUNT];
        if let Some(c) = self.cpu {
            v[0] = Some(c.busy);
            v[1] = Some(c.user);
            v[2] = Some(c.system);
            v[3] = Some(c.iowait);
            v[4] = Some(c.irq);
        }
        if let Some(m) = self.mem {
            v[5] = Some(m.used_fraction());
            v[6] = Some(m.available_fraction());
            v[7] = Some(m.cached_fraction());
        }
        if let Some(l) = self.load {
            v[8] = Some((l.one / cores).clamp(0.0, 64.0));
        }
        v[9] = self.pressure_cpu;
        v[10] = self.pressure_mem;
        v[11] = self.procs_blocked.map(|b| b as f64);
        v
    }

    /// Canais sem medição neste ciclo.
    pub fn missing_channels(&self) -> Vec<&'static str> {
        let values = self.channel_values();
        CHANNELS
            .iter()
            .zip(values.iter())
            .filter_map(|(spec, value)| if value.is_none() { Some(spec.name) } else { None })
            .collect()
    }
}

/// Coleta a telemetria; CPU usa o delta do [`CpuMeter`].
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
        gpu,
        gpu_error,
    }
}

fn read_meminfo() -> Option<MemInfo> {
    let text = fs::read_to_string("/proc/meminfo").ok()?;
    let mut total_kb = None;
    let mut avail_kb = None;
    let mut cached_kb = 0.0;
    for line in text.lines() {
        let mut it = line.split_whitespace();
        let key = it.next().unwrap_or_default();
        let val = it.next().and_then(|v| v.parse::<f64>().ok());
        match key {
            "MemTotal:" => total_kb = val,
            "MemAvailable:" => avail_kb = val,
            "Cached:" => cached_kb = val.unwrap_or(0.0),
            _ => {}
        }
    }
    let total_kb = total_kb?;
    if total_kb <= 0.0 {
        return None;
    }
    Some(MemInfo {
        total_mb: total_kb / 1024.0,
        available_mb: avail_kb.unwrap_or(total_kb) / 1024.0,
        cached_mb: cached_kb / 1024.0,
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

fn read_gpu() -> (Option<GpuSample>, Option<String>) {
    let output = Command::new("nvidia-smi")
        .args([
            "--query-gpu=utilization.gpu,memory.used,memory.total,temperature.gpu",
            "--format=csv,noheader,nounits",
        ])
        .output();
    match output {
        Ok(out) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout);
            let Some(line) = text.lines().next() else {
                return (None, Some("nvidia-smi: saída vazia".into()));
            };
            let parts: Vec<&str> = line.split(',').map(str::trim).collect();
            if parts.len() < 4 {
                return (None, Some(format!("nvidia-smi: linha inesperada {line:?}")));
            }
            let parse = |s: &str| s.parse::<f64>().ok();
            match (parse(parts[0]), parse(parts[1]), parse(parts[2]), parse(parts[3])) {
                (Some(u), Some(used), Some(total), Some(temp)) => (
                    Some(GpuSample {
                        utilization_pct: u,
                        memory_used_mb: used,
                        memory_total_mb: total,
                        temperature_c: temp,
                    }),
                    None,
                ),
                _ => (None, Some(format!("nvidia-smi: valores não numéricos {line:?}"))),
            }
        }
        Ok(out) => (
            None,
            Some(format!(
                "nvidia-smi exit {}: {}",
                out.status.code().unwrap_or(-1),
                String::from_utf8_lossy(&out.stderr).trim()
            )),
        ),
        Err(err) => (None, Some(format!("nvidia-smi indisponível: {err}"))),
    }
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
        assert!(second.has_machine_data());

        let values = second.channel_values();
        assert_eq!(values.len(), CHANNEL_COUNT);
        assert!(values[0].is_some());
        assert!(values[5].is_some());
        assert!(values[11].is_some());
    }

    #[test]
    fn cpu_delta_is_normalized() {
        let prev = CpuTimes { user: 100, system: 50, idle: 850, iowait: 20, irq: 0, softirq: 0, steal: 0 };
        let cur = CpuTimes { user: 150, system: 60, idle: 900, iowait: 30, irq: 5, softirq: 5, steal: 0 };
        let d = CpuDelta::between(prev, cur).expect("delta");
        assert!((d.user - 50.0 / 130.0).abs() < 1e-12);
        assert!((d.busy - 80.0 / 130.0).abs() < 1e-12);
        assert!((d.irq - 10.0 / 130.0).abs() < 1e-12);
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
}
