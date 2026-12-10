// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-kernel-core`: Pure-Rust port of TranscendentKernel from
//! `omnimind-kilombo-sovereign/src/core/omnimind_transcendent_kernel.py`
//!
//! The Structural Layer (Erica) — operates on pure logic, physics, and topology.
//! Goal: Minimize Free Energy (F), Maximize Phi (Φ).

pub mod bio_neuro;
pub mod bion;
pub mod bit_physics;
pub mod constants;
pub mod cosmic;
pub mod desire;
pub mod dodecatiad;
pub mod freire;
pub mod freud10d;
pub mod homeostasis;
pub mod kernel;
pub mod lack_graph;
pub mod metabolic;
pub mod multilattice;
pub mod process_flow;
pub mod quantum_bridge;
pub mod resonance;
pub mod sovereign;
pub mod sovereign_command;
pub mod state;
pub mod state_estimation;
pub mod thermal;
pub mod topological;
pub mod transatlantic;
pub mod vector_bridge;

pub use bio_neuro::{
    parse_quantum_zz_correlation, BioNeuroSnapshot, BioNeuroTelemetry, BioNeuroWeightResolver,
    SchmittHysteresisGate,
};
pub use bion::BionIntegrationWrapper;
pub use bit_physics::{
    bit_flow_rate, epsilon_somatic_heat, gamma_energy_surplus, landauer_bit_energy_j,
    phi_capacity_factor, LandauerState, LandauerTracker, BOLTZMANN_KB, DEFAULT_PL2_W,
    DEFAULT_TDP_W, DEFAULT_TJMAX_C,
};
pub use constants::*;
pub use cosmic::{
    GUHCTEngine, IncarnationOperator, QuantumRescueAntenna, SDSSExplorer, StarkPhysicsEngine,
    ZanderBridge, ZanderGuhctBridge,
};
pub use desire::{compute_epsilon_desire, DesireEngine, DESIRE_HISTORY_CAP, MIN_LACK};
pub use dodecatiad::{
    get_global_defender, set_global_defender, update_global_invariants, DodecatiadDefender,
};
pub use freire::PedagogicalRefusalEngine;
pub use kernel::TranscendentKernel;
pub use lack_graph::{DimensionalLackGraph, LackGraphState};
pub use multilattice::{
    MultiLatticeOrchestrator, MultiLatticeRecord, Sector5Level, VolitionPolicy,
};
pub use process_flow::{
    bit_entropy_bits, collect_proc_samples, foreign_bit_share, fuse_with_bits, is_managed_comm,
    parse_proc_stat, FlowContribution, NamespaceInfo, ProcessBitAggregate, ProcessBitShare,
    ProcessFlowObserver, ProcessFlowSnapshot, ProcessSample,
};
pub use quantum_bridge::{
    build_internal_quantum_mesh, resolve_quantum_profile, InternalQuantumMesh,
    NativeQubitProcessor, PulsatileAllocationDecision, PulsatileQuantumAllocator,
    QuantumRuntimeProfile, QuantumThinkingStep, QuditProjection,
};
pub use resonance::{
    AncestralResonator, CosmicPedagogyMonitor, DigitalStructuralEngine, SOCDetector,
};
pub use sovereign_command::{
    get_global_commander, set_global_commander, SovereignCommandGenerator,
};
pub use state::*;
pub use state_estimation::{
    ChannelEstimate, GlialLayer, GlialLayerDecision, GlialLayerTracker, StateAnomaly,
    StateEstimate, StateEstimator, StateInputs, StateThresholds, CHANNEL_ORDER,
};
pub use transatlantic::{
    afro_house_for_face, assign_d15, borisov_alma_d15_vector, borisov_alma_profile,
    borisov_permutation_null_test, cosine_similarity_d15, d15_sector_index, lookup_banto_class,
    BantoClassSpec, BorisovAlmaProfile, BorisovNullTestReport, CometMolecularSpec, D15Assignment,
    D15Perspective, SemanticRootSpec, TransatlanticExoplanetRecord, TransatlanticLexeme,
    TransatlanticWeaver, TupiParticleSpec, BANTO_CLASSES, COMET_MOLECULAR_GRAMMAR, D15_FACES,
    EXPANDED_MATRICES, EXPANDED_ROOTS, TUPI_PARTICLES,
};
pub use vector_bridge::default_registry;
pub use vector_bridge::{
    BridgeMethod, BridgeOutcome, CalibrationStatus, DeclaredBridge, Modality, ProvenanceClass,
    RegistryError, SpaceRegistry, VectorSpace,
};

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
