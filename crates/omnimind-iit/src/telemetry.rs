// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Série multivariada **real** da máquina para o Φ* gaussiano.
//!
//! O Φ* de Oizumi–Amari é definido sobre a densidade conjunta de um processo
//! `X_t → X_{t+τ}`. A série é construída a partir de leituras diretas de
//! `/proc` (sem subprocesso, sem RNG, sem fixture) em
//! [`omnimind_telemetry::series`]; este módulo preserva o caminho público
//! `omnimind_iit::telemetry::sample_machine` etc. sem duplicar o amostrador.
//!
//! Este é o contrato de **série** (amostras ao longo do tempo), distinto do
//! snapshot por ciclo de [`omnimind_telemetry::telemetry`] usado pelos demais
//! substratos.

pub use omnimind_telemetry::series::{
    channel_stats, read_load1, read_proc_stat, read_psi_cpu_fraction, read_ram_used_fraction,
    sample_machine, ChannelStat, SamplePlan, SeriesGrid, MIN_INTERVAL_MS,
};