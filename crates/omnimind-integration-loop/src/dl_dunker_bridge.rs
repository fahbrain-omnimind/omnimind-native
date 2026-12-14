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
    pub regime_decision: String,
    pub recommended_stance: ClosedLoopStance,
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

    // 1. Dynamic stability check (`omnimind-dl-dyn`) on 2x2 coupling Jacobian.
    let diag = -0.35 * m.heavy_damping - 0.15;
    let off = 0.12 * m.play_sublimation;
    let jac = DMatrix::from_row_slice(2, 2, &[diag, off, -off, diag]);
    let (jacobian_stable, max_real_eigenvalue) = match eigenvalues(&jac) {
        Ok(ev) => {
            let rep = stability_from_eigenvalues(&ev);
            (rep.stable, rep.max_real_part)
        }
        Err(_) => (false, 0.0),
    };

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
    let recommended_stance = matass_normalize(&dm)
        .and_then(|nm| matass_topsis(&nm))
        .map(|top| match top.ranking.first().copied().unwrap_or(0) {
            0 => ClosedLoopStance::ExplorePlay,
            1 => ClosedLoopStance::WitnessAudit,
            _ => ClosedLoopStance::ConsolidateDamp,
        })
        .unwrap_or(ClosedLoopStance::ExplorePlay);

    DlDunkerCycleSummary {
        dunker,
        jacobian_stable,
        max_real_eigenvalue,
        regime_decision,
        recommended_stance,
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
        assert_eq!(summary.regime_decision, "Adopt");
    }
}
