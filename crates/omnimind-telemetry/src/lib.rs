// SPDX-License-Identifier: Apache-2.0
//! Telemetria da máquina compartilhada pelos substratos da onda 2.
//!
//! Fonte única de leitura de `/proc/stat`, `/proc/meminfo`, `/proc/loadavg`,
//! `/proc/pressure/{cpu,memory}` e `nvidia-smi` (opcional; ausência vira
//! `None` + motivo, nunca zero). Consumers reexportam o módulo como
//! `telemetry` para preservar os caminhos públicos antigos
//! `None` + motivo, nunca zero). Consumers reexportam o módulo como
//! `telemetry` para preservar os caminhos públicos antigos
//! (`omnimind-ternary::telemetry::collect`, etc.).
//!
//! O módulo `series` é o contrato de série temporal (amostras com recusa de
//! série degenerada) usado pelo Φ* gaussiano do `omnimind-iit`.

pub mod series;
pub mod telemetry;

pub use series::{
    channel_stats, read_load1, read_proc_stat, read_psi_cpu_fraction, read_ram_used_fraction,
    sample_machine, ChannelStat, SamplePlan, SeriesGrid, MIN_INTERVAL_MS,
};
pub use telemetry::{
    collect, ChannelSpec, CpuDelta, CpuMeter, CpuTimes, GpuSample, LoadAvg, MemInfo, Telemetry,
    now_epoch,
};

/// Gera o wrapper `Telemetry`, `collect(meter)` e teste de unicidade para `CHANNEL_COUNT`/`CHANNELS`.
#[macro_export]
macro_rules! define_projected_telemetry {
    ($count:ident, $channels:ident) => {
        /// Telemetria do ciclo: a máquina lida compartilhada, projetada nos canais do domínio.
        #[derive(Debug, Clone)]
        pub struct Telemetry($crate::Telemetry);

        impl ::std::ops::Deref for Telemetry {
            type Target = $crate::Telemetry;
            fn deref(&self) -> &$crate::Telemetry {
                &self.0
            }
        }

        impl Telemetry {
            /// `true` quando há pelo menos uma medida real da máquina.
            pub fn has_machine_data(&self) -> bool {
                self.0.has_machine_data()
            }
            /// Valores dos canais, `None` quando a fonte não existe nesta máquina.
            pub fn channel_values(&self) -> [Option<f64>; $count] {
                self.0.project(&$channels)
            }
            /// Nome dos canais indisponíveis neste ciclo.
            pub fn missing_channels(&self) -> Vec<&'static str> {
                self.0.missing_channels_with(&$channels)
            }
        }

        /// Coleta a telemetria da máquina; CPU usa o delta do [`CpuMeter`].
        pub fn collect(meter: &mut $crate::CpuMeter) -> Telemetry {
            Telemetry($crate::collect(meter))
        }

        #[cfg(test)]
        mod generated_telemetry_tests {
            use super::*;

            #[test]
            fn channel_specs_are_unique() {
                for i in 0..$count {
                    for j in (i + 1)..$count {
                        assert_ne!($channels[i].name, $channels[j].name);
                    }
                }
            }
        }
    };
}