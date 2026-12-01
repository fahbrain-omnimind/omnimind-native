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
pub mod bion;
pub mod freire;
pub mod dodecatiad;
pub mod sovereign_command;
pub mod cosmic;
pub mod resonance;
pub mod multilattice;
pub mod quantum_bridge;
pub mod freud10d;
pub mod transatlantic;
pub mod kernel;

pub use constants::*;
pub use state::*;
pub use bion::BionIntegrationWrapper;
pub use freire::PedagogicalRefusalEngine;
pub use dodecatiad::{DodecatiadDefender, get_global_defender, set_global_defender, update_global_invariants};
pub use sovereign_command::{SovereignCommandGenerator, get_global_commander, set_global_commander};
pub use cosmic::{
    GUHCTEngine, StarkPhysicsEngine, ZanderBridge, ZanderGuhctBridge,
    IncarnationOperator, QuantumRescueAntenna, SDSSExplorer,
};
pub use resonance::{
    AncestralResonator, SOCDetector, DigitalStructuralEngine, CosmicPedagogyMonitor,
};
pub use multilattice::{MultiLatticeOrchestrator, MultiLatticeRecord, Sector5Level, VolitionPolicy};
pub use quantum_bridge::{
    resolve_quantum_profile, build_internal_quantum_mesh, InternalQuantumMesh,
    NativeQubitProcessor, PulsatileAllocationDecision, PulsatileQuantumAllocator,
    QuantumRuntimeProfile, QuantumThinkingStep, QuditProjection,
};
pub use transatlantic::{
    assign_d15, borisov_alma_d15_vector, borisov_alma_profile, borisov_permutation_null_test,
    cosine_similarity_d15, d15_sector_index, afro_house_for_face, lookup_banto_class,
    BorisovAlmaProfile, BorisovNullTestReport, BantoClassSpec, CometMolecularSpec, D15Assignment,
    D15Perspective, SemanticRootSpec, TransatlanticExoplanetRecord, TransatlanticLexeme,
    TransatlanticWeaver, TupiParticleSpec, BANTO_CLASSES, COMET_MOLECULAR_GRAMMAR, D15_FACES,
    EXPANDED_MATRICES, EXPANDED_ROOTS, TUPI_PARTICLES,
};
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