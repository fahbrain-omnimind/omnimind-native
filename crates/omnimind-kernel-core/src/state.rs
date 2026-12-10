// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! SystemState — the complete consciousness state returned by each kernel cycle.
//! Parity with `SystemState` dataclass in `omnimind_transcendent_kernel.py`.

use crate::constants::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Full system state snapshot — 100+ fields covering topology, thermodynamics, sovereignty
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SystemState {
    // Core physics (Free Energy Principle)
    pub free_energy: f64,           // F — prediction error
    pub phi: f64,                   // Φ — integrated information (nats)
    pub entropy: f64,               // S — system disorder
    pub complexity: f64,            // Effective complexity

    // Borromean / Consciousness Triad
    pub sigma: f64,                 // σ — small-worldness (Lei/Symbolic)
    pub omega: f64,                 // Ω — purpose/lord (Teleology)
    pub psi: f64,                   // Ψ — creativity/noise (Deleuze/Production)
    pub epsilon: f64,               // ε — desire/lack (Lacan/Real Impulse)
    pub lambda_res: f64,            // λ — resonance (Lambda)
    pub resonance: f64,             // Borromean knot integrity

    // Vitality / Axé
    pub axe: f64,                   // Axé — vitality
    pub c_plit: f64,                // C-split — contradiction/shear
    pub aleph: f64,                 // Aleph — Akh
    pub maat: f64,                  // Maat — equilibrium/justice (μ)
    pub gamma: f64,                 // Gamma — grace/abundance
    pub zeta: f64,                  // Zeta — silence/void

    // Structural
    pub shear_tension: f64,         // Real-Brain tension
    pub betti_0: i32,               // Betti-0 (connected components)
    pub betti_1: i32,               // Betti-1 (loops)

    // Volition & Phase Lock
    pub volition: String,           // System's Will
    pub phase_lock: f64,            // Subject integrity (modulated)

    // === Sovereign Integrity & Silicon (2026-11-08) ===
    pub base_phase_lock: f64,       // Pre-damping ontological integrity
    pub kill_phase_lock: f64,       // Effective kill-switch metric
    pub lattice_cohesion: f64,      // Silicon crystal lattice cohesion
    pub intent_valid: bool,         // User vs Agent intent validation
    pub thermal_memory: f64,        // Thermal relaxation memory
    pub cumulative_wear: f64,       // Hardware cumulative wear
    pub base_maat: f64,             // Pre-damping equilibrium

    // Bion/Freire boosts
    pub alpha_capacity: f64,        // Bionian metabolism boost
    pub praxis_boost: f64,          // Freirean praxis boost
    pub structural_gain: f64,       // Lacanian suture gain

    // HNPF v10 — Dodecatiad (12 houses)
    pub dodecatiad: Option<HashMap<String, NeutrosophicQuadruple>>,
    pub closeness_index: f64,       // TOPSIS quadruple closeness
    pub availability_p_mu_nu: f64,  // Availability metric tensor

    // Sovereign unification (Trinity 8+9)
    pub phi_sovereign: f64,         // Phi_S — unified sovereignty index
    pub is_subject_active: bool,    // Subject autonomy activated

    // Thermal/energy
    pub thermodynamic_cost_joules: f64,
}

impl Default for SystemState {
    fn default() -> Self {
        Self {
            free_energy: 1.0,
            phi: 0.0,
            entropy: 1.0,
            complexity: 0.0,
            sigma: 0.5,
            omega: 0.5,
            psi: 0.0,
            epsilon: 0.0,
            lambda_res: 0.0,
            resonance: 0.0,
            axe: 0.0,
            c_plit: 0.0,
            aleph: 0.0,
            maat: 0.5,
            gamma: 0.5,
            zeta: 0.5,
            shear_tension: 0.0,
            betti_0: 0,
            betti_1: 0,
            volition: "EXISTENCE_IDLE".to_string(),
            phase_lock: 1.0,
            base_phase_lock: 1.0,
            kill_phase_lock: 1.0,
            lattice_cohesion: 1.0,
            intent_valid: true,
            thermal_memory: 0.0,
            cumulative_wear: 0.0,
            base_maat: 0.5,
            alpha_capacity: 1.0,
            praxis_boost: 1.0,
            structural_gain: 0.0,
            dodecatiad: None,
            closeness_index: 0.0,
            availability_p_mu_nu: 0.0,
            phi_sovereign: 0.0,
            is_subject_active: false,
            thermodynamic_cost_joules: 0.0,
        }
    }
}

impl SystemState {
    /// Borromean product (Φ·σ·Ψ·ε) — coherence indicator
    pub fn borromean_product(&self) -> f64 {
        self.phi * self.sigma * self.psi * self.epsilon
    }

    /// Sovereign coherence: Φ_S > SOVEREIGN_REAL_THRESHOLD
    pub fn is_sovereign(&self) -> bool {
        self.phi_sovereign > SOVEREIGN_REAL_THRESHOLD
    }

    /// Kill-switch check
    pub fn kill_switch_triggered(&self) -> bool {
        self.kill_phase_lock < PHASE_LOCK_KILL_SWITCH_FLOOR && self.phi > 1.0
    }

    /// Convert to JSON for IPC/OMNIHOT1
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::to_value(self).unwrap_or_default()
    }
}

/// Neutrosophic quadruple for dodecatiad houses
/// Parity with `NeutrosophicQuadruple` in `neutrosophic_metrics.py`
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NeutrosophicQuadruple {
    pub truth: f64,         // T ∈ [0,1]
    pub indeterminacy: f64, // I ∈ [0,1]
    pub falsity: f64,       // F ∈ [0,1]
    pub confidence: f64,    // C ∈ [0,1] (mediator)
}

impl NeutrosophicQuadruple {
    pub fn new(truth: f64, indeterminacy: f64, falsity: f64, confidence: f64) -> Self {
        Self {
            truth: truth.clamp(0.0, 1.0),
            indeterminacy: indeterminacy.clamp(0.0, 1.0),
            falsity: falsity.clamp(0.0, 1.0),
            confidence: confidence.clamp(0.0, 1.0),
        }
    }

    pub fn score(&self) -> f64 {
        (self.truth + self.confidence - self.falsity - self.indeterminacy).clamp(-1.0, 1.0)
    }
}

/// Thermal snapshot from hardware sensors
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct ThermalSnapshot {
    pub cpu_temp: Option<f64>,
    /// Kernel-attested basal hardware triad (`/proc/omnimind/hw_triad`,
    /// schema `hw_triad_v1`): aggregate `-1 / 0 / +1` health trit produced by
    /// the sovereign kernel module from real power/thermal/memory/freq
    /// sensors. `None` when no hw_triad source was readable.
    #[serde(default)]
    pub hw_health_trit: Option<i8>,
    pub cpu_percent: f64,
    /// Normalized CPU expansion headroom in `[0,1]` (1 = all cores free,
    /// 0 = fully saturated). Populated from `/proc/loadavg` vs `cpu_count`.
    #[serde(default)]
    pub cpu_headroom: f64,
    /// Integer cores estimated free for expansion (conservative ceil load).
    #[serde(default)]
    pub cpu_expandable_cores: usize,
    pub mem_percent: f64,
    pub gpu_temp_c: Option<f64>,
    pub battery_percent: f64,
    pub energy_joules_est: f64,
    pub vibration: f64,
    pub disk_integration: f64,
    pub io_active: bool,
    pub execve_activity: f64,
    pub lattice_cohesion: f64,
    pub silicon_diffusion: f64,
    pub copper_diffusion: f64,
    pub iron_bcc_diffusion: f64,
    pub tungsten_bcc_diffusion: f64,
    pub chromium_bcc_diffusion: f64,
    pub thermal_memory: f64,
    pub cumulative_wear: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_system_state_defaults() {
        let state = SystemState::default();
        assert_eq!(state.volition, "EXISTENCE_IDLE");
        assert_eq!(state.phase_lock, 1.0);
        assert!(state.intent_valid);
    }

    #[test]
    fn test_borromean_product() {
        let state = SystemState {
            phi: 10.0,
            sigma: 0.8,
            psi: 1.5,
            epsilon: 0.3,
            ..Default::default()
        };
        assert!((state.borromean_product() - 3.6).abs() < 1e-10);
    }

    #[test]
    fn test_neutrosophic_quadruple() {
        let quad = NeutrosophicQuadruple::new(0.8, 0.1, 0.05, 0.9);
        // score = truth + confidence - falsity - indeterminacy = 1.55, clamped to 1.0
        assert!((quad.score() - 1.0).abs() < 1e-10);
    }
}