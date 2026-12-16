// SPDX-License-Identifier: Apache-2.0
//! Implementação do snapshot afetivo (par `CycleSnapshot`/schema + API
//! delegada para `omnimind_snapshot`), reexportada por `snapshot::shared`.

omnimind_snapshot::define_cycle_snapshot!(
    schema_version: "omnimind-affect-cycle/v1",
    lake: "affect_cycles",
    tag: "omnimind-affect/1.0",
    fields: [
        run_id: String,
        cycle: u32,
        ts: f64,
        status: String,
        channels_seen: u32,
        basal_neg: u32,
        basal_zero: u32,
        basal_pos: u32,
        soler_neg: u32,
        soler_zero: u32,
        soler_pos: u32,
        panksepp_syndrome: u32,
        faulty_systems: u32,
        frame28_norm: f64,
        frame28_entropy: f64,
        membrane_norm: f64,
        roundtrip_fidelity: f64,
        kleene_ok: bool,
        tryte_sum: i64,
        basal_trits: String,
        soler_trits: String,
        header_trits: String,
        frame28_json: String,
        panksepp_json: String,
        duration_ms: f64,
        reason: opt_str,
    ]
);
