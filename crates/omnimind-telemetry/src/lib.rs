// SPDX-License-Identifier: CC-BY-NC-ND-4.0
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