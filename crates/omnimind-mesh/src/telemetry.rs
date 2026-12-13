// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Telemetria **da máquina** (fonte do estado da malha, não baseline do i5).
//!
//! A leitura física (`/proc/stat`, `/proc/meminfo`, `/proc/loadavg` e
//! `nvidia-smi`) é única e vive em `omnimind_telemetry`. Este módulo mantém
//! o contrato da malha: [`CpuMeter`] devolve a fração ocupada (o shared devolve
//! `CpuDelta`) e [`Telemetry`] é a projeção da máquina no esquema de 64D
//! consumido por [`Telemetry::code64`].

pub use omnimind_telemetry::GpuSample;

use omnimind_telemetry::{collect as collect_machine, CpuMeter as MachineCpuMeter};

/// Medidor de CPU com delta entre ciclos (primeira leitura não tem delta).
#[derive(Debug, Default)]
pub struct CpuMeter(MachineCpuMeter);

impl CpuMeter {
    /// Lê `/proc/stat` e devolve a fração ocupada desde a amostra anterior.
    ///
    /// Primeira chamada devolve `None` (sem intervalo), por honestidade.
    pub fn sample(&mut self) -> Option<f64> {
        self.0.sample().map(|delta| delta.busy)
    }

    /// Descarta a amostra anterior (reinício de janela).
    pub fn reset(&mut self) {
        self.0.reset()
    }
}

/// Telemetria consolidada de um ciclo, no esquema da malha.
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
    let m = collect_machine(&mut meter.0);
    Telemetry {
        ts: m.ts,
        cpu_busy_fraction: m.cpu.map(|c| c.busy),
        cpu_cores: m.cores,
        loadavg_1: m.load.map(|l| l.one),
        ram_total_mb: m.mem.map(|x| x.total_mb),
        ram_available_mb: m.mem.map(|x| x.available_mb),
        ram_used_fraction: m.mem.map(|x| x.used_fraction()),
        gpu: m.gpu,
        gpu_error: m.gpu_error,
    }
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