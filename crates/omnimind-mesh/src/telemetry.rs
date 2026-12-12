// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Telemetria **da máquina** (fonte do estado da malha, não baseline do i5).
//!
//! Fontes, todas locais e verificáveis:
//!
//! - CPU: `/proc/stat` (delta de `user+nice+system+irq+softirq+steal` sobre o
//!   total do mesmo intervalo) — `cpu_busy_fraction ∈ [0,1]`.
//! - RAM: `/proc/meminfo` (`MemTotal`, `MemAvailable`) em MB.
//! - Carga: `/proc/loadavg` normalizada por núcleo.
//! - GPU: `nvidia-smi --query-gpu=utilization.gpu,memory.used,memory.total,
//!   temperature.gpu --format=csv,noheader,nounits` (L4 na VM; ausente ⇒
//!   `None` + motivo, nunca zero inventado).
//!
//! Nada aqui lê `data/` do i5 nem baseline de Dodecatíade. O código de
//! telemetria da malha é próprio, mas a leitura é a mesma fonte de sistema
//! usada pelos outros serviços (`/proc`, `nvidia-smi`).

use std::fs;
use std::process::Command;

/// Amostra bruta de CPU (jiffies acumulados).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuSample {
    /// Total de jiffies (todos os campos).
    pub total: u64,
    /// Jiffies ociosos (`idle` + `iowait`).
    pub idle: u64,
}

/// Medidor de CPU com delta entre ciclos (primeira leitura não tem delta).
#[derive(Debug, Default)]
pub struct CpuMeter {
    prev: Option<CpuSample>,
}

impl CpuMeter {
    /// Lê `/proc/stat` e devolve a fração ocupada desde a amostra anterior.
    ///
    /// Primeira chamada devolve `None` (sem intervalo), por honestidade.
    pub fn sample(&mut self) -> Option<f64> {
        let cur = read_proc_stat()?;
        let frac = self.prev.map(|prev| {
            let dt = cur.total.saturating_sub(prev.total) as f64;
            let di = cur.idle.saturating_sub(prev.idle) as f64;
            if dt <= 0.0 {
                return 0.0;
            }
            ((dt - di) / dt).clamp(0.0, 1.0)
        });
        self.prev = Some(cur);
        frac
    }

    /// Descarta a amostra anterior (reinício de janela).
    pub fn reset(&mut self) {
        self.prev = None;
    }
}

fn read_proc_stat() -> Option<CpuSample> {
    let text = fs::read_to_string("/proc/stat").ok()?;
    let line = text.lines().next()?;
    let mut fields = line.split_whitespace();
    if fields.next()? != "cpu" {
        return None;
    }
    let vals: Vec<u64> = fields.filter_map(|v| v.parse::<u64>().ok()).collect();
    if vals.len() < 4 {
        return None;
    }
    let total: u64 = vals.iter().sum();
    // user nice system idle iowait irq softirq steal guest guest_nice
    let idle = vals[3] + vals.get(4).copied().unwrap_or(0);
    Some(CpuSample { total, idle })
}

/// Amostra de GPU (uma GPU, a primeira reportada pelo `nvidia-smi`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GpuSample {
    /// Utilização do SM em % (0–100).
    pub utilization_pct: f64,
    /// VRAM usada em MB.
    pub memory_used_mb: f64,
    /// VRAM total em MB.
    pub memory_total_mb: f64,
    /// Temperatura em °C.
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
    /// Fração de CPU ocupada desde o ciclo anterior (`None` na 1ª amostra).
    pub cpu_busy_fraction: Option<f64>,
    /// Núcleos lógicos disponíveis.
    pub cpu_cores: usize,
    /// Carga média de 1 minuto (quando legível).
    pub loadavg_1: Option<f64>,
    /// RAM total em MB.
    pub ram_total_mb: Option<f64>,
    /// RAM disponível em MB.
    pub ram_available_mb: Option<f64>,
    /// Fração de RAM usada em `[0,1]`.
    pub ram_used_fraction: Option<f64>,
    /// GPU (quando `nvidia-smi` responde).
    pub gpu: Option<GpuSample>,
    /// Motivo explícito quando a GPU não foi lida.
    pub gpu_error: Option<String>,
}

impl Telemetry {
    /// `true` quando há pelo menos uma medida real da máquina.
    pub fn has_machine_data(&self) -> bool {
        self.cpu_busy_fraction.is_some()
            || self.ram_used_fraction.is_some()
            || self.gpu.is_some()
    }

    /// Código 64D determinístico a partir da telemetria real.
    ///
    /// Coordenadas usadas (resto zero, base ortonormal fixa do lift):
    /// `0` CPU ocupada, `1` carga/cores (clamp 2), `2` RAM usada,
    /// `3` RAM disponível (fração), `4` GPU util/100, `5` VRAM usada,
    /// `6` temperatura GPU/100, `7` núcleos/64.
    ///
    /// Coordenada sem medida = 0 **e** registrada em `missing` para o
    /// chamador poder marcar `degraded` com motivo.
    pub fn code64(&self) -> (Vec<f64>, Vec<&'static str>) {
        let mut v = vec![0.0f64; 64];
        let mut missing: Vec<&'static str> = Vec::new();
        match self.cpu_busy_fraction {
            Some(x) => v[0] = x,
            None => missing.push("cpu_busy_fraction"),
        }
        match (self.loadavg_1, self.cpu_cores) {
            (Some(load), cores) if cores > 0 => v[1] = (load / cores as f64 / 2.0).clamp(0.0, 1.0),
            _ => missing.push("loadavg_1"),
        }
        match self.ram_used_fraction {
            Some(x) => v[2] = x,
            None => missing.push("ram_used_fraction"),
        }
        if let Some(avail) = self.ram_available_fraction() {
            v[3] = avail;
        } else {
            missing.push("ram_available_fraction");
        }
        match self.gpu {
            Some(g) => {
                v[4] = (g.utilization_pct / 100.0).clamp(0.0, 1.0);
                v[5] = g.memory_fraction();
                v[6] = (g.temperature_c / 100.0).clamp(0.0, 1.5);
            }
            None => {
                missing.push("gpu_utilization");
                missing.push("gpu_memory");
                missing.push("gpu_temperature");
            }
        }
        if self.cpu_cores > 0 {
            v[7] = (self.cpu_cores as f64 / 64.0).min(1.0);
        }
        (v, missing)
    }

    /// Fração disponível de RAM em `[0,1]`.
    pub fn ram_available_fraction(&self) -> Option<f64> {
        match (self.ram_available_mb, self.ram_total_mb) {
            (Some(a), Some(t)) if t > 0.0 => Some((a / t).clamp(0.0, 1.0)),
            _ => None,
        }
    }
}

/// Coleta a telemetria da máquina. CPU usa o delta do [`CpuMeter`].
pub fn collect(meter: &mut CpuMeter) -> Telemetry {
    let cpu_busy_fraction = meter.sample();
    let cpu_cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let (ram_total_mb, ram_available_mb, ram_used_fraction) = read_meminfo();
    let loadavg_1 = read_loadavg();
    let (gpu, gpu_error) = read_gpu();
    Telemetry {
        ts: now_epoch(),
        cpu_busy_fraction,
        cpu_cores,
        loadavg_1,
        ram_total_mb,
        ram_available_mb,
        ram_used_fraction,
        gpu,
        gpu_error,
    }
}

fn read_meminfo() -> (Option<f64>, Option<f64>, Option<f64>) {
    let Ok(text) = fs::read_to_string("/proc/meminfo") else {
        return (None, None, None);
    };
    let mut total_kb = None;
    let mut avail_kb = None;
    for line in text.lines() {
        let mut it = line.split_whitespace();
        match it.next() {
            Some("MemTotal:") => total_kb = it.next().and_then(|v| v.parse::<f64>().ok()),
            Some("MemAvailable:") => avail_kb = it.next().and_then(|v| v.parse::<f64>().ok()),
            _ => {}
        }
    }
    match (total_kb, avail_kb) {
        (Some(t), Some(a)) if t > 0.0 => {
            let total_mb = t / 1024.0;
            let avail_mb = a / 1024.0;
            let used = ((t - a) / t).clamp(0.0, 1.0);
            (Some(total_mb), Some(avail_mb), Some(used))
        }
        (Some(t), _) if t > 0.0 => (Some(t / 1024.0), None, None),
        _ => (None, None, None),
    }
}

fn read_loadavg() -> Option<f64> {
    let text = fs::read_to_string("/proc/loadavg").ok()?;
    text.split_whitespace().next()?.parse::<f64>().ok()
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
        assert!(first.cpu_cores >= 1);
        assert!(first.ram_total_mb.unwrap_or(0.0) > 0.0, "sem /proc/meminfo");
        assert!(first.ram_used_fraction.is_some());
        assert!(first.cpu_busy_fraction.is_none(), "1ª amostra não tem delta");
        std::thread::sleep(std::time::Duration::from_millis(120));
        let second = collect(&mut meter);
        let busy = second.cpu_busy_fraction.expect("delta de CPU");
        assert!((0.0..=1.0).contains(&busy));
        assert!(second.has_machine_data());
    }

    #[test]
    fn code64_reflects_measurements_and_flags_missing() {
        let tel = Telemetry {
            ts: 0.0,
            cpu_busy_fraction: Some(0.25),
            cpu_cores: 8,
            loadavg_1: Some(2.0),
            ram_total_mb: Some(1000.0),
            ram_available_mb: Some(400.0),
            ram_used_fraction: Some(0.6),
            gpu: Some(GpuSample {
                utilization_pct: 50.0,
                memory_used_mb: 1000.0,
                memory_total_mb: 4000.0,
                temperature_c: 40.0,
            }),
            gpu_error: None,
        };
        let (code, missing) = tel.code64();
        assert_eq!(code.len(), 64);
        assert!(missing.is_empty());
        assert!((code[0] - 0.25).abs() < 1e-12);
        assert!((code[1] - 2.0 / 8.0 / 2.0).abs() < 1e-12);
        assert!((code[2] - 0.6).abs() < 1e-12);
        assert!((code[3] - 0.4).abs() < 1e-12);
        assert!((code[4] - 0.5).abs() < 1e-12);
        assert!((code[5] - 0.25).abs() < 1e-12);
        assert!((code[6] - 0.4).abs() < 1e-12);

        let empty = Telemetry {
            ts: 0.0,
            cpu_busy_fraction: None,
            cpu_cores: 0,
            loadavg_1: None,
            ram_total_mb: None,
            ram_available_mb: None,
            ram_used_fraction: None,
            gpu: None,
            gpu_error: Some("ausente".into()),
        };
        let (code, missing) = empty.code64();
        assert!(code.iter().all(|v| *v == 0.0));
        assert!(missing.contains(&"cpu_busy_fraction"));
        assert!(missing.contains(&"gpu_utilization"));
        assert!(!empty.has_machine_data());
    }
}
