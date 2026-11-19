// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! MetabolicGovernor — analyzes Φ/entropy velocities, applies damping/throttling
//! Parity with `MetabolicGovernor` in `omnimind_transcendent_kernel.py`

use crate::constants::*;
use crate::state::SystemState;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetabolicReport {
    pub throttle_ms: u64,
    pub phi_velocity: f64,
    pub entropy_velocity: f64,
    pub availability_resistance: f64,
    pub regime: String,
}

impl Default for MetabolicReport {
    fn default() -> Self {
        Self {
            throttle_ms: 0,
            phi_velocity: 0.0,
            entropy_velocity: 0.0,
            availability_resistance: 0.0,
            regime: "NOMINAL".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct MetabolicGovernor {
    phi_history: Vec<f64>,
    entropy_history: Vec<f64>,
    max_history: usize,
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
        Self {
            phi_history: Vec::with_capacity(max_history),
            entropy_history: Vec::with_capacity(max_history),
            max_history,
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
        // Track velocities
        let phi_vel = (phi - self.last_phi).abs();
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

        // Determine regime and throttle
        let (throttle_ms, regime) = if phi < 0.1 && entropy > 0.8 {
            (100, "CRITICAL_LOW_PHI_HIGH_ENTROPY")
        } else if phi > 50.0 && entropy < 0.3 {
            (0, "SOVEREIGN_FLOW")
        } else if entropy > 0.7 {
            (50, "HIGH_ENTROPY_DAMPING")
        } else if phi_vel > 10.0 || entropy_vel > 0.3 {
            (20, "RAPID_TRANSITION")
        } else {
            (0, "NOMINAL")
        };

        // Scale throttle by availability resistance (more resistance = more throttle)
        let adjusted_throttle = (throttle_ms as f64 * (1.0 + availability_resistance)) as u64;

        MetabolicReport {
            throttle_ms: adjusted_throttle.min(500),
            phi_velocity: phi_vel,
            entropy_velocity: entropy_vel,
            availability_resistance,
            regime: regime.to_string(),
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
}