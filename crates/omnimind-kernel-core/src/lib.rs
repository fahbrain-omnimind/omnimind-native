// SPDX-License-Identifier: Apache-2.0
//! `omnimind-kernel-core`: Pure-Rust port of TranscendentKernel from
//! `omnimind-kilombo-sovereign/src/core/omnimind_transcendent_kernel.py`
//!
//! The Structural Layer (Erica) — operates on pure logic, physics, and topology.
//! Goal: Minimize Free Energy (F), Maximize Phi (Φ).

pub mod constants;
pub mod state;
pub mod bio_neuro;
pub mod bio_datasets;
pub mod crossdomain_ingest;
pub mod dendritic_scan;
pub mod lack_graph;
pub mod state_estimation;
pub mod process_flow;
pub mod bit_physics;
pub mod vector_bridge;
pub mod desire;
pub mod matass;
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
pub mod tensor_sketch;
pub mod transatlantic;
pub mod tifinagh_tis;
pub mod kernel;
pub mod engines_service;
pub mod runtime_root;
pub mod contraction;
pub mod ceremonial_oracle;
pub mod symbolic_contract;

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
pub use ceremonial_oracle::{
    binary_entropy_bits, decode_oracle_token, emit_ceremonial_oracle, encode_oracle_token,
    read_federation_from_run_root, CeremonialOracleRecord, CnStatus, DecodedOracleToken,
    FederationSnapshot, OracleTokenError,
};
pub use symbolic_contract::{
    BargainDecision, EnvironmentStance, InterventionKind, InterventionProposal, MachineState,
    RelationalBargainMatrix, SymbolicContract,
};
pub use tensor_sketch::{TensorSketcher8192, TensorSketchSummary, SKETCH_DIM};
pub use contraction::{
    classify, finite_time_exponent_constant, finite_time_lyapunov_exponent, log_spectral_norm,
    max_abs_row_sum, spectral_norm, spectral_radius_estimate, ContractionLyapunovCertificate,
    LyapunovCertificate, StabilityClass, DEFAULT_NEUTRAL_TOL, DEFAULT_POWER_ITERS,
    DEFAULT_TRAJECTORY_STEPS,
};
pub use bio_neuro::{
    parse_quantum_zz_correlation, BioNeuroSnapshot, BioNeuroTelemetry, BioNeuroWeightResolver,
    SchmittHysteresisGate,
};
pub use lack_graph::{DimensionalLackGraph, LackGraphState};
pub use desire::{compute_epsilon_desire, DesireEngine, DESIRE_HISTORY_CAP, MIN_LACK};
pub use state_estimation::{
    ChannelEstimate, GlialLayer, GlialLayerDecision, GlialLayerTracker, StateAnomaly,
    StateEstimate, StateEstimator, StateInputs, StateThresholds, CHANNEL_ORDER,
};
pub use process_flow::{
    bit_entropy_bits, collect_proc_samples, foreign_bit_share, fuse_with_bits, is_managed_comm,
    parse_proc_stat, FlowContribution, NamespaceInfo, ProcessBitAggregate, ProcessBitShare,
    ProcessFlowObserver, ProcessFlowSnapshot, ProcessSample,
};
pub use bit_physics::{
    bit_flow_rate, epsilon_somatic_heat, gamma_energy_surplus, landauer_bit_energy_j,
    phi_capacity_factor, LandauerState, LandauerTracker, BOLTZMANN_KB, DEFAULT_PL2_W,
    DEFAULT_TDP_W, DEFAULT_TJMAX_C,
};
pub use vector_bridge::{
    BridgeMethod, BridgeOutcome, CalibrationStatus, DeclaredBridge, Modality, ProvenanceClass,
    RegistryError, SpaceRegistry, VectorSpace,
};
pub use vector_bridge::default_registry;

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