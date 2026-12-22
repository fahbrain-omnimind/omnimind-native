// SPDX-License-Identifier: Apache-2.0
//! MetabolicGovernor — analyzes Φ/entropy velocities, applies damping/throttling
//! Parity with `MetabolicGovernor` in `omnimind_transcendent_kernel.py`

use serde::{Deserialize, Serialize};

/// Escala explícita de Φ (`divisor = 1.0` para `[0, 1]`, `100.0` para `[0, 100]`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PhiScale {
    pub divisor: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetabolicReport {
    pub throttle_ms: u64,
    pub phi_velocity: f64,
    pub entropy_velocity: f64,
    pub availability_resistance: f64,
    pub regime: String,
    #[serde(default = "default_phi_scale")]
    pub phi_scale: f64,
    #[serde(default)]
    pub regime_reason: String,
}

fn default_phi_scale() -> f64 {
    100.0
}

impl Default for MetabolicReport {
    fn default() -> Self {
        Self {
            throttle_ms: 0,
            phi_velocity: 0.0,
            entropy_velocity: 0.0,
            availability_resistance: 0.0,
            regime: "NOMINAL".to_string(),
            phi_scale: 100.0,
            regime_reason: "default".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct MetabolicGovernor {
    phi_history: Vec<f64>,
    entropy_history: Vec<f64>,
    max_history: usize,
    phi_scale: f64,
    last_phi: f64,
    last_entropy: f64,
}

impl Default for MetabolicGovernor {
    fn default() -> Self {
        Self::new(128)
    }
}

impl MetabolicGovernor {
    pub fn new(max_history: usize) -> Self {
        Self::new_scaled(max_history, 100.0)
    }

    pub fn new_scaled(max_history: usize, phi_scale: f64) -> Self {
        assert!(phi_scale.is_finite() && phi_scale > 0.0, "phi_scale must be finite and > 0");
        Self {
            phi_history: Vec::with_capacity(max_history),
            entropy_history: Vec::with_capacity(max_history),
            max_history,
            phi_scale,
            last_phi: 0.0,
            last_entropy: 1.0,
        }
    }

    /// Analyze metabolism and return throttle recommendation
    /// Parity with `analyze_metabolism` in Python kernel
    pub fn analyze_metabolism(
        &mut self,
        phi: f64,
        entropy: f64,
        availability_p_mu_nu: f64,
    ) -> MetabolicReport {
        assert!(
            phi.is_finite() && entropy.is_finite() && availability_p_mu_nu.is_finite(),
            "non-finite metabolic input"
        );
        // Track velocities (raw and scale-normalized)
        let phi_vel = (phi - self.last_phi).abs();
        let phi_vel_norm = phi_vel / self.phi_scale;
        let phi_norm = (phi / self.phi_scale).clamp(0.0, 1.0);
        let entropy_vel = (entropy - self.last_entropy).abs();

        self.phi_history.push(phi);
        self.entropy_history.push(entropy);
        if self.phi_history.len() > self.max_history {
            self.phi_history.remove(0);
            self.entropy_history.remove(0);
        }

        self.last_phi = phi;
        self.last_entropy = entropy;

        // Availability metric as topological resistance
        let availability_resistance = availability_p_mu_nu.clamp(0.0, 1.0);

        // Determine regime and throttle over normalized scale
        let (throttle_ms, regime, regime_reason) = if phi_norm < 0.001 && entropy > 0.8 {
            (100, "CRITICAL_LOW_PHI_HIGH_ENTROPY", "phi_norm<0.001 && entropy>0.80")
        } else if phi_norm > 0.50 && entropy < 0.3 {
            (0, "SOVEREIGN_FLOW", "phi_norm>0.50 && entropy<0.30 (low relative pressure)")
        } else if entropy > 0.7 {
            (50, "HIGH_ENTROPY_DAMPING", "entropy>0.70")
        } else if phi_vel_norm > 0.10 || entropy_vel > 0.3 {
            (20, "RAPID_TRANSITION", "phi_vel_norm>0.10 || entropy_vel>0.30")
        } else {
            (0, "NOMINAL", "within_nominal_band")
        };

        // Scale throttle by availability resistance (more resistance = more throttle)
        let adjusted_throttle = (throttle_ms as f64 * (1.0 + availability_resistance)) as u64;

        MetabolicReport {
            throttle_ms: adjusted_throttle.min(500),
            phi_velocity: phi_vel,
            entropy_velocity: entropy_vel,
            availability_resistance,
            regime: regime.to_string(),
            phi_scale: self.phi_scale,
            regime_reason: regime_reason.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_metabolic_governor_nominal() {
        let mut gov = MetabolicGovernor::default();
        // First call establishes baseline
        gov.analyze_metabolism(1.0, 0.5, 0.1);
        // Second call tests nominal
        let report = gov.analyze_metabolism(1.0, 0.5, 0.1);
        assert_eq!(report.regime, "NOMINAL");
        assert_eq!(report.throttle_ms, 0);
    }

    #[test]
    fn test_metabolic_governor_critical() {
        let mut gov = MetabolicGovernor::default();
        let report = gov.analyze_metabolism(0.05, 0.9, 0.5);
        assert_eq!(report.regime, "CRITICAL_LOW_PHI_HIGH_ENTROPY");
        assert!(report.throttle_ms > 0);
    }

    #[test]
    fn test_metabolic_governor_sovereign() {
        let mut gov = MetabolicGovernor::default();
        let report = gov.analyze_metabolism(60.0, 0.2, 0.0);
        assert_eq!(report.regime, "SOVEREIGN_FLOW");
        assert_eq!(report.throttle_ms, 0);
    }

    #[test]
    fn test_metabolic_governor_scaled_contract() {
        let mut gov = MetabolicGovernor::new_scaled(128, 1.0);
        let report = gov.analyze_metabolism(0.85, 0.2, 0.0);
        assert!((report.phi_scale - 1.0).abs() < 1e-12);
        assert_eq!(report.regime, "SOVEREIGN_FLOW");
        assert_eq!(report.throttle_ms, 0);
        assert!(!report.regime_reason.is_empty());

        let low = gov.analyze_metabolism(0.0005, 0.9, 0.5);
        assert_eq!(low.regime, "CRITICAL_LOW_PHI_HIGH_ENTROPY");
        assert!(low.throttle_ms > 0);
    }
}