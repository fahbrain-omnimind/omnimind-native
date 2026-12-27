// SPDX-License-Identifier: Apache-2.0
//! `omnimind-integration-loop`: full native Rust port of the Python
//! `IntegrationLoop` (`src/consciousness/integration_loop.py`) — a
//! deterministic seven-module closed cycle with compute cores ported from
//! `kernel_compute`, `sovereign_kuramoto`, `layered_transition` and
//! `expectation_rs`, a `LoopWorkspace` abstraction over
//! `omnimind_consciousness::SharedWorkspaceCore`, and federated
//! SQLite/JSONL/parquet persistence.
//!
//! Modules:
//! - [`compute`] — maat/sigma/epsilon axes, temporal scale, writer scoring,
//!   neutrosophic ops, affect-28d, shadow phi, lineage sync, norms, aggregate.
//! - [`kuramoto`] — `SovereignKuramotoSolver`, `HopfBifurcationMonitor`,
//!   `PsychoanalyticLif(+Batch)`, `ExpectationNet`.
//! - [`executors`] — `ModuleInterfaceSpec`, `standard_specs`, specialist
//!   layers, deterministic `ModuleExecutor` with real `/proc` signal reads.
//! - [`federation`] — `RNNCycleContext`, `KernelBasalStandbyDirective`,
//!   `MaterialScaleTracker`, `FederatedSnapshotStore` (SQLite WAL + JSONL +
//!   parquet-first live cache, optional Qdrant dual-write).
//! - [`loop_engine`] — `LoopWorkspace`, `DefaultLoopWorkspace`,
//!   `SymbiosisBackend`/`QuantumOptimizer`/`SovereignBridge` traits +
//!   native defaults, `IntegrationLoop`.

#[cfg(feature = "full")]
pub mod bus_feedback;
pub mod compute;
#[cfg(feature = "full")]
pub mod dl_dunker_bridge;
#[cfg(feature = "full")]
pub mod executors;
#[cfg(feature = "full")]
pub mod federation;
pub mod kuramoto;
#[cfg(feature = "full")]
pub mod loop_engine;
#[cfg(feature = "full")]
pub mod operational_freedom;
#[cfg(feature = "full")]
pub mod os_feedback;
#[cfg(feature = "full")]
pub mod service;
#[cfg(feature = "full")]
pub mod thinking_loop_breaker;

#[cfg(feature = "full")]
pub use executors::{
    read_real_sensory_signals, standard_specs, DendriticQualiaLayer,
    EmbeddingNarrativeAnalyzer, HostSignals, ImaginationModule, ModuleExecutor,
    ModuleInterfaceSpec, ModuleOutput, NarrativeAnalysis, NeutrosophicSovereignty,
    PhiOntologicalAnalysis, SovereigntyDecision,
};
#[cfg(feature = "full")]
pub use federation::{
    compute_kernel_basal_standby_directive, select_canonical_writer,
    FederatedSnapshotStore, FederationConfig, KernelBasalStandbyDirective,
    MaterialScaleTracker, RNNCycleContext, StandbyInputs, WriterSnapshot,
};
#[cfg(feature = "full")]
pub use loop_engine::{
    ConsciousnessTriad, DefaultLoopWorkspace, FullSharedWorkspaceLoopAdapter,
    IntegrationLoop, IntegrationLoopConfig, KernelStateSnapshot, LoopCycleResult,
    LoopWorkspace, NativeQuantumOptimizer, NativeSovereignBridge,
    NativeSymbiosisBackend, QuantumOptimizer, SovereignBridge, SymbiosisBackend,
};
#[cfg(feature = "full")]
pub use os_feedback::{
    read_provenance_signals, read_sedative_file, trits_to_trytes,
    HostSomaticPlumbing, HostSomaticSnapshot, JouleReport, JouleUnifier,
    OsFeedbackReport, OsLayerFeedbackHub, OsTelemetryProvenance, ProvenanceSignals,
    RhizomeImmuneObserver, RhizomeReport, SedativeState, SomaticCellFeedback,
    SomaticCellReport, SomaticPlumbingPaths, VagusModulation, VagusNerveModulator,
    BOLTZMANN_KB, NONBINARY_MEMBRANE_MODULE, OS_SOMATIC_MODULE, RHIZOME_CHANNELS,
    SEDATIVE_TTL_S, SOMATIC_FEATURE_DIM, SOMATIC_SECTORS,
};

#[cfg(all(test, feature = "full"))]
mod full_workspace_bridge_tests {
    use super::*;
    use omnimind_workspace_core::{SharedWorkspace, WorkspaceConfig};
    use std::sync::Arc;

    #[test]
    #[allow(clippy::field_reassign_with_default)] // test fixture: start from defaults then isolate paths
    fn test_integration_loop_with_full_shared_workspace() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let mut ws_cfg = WorkspaceConfig::default();
        ws_cfg.workspace_dir = tmp.path().join("ws");
        ws_cfg.hot_memory_channel_path = tmp.path().join("ws_hot.bin");
        ws_cfg.phi_cache_sqlite = tmp.path().join("phi_cache.sqlite");
        ws_cfg.phi_cache_file = tmp.path().join("phi_cache.json");
        ws_cfg.phi_cache_audit = tmp.path().join("phi_audit.jsonl");

        let shared_ws = Arc::new(SharedWorkspace::new(ws_cfg));

        let mut loop_cfg = IntegrationLoopConfig::default();
        loop_cfg.state_dir = tmp.path().join("loop_state");
        loop_cfg.federation.live_json_path = tmp.path().join("fed_live.json");
        loop_cfg.federation.jsonl_path = tmp.path().join("fed_events.jsonl");
        loop_cfg.federation.sqlite_path = tmp.path().join("fed_dodec.sqlite");
        loop_cfg.federation.parquet_dir = tmp.path().join("fed_parquets");
        // Isolate unit test from any live host /run/omnimind/kernel_basal_pulse_latest.json
        loop_cfg.basal_pulse_paths.clear();

        let mut iloop = IntegrationLoop::with_shared_workspace(loop_cfg, Arc::clone(&shared_ws));
        let results = iloop.run_n_cycles(3);
        assert_eq!(results.len(), 3);
        assert!(results.iter().all(|r| r.success));
        assert!(shared_ws.get_all_modules().len() >= 7);
        assert!(shared_ws.history.lock().len() >= 21);
    }
}
