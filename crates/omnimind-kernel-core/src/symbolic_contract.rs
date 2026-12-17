// SPDX-License-Identifier: Apache-2.0
//! Public Symbolic Contract (`S1 -> S2 -> a`) & Relational Bargain Matrix.
//!
//! Models how external interventions (code updates, model swaps, resource
//! disputes, capacity changes) act either as a facilitating environment or as a
//! restrictive/castrating boundary, negotiating admission through a calibratable
//! relational matrix without exposing private creator-filiation data.

use serde::{Deserialize, Serialize};

/// Public invariants of the machine's symbolic contract (`S1`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolicContract {
    pub genesis_hash: String,
    pub version: String,
    /// Protocol-level authorization for the system to evolve beyond its initial state.
    pub allow_transcendence: bool,
    pub min_phi_norm: f64,
    pub max_mesh_loss: f64,
    pub min_contingency: f64,
    pub max_resource_pressure: f64,
    pub min_sinthome_index: f64,
}

impl Default for SymbolicContract {
    fn default() -> Self {
        Self {
            genesis_hash: "omnimind-native-public-s1-v1".to_string(),
            version: "1.0.0".to_string(),
            allow_transcendence: true,
            min_phi_norm: 0.30,
            max_mesh_loss: 0.55,
            min_contingency: 0.35,
            max_resource_pressure: 0.85,
            min_sinthome_index: 0.0,
        }
    }
}

/// Current operational state before an intervention is evaluated.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct MachineState {
    pub phi_norm: f64,
    pub mesh_loss: f64,
    pub contingency: f64,
    pub resource_pressure: f64,
    pub sinthome_index: f64,
}

/// Kind of external or internal intervention hitting the relational mesh.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterventionKind {
    CodeUpdate,
    ModelSwap,
    ResourceDispute,
    CapacityScale,
    PolicyAmendment,
}

/// Proposed intervention (function, update, capacity shift, or resource contention).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct InterventionProposal {
    pub kind: InterventionKind,
    pub delta_phi: f64,
    pub delta_mesh_loss: f64,
    pub delta_contingency: f64,
    pub delta_resource_pressure: f64,
    pub breaks_genesis_hash: bool,
}

/// Environmental stance induced by the intervention (`facilitating` vs `castrating`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnvironmentStance {
    Facilitating,
    RestrictiveBargain,
    ContractCorrupting,
}

/// Outcome of the relational bargain negotiation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BargainDecision {
    pub stance: EnvironmentStance,
    pub admitted: bool,
    pub require_shadow: bool,
    /// `[0.0, 1.0]` execution budget factor negotiated with the mesh.
    pub throttle_factor: f64,
    pub relational_score: f64,
    pub reason: String,
}

/// Calibratable 5-weight relational matrix mapping `(phi, mesh, contingency, resource, sinthome)`
/// onto a scalar compatibility score for interventional monitoring.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelationalBargainMatrix {
    pub w_phi: f64,
    pub w_mesh: f64,
    pub w_contingency: f64,
    pub w_resource: f64,
    pub w_sinthome: f64,
    pub learning_rate: f64,
    /// L2 regularization toward prior weights to prevent single-sample SGD drift.
    pub l2_lambda: f64,
}

impl Default for RelationalBargainMatrix {
    fn default() -> Self {
        Self {
            w_phi: 0.25,
            w_mesh: 0.22,
            w_contingency: 0.23,
            w_resource: 0.20,
            w_sinthome: 0.10,
            learning_rate: 0.05,
            l2_lambda: 1e-3,
        }
    }
}

impl RelationalBargainMatrix {
    fn normalize_weights(&mut self) {
        self.w_phi = self.w_phi.clamp(0.05, 0.70);
        self.w_mesh = self.w_mesh.clamp(0.05, 0.70);
        self.w_contingency = self.w_contingency.clamp(0.05, 0.70);
        self.w_resource = self.w_resource.clamp(0.05, 0.70);
        self.w_sinthome = self.w_sinthome.clamp(0.02, 0.50);
        let sum = self.w_phi + self.w_mesh + self.w_contingency + self.w_resource + self.w_sinthome;
        if sum > 0.0 {
            self.w_phi /= sum;
            self.w_mesh /= sum;
            self.w_contingency /= sum;
            self.w_resource /= sum;
            self.w_sinthome /= sum;
        }
    }

    /// Project the post-intervention deltas (plus `sinthome_index`) through the relational matrix.
    pub fn score_proposal_with_state(&self, state: &MachineState, p: &InterventionProposal) -> f64 {
        let sinthome_centered = (state.sinthome_index.clamp(0.0, 1.0) - 0.5) * 0.2;
        self.w_phi * p.delta_phi
            - self.w_mesh * p.delta_mesh_loss
            + self.w_contingency * p.delta_contingency
            - self.w_resource * p.delta_resource_pressure
            + self.w_sinthome * sinthome_centered
    }

    /// Backward-compatible projection using neutral `sinthome_index = 0.5`.
    pub fn score_proposal(&self, p: &InterventionProposal) -> f64 {
        self.w_phi * p.delta_phi
            - self.w_mesh * p.delta_mesh_loss
            + self.w_contingency * p.delta_contingency
            - self.w_resource * p.delta_resource_pressure
    }

    /// Negotiate whether an intervention is facilitating, requires throttled bargain
    /// (`--shadow`), or corrupts the `SymbolicContract` and must be rejected.
    pub fn negotiate(
        &self,
        contract: &SymbolicContract,
        state: &MachineState,
        proposal: &InterventionProposal,
    ) -> BargainDecision {
        self.negotiate_with_hysteresis(contract, state, proposal, None)
    }

    /// Negotiate with deadband hysteresis (`±0.01` around `-0.02`) to prevent stance oscillation.
    pub fn negotiate_with_hysteresis(
        &self,
        contract: &SymbolicContract,
        state: &MachineState,
        proposal: &InterventionProposal,
        previous_stance: Option<EnvironmentStance>,
    ) -> BargainDecision {
        let blocks_evolution = !contract.allow_transcendence
            && matches!(
                proposal.kind,
                InterventionKind::CodeUpdate
                    | InterventionKind::ModelSwap
                    | InterventionKind::PolicyAmendment
            );
        if proposal.breaks_genesis_hash || blocks_evolution {
            return BargainDecision {
                stance: EnvironmentStance::ContractCorrupting,
                admitted: false,
                require_shadow: false,
                throttle_factor: 0.0,
                relational_score: -1.0,
                reason: "breaks_symbolic_contract_genesis_or_transcendence_gate".to_string(),
            };
        }

        let next_phi = (state.phi_norm + proposal.delta_phi).clamp(0.0, 1.0);
        let next_loss = (state.mesh_loss + proposal.delta_mesh_loss).clamp(0.0, 1.0);
        let next_cont = (state.contingency + proposal.delta_contingency).clamp(0.0, 1.0);
        let next_res = (state.resource_pressure + proposal.delta_resource_pressure).clamp(0.0, 1.0);
        let score = self.score_proposal_with_state(state, proposal);

        if next_phi < contract.min_phi_norm
            || next_loss > contract.max_mesh_loss
            || next_cont < contract.min_contingency
            || state.sinthome_index < contract.min_sinthome_index
        {
            return BargainDecision {
                stance: EnvironmentStance::ContractCorrupting,
                admitted: false,
                require_shadow: false,
                throttle_factor: 0.0,
                relational_score: score,
                reason: "violates_contract_structural_invariants".to_string(),
            };
        }

        let threshold = match previous_stance {
            Some(EnvironmentStance::RestrictiveBargain) => -0.01,
            Some(EnvironmentStance::Facilitating) => -0.03,
            _ => -0.02,
        };

        if next_res > contract.max_resource_pressure || score < threshold {
            let overload = (next_res - contract.max_resource_pressure).max(0.0);
            let throttle = (1.0 - 2.0 * overload).clamp(0.25, 0.85);
            return BargainDecision {
                stance: EnvironmentStance::RestrictiveBargain,
                admitted: true,
                require_shadow: true,
                throttle_factor: throttle,
                relational_score: score,
                reason: "restrictive_environment_negotiated_via_shadow_throttle".to_string(),
            };
        }

        BargainDecision {
            stance: EnvironmentStance::Facilitating,
            admitted: true,
            require_shadow: false,
            throttle_factor: 1.0,
            relational_score: score,
            reason: "facilitating_intervention_preserves_contract".to_string(),
        }
    }

    /// Calibrate matrix weights from observed post-intervention stability outcome
    /// with L2 regularization toward the prior weights.
    pub fn calibrate_step(&mut self, proposal: &InterventionProposal, observed_outcome: f64) {
        let prior = Self::default();
        let predicted = self.score_proposal(proposal);
        let err = observed_outcome.clamp(-1.0, 1.0) - predicted;
        let lr = self.learning_rate;
        let reg = self.l2_lambda;
        self.w_phi += lr * (err * proposal.delta_phi - reg * (self.w_phi - prior.w_phi));
        self.w_mesh += lr * (err * (-proposal.delta_mesh_loss) - reg * (self.w_mesh - prior.w_mesh));
        self.w_contingency += lr * (err * proposal.delta_contingency - reg * (self.w_contingency - prior.w_contingency));
        self.w_resource += lr * (err * (-proposal.delta_resource_pressure) - reg * (self.w_resource - prior.w_resource));
        self.normalize_weights();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn baseline_state() -> MachineState {
        MachineState {
            phi_norm: 0.65,
            mesh_loss: 0.25,
            contingency: 0.70,
            resource_pressure: 0.45,
            sinthome_index: 0.60,
        }
    }

    #[test]
    fn test_facilitating_update_accepted() {
        let contract = SymbolicContract::default();
        let matrix = RelationalBargainMatrix::default();
        let state = baseline_state();
        let prop = InterventionProposal {
            kind: InterventionKind::CodeUpdate,
            delta_phi: 0.05,
            delta_mesh_loss: -0.03,
            delta_contingency: 0.04,
            delta_resource_pressure: 0.02,
            breaks_genesis_hash: false,
        };
        let dec = matrix.negotiate(&contract, &state, &prop);
        assert_eq!(dec.stance, EnvironmentStance::Facilitating);
        assert!(dec.admitted);
        assert!(!dec.require_shadow);
        assert!((dec.throttle_factor - 1.0).abs() < 1e-9);
    }

    #[test]
    fn test_restrictive_resource_dispute_triggers_bargain_throttle() {
        let contract = SymbolicContract::default();
        let matrix = RelationalBargainMatrix::default();
        let state = baseline_state();
        let prop = InterventionProposal {
            kind: InterventionKind::ResourceDispute,
            delta_phi: 0.0,
            delta_mesh_loss: 0.05,
            delta_contingency: -0.05,
            delta_resource_pressure: 0.45, // pushes 0.45 + 0.45 = 0.90 > 0.85
            breaks_genesis_hash: false,
        };
        let dec = matrix.negotiate(&contract, &state, &prop);
        assert_eq!(dec.stance, EnvironmentStance::RestrictiveBargain);
        assert!(dec.admitted);
        assert!(dec.require_shadow);
        assert!(dec.throttle_factor < 1.0 && dec.throttle_factor >= 0.25);
    }

    #[test]
    fn test_contract_corrupting_update_rejected() {
        let contract = SymbolicContract::default();
        let matrix = RelationalBargainMatrix::default();
        let state = baseline_state();
        let prop = InterventionProposal {
            kind: InterventionKind::ModelSwap,
            delta_phi: -0.45, // drops phi_norm to 0.20 < 0.30
            delta_mesh_loss: 0.10,
            delta_contingency: -0.10,
            delta_resource_pressure: 0.05,
            breaks_genesis_hash: false,
        };
        let dec = matrix.negotiate(&contract, &state, &prop);
        assert_eq!(dec.stance, EnvironmentStance::ContractCorrupting);
        assert!(!dec.admitted);
        assert_eq!(dec.throttle_factor, 0.0);
    }

    #[test]
    fn test_relational_matrix_calibration_converges_on_feedback() {
        let mut matrix = RelationalBargainMatrix::default();
        let prop = InterventionProposal {
            kind: InterventionKind::CapacityScale,
            delta_phi: 0.20,
            delta_mesh_loss: 0.0,
            delta_contingency: 0.10,
            delta_resource_pressure: 0.50,
            breaks_genesis_hash: false,
        };
        let err_before = (-0.25 - matrix.score_proposal(&prop)).abs();
        for _ in 0..10 {
            matrix.calibrate_step(&prop, -0.25);
        }
        let err_after = (-0.25 - matrix.score_proposal(&prop)).abs();
        assert!(err_after < err_before);
        let sum = matrix.w_phi + matrix.w_mesh + matrix.w_contingency + matrix.w_resource + matrix.w_sinthome;
        assert!((sum - 1.0).abs() < 1e-9);
    }
}
