// SPDX-License-Identifier: Apache-2.0
//! Implementação do snapshot ternário (par `CycleSnapshot`/schema + API
//! histórica) delegando a lógica comum para `omnimind_snapshot`.

omnimind_snapshot::define_cycle_snapshot!(
    schema_version: "omnimind-ternary-cycle/v1",
    lake: "ternary_cycles",
    tag: "omnimind-ternary/1.0",
    fields: [
        run_id: String,
        cycle: u32,
        ts: f64,
        status: String,
        channels_seen: u32,
        trits_neg: u32,
        trits_zero: u32,
        trits_pos: u32,
        tmu_ratio: f64,
        entropy_bits: f64,
        checksum: i64,
        tryte_sum: i64,
        syndrome7: u32,
        syndrome15: u32,
        faulty_groups: u32,
        faulty_sectors: u32,
        ecc_corrected: bool,
        ecc_selfcheck_ok: bool,
        roundtrip_fidelity: f64,
        kleene_ok: bool,
        membrane_norm: f64,
        trits: String,
        zscores_json: String,
        duration_ms: f64,
        reason: opt_str,
    ]
);
