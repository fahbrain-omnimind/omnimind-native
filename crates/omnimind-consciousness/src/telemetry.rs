// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Telemetria **da máquina** para o serviço de consciência (12 canais).
//!
//! A leitura física (`/proc/stat`, `/proc/meminfo`, `/proc/loadavg`,
//! `/proc/pressure/*` e `nvidia-smi` opcional) é única e vive em
//! `omnimind_telemetry`; este módulo fixa os 12 canais do substrato e projeta
//! a máquina neles. O canal `cpu_irq` funde hard+soft, contrato próprio do
//! substrato (corrigido na projeção, sem renomear o canal publicado).

pub use omnimind_telemetry::{
    ChannelSpec, CpuDelta, CpuMeter, CpuTimes, GpuSample, LoadAvg, MemInfo,
    Telemetry as MachineTelemetry, now_epoch,
};

/// Quantidade de canais de máquina (também o número de módulos do workspace).
pub const CHANNEL_COUNT: usize = 12;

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

/// Telemetria da amostra: a máquina lida compartilhada, projetada nos 12 canais.
#[derive(Debug, Clone)]
pub struct Telemetry(MachineTelemetry);

impl std::ops::Deref for Telemetry {
    type Target = MachineTelemetry;

    fn deref(&self) -> &MachineTelemetry {
        &self.0
    }
}

impl Telemetry {
    /// `true` quando há pelo menos uma medida real.
    pub fn has_machine_data(&self) -> bool {
        self.0.has_machine_data()
    }

    /// Valores dos 12 canais, `None` quando a fonte não existe.
    ///
    /// `cpu_irq` é a soma de hard+soft (o shared projeta só o hard); o resto
    /// das colunas vem da projeção por nome canônico.
    pub fn channel_values(&self) -> [Option<f64>; CHANNEL_COUNT] {
        let mut values = self.0.project(&CHANNELS);
        if let Some(cpu) = self.cpu {
            values[4] = Some((cpu.irq + cpu.softirq).clamp(0.0, 1.0));
        }
        values
    }

    /// Canais sem medição neste ciclo (respeita a fusão de `cpu_irq`).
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
        assert!(values[0].is_some(), "cpu_busy");
        assert!(values[5].is_some(), "mem_used");
        assert!(values[11].is_some(), "procs_blocked");
        // Contrato do substrato: cpu_irq = hard + soft.
        assert!((values[4].unwrap() - (cpu.irq + cpu.softirq)).abs() < 1e-12);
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