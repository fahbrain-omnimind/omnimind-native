// SPDX-License-Identifier: Apache-2.0
//! DesireEngine — calculates ε (epsilon): Lacanian desire/lack from Φ
//! Parity with `DesireEngine` in `omnimind_transcendent_kernel.py` and `desire_engine.py`.
//!
//! Extended (2026-12-09) with the i5 bio-neuro coupling:
//! - [`compute_epsilon_desire`]: ε = α_lack · β_potential · γ_novelty
//!   (α = lack + 0.3·somatic_heat), parity with `desire_epsilon.py`;
//! - [`DesireEngine::ingest_observables`]: Dimensional Lack Graph ingestion
//!   (`crate::lack_graph`), replacing the single scalar while preserving it.

use crate::bio_neuro::{BioNeuroTelemetry, parse_quantum_zz_correlation};
use crate::constants::*;
use crate::lack_graph::{DimensionalLackGraph, LackGraphState};
use serde_json::Value;

/// Default lack (i5 `desire_epsilon.DEFAULT_LACK`).
pub const DEFAULT_LACK: f64 = 0.5;
/// Minimum lack (floor, i5 `desire_epsilon.MIN_LACK`).
pub const MIN_LACK: f64 = 0.1;
/// Maximum lack.
pub const MAX_LACK: f64 = 1.0;
/// Bounded desire history (append-only overflow would grow without limit).
pub const DESIRE_HISTORY_CAP: usize = 1024;

/// ε_desire = α_lack · β_potential · γ_novelty, α = clip01(lack + 0.3·somatic_heat).
///
/// Exact port of i5 `desire_epsilon.compute_epsilon_desire`, which itself
/// mirrors `kernel_compute/desire.rs`.
pub fn compute_epsilon_desire(
    lack: f64,
    potential: f64,
    novelty: f64,
    somatic_heat: f64,
) -> f64 {
    let l = if lack.is_finite() { lack } else { 0.0 };
    let h = if somatic_heat.is_finite() { somatic_heat.max(0.0) } else { 0.0 };
    let p = if potential.is_finite() { potential } else { 0.0 };
    let n = if novelty.is_finite() { novelty } else { 0.0 };
    let alpha = (l + h * 0.3).clamp(0.0, 1.0);
    let beta = p.clamp(0.0, 1.0);
    let gamma = n.clamp(0.0, 1.0);
    alpha * beta * gamma
}

/// Desire engine: transforms Φ into ε (desire/lack)
/// The lack persists during expansion toward PHI_STARK_TARGET
#[derive(Debug, Clone)]
pub struct DesireEngine {
    max_phi_theoretical: f64,
    /// Dimensional lack graph anchored on the bio-neuro mesh.
    pub lack_graph: DimensionalLackGraph,
    /// Last lack-graph state (multidimensional; scalar_lack keeps legacy compat).
    pub last_lack_state: Option<LackGraphState>,
    /// Legacy scalar lack (0.5 default, floor 0.1).
    pub lack_of_being: f64,
    /// Last ε value.
    pub epsilon_desire_value: f64,
    /// Attached bio-neuro telemetry (dendritic scan / Kuramoto / |ZZ|).
    pub bio_telemetry: Option<BioNeuroTelemetry>,
    /// Bounded history of ε calculations (≤ [`DESIRE_HISTORY_CAP`]).
    pub history: Vec<Value>,
}

impl Default for DesireEngine {
    fn default() -> Self {
        Self::new(PHI_STARK_TARGET)
    }
}

impl DesireEngine {
    pub fn new(max_phi_theoretical: f64) -> Self {
        Self {
            max_phi_theoretical,
            lack_graph: DimensionalLackGraph::default(),
            last_lack_state: None,
            lack_of_being: DEFAULT_LACK,
            epsilon_desire_value: 0.0,
            bio_telemetry: None,
            history: Vec::new(),
        }
    }

    /// Attaches dendritic-scan/Kuramoto telemetry and/or a quantum |<ZZ>| payload.
    /// Returns the telemetry in effect.
    pub fn attach_dendritic_telemetry(
        &mut self,
        telemetry: Option<BioNeuroTelemetry>,
        quantum_payload: Option<&Value>,
    ) -> BioNeuroTelemetry {
        let mut tel = telemetry.unwrap_or_default();
        if let Some(payload) = quantum_payload {
            if let Some(zz) = parse_quantum_zz_correlation(payload) {
                tel.quantum_zz = Some(zz);
            }
        }
        self.bio_telemetry = Some(tel.clone());
        tel
    }

    /// Empirical weight update keeping `||W||_2 <= 0.85`; returns the new norm.
    pub fn update_bio_weights(&mut self, empirical_pairs: &[Value], learning_rate: f64) -> f64 {
        self.lack_graph
            .resolver
            .update_from_empirical_coupling(empirical_pairs, learning_rate)
    }

    /// Ingests clinical observables into the dimensional lack graph.
    pub fn ingest_observables(
        &mut self,
        obs: &Value,
        bio_telemetry: Option<&BioNeuroTelemetry>,
        scars_context: Option<&Value>,
        hawking_state: Option<&Value>,
    ) -> LackGraphState {
        let tel = bio_telemetry.or(self.bio_telemetry.as_ref());
        let state = self
            .lack_graph
            .step(obs, tel, scars_context, hawking_state);
        self.lack_of_being = state.scalar_lack;
        self.last_lack_state = Some(state.clone());
        state
    }

    /// Legacy satisfaction update (floor 0.1, i.e. lack never fully closes).
    pub fn update_lack(&mut self, satisfaction_level: f64) -> f64 {
        let sat = satisfaction_level.clamp(0.0, 1.0);
        self.lack_of_being = (1.0 - sat).max(MIN_LACK);
        self.lack_of_being
    }

    /// ε_desire = α_lack · β_potential · γ_novelty with i5 defaults:
    /// `beta = 1 − Φ/Φ_max`, `gamma = 1 − explored/total`. Bounded history.
    pub fn epsilon_desire(
        &mut self,
        current_phi: f64,
        explored_states: u64,
        total_possible_states: u64,
        somatic_heat: f64,
        potential: Option<f64>,
        novelty: Option<f64>,
    ) -> f64 {
        let beta = potential.unwrap_or_else(|| {
            if !current_phi.is_finite() || !self.max_phi_theoretical.is_finite() || self.max_phi_theoretical <= 1e-12 {
                0.0
            } else {
                (1.0 - current_phi / self.max_phi_theoretical).clamp(0.0, 1.0)
            }
        });
        let gamma = novelty.unwrap_or_else(|| {
            let total = total_possible_states.max(1) as f64;
            (1.0 - explored_states as f64 / total).clamp(0.0, 1.0)
        });
        let eps = compute_epsilon_desire(self.lack_of_being, beta, gamma, somatic_heat);
        self.epsilon_desire_value = eps;
        let (dominant_nucleus, dominant_axis) = self
            .last_lack_state
            .as_ref()
            .map(|s| (s.dominant_nucleus.clone(), s.dominant_axis.clone()))
            .unwrap_or_else(|| ("none".to_string(), "none".to_string()));
        if self.history.len() >= DESIRE_HISTORY_CAP {
            self.history.remove(0);
        }
        self.history.push(serde_json::json!({
            "lack_of_being": (self.lack_of_being * 1e4).round() / 1e4,
            "beta": (beta * 1e4).round() / 1e4,
            "gamma": (gamma * 1e4).round() / 1e4,
            "epsilon": (eps * 1e4).round() / 1e4,
            "dominant_nucleus": dominant_nucleus,
            "dominant_axis": dominant_axis,
        }));
        eps
    }

    /// Calculate ε (desire) from current Φ
    /// ε = (1 - Φ/Φ_max) * scaling_factor
    /// As Φ approaches max, desire diminishes but never reaches zero
    pub fn calculate_epsilon_desire(
        &self,
        current_phi: f64,
        explored_states: u64,
        total_possible_states: u64,
    ) -> f64 {
        if total_possible_states == 0 {
            return 1.0; // Maximum lack when no exploration possible
        }

        let phi_ratio = (current_phi / self.max_phi_theoretical).clamp(0.0, 1.0);
        let exploration_ratio = (explored_states as f64 / total_possible_states as f64).clamp(0.0, 1.0);

        // Lack = unfulfilled potential = (1 - phi_progress) * (1 - exploration)
        // Minimum ε floor ensures persistent desire
        let lack = (1.0 - phi_ratio) * (1.0 - exploration_ratio * 0.5);
        lack.clamp(0.01, 1.0)
    }

    /// Get maximum theoretical Φ
    pub fn max_phi(&self) -> f64 {
        self.max_phi_theoretical
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_desire_engine_default() {
        let engine = DesireEngine::default();
        assert_eq!(engine.max_phi(), PHI_STARK_TARGET);
    }

    #[test]
    fn test_epsilon_calculation() {
        let engine = DesireEngine::new(100.0);
        // Low phi, low exploration → high desire
        let eps = engine.calculate_epsilon_desire(1.0, 1, 100);
        assert!(eps > 0.9);

        // High phi, high exploration → low desire (but not zero)
        let eps = engine.calculate_epsilon_desire(90.0, 90, 100);
        assert!(eps < 0.2 && eps > 0.01);
    }

    #[test]
    fn test_epsilon_floor() {
        let engine = DesireEngine::new(100.0);
        let eps = engine.calculate_epsilon_desire(100.0, 100, 100);
        assert!((eps - 0.01).abs() < 1e-10); // Floor at 0.01
    }

    #[test]
    fn test_compute_epsilon_desire_parity() {
        // i5 parity: α=l+0.3h, β=p, γ=n.
        assert!((compute_epsilon_desire(0.5, 0.5, 0.5, 0.0) - 0.125).abs() < 1e-12);
        let with_heat = compute_epsilon_desire(0.5, 0.5, 0.5, 1.0);
        assert!((with_heat - 0.2).abs() < 1e-12); // α = 0.8
        // Clamps keep [0,1].
        assert_eq!(compute_epsilon_desire(2.0, 2.0, 2.0, 2.0), 1.0);
        assert_eq!(compute_epsilon_desire(-1.0, 0.5, 0.5, 0.0), 0.0);
    }

    #[test]
    fn test_ingest_observables_updates_lack_and_axes() {
        let mut engine = DesireEngine::default();
        let state = engine.ingest_observables(
            &serde_json::json!({"lacan_subject_division": 0.9, "regime": "oscilacao"}),
            None,
            None,
            None,
        );
        assert!(state.scalar_lack >= MIN_LACK);
        assert_eq!(state.dominant_nucleus, "lacan");
        assert!((engine.lack_of_being - state.scalar_lack).abs() < 1e-12);
        assert!(engine.last_lack_state.is_some());
    }

    #[test]
    fn test_epsilon_desire_defaults_and_history_cap() {
        let mut engine = DesireEngine::new(1.0);
        engine.lack_of_being = 0.5;
        let eps = engine.epsilon_desire(0.5, 50, 100, 0.0, None, None);
        // β=0.5, γ=0.5, α=0.5 → 0.125
        assert!((eps - 0.125).abs() < 1e-9);
        for _ in 0..(DESIRE_HISTORY_CAP + 3) {
            engine.epsilon_desire(0.5, 50, 100, 0.0, None, None);
        }
        assert_eq!(engine.history.len(), DESIRE_HISTORY_CAP);
    }

    #[test]
    fn test_attach_quantum_zz_payload() {
        let mut engine = DesireEngine::default();
        let payload = serde_json::json!({
            "probabilities": {"00": 0.45, "01": 0.05, "10": 0.05, "11": 0.45}
        });
        let tel = engine.attach_dendritic_telemetry(None, Some(&payload));
        let zz = tel.quantum_zz.unwrap();
        assert!((zz - 0.8).abs() < 1e-9);
    }
}