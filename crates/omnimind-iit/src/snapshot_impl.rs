// SPDX-License-Identifier: Apache-2.0
//! Implementação do snapshot IIT (par `IitSnapshot`/schema + API delegada para
//! `omnimind_snapshot`), reexportada por `snapshot::shared`.
//!
//! O schema Parquet (tipos/nulos) é definido aqui; a escrita atômica, a leitura
//! de round-trip e a varredura do lake vêm de `omnimind_snapshot`.

/// Tag do schema, passada ao macro `define_cycle_snapshot!`.
pub const TAG: &str = "omnimind-iit/1.0";

omnimind_snapshot::define_cycle_snapshot!(
    schema_version: "omnimind-iit-cycle/v1",
    lake: "iit_cycles",
    tag: TAG,
    fields: [
        run_id: String,
        cycle: u32,
        ts: f64,
        status: String,
        source: String,
        n_vars: u32,
        n_samples: u32,
        sample_interval_ms: u32,
        tau: u32,
        method: String,
        phi_star: opt_f64,
        phi_normalized: opt_f64,
        mi_full: opt_f64,
        ceiling_value: opt_f64,
        ceiling_hit: bool,
        mip_m1: String,
        mip_m2: String,
        mip_phi: opt_f64,
        partitions_evaluated: u32,
        spectral_lambda_2: opt_f64,
        reg_used: opt_f64,
        var1_spectral_radius: opt_f64,
        var1_stationary: bool,
        exact: bool,
        channels: String,
        channel_stats: String,
        duration_ms: f64,
        reason: opt_str,
    ]
);

/// Alias estável para o snapshot por ciclo gerado pelo macro.
pub type IitSnapshot = CycleSnapshot;
