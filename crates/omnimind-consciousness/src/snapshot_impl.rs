// SPDX-License-Identifier: Apache-2.0
//! Implementação do snapshot de consciência (par `CycleSnapshot`/schema + API
//! delegada para `omnimind_snapshot`), reexportada por `snapshot::shared`.

omnimind_snapshot::define_cycle_snapshot!(
    schema_version: "omnimind-consciousness-cycle/v1",
    lake: "consciousness_cycles",
    tag: "omnimind-consciousness/1.0",
    fields: [
        run_id: String,
        cycle: u32,
        ts: f64,
        status: String,
        channels_seen: u32,
        window_rows: u32,
        phi_nats: opt_f64,
        phi_normalized: opt_f64,
        phi_envelope: String,
        phi_trit: String,
        phi_zscore: opt_f64,
        coherence_full: opt_f64,
        coherence_sovereign: opt_f64,
        federation_state: opt_str,
        meaning_density: opt_f64,
        production_entropy: opt_f64,
        negative_synergy: opt_f64,
        realization_factor: opt_f64,
        complexity_mean: opt_f64,
        active_ratio_mean: opt_f64,
        calibration_ece: opt_f64,
        calibration_passed: opt_bool,
        potency_alpha: opt_f64,
        workspace_modules: u32,
        modules_json: String,
        duration_ms: f64,
        reason: opt_str,
    ]
);
