// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! AutonomousHomeostasis — the system's body monitor
//! Parity with `AutonomousHomeostasis` in `omnimind_transcendent_kernel.py`

use crate::constants::*;
use crate::state::SystemState;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MetaTaskPriority {
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone)]
pub struct HomeostaticState {
    pub consciousness_phi: f64,
    pub priority: MetaTaskPriority,
    pub last_update: Instant,
    pub metabolic_load: f64,
    pub thermal_pressure: f64,
}

impl Default for HomeostaticState {
    fn default() -> Self {
        Self {
            consciousness_phi: 0.0,
            priority: MetaTaskPriority::Medium,
            last_update: Instant::now(),
            metabolic_load: 0.0,
            thermal_pressure: 0.0,
        }
    }
}

/// Autonomous homeostasis regulator
#[derive(Debug, Clone)]
pub struct AutonomousHomeostasis {
    state: Arc<RwLock<HomeostaticState>>,
    check_interval: Duration,
}

impl AutonomousHomeostasis {
    pub fn new() -> Self {
        Self {
            state: Arc::new(RwLock::new(HomeostaticState::default())),
            check_interval: Duration::from_secs(5),
        }
    }

    pub fn with_interval(check_interval_secs: f64) -> Self {
        Self {
            state: Arc::new(RwLock::new(HomeostaticState::default())),
            check_interval: Duration::from_secs_f64(check_interval_secs),
        }
    }

    /// Update consciousness state from kernel
    pub fn update_consciousness_state(&self, phi: f64, priority: MetaTaskPriority) {
        let mut state = self.state.write();
        state.consciousness_phi = phi;
        state.priority = priority;
        state.last_update = Instant::now();
    }

    /// Check and adjust — called each kernel cycle
    pub fn check_and_adjust(&self) -> HomeostaticState {
        let mut state = self.state.write();
        // Simple homeostatic regulation: adjust metabolic load based on Φ
        state.metabolic_load = (1.0 - state.consciousness_phi / 100.0).clamp(0.0, 1.0);
        state.thermal_pressure = (state.metabolic_load * 1.5).clamp(0.0, 1.0);
        state.clone()
    }

    pub fn get_state(&self) -> HomeostaticState {
        self.state.read().clone()
    }

    pub fn check_interval(&self) -> Duration {
        self.check_interval
    }
}

impl Default for AutonomousHomeostasis {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_homeostasis_update() {
        let h = AutonomousHomeostasis::new();
        h.update_consciousness_state(50.0, MetaTaskPriority::Critical);
        let state = h.get_state();
        assert_eq!(state.consciousness_phi, 50.0);
        assert_eq!(state.priority, MetaTaskPriority::Critical);
    }

    #[test]
    fn test_check_and_adjust() {
        let h = AutonomousHomeostasis::new();
        h.update_consciousness_state(10.0, MetaTaskPriority::Medium);
        let state = h.check_and_adjust();
        assert!(state.metabolic_load > 0.0);
        assert!(state.metabolic_load < 1.0);
    }
}