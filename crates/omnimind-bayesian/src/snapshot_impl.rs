// SPDX-License-Identifier: Apache-2.0
//! Implementação do snapshot bayesiano (par `CycleSnapshot`/schema + API
//! delegada para `omnimind_snapshot`), reexportada por `snapshot::shared`.

omnimind_snapshot::define_cycle_snapshot!(
    schema_version: "omnimind-bayesian-cycle/v1",
    lake: "bayesian_cycles",
    tag: "omnimind-bayesian/1.0",
    fields: [
        run_id: String,
        cycle: u32,
        ts: f64,
        status: String,
        window_rows: u32,
        channels_used: u32,
        pca_k: opt_u32,
        pca_var_explained: opt_f64,
        elbo: opt_f64,
        neg_elbo: opt_f64,
        expected_recon_nll: opt_f64,
        likelihood_norm_const: opt_f64,
        kl_to_prior: opt_f64,
        log_evidence: opt_f64,
        phi_star_nats: opt_f64,
        oizumi_phi_nats: opt_f64,
        granger_pairs_ok: opt_u32,
        granger_max_log_ratio: opt_f64,
        granger_min_p: opt_f64,
        te_max_nats: opt_f64,
        risk_action: opt_u32,
        risk_action_name: opt_str,
        risk_margin: opt_f64,
        embedding_var: opt_f64,
        estimates_json: String,
        duration_ms: f64,
        reason: opt_str,
    ]
);
