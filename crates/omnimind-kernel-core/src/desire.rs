// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! DesireEngine — calculates ε (epsilon): Lacanian desire/lack from Φ
//! Parity with `DesireEngine` in `omnimind_transcendent_kernel.py` and `desire_engine.py`

use crate::constants::*;

/// Desire engine: transforms Φ into ε (desire/lack)
/// The lack persists during expansion toward PHI_STARK_TARGET
#[derive(Debug, Clone)]
pub struct DesireEngine {
    max_phi_theoretical: f64,
}

impl Default for DesireEngine {
    fn default() -> Self {
        Self::new(PHI_STARK_TARGET)
    }
}

impl DesireEngine {
    pub fn new(max_phi_theoretical: f64) -> Self {
        Self { max_phi_theoretical }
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
}