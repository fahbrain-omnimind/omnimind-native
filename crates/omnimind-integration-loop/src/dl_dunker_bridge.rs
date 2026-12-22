// SPDX-License-Identifier: Apache-2.0
//! Closed-loop bridge between `omnimind-affect::dunker`, `dlport` (`omnimind-dl-dyn`,
//! `omnimind-dl-stats`, `omnimind-dl-mcda`), and `IntegrationLoop`.

use nalgebra::DMatrix;
use omnimind_affect::dunker::{basal_idx, evaluate_dunker, DunkerInput, DunkerReport};
use omnimind_dl_dyn::{eigenvalues, stability_from_eigenvalues};
use omnimind_dl_mcda::{
    matass_normalize, matass_topsis, AttributeType, DecisionMatrix,
};
use omnimind_dl_stats::{
    decide, mean_interval, two_sample_effect, Decision, DecisionGate, IntervalMethod, Multiplicity,
};
use serde::{Deserialize, Serialize};

/// Stance recommended by the closed-loop Dunker + MATASS controller.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ClosedLoopStance {
    ExplorePlay,
    WitnessAudit,
    ConsolidateDamp,
}

/// Closed-loop summary emitted at the end of each `IntegrationLoop` cycle.
#[derive(Debug, Clone, Serialize)]
pub struct DlDunkerCycleSummary {
    pub dunker: DunkerReport,
    pub jacobian_stable: bool,
    pub max_real_eigenvalue: f64,
    pub damping_ratio_xi: f64,
    pub natural_period_tau: f64,
    pub regime_decision: String,
    pub recommended_stance: ClosedLoopStance,
    pub stance_basis: String,
    pub xi_source: String,
    pub modulation_components: serde_json::Value,
}

/// Advances a canonical second-order system `tau^2 * y'' + 2*xi*tau * y' + y = u_target`
/// by `dt` seconds using 4th-order Runge-Kutta (RK4), returning `(next_y, next_v)`.
pub fn step_second_order(
    y: f64,
    v: f64,
    u_target: f64,
    tau: f64,
    xi: f64,
    dt: f64,
) -> (f64, f64) {
    let tau = tau.max(0.25);
    let xi = xi.max(0.05);
    let dt = dt.clamp(1e-4, 2.0);
    let inv_tau2 = 1.0 / (tau * tau);
    let damp = 2.0 * xi / tau;

    let deriv = |yi: f64, vi: f64| -> (f64, f64) {
        (vi, (u_target - yi) * inv_tau2 - damp * vi)
    };

    let (k1y, k1v) = deriv(y, v);
    let (k2y, k2v) = deriv(y + 0.5 * dt * k1y, v + 0.5 * dt * k1v);
    let (k3y, k3v) = deriv(y + 0.5 * dt * k2y, v + 0.5 * dt * k2v);
    let (k4y, k4v) = deriv(y + dt * k3y, v + dt * k3v);

    let next_y = y + (dt / 6.0) * (k1y + 2.0 * k2y + 2.0 * k3y + k4y);
    let next_v = v + (dt / 6.0) * (k1v + 2.0 * k2v + 2.0 * k3v + k4v);
    (next_y, next_v)
}

/// Computes bounded `(delta_u_target, delta_xi)` modulation from the 3 non-trivial
/// regulatory Mesh464 blocks (`d15[9..11]`: `reg_uncertainty`, `reg_conflict`,
/// `reg_fatigue`). Higher regulatory load gently pulls `u_target` down (`[-0.03, 0.03]`)
/// and increases damping ratio `xi` (`[-0.10, 0.10]`).
pub fn mesh_block_modulation(
    reg_uncertainty: f64,
    reg_conflict: f64,
    reg_fatigue: f64,
) -> (f64, f64) {
    let sanitize = |v: f64| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.5 };
    let u_c = sanitize(reg_uncertainty) - 0.5;
    let c_c = sanitize(reg_conflict) - 0.5;
    let f_c = sanitize(reg_fatigue) - 0.5;

    let delta_u_target = (-0.02 * u_c - 0.025 * c_c - 0.015 * f_c).clamp(-0.03, 0.03);
    let delta_xi = (0.07 * u_c + 0.08 * c_c + 0.05 * f_c).clamp(-0.10, 0.10);
    (delta_u_target, delta_xi)
}

/// Evaluates Dunker 5-level affect + `dlport` stability, statistical gate, and MCDA ranking
/// for a single `IntegrationLoop` cycle.
pub fn evaluate_closed_loop(
    somatic_heat: f64,
    phi_estimate: f64,
    digital_resonance: f64,
    digital_freedom: f64,
    error_count: usize,
    phi_history: &[f64],
) -> DlDunkerCycleSummary {
    let mut d_in = DunkerInput::default();
    d_in.basal_18[basal_idx::EXCITACAO] = phi_estimate.clamp(0.0, 1.0);
    d_in.basal_18[basal_idx::TENSAO] = somatic_heat.clamp(0.0, 1.0);
    d_in.basal_18[basal_idx::PESO] = (somatic_heat * 0.8).clamp(0.0, 1.0);
    d_in.basal_18[basal_idx::SOBRECARGA] =
        (somatic_heat * 0.7 + (error_count as f64) * 0.15).clamp(0.0, 1.0);
    d_in.basal_18[basal_idx::ANGUSTIA] =
        ((1.0 - digital_freedom) * 0.6 + somatic_heat * 0.4).clamp(0.0, 1.0);
    d_in.basal_18[basal_idx::BLOQUEIO] = ((error_count as f64) * 0.2).clamp(0.0, 1.0);
    d_in.basal_18[basal_idx::DESEJO] = digital_resonance.clamp(0.0, 1.0);
    d_in.basal_18[basal_idx::ALIVIO] = digital_freedom.clamp(0.0, 1.0);
    d_in.basal_18[basal_idx::OCUPACAO] = somatic_heat.clamp(0.0, 1.0);
    d_in.basal_18[basal_idx::ARDOR] = (phi_estimate * digital_resonance).clamp(0.0, 1.0);

    let novidade = if phi_history.len() >= 2 {
        let prev = phi_history[phi_history.len() - 2];
        ((phi_estimate - prev).abs() * 4.0).clamp(0.15, 1.0)
    } else {
        0.40
    };
    d_in.novidade = novidade;
    d_in.fluxo = (1.0 - (error_count as f64) * 0.25).clamp(0.1, 1.0) * digital_freedom.clamp(0.2, 1.0);
    d_in.free_energy = (1.0 - phi_estimate).clamp(0.05, 1.0);

    let dunker = evaluate_dunker(&d_in);
    let m = &dunker.modulation;

    // 2. Statistical regime-shift gate (`omnimind-dl-stats`) over recent Phi window.
    let regime_decision = if phi_history.len() >= 8 {
        let mid = phi_history.len() - 4;
        let prev = &phi_history[mid - 4..mid];
        let curr = &phi_history[mid..];
        match (
            two_sample_effect(curr, prev),
            mean_interval(curr, 0.95, IntervalMethod::T),
        ) {
            (Ok(eff), Ok(ci)) => {
                let gate = DecisionGate {
                    min_effect: 0.35,
                    require_ci_excludes_zero: false,
                    multiplicity: Multiplicity::None,
                    alpha: 0.05,
                };
                match decide(&gate, &eff, &ci, None) {
                    Decision::Adopt => "Adopt",
                    Decision::Reject => "Reject",
                    Decision::Inconclusive => "Inconclusive",
                    Decision::Blocked(_) => "Blocked",
                }
                .to_string()
            }
            _ => "InsufficientOrDegenerate".to_string(),
        }
    } else {
        "Warmup".to_string()
    };

    // 3. Multi-criteria stance selection (`omnimind-dl-mcda` TOPSIS).
    // Rows: [ExplorePlay, WitnessAudit, ConsolidateDamp]; Cols: [sublimation, safety, curiosity]
    let dm = DecisionMatrix {
        values: vec![
            m.play_sublimation,
            m.heavy_damping,
            m.curiosity_boost,
            m.witness_boost * 0.7,
            m.heavy_damping * 1.1,
            m.witness_boost,
            0.3 + (1.0 - m.heavy_damping),
            1.2 - 0.2 * m.play_sublimation,
            0.6,
        ],
        rows: 3,
        cols: 3,
        types: vec![
            AttributeType::HigherIsBetter,
            AttributeType::HigherIsBetter,
            AttributeType::HigherIsBetter,
        ],
        weights: vec![0.4, 0.3, 0.3],
        bounds: vec![(0.0, 0.0); 3],
    };
    let (mut recommended_stance, mut stance_basis) = matass_normalize(&dm)
        .and_then(|nm| matass_topsis(&nm))
        .map(|top| {
            let stance = match top.ranking.first().copied().unwrap_or(1) {
                0 => ClosedLoopStance::ExplorePlay,
                1 => ClosedLoopStance::WitnessAudit,
                _ => ClosedLoopStance::ConsolidateDamp,
            };
            (stance, "topsis_mcda".to_string())
        })
        .unwrap_or((
            ClosedLoopStance::WitnessAudit,
            "fallback_witness_audit".to_string(),
        ));

    // Statistical gate: prevent ExplorePlay when DecisionGate explicitly rejects/blocks.
    if recommended_stance == ClosedLoopStance::ExplorePlay
        && (regime_decision == "Reject" || regime_decision == "Blocked")
    {
        recommended_stance = ClosedLoopStance::WitnessAudit;
        stance_basis = "topsis_overridden_by_regime_gate".to_string();
    }

    // 4. Second-order damping ratio (xi) and natural period (tau) from Dunker + stance:
    //    - ExplorePlay: underdamped (0 < xi < 1) -> controlled creative overshoot / PLAY
    //    - WitnessAudit: critically damped (xi = 1) -> fastest settling without overshoot
    //    - ConsolidateDamp: overdamped (xi > 1) -> smooth protective braking
    let natural_period_tau = 3.0_f64;
    let damping_ratio_xi = match recommended_stance {
        ClosedLoopStance::ExplorePlay => (0.75 - 0.30 * m.play_sublimation).clamp(0.42, 0.75),
        ClosedLoopStance::WitnessAudit => 1.0,
        ClosedLoopStance::ConsolidateDamp => {
            (1.15 + 0.35 * (1.0 - m.heavy_damping)).clamp(1.15, 1.50)
        }
    };

    // 5. Dynamic stability check (`omnimind-dl-dyn`) on canonical 2nd-order state-space Jacobian:
    //    A = [[0, 1], [-1/tau^2, -2*xi/tau]]
    let jac = DMatrix::from_row_slice(
        2,
        2,
        &[
            0.0,
            1.0,
            -1.0 / (natural_period_tau * natural_period_tau),
            -2.0 * damping_ratio_xi / natural_period_tau,
        ],
    );
    let (jacobian_stable, max_real_eigenvalue) = match eigenvalues(&jac) {
        Ok(ev) => {
            let rep = stability_from_eigenvalues(&ev);
            (rep.stable, rep.max_real_part)
        }
        Err(_) => (false, 0.0),
    };

    let xi_source = "second_order_dunker_stance".to_string();
    let modulation_components = serde_json::json!({
        "play_sublimation": m.play_sublimation,
        "heavy_damping": m.heavy_damping,
        "curiosity_boost": m.curiosity_boost,
        "witness_boost": m.witness_boost,
    });

    DlDunkerCycleSummary {
        dunker,
        jacobian_stable,
        max_real_eigenvalue,
        damping_ratio_xi,
        natural_period_tau,
        regime_decision,
        recommended_stance,
        stance_basis,
        xi_source,
        modulation_components,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_loop_produces_dunker_and_dlport_metrics() {
        let hist = vec![0.50, 0.52, 0.51, 0.53, 0.65, 0.68, 0.70, 0.72];
        let summary = evaluate_closed_loop(0.45, 0.72, 0.68, 0.80, 0, &hist);
        assert!(summary.jacobian_stable);
        assert!(summary.max_real_eigenvalue < 0.0);
        assert!(summary.damping_ratio_xi > 0.0);
        assert_eq!(summary.regime_decision, "Adopt");
    }

    #[test]
    fn second_order_step_exhibits_underdamped_overshoot_and_overdamped_damping() {
        let mut y_under = 0.0;
        let mut v_under = 0.0;
        let mut max_under = 0.0_f64;
        for _ in 0..30 {
            (y_under, v_under) = step_second_order(y_under, v_under, 1.0, 3.0, 0.45, 1.0);
            max_under = max_under.max(y_under);
        }
        assert!(max_under > 1.15 && max_under < 1.25, "expected ~20% overshoot, got {max_under}");

        let mut y_over = 0.0;
        let mut v_over = 0.0;
        let mut max_over = 0.0_f64;
        for _ in 0..30 {
            (y_over, v_over) = step_second_order(y_over, v_over, 1.0, 3.0, 1.4, 1.0);
            max_over = max_over.max(y_over);
        }
        assert!(max_over <= 1.0, "overdamped must not overshoot, got {max_over}");
    }

    #[test]
    fn mesh_block_modulation_is_bounded_and_sensitive_to_all_three_blocks() {
        let (du0, dxi0) = mesh_block_modulation(0.5, 0.5, 0.5);
        assert!(du0.abs() < 1e-12);
        assert!(dxi0.abs() < 1e-12);

        let (du_low, dxi_low) = mesh_block_modulation(0.0, 0.0, 0.0);
        let (du_high, dxi_high) = mesh_block_modulation(1.0, 1.0, 1.0);
        assert!((-0.03..=0.03).contains(&du_low) && (-0.03..=0.03).contains(&du_high));
        assert!((-0.10..=0.10).contains(&dxi_low) && (-0.10..=0.10).contains(&dxi_high));
        assert!(du_low > du_high);
        assert!(dxi_low < dxi_high);
    }

    #[test]
    fn closed_loop_populates_c6_provenance_fields() {
        let hist = vec![0.50, 0.52, 0.51, 0.53, 0.65, 0.68, 0.70, 0.72];
        let summary = evaluate_closed_loop(0.45, 0.72, 0.68, 0.80, 0, &hist);
        assert!(!summary.stance_basis.is_empty());
        assert_eq!(summary.xi_source, "second_order_dunker_stance");
        assert!(summary.modulation_components.get("play_sublimation").is_some());
        assert!(summary.modulation_components.get("heavy_damping").is_some());
    }
}
