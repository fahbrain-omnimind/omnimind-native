// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Telemetria **da máquina** para o substrato psicoafetivo (20 canais).
//!
//! A leitura física (`/proc/stat`, `/proc/meminfo`, `/proc/loadavg`,
//! `/proc/pressure/*`, cgroup v2/v1 e `nvidia-smi`) é única e vive em
//! `omnimind_telemetry`; este módulo fixa o esquema de 20 canais do afeto e
//! projeta a máquina neles, sem duplicar leitores.

pub use omnimind_telemetry::{
    ChannelSpec, CpuDelta, CpuMeter, CpuTimes, GpuSample, LoadAvg, MemInfo,
    Telemetry as MachineTelemetry, now_epoch,
};

/// Quantidade de canais de máquina que alimentam as 18 afecções basais.
pub const CHANNEL_COUNT: usize = 20;

/// Os 20 canais de máquina lidos por ciclo.
pub const CHANNELS: [ChannelSpec; CHANNEL_COUNT] = [
    ChannelSpec { name: "cpu_busy", unit: "fraction_0_1", source: "/proc/stat (delta busy/total)" },
    ChannelSpec { name: "cpu_user", unit: "fraction_0_1", source: "/proc/stat (delta user+nice/total)" },
    ChannelSpec { name: "cpu_system", unit: "fraction_0_1", source: "/proc/stat (delta system/total)" },
    ChannelSpec { name: "cpu_iowait", unit: "fraction_0_1", source: "/proc/stat (delta iowait/total)" },
    ChannelSpec { name: "cpu_irq", unit: "fraction_0_1", source: "/proc/stat (delta irq/total)" },
    ChannelSpec { name: "cpu_softirq", unit: "fraction_0_1", source: "/proc/stat (delta softirq/total)" },
    ChannelSpec { name: "cpu_steal", unit: "fraction_0_1", source: "/proc/stat (delta steal/total)" },
    ChannelSpec { name: "mem_used", unit: "fraction_0_1", source: "/proc/meminfo ((MemTotal-MemAvailable)/MemTotal)" },
    ChannelSpec { name: "mem_available", unit: "fraction_0_1", source: "/proc/meminfo (MemAvailable/MemTotal)" },
    ChannelSpec { name: "mem_cached", unit: "fraction_0_1", source: "/proc/meminfo (Cached/MemTotal)" },
    ChannelSpec { name: "mem_dirty", unit: "fraction_0_1", source: "/proc/meminfo (Dirty/MemTotal)" },
    ChannelSpec { name: "load1_per_core", unit: "load_per_core", source: "/proc/loadavg (load1/cores)" },
    ChannelSpec { name: "load5_per_core", unit: "load_per_core", source: "/proc/loadavg (load5/cores)" },
    ChannelSpec { name: "pressure_cpu_some", unit: "fraction_0_1", source: "/proc/pressure/cpu some avg10/100" },
    ChannelSpec { name: "pressure_mem_some", unit: "fraction_0_1", source: "/proc/pressure/memory some avg10/100" },
    ChannelSpec { name: "procs_blocked", unit: "count", source: "/proc/stat (procs_blocked)" },
    ChannelSpec { name: "gpu_util_pct", unit: "percent_0_100", source: "nvidia-smi utilization.gpu" },
    ChannelSpec { name: "gpu_mem_fraction", unit: "fraction_0_1", source: "nvidia-smi memory.used/memory.total" },
    ChannelSpec { name: "gpu_temp_c", unit: "celsius", source: "nvidia-smi temperature.gpu" },
    ChannelSpec { name: "cgroup_mem_fraction", unit: "fraction_0_1", source: "/sys/fs/cgroup/memory.current/memory.max" },
];

/// Telemetria do ciclo: a máquina lida compartilhada, projetada nos 20 canais.
#[derive(Debug, Clone)]
pub struct Telemetry(MachineTelemetry);

impl std::ops::Deref for Telemetry {
    type Target = MachineTelemetry;

    fn deref(&self) -> &MachineTelemetry {
        &self.0
    }
}

impl Telemetry {
    /// `true` quando há pelo menos uma medida real da máquina.
    pub fn has_machine_data(&self) -> bool {
        self.0.has_machine_data()
    }

    /// Valores dos 20 canais, `None` quando a fonte não existe nesta máquina.
    pub fn channel_values(&self) -> [Option<f64>; CHANNEL_COUNT] {
        self.0.project(&CHANNELS)
    }

    /// Nome dos canais indisponíveis neste ciclo.
    pub fn missing_channels(&self) -> Vec<&'static str> {
        self.0.missing_channels_with(&CHANNELS)
    }
}

/// Coleta a telemetria da máquina; CPU usa o delta do [`CpuMeter`].
pub fn collect(meter: &mut CpuMeter) -> Telemetry {
    Telemetry(omnimind_telemetry::collect(meter))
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
        assert!(values[0].is_some(), "cpu_busy deveria ter valor");
        assert!(values[7].is_some(), "mem_used deveria ter valor");
        assert!(values[15].is_some(), "procs_blocked deveria ter valor");
        // GPU e cgroup são opcionais: espelham a presença da fonte, nunca zero.
        let gpu = second.gpu.is_some();
        for (index, name) in [16, 17, 18]
            .into_iter()
            .zip(["gpu_util_pct", "gpu_mem_fraction", "gpu_temp_c"])
        {
            assert_eq!(values[index].is_some(), gpu, "{name} deve espelhar a GPU");
        }
        if second.cgroup_mem_fraction.is_none() {
            assert!(values[19].is_none(), "cgroup ausente não pode virar 0");
        }
        // missing_channels é o complemento exato dos canais não medidos.
        let missing = second.missing_channels();
        assert!(missing.iter().all(|name| CHANNELS.iter().any(|c| c.name == *name)));
        for (index, spec) in CHANNELS.iter().enumerate() {
            assert_eq!(
                values[index].is_none(),
                missing.contains(&spec.name),
                "canal {} inconsistente entre channel_values e missing_channels",
                spec.name
            );
        }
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