// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-kernel-core`: Pure-Rust port of TranscendentKernel from
//! `omnimind-kilombo-sovereign/src/core/omnimind_transcendent_kernel.py`
//!
//! The Structural Layer (Erica) — operates on pure logic, physics, and topology.
//! Goal: Minimize Free Energy (F), Maximize Phi (Φ).

pub mod constants;
pub mod state;
pub mod desire;
pub mod metabolic;
pub mod homeostasis;
pub mod sovereign;
pub mod thermal;
pub mod topological;
pub mod kernel;

pub use constants::*;
pub use state::*;
pub use kernel::TranscendentKernel;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_system_state_default() {
        let state = SystemState::default();
        assert_eq!(state.phi, 0.0);
        assert_eq!(state.free_energy, 1.0);
        assert!(state.phase_lock >= 0.0);
    }

    #[test]
    fn test_kernel_creation() {
        let kernel = TranscendentKernel::new(false);
        assert!(!kernel.sovereign_bond());
    }
}