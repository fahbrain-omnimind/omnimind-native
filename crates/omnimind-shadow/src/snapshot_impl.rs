// SPDX-License-Identifier: Apache-2.0
//! Implementação do snapshot de ticks do gêmeo (par `ShadowSnapshot`/schema +
//! API delegada para `omnimind_snapshot`), reexportada por `snapshot::shared`.
//!
//! O schema Parquet (tipos/nulos, incl. Int8 kleene, Int32 tryte e campos
//! opcionais) é definido aqui; a escrita atômica, a leitura de round-trip e a
//! varredura do lake vêm de `omnimind_snapshot`.

use omnimind_snapshot::define_cycle_snapshot;

define_cycle_snapshot!(
    schema_version: "omnimind-shadow-tick/v1",
    lake: "shadow_ticks",
    tag: "omnimind-shadow/1.0",
    fields: [
        run_id: String,
        cycle: u32,
        ts: f64,
        status: String,
        mode: String,
        kind: String,
        failover_engaged: bool,
        kleene: i8,
        syndrome_7: u32,
        faulty_channel: opt_u32,
        advisory_hold: bool,
        tryte: i32,
        nsh_published: bool,
        nsh_frame_bytes: u32,
        contract_fresh_enough: opt_u32,
        contract_decoupled_but_linked: opt_u32,
        contract_writer_visible_in_live: opt_u32,
        primary_age_s: opt_f64,
        sigma: opt_f64,
        maat: opt_f64,
        phi: opt_f64,
        psi: opt_f64,
        epsilon: opt_f64,
        pressure_level: String,
        mem_used_pct: f64,
        load1: f64,
        max_cpu_temp_c: f64,
        duration_ms: f64,
        reason: opt_str
    ]
);

/// Alias para compatibilidade com código existente.
pub type ShadowSnapshot = CycleSnapshot;
