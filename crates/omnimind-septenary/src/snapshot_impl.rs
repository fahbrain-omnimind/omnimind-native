// SPDX-License-Identifier: Apache-2.0
//! Implementação do snapshot septenário (par `CycleSnapshot`/schema + API
//! delegada para `omnimind_snapshot`), reexportada por `snapshot::shared`.

omnimind_snapshot::define_cycle_snapshot!(
    schema_version: "omnimind-septenary-cycle/v1",
    lake: "septenary_cycles",
    tag: "omnimind-septenary/1.0",
    fields: [
        run_id: String,
        cycle: u32,
        ts: f64,
        status: String,
        input_signal: f64,
        action: String,
        cycle_type: String,
        rsi_0: f64,
        rsi_1: f64,
        rsi_2: f64,
        thermo_0: f64,
        thermo_1: f64,
        thermo_2: f64,
        thermo_3: f64,
        rsi_entropy_bits: f64,
        thermo_entropy_bits: f64,
        born_max: f64,
        shadow: String,
        membrane_norm: f64,
        ternary_membrane_norm: f64,
        batch_actions: String,
        invariants_ok: bool,
        duration_ms: f64,
        reason: opt_str,
    ]
);
