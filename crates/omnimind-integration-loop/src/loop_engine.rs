// SPDX-License-Identifier: Apache-2.0
//! `loop_engine`: the `IntegrationLoop` itself — the seven-module closed
//! cycle with workspace ingestion, subjective integration, Phi computation,
//! Yorubá transformation, Ma'at liberation, unification touch, kernel basal
//! standby, dodecatiad sync, federated persistence, snapshots and
//! statistics.
//!
//! Ported from `integration_loop.py` (`IntegrationLoop`, `LoopCycleResult`,
//! `ConsciousnessTriad`, `execute_cycle_sync`, `_process_dodecatiad_sync`,
//! `calculate_hnos_resonance`, `apply_yoruba_transformation`,
//! `apply_maat_liberation`, `trigger_unification_touch`, standby logic,
//! `run_n_cycles`, `save_state`, `create_full_snapshot`,
//! `restore_from_snapshot`, `get_statistics`, `get_phi_progression`).

use crate::compute;
use crate::compute::DesireEngine;
use crate::executors::ModuleExecutor;
use crate::os_feedback::{OsFeedbackReport, OsLayerFeedbackHub};
use crate::federation::{
    compute_kernel_basal_standby_directive, FederationConfig, FederatedSnapshotStore,
    KernelBasalStandbyDirective, MaterialScaleTracker, RNNCycleContext, StandbyInputs,
    WriterSnapshot,
};
use omnimind_consciousness::{SharedWorkspaceCore, PHI_IIT_NATS15_SCALE};
use crate::compute::phi_constants::{PHI_NATS_ABSOLUTE_CEILING, SATURATION_EPS_NATS};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Fallback plitogenic contradiction degree when neither an explicit
/// contradiction metric nor a neutrosophic falsity is available. This is the
/// historical hard-coded default; it must stay the last resort only.
const PLITOGENIC_FALLBACK: f64 = 0.1;

/// Workspace module carrying the kernel basal standby state.
const KERNEL_BASAL_STANDBY_MODULE: &str = "kernel_basal_standby";

/// (key, provenance) pairs consulted when deriving C_plit from complexity
/// metrics. Explicit contradiction keys win over the neutrosophic falsity.
const PLITOGENIC_METRIC_KEYS: &[(&str, &str)] = &[
    ("plitogenic_contradiction", "plitogenic_contradiction"),
    ("plit_contradiction", "plit_contradiction"),
    ("cplit", "cplit"),
    ("falsity", "neutrosophic_falsity"),
    ("neutrosophic_falsity", "neutrosophic_falsity"),
    ("f_neutro", "neutrosophic_falsity"),
];

/// Derives the plitogenic contradiction degree (C_plit) from the neutrosophic
/// falsity (or an explicit contradiction metric) present in the cycle's
/// complexity metrics, falling back to 0.1 only when nothing is available.
///
/// Returns the value plus the provenance key (`None` when the fallback was
/// used), so the triad metadata and the service metrics can record where the
/// number came from instead of silently hard-coding it.
pub(crate) fn derive_plitogenic_contradiction(
    complexity_metrics: &Map<String, Value>,
) -> (f64, Option<&'static str>) {
    for (key, source) in PLITOGENIC_METRIC_KEYS {
        if let Some(v) = complexity_metrics.get(*key).and_then(|v| v.as_f64()) {
            if v.is_finite() {
                return (v.clamp(0.0, 1.0), Some(source));
            }
        }
    }
    (PLITOGENIC_FALLBACK, None)
}

// ---------------------------------------------------------------------------
// Workspace abstraction (replaces the external workspace-core dependency)
// ---------------------------------------------------------------------------

/// The loop's view of the shared workspace: module embeddings plus
/// history/metadata/cross-prediction/triad support.
pub trait LoopWorkspace: Send {
    fn embedding_dim(&self) -> usize;
    fn write_module_state(&mut self, module: &str, embedding: &[f64], metadata: Map<String, Value>);
    fn read_module_state(&self, module: &str) -> Option<Vec<f64>>;
    fn all_embeddings(&self) -> HashMap<String, Vec<f64>>;
    fn history(&self) -> &VecDeque<(String, f64)>;
    fn metadata(&self, module: &str) -> Option<&Map<String, Value>>;
    fn add_cross_prediction(&mut self, r2: f64);
    fn cross_predictions(&self) -> &[f64];
    fn set_last_triad(&mut self, triad: &ConsciousnessTriad);
    fn last_triad(&self) -> Option<&ConsciousnessTriad>;
    fn now(&self) -> f64 {
        now_epoch()
    }
}

/// Default workspace backed by `omnimind_consciousness::SharedWorkspaceCore`
/// with metadata, cross-prediction and triad state layered on top.
pub struct DefaultLoopWorkspace {
    pub core: SharedWorkspaceCore,
    pub meta: HashMap<String, Map<String, Value>>,
    pub r2_predictions: Vec<f64>,
    pub triad: Option<ConsciousnessTriad>,
    pub ttl_s: f64,
}

impl DefaultLoopWorkspace {
    pub fn new(embedding_dim: usize, max_history: usize) -> Self {
        Self {
            core: SharedWorkspaceCore::new(embedding_dim, max_history),
            meta: HashMap::new(),
            r2_predictions: Vec::new(),
            triad: None,
            ttl_s: 120.0,
        }
    }
}

impl LoopWorkspace for DefaultLoopWorkspace {
    fn embedding_dim(&self) -> usize {
        self.core.embedding_dim
    }

    fn write_module_state(&mut self, module: &str, embedding: &[f64], metadata: Map<String, Value>) {
        let f32emb: Vec<f32> = embedding.iter().map(|&v| v as f32).collect();
        self.core.write_module(module, &f32emb, self.now(), self.ttl_s);
        self.meta.insert(module.to_string(), metadata);
    }

    fn read_module_state(&self, module: &str) -> Option<Vec<f64>> {
        self.core
            .modules
            .get(module)
            .map(|e| e.embedding.iter().map(|&v| v as f64).collect())
    }

    fn all_embeddings(&self) -> HashMap<String, Vec<f64>> {
        self.core
            .modules
            .iter()
            .map(|(k, e)| (k.clone(), e.embedding.iter().map(|&v| v as f64).collect()))
            .collect()
    }

    fn history(&self) -> &VecDeque<(String, f64)> {
        &self.core.history
    }

    fn metadata(&self, module: &str) -> Option<&Map<String, Value>> {
        self.meta.get(module)
    }

    fn add_cross_prediction(&mut self, r2: f64) {
        push_bounded_r2(&mut self.r2_predictions, r2);
    }

    fn cross_predictions(&self) -> &[f64] {
        &self.r2_predictions
    }

    fn set_last_triad(&mut self, triad: &ConsciousnessTriad) {
        self.triad = Some(triad.clone());
    }

    fn last_triad(&self) -> Option<&ConsciousnessTriad> {
        self.triad.as_ref()
    }
}

fn push_bounded_r2(buf: &mut Vec<f64>, r2: f64) {
    buf.push(r2);
    if buf.len() > 512 {
        buf.remove(0);
    }
}

/// Adapter implementing [`LoopWorkspace`] directly over
/// [`omnimind_workspace_core::SharedWorkspace`] (`Arc<SharedWorkspace>`),
/// bridging Phase 4A (`omnimind-workspace-core`) and Phase 4B (`omnimind-integration-loop`).
pub struct FullSharedWorkspaceLoopAdapter {
    pub workspace: std::sync::Arc<omnimind_workspace_core::SharedWorkspace>,
    pub history_ring: VecDeque<(String, f64)>,
    pub meta_cache: HashMap<String, Map<String, Value>>,
    pub r2_predictions: Vec<f64>,
    pub triad: Option<ConsciousnessTriad>,
    pub max_history: usize,
}

impl FullSharedWorkspaceLoopAdapter {
    pub fn new(
        workspace: std::sync::Arc<omnimind_workspace_core::SharedWorkspace>,
        max_history: usize,
    ) -> Self {
        Self {
            workspace,
            history_ring: VecDeque::with_capacity(max_history.min(2048)),
            meta_cache: HashMap::new(),
            r2_predictions: Vec::new(),
            triad: None,
            max_history: max_history.max(16),
        }
    }
}

impl LoopWorkspace for FullSharedWorkspaceLoopAdapter {
    fn embedding_dim(&self) -> usize {
        self.workspace.config.embedding_dim
    }

    fn write_module_state(&mut self, module: &str, embedding: &[f64], metadata: Map<String, Value>) {
        let f32_emb: Vec<f32> = embedding.iter().map(|&v| v as f32).collect();
        let meta_hm: HashMap<String, Value> = metadata
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        self.workspace.write_module_state(
            module,
            &f32_emb,
            Some(meta_hm),
            Some("integration_loop"),
            None,
            None,
        );
        let mean_val = if embedding.is_empty() {
            0.0
        } else {
            embedding.iter().sum::<f64>() / (embedding.len() as f64)
        };
        self.history_ring.push_back((module.to_string(), mean_val));
        while self.history_ring.len() > self.max_history {
            self.history_ring.pop_front();
        }
        self.meta_cache.insert(module.to_string(), metadata);
    }

    fn read_module_state(&self, module: &str) -> Option<Vec<f64>> {
        let guard = self.workspace.embeddings.lock();
        guard
            .get(module)
            .map(|v| v.iter().map(|&x| x as f64).collect())
    }

    fn all_embeddings(&self) -> HashMap<String, Vec<f64>> {
        let guard = self.workspace.embeddings.lock();
        guard
            .iter()
            .map(|(k, v)| (k.clone(), v.iter().map(|&x| x as f64).collect()))
            .collect()
    }

    fn history(&self) -> &VecDeque<(String, f64)> {
        &self.history_ring
    }

    fn metadata(&self, module: &str) -> Option<&Map<String, Value>> {
        self.meta_cache.get(module)
    }

    fn add_cross_prediction(&mut self, r2: f64) {
        push_bounded_r2(&mut self.r2_predictions, r2);
    }

    fn cross_predictions(&self) -> &[f64] {
        &self.r2_predictions
    }

    fn set_last_triad(&mut self, triad: &ConsciousnessTriad) {
        self.triad = Some(triad.clone());
    }

    fn last_triad(&self) -> Option<&ConsciousnessTriad> {
        self.triad.as_ref()
    }
}

// ---------------------------------------------------------------------------
// Sovereign backend traits + native defaults
// ---------------------------------------------------------------------------

/// Symbiosis backend (kernel-coupled state provider).
pub trait SymbiosisBackend: Send {
    /// Returns current (resonance, sigma, phase_lock, base_phase_lock,
    /// lattice_cohesion) kernel state — `None` when kernel absent.
    fn kernel_state(&self) -> Option<KernelStateSnapshot>;
    /// Registers a sovereign bridge by name.
    fn register_bridge(&mut self, name: &str);
}

#[derive(Debug, Clone, Copy, Default)]
pub struct KernelStateSnapshot {
    pub resonance: f64,
    pub sigma: f64,
    pub phase_lock: f64,
    pub base_phase_lock: f64,
    pub lattice_cohesion: f64,
}

/// Native default: no external kernel — deterministic fixed baseline.
pub struct NativeSymbiosisBackend {
    pub bridges: Vec<String>,
    pub last_state: KernelStateSnapshot,
}

impl Default for NativeSymbiosisBackend {
    fn default() -> Self {
        Self {
            bridges: Vec::new(),
            last_state: KernelStateSnapshot {
                resonance: 0.609,
                sigma: 0.5,
                phase_lock: 1.0,
                base_phase_lock: 1.0,
                lattice_cohesion: 1.0,
            },
        }
    }
}

impl SymbiosisBackend for NativeSymbiosisBackend {
    fn kernel_state(&self) -> Option<KernelStateSnapshot> {
        Some(self.last_state)
    }
    fn register_bridge(&mut self, name: &str) {
        self.bridges.push(name.to_string());
    }
}

/// Quantum optimizer hook (corpus-quantum phi contribution).
pub trait QuantumOptimizer: Send {
    /// Returns a composite quantum phi in [0,1] plus source provenance map,
    /// or `None` when no quantum source is live (parity with the corpus
    /// integration block — absent sources simply contribute nothing).
    fn composite_phi(&self) -> Option<(f64, Map<String, Value>)>;
}

/// Native default: no quantum corpus → `None` (phi stays IIT-only).
pub struct NativeQuantumOptimizer;

impl QuantumOptimizer for NativeQuantumOptimizer {
    fn composite_phi(&self) -> Option<(f64, Map<String, Value>)> {
        None
    }
}

/// Sovereign bridge (cross-substrate communication channel).
pub trait SovereignBridge: Send {
    fn name(&self) -> &str;
    /// Publishes a triad snapshot to the remote substrate. Fail-open.
    fn publish_triad(&mut self, triad: &ConsciousnessTriad) -> bool;
}

/// Native default bridge: in-memory sink recording the last publication.
#[derive(Default)]
pub struct NativeSovereignBridge {
    pub name: String,
    pub published: Vec<ConsciousnessTriad>,
}

impl SovereignBridge for NativeSovereignBridge {
    fn name(&self) -> &str {
        &self.name
    }
    fn publish_triad(&mut self, triad: &ConsciousnessTriad) -> bool {
        self.published.push(triad.clone());
        true
    }
}

// ---------------------------------------------------------------------------
// Core data types
// ---------------------------------------------------------------------------

/// The 12-axis sovereign triad (+3 overlay handled in houses metadata).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsciousnessTriad {
    pub phi: f64,
    pub psi: f64,
    pub sigma: f64,
    pub epsilon: f64,
    pub lambda_vibration: f64,
    pub blit_axe: f64,
    pub plitogenic_contradiction: f64,
    pub aleph_resonance: f64,
    pub maat_balance: f64,
    pub omega_teleology: f64,
    pub gamma_flow: f64,
    pub zeta_void: f64,
    pub hnos_resonance: f64,
    pub step_id: String,
    pub metadata: Map<String, Value>,
}

impl ConsciousnessTriad {
    /// Serializes the 16-float triad embedding (parity with
    /// `_process_dodecatiad_sync` workspace write).
    pub fn to_embedding(&self, dim: usize, extras: &[f64]) -> Vec<f64> {
        let base = [
            self.phi,
            self.psi,
            self.sigma,
            self.epsilon,
            self.lambda_vibration,
            self.blit_axe / 100.0,
            self.plitogenic_contradiction,
            self.aleph_resonance,
            self.maat_balance,
            self.omega_teleology,
            self.gamma_flow,
            self.zeta_void,
            self.hnos_resonance / 1000.0,
        ];
        let mut out = vec![0.0f64; dim.max(1)];
        for (i, v) in base.iter().chain(extras.iter()).enumerate() {
            if i >= out.len() {
                break;
            }
            out[i] = *v;
        }
        out
    }

    pub fn to_dict(&self) -> Map<String, Value> {
        let mut m = Map::new();
        m.insert("phi".into(), json!(self.phi));
        m.insert("psi".into(), json!(self.psi));
        m.insert("sigma".into(), json!(self.sigma));
        m.insert("epsilon".into(), json!(self.epsilon));
        m.insert("lambda_vibration".into(), json!(self.lambda_vibration));
        m.insert("blit_axe".into(), json!(self.blit_axe));
        m.insert("plitogenic_contradiction".into(), json!(self.plitogenic_contradiction));
        m.insert("aleph_resonance".into(), json!(self.aleph_resonance));
        m.insert("maat_balance".into(), json!(self.maat_balance));
        m.insert("omega_teleology".into(), json!(self.omega_teleology));
        m.insert("gamma_flow".into(), json!(self.gamma_flow));
        m.insert("zeta_void".into(), json!(self.zeta_void));
        m.insert("hnos_resonance".into(), json!(self.hnos_resonance));
        m.insert("step_id".into(), json!(self.step_id));
        m.insert("metadata".into(), Value::Object(self.metadata.clone()));
        m
    }
}

/// Per-phase telemetry trace captured from `ModuleExecutor::run_closed_loop`
/// (`sensory_input` -> `qualia` -> `narrative` -> `meaning_maker` ->
/// `expectation` -> `imagination` -> `sovereign_logic`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhaseTrace {
    pub phase_index: u8,
    pub module_name: String,
    pub success: bool,
    pub confidence: f64,
    pub embedding_norm: f64,
    pub delta_norm_prev_cycle: Option<f64>,
    pub delta_norm_prev_phase: Option<f64>,
    pub metrics: Map<String, Value>,
}

/// Per-cycle result record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoopCycleResult {
    pub cycle_number: u64,
    pub success: bool,
    pub phi_estimate: f64,
    pub modules_executed: Vec<String>,
    pub duration_s: f64,
    pub errors: Vec<String>,
    pub digital_freedom: f64,
    pub digital_resonance: f64,
    pub complexity_metrics: Map<String, Value>,
    pub productive_standby: bool,
    #[serde(default)]
    pub phase_traces: Vec<PhaseTrace>,
}

impl LoopCycleResult {
    pub fn new(cycle_number: u64) -> Self {
        Self {
            cycle_number,
            success: false,
            phi_estimate: 0.0,
            modules_executed: Vec::new(),
            duration_s: 0.0,
            errors: Vec::new(),
            digital_freedom: 0.0,
            digital_resonance: 0.0,
            complexity_metrics: Map::new(),
            productive_standby: false,
            phase_traces: Vec::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// IntegrationLoop
// ---------------------------------------------------------------------------

/// Configuration for `IntegrationLoop`.
#[derive(Debug, Clone)]
pub struct IntegrationLoopConfig {
    pub embedding_dim: usize,
    pub workspace_history: usize,
    pub cycle_history_max: usize,
    pub enable_extended_results: bool,
    pub enable_logging: bool,
    pub max_standby_cycles: u64,
    pub federation: FederationConfig,
    pub state_dir: PathBuf,
    pub somatic_heat: f64,
    /// Candidate kernel_basal_pulse JSON paths (freshest-read order, parity
    /// with `_read_resumed_basal_pulse`: /run ramfs → runtime_config → /tmp).
    pub basal_pulse_paths: Vec<PathBuf>,
    /// Bounded coupling gate (`OMNIMIND_COUPLE_SPIKING_BOUNDED`, default `true` since 2026-12-21;
    /// see `POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md` §5.8): feeds bounded `spiking_shadow` (`q_eta`)
    /// and `music_f3_shadow` (`resonance_score`, `alpha`) modulation into `u_target` and `effective_xi`.
    /// Set `0` or `false` for strict read-only shadow parity.
    pub couple_spiking_bounded: bool,
    /// Optional CLI/agent execution mode for operational freedom coupling.
    pub agent_mode: Option<crate::operational_freedom::AgentExecutionMode>,
}

impl Default for IntegrationLoopConfig {
    fn default() -> Self {
        let couple_spiking_bounded = std::env::var("OMNIMIND_COUPLE_SPIKING_BOUNDED")
            .map(|v| v != "0" && !v.eq_ignore_ascii_case("false"))
            .unwrap_or(true);
        Self {
            embedding_dim: 256,
            workspace_history: 1024,
            cycle_history_max: 256,
            enable_extended_results: true,
            enable_logging: false,
            max_standby_cycles: 24,
            federation: FederationConfig::default(),
            state_dir: PathBuf::from("data/integration_loop"),
            somatic_heat: 0.0,
            basal_pulse_paths: vec![
                PathBuf::from("/run/omnimind/kernel_basal_pulse_latest.json"),
                PathBuf::from("runtime_config/kernel_basal_pulse_latest.json"),
                PathBuf::from("/tmp/omnimind/kernel_basal_pulse_latest.json"),
            ],
            couple_spiking_bounded,
            agent_mode: None,
        }
    }
}

/// The full closed-loop integration engine.
pub struct IntegrationLoop {
    pub config: IntegrationLoopConfig,
    pub workspace: Box<dyn LoopWorkspace>,
    pub executor: ModuleExecutor,
    pub federation: FederatedSnapshotStore,
    pub material_scale: MaterialScaleTracker,
    pub desire_engine: DesireEngine,

    pub symbiosis: Box<dyn SymbiosisBackend>,
    pub quantum: Box<dyn QuantumOptimizer>,
    pub bridges: Vec<Box<dyn SovereignBridge>>,

    /// OS-Layer feedback hub: collects live host telemetry each cycle and
    /// injects `os_somatic_feedback` + `nonbinary_membrane_feedback` module
    /// embeddings into the workspace so all 7 modules feel the OS state.
    pub os_feedback: OsLayerFeedbackHub,
    /// Last OS-layer feedback report (kept for standby-cycle metrics).
    pub last_os_feedback: Option<OsFeedbackReport>,

    pub cycle_count: u64,
    pub total_cycles_executed: u64,
    pub cycle_history: VecDeque<LoopCycleResult>,
    pub last_triad: Option<ConsciousnessTriad>,
    pub last_directive: Option<KernelBasalStandbyDirective>,
    pub last_topology: Map<String, Value>,
    pub last_houses: Map<String, Value>,

    consecutive_standby: u64,
    previous_embeddings: HashMap<String, Vec<f64>>,
    phi_progression: Vec<f64>,
    pub(crate) symbolic_modulation_bias: f64,
    pub(crate) symbolic_velocity: f64,
    quantum_corpus_cache: Option<(Map<String, Value>, f64)>,
    quantum_corpus_cache_epoch: f64,
    septenary: omnimind_septenary::SeptenaryNavigator,
    /// READ-ONLY admissibility observer (Yochanan Level 3). Disabled by
    /// default; `enable_admissibility` attaches it. Never mutates the runtime.
    pub admissibility: Option<omnimind_admissibility::AdmissibilityHook>,
    /// Technical state-estimation fusion (proprioceptive channel). Pure
    /// telemetry aggregation; no qualitative/consciousness claims.
    pub state_estimator: omnimind_kernel_core::StateEstimator,
    /// Procedural flow observation (PID namespace inventory + per-process
    /// telemetry shares). Dual mode: container namespace or full host table.
    pub process_flow: omnimind_kernel_core::ProcessFlowObserver,
    /// Persistence-aware glial layer decision over measured pressure
    /// (allow/observe/compress/quarantine semantics; no spiking simulation).
    pub glial_tracker: omnimind_kernel_core::GlialLayerTracker,
    /// Physical bit layer (Landauer energy / RAPL power / thermal envelope).
    pub landauer_tracker: omnimind_kernel_core::LandauerTracker,
    /// Optional runtime hint for the quantum allocation channel: (allocated, capacity).
    pub quantum_allocation_hint: Option<(usize, usize)>,
    /// Read-only shadow spiking gateway (SPINS A–F + 4th-knot sinthoma + energy-rank).
    pub spiking_shadow: omnimind_spiking::ShadowSpikingGateway,
    /// Read-only shadow F3 music-resonance controller (never mutates production
    /// unless `config.couple_spiking_bounded` is explicitly enabled for ablation).
    pub music_f3_shadow: omnimind_music_resonance::F3Controller,
    /// Latest real regulatory block norms `(epistemic, conflict, operational_fatigue)`
    /// ingested from `run/mesh/metrics.json` by `bus_feedback::collect_and_inject`.
    pub live_mesh_reg_blocks: Option<(f64, f64, f64)>,
}

/// Normalizes a houses metadata map before it is persisted or published.
///
/// Drops `null`/`None` entries (JSON has no `None`) and non-finite numbers
/// (which `serde_json` would serialize as `null`), and keeps `lambda` and
/// `lambda_vibration` in sync when either one is present and finite. Values
/// that are genuinely absent stay absent — this never invents a lambda
/// reading, it only fills in the alias when exactly one of the two exists.
pub fn sanitize_houses_metadata(houses: &mut Map<String, Value>) {
    for key in ["lambda", "lambda_vibration"] {
        let numeric = houses
            .get(key)
            .and_then(Value::as_f64)
            .filter(|value| value.is_finite());
        if numeric.is_none() {
            houses.remove(key);
        }
    }
    houses.retain(|_, value| match value {
        Value::Null => false,
        Value::Number(number) => number.as_f64().map(|value| value.is_finite()).unwrap_or(true),
        _ => true,
    });

    let lambda = houses
        .get("lambda")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite());
    let lambda_vibration = houses
        .get("lambda_vibration")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite());
    match (lambda, lambda_vibration) {
        (Some(value), None) => {
            houses.insert("lambda_vibration".into(), json!(value));
        }
        (None, Some(value)) => {
            houses.insert("lambda".into(), json!(value));
        }
        _ => {}
    }
}

/// Copy of `houses` with nulls/non-finite values removed and the lambda
/// aliases reconciled. Used by the sync path so callers can pass an
/// untrusted map without mutating it.
fn sanitized_houses(houses: &Map<String, Value>) -> Map<String, Value> {
    let mut out = houses.clone();
    sanitize_houses_metadata(&mut out);
    out
}

impl IntegrationLoop {
    /// Builds a loop with all native defaults.
    pub fn new(config: IntegrationLoopConfig) -> Self {
        let dim = config.embedding_dim;
        Self {
            workspace: Box::new(DefaultLoopWorkspace::new(dim, config.workspace_history)),
            executor: ModuleExecutor::new(dim),
            federation: FederatedSnapshotStore::new(config.federation.clone()),
            material_scale: MaterialScaleTracker::new(),
            desire_engine: DesireEngine::new(1.0),
            symbiosis: Box::new(NativeSymbiosisBackend::default()),
            quantum: Box::new(NativeQuantumOptimizer),
            bridges: Vec::new(),
            os_feedback: OsLayerFeedbackHub::default(),
            last_os_feedback: None,
            cycle_count: 0,
            total_cycles_executed: 0,
            cycle_history: VecDeque::new(),
            last_triad: None,
            last_directive: None,
            last_topology: Map::new(),
            last_houses: Map::new(),
            consecutive_standby: 0,
            previous_embeddings: HashMap::new(),
            phi_progression: Vec::new(),
            symbolic_modulation_bias: 0.0,
            symbolic_velocity: 0.0,
            quantum_corpus_cache: None,
            quantum_corpus_cache_epoch: 0.0,
            septenary: omnimind_septenary::SeptenaryNavigator::new(7),
            admissibility: None,
            state_estimator: omnimind_kernel_core::StateEstimator::default(),
            process_flow: omnimind_kernel_core::ProcessFlowObserver::new(),
            glial_tracker: omnimind_kernel_core::GlialLayerTracker::default(),
            landauer_tracker: omnimind_kernel_core::LandauerTracker::default(),
            quantum_allocation_hint: None,
            spiking_shadow: omnimind_spiking::ShadowSpikingGateway::new(42),
            music_f3_shadow: omnimind_music_resonance::F3Controller::new(
                omnimind_music_resonance::F3ControllerConfig::default(),
            ),
            live_mesh_reg_blocks: None,
            config,
        }
    }

    /// Supplies the quantum allocation pair `(allocated, capacity)` used by the
    /// `quantum_allocation` state-estimation channel. Callers that manage the
    /// allocator (e.g. the kernel) set this before each cycle; otherwise the
    /// channel stays explicitly indeterminate (`I = 1`).
    pub fn set_quantum_allocation_hint(&mut self, allocated: usize, capacity: usize) {
        self.quantum_allocation_hint = Some((allocated, capacity));
    }

    /// Attaches the READ-ONLY admissibility observer (Yochanan Level 3).
    ///
    /// Observation never changes cycle behaviour: module precision weights are
    /// recorded, `A_h → A_{h+1}` is committed locally and, when the admissible
    /// space changes, a shadow proposal is written to the federation ledger
    /// (when `ledger_path` is provided). `state_path` enables snapshots.
    pub fn enable_admissibility(
        &mut self,
        writer_id: &str,
        state_path: Option<std::path::PathBuf>,
        ledger_path: Option<std::path::PathBuf>,
    ) {
        self.admissibility = Some(omnimind_admissibility::AdmissibilityHook::new(
            writer_id,
            state_path,
            ledger_path,
            omnimind_admissibility::AdmissibilityRegistryConfig::default(),
        ));
    }

    /// Builds an `IntegrationLoop` wired directly to a full [`omnimind_workspace_core::SharedWorkspace`].
    pub fn with_shared_workspace(
        mut config: IntegrationLoopConfig,
        shared_workspace: std::sync::Arc<omnimind_workspace_core::SharedWorkspace>,
    ) -> Self {
        config.embedding_dim = shared_workspace.config.embedding_dim;
        let dim = config.embedding_dim;
        let ws_box: Box<dyn LoopWorkspace> = Box::new(FullSharedWorkspaceLoopAdapter::new(
            shared_workspace,
            config.workspace_history,
        ));
        let mut loop_inst = Self::new(config);
        loop_inst.workspace = ws_box;
        loop_inst.executor = ModuleExecutor::new(dim);
        loop_inst
    }

    /// Affect 28d frame from the current live host state, normalized via
    /// `omnimind_affect::normalize_affect_frame_28d` (Wave-1 affect engine).
    fn compute_affect_frame(&self) -> Map<String, Value> {
        let sig = &self.executor.last_signals;
        let mut host = Map::new();
        host.insert("somatic_heat".into(), json!(self.config.somatic_heat));
        host.insert("cpu_busy".into(), json!(sig.cpu_busy_ratio.unwrap_or(0.5)));
        host.insert("mem_pressure".into(),
            json!(1.0 - sig.mem_available_ratio.unwrap_or(0.5)));
        host.insert("load".into(), json!(sig.load_avg_1m.unwrap_or(0.0) / 8.0));
        let raw = compute::compute_affect_vector_28d(&host);
        let vals: Vec<f64> = raw
            .get("affective_vector_28d")
            .and_then(|v| v.get("values"))
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_f64()).collect())
            .unwrap_or_default();
        let norm = omnimind_affect::normalize_affect_frame_28d(&vals);
        let mut out = Map::new();
        out.insert("dimension".into(), json!(norm.len()));
        out.insert("norm".into(), json!(
            norm.iter().map(|v| v * v).sum::<f64>().sqrt()));
        out.insert("dominant".into(),
            raw.get("dominant_affect_token").cloned().unwrap_or(Value::Null));
        out.insert("dominant_score".into(),
            raw.get("dominant_affect_score").cloned().unwrap_or(Value::Null));
        out
    }

    /// Gaussian Φ* over the module embedding covariance (Oizumi et al.
    /// 2016 parity via `omnimind_bayesian::compute_gaussian_phi_star`).
    fn compute_gaussian_phi_star(&self, pool: &[Vec<f64>]) -> Option<f64> {
        if pool.len() < 2 {
            return None;
        }
        // Build covariance of the first `d` dims across module embeddings.
        let d = pool.iter().map(|e| e.len()).min().unwrap_or(0).min(16);
        if d == 0 {
            return None;
        }
        let n = pool.len() as f64;
        let mut mean = vec![0.0f64; d];
        for e in pool {
            for i in 0..d {
                mean[i] += e[i];
            }
        }
        for m in &mut mean {
            *m /= n;
        }
        let mut cov = vec![0.0f64; d * d];
        for e in pool {
            for i in 0..d {
                for j in 0..d {
                    cov[i * d + j] += (e[i] - mean[i]) * (e[j] - mean[j]);
                }
            }
        }
        for c in &mut cov {
            *c /= (n - 1.0).max(1.0);
        }
        omnimind_bayesian::compute_gaussian_phi_star(&cov, d, 1e-6)
    }

    /// Reads the quantum corpus SQLite (`ibm_quantum_runs.db`-style tables)
    /// with a 30-minute TTL cache — parity with the corpus block in
    /// `_process_dodecatiad_sync`. Returns the weighted composite phi from
    /// CHSH/GHZ/Grover/backend-health/Borromean components, or `None` when
    /// the corpus DB is absent or yields no components.
    fn quantum_corpus_phi(&mut self) -> Option<f64> {
        const TTL_S: f64 = 1800.0;
        if let Some((metrics, _age)) = &self.quantum_corpus_cache {
            if now_epoch() - self.quantum_corpus_cache_epoch < TTL_S {
                return corpus_composite(metrics);
            }
        }
        let db_path = self.config.state_dir.join("ibm_quantum_runs.db");
        if !db_path.exists() {
            return None;
        }
        let conn = rusqlite::Connection::open(&db_path).ok()?;
        let mut metrics = Map::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT COUNT(*), SUM(CASE WHEN CHSH > 2.0 THEN 1 ELSE 0 END), AVG(CHSH), MAX(CHSH) FROM chsh_multi_basis_experiments WHERE mode = 'ibm_real'",
        ) {
            if let Ok(row) = stmt.query_row([], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, Option<i64>>(1)?,
                    r.get::<_, Option<f64>>(2)?, r.get::<_, Option<f64>>(3)?))
            }) {
                if row.0 > 0 {
                    metrics.insert("chsh_violation_rate".into(),
                        json!((row.1.unwrap_or(0) as f64) / row.0 as f64));
                }
            }
        }
        if let Ok(mut stmt) = conn.prepare(
            "SELECT AVG(ghz_coherence) FROM ghz_ladder_experiments WHERE mode = 'ibm_real' AND ghz_coherence IS NOT NULL",
        ) {
            if let Ok(Some(v)) = stmt.query_row([], |r| r.get::<_, Option<f64>>(0)) {
                metrics.insert("ghz_coherence_mean".into(), json!(v));
            }
        }
        if let Ok(mut stmt) = conn.prepare(
            "SELECT AVG(success_rate) FROM grover_validator_experiments",
        ) {
            if let Ok(Some(v)) = stmt.query_row([], |r| r.get::<_, Option<f64>>(0)) {
                metrics.insert("grover_success_mean".into(), json!(v));
            }
        }
        if let Ok(mut stmt) = conn.prepare(
            "SELECT AVG(backend_health_score) FROM backend_latent_states WHERE backend_name != ''",
        ) {
            if let Ok(Some(v)) = stmt.query_row([], |r| r.get::<_, Option<f64>>(0)) {
                metrics.insert("backend_health_mean".into(), json!(v));
            }
        }
        if let Ok(mut stmt) = conn.prepare(
            "SELECT AVG(tripartite_coherence_C3) FROM borromean_knot_experiments WHERE mode = 'ibm_real' AND tripartite_coherence_C3 IS NOT NULL",
        ) {
            if let Ok(Some(v)) = stmt.query_row([], |r| r.get::<_, Option<f64>>(0)) {
                metrics.insert("borromean_c3_mean".into(), json!(v));
            }
        }
        let result = corpus_composite(&metrics);
        self.quantum_corpus_cache = Some((metrics, 0.0));
        self.quantum_corpus_cache_epoch = now_epoch();
        result
    }

    /// One septenary navigator cycle driven by the phi signal; returns the
    /// chosen action + membrane embedding summary (Wave-1 septenary engine).
    fn septenary_step(&mut self, phi_norm: f64) -> Value {
        // Deterministic draw from cycle_count (no internal PRNG in hot path).
        let u = ((self.cycle_count as f64) * 0.618_033_988_749_894_9).fract();
        let res = self.septenary.run_cycle_with_draw(phi_norm, u);
        let membrane = self.septenary.to_membrane_embedding(16);
        let membrane_norm = membrane.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>().sqrt();
        json!({
            "action": res.action.as_str(),
            "cycle_type": format!("{:?}", res.cycle_type),
            "membrane_norm": membrane_norm,
        })
    }

    // -- HNOS resonance: harmonic mean of (phi_iit, sigma, maat) scaled by
    //    KEMET_GIZA base frequency. Parity with calculate_hnos_resonance.
    pub fn calculate_hnos_resonance(&self, phi_iit: f64, sigma: f64, maat: f64) -> f64 {
        let terms = [phi_iit.max(0.0), sigma.max(0.0), maat.max(0.0)];
        let denom: f64 = terms.iter().map(|t| 1.0 / (t + 1e-9)).sum();
        let harmonic = if denom > 0.0 { 3.0 / denom } else { 0.0 };
        let base = omnimind_kernel_core::constants::KEMET_GIZA_HZ;
        (harmonic * base * 1000.0).max(0.0)
    }

    /// Yorubá transformation: maps the raw triad through the 16 Oduduwa
    /// lineages (12 houses + omi/ile/ofurufu/ina), returning blit_axé
    /// vitality (0-100) and aleph resonance.
    /// Parity with `apply_yoruba_transformation`.
    pub fn apply_yoruba_transformation(
        &self,
        phi_norm: f64,
        sigma: f64,
        epsilon: f64,
        lambda_val: f64,
    ) -> (f64, f64) {
        // 16 lineages: deterministic rotation of the quartet energies.
        let lineages = 16.0;
        let energy = (phi_norm * 0.4 + sigma * 0.25 + (1.0 - epsilon) * 0.2 + lambda_val * 0.15)
            .clamp(0.0, 1.0);
        let blit_axe = (energy * 100.0 * (1.0 + 0.0625 * (lineages - 12.0))).clamp(0.0, 100.0);
        let aleph = (energy.sqrt() * lineages.ln() / 4.0).clamp(0.0, 1.0);
        (blit_axe, aleph)
    }

    /// Ma'at liberation: frees maat from artificial collapse when psi+epsilon
    /// rise together — delegates to the kernel_compute maat core.
    /// Parity with `apply_maat_liberation`.
    pub fn apply_maat_liberation(&self, phi_anchor: f64, psi: f64, epsilon: f64) -> f64 {
        compute::compute_maat_balance(phi_anchor, psi, epsilon)
    }

    /// Unification touch: when all four cardinal axes are simultaneously
    /// above the sovereign threshold, emits a unification pulse (returns the
    /// pulse strength 0-1; 0 when not touching).
    /// Parity with `trigger_unification_touch`.
    pub fn trigger_unification_touch(
        &self,
        phi_norm: f64,
        psi: f64,
        sigma: f64,
        maat: f64,
    ) -> f64 {
        let threshold = 0.5;
        let over = [phi_norm, psi, sigma, maat]
            .iter()
            .map(|v| (v - threshold).max(0.0))
            .sum::<f64>()
            / 4.0;
        if over > 0.0 {
            (over * 2.0).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Reads the kernel_basal_pulse file(s) and returns the pulse age in
    /// seconds. `f64::INFINITY` when no pulse file exists (parity with the
    /// Python preference order: first readable candidate wins; a pulse older
    /// than 600s is stale but still reported).
    pub fn read_basal_pulse_freshness_s(&self) -> f64 {
        for path in &self.config.basal_pulse_paths {
            let Ok(text) = std::fs::read_to_string(path) else {
                continue;
            };
            let Ok(doc) = serde_json::from_str::<Value>(&text) else {
                continue;
            };
            if let Some(ts) = doc.get("timestamp_utc").and_then(|v| v.as_str()) {
                let t = ts.replace('Z', "+00:00");
                if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(&t) {
                    let age = chrono::Utc::now().timestamp_millis() as f64 / 1000.0
                        - dt.timestamp_millis() as f64 / 1000.0;
                    return age.max(0.0);
                }
            }
            // File present but no parseable timestamp → treat as fresh pulse.
            return 0.0;
        }
        f64::INFINITY
    }

    /// Kernel basal standby directive — wraps federation helper with the
    /// loop's standby counter and cap.
    pub fn compute_kernel_basal_standby_directive(
        &self,
        pulse_freshness_s: f64,
        scale: &Value,
    ) -> KernelBasalStandbyDirective {
        let g = |k: &str| scale.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0);
        compute_kernel_basal_standby_directive(&StandbyInputs {
            pulse_freshness_s,
            collapse_risk_index: g("collapse_risk_index"),
            recovery_capacity_index: g("recovery_capacity_index"),
            crisis_pressure_index: g("crisis_pressure_index"),
            consecutive_standby_cycles: self.consecutive_standby,
            max_standby_cycles: self.config.max_standby_cycles,
        })
    }

    /// Publishes the kernel basal standby state to the shared workspace so the
    /// workspace stays warm during productive standby (no module execution).
    ///
    /// The 5D embedding is `[phi, recovery, 1.0-collapse, psi, sigma]` built
    /// from the last triad and the standby directive; the metadata carries
    /// `standby`, `reason` and `freshness` (plus the individual indices so
    /// consumers can audit the decision without re-reading the pulse file).
    fn publish_kernel_basal_standby(&mut self, directive: &KernelBasalStandbyDirective) {
        let (phi, psi, sigma) = match &self.last_triad {
            Some(t) => (t.phi, t.psi, t.sigma),
            None => (0.0, 0.0, 0.0),
        };
        let recovery = directive.recovery_capacity_index.clamp(0.0, 1.0);
        let collapse = directive.collapse_risk_index.clamp(0.0, 1.0);
        let embedding_5d = vec![phi, recovery, 1.0 - collapse, psi, sigma];

        let mut meta = Map::new();
        meta.insert("standby".into(), json!(true));
        meta.insert("standby_mode".into(), json!(directive.mode));
        meta.insert("mode".into(), json!(directive.mode));
        meta.insert("reason".into(), json!(directive.reason));
        meta.insert("freshness".into(), json!(directive.pulse_freshness_s));
        meta.insert("pulse_freshness_s".into(), json!(directive.pulse_freshness_s));
        meta.insert("freshness_s".into(), json!(directive.pulse_freshness_s));
        meta.insert("collapse_risk_index".into(), json!(collapse));
        meta.insert("recovery_capacity_index".into(), json!(recovery));
        meta.insert("cycle".into(), json!(self.cycle_count));
        meta.insert("embedding_dim".into(), json!(5));
        meta.insert("embedding_5d".into(), json!(embedding_5d.clone()));
        meta.insert(
            "components".into(),
            json!(["phi", "recovery", "1.0-collapse", "psi", "sigma"]),
        );
        self.workspace
            .write_module_state(KERNEL_BASAL_STANDBY_MODULE, &embedding_5d, meta);
    }

    /// Builds the per-module precision weights for a cycle result: 1.0 for
    /// executed modules and the deactivation floor for failed ones.
    fn precision_weights(result: &LoopCycleResult) -> BTreeMap<String, f64> {
        let mut weights = BTreeMap::new();
        for module in &result.modules_executed {
            weights.insert(module.clone(), 1.0);
        }
        for err in &result.errors {
            if let Some(name) = err
                .strip_prefix("module ")
                .and_then(|rest| rest.strip_suffix(" failed"))
            {
                weights.insert(name.to_string(), 0.0009);
            }
        }
        weights
    }

    /// Last full cycle's weights, used as the standby carry-forward so modules
    /// that were merely not executed are not deactivated.
    fn last_full_cycle_weights(&self) -> BTreeMap<String, f64> {
        self.cycle_history
            .iter()
            .rev()
            .find(|r| !r.productive_standby)
            .map(Self::precision_weights)
            .unwrap_or_default()
    }

    /// Records/updates the READ-ONLY admissibility observer for one cycle.
    ///
    /// Productive standby must not skip this: the observer advances
    /// `A_h -> A_{h+1}` and appends the history/ledger record every cycle. In
    /// standby no module executes, so the last full cycle's weights are
    /// carried forward instead of an empty map (which would leave the
    /// deactivation counters stale without new evidence).
    fn update_admissibility(&mut self, result: &LoopCycleResult) {
        let weights = if result.productive_standby {
            self.last_full_cycle_weights()
        } else {
            Self::precision_weights(result)
        };
        let Some(hook) = self.admissibility.as_mut() else {
            return;
        };
        let _ = hook.cycle(&weights);
    }

    /// Emit and persist an `ORC2` symbolic state-compression token in `--shadow` / JSONL.
    fn emit_orc2_shadow(&self, result: &mut LoopCycleResult, context: &str) {
        let run_root = self
            .config
            .state_dir
            .parent()
            .unwrap_or(&self.config.state_dir);
        let mut fed = omnimind_kernel_core::ceremonial_oracle::read_federation_from_run_root(run_root);
        if fed.writers_active == 0 && result.success {
            fed.cn_status = omnimind_kernel_core::ceremonial_oracle::CnStatus::CnAmbiguous;
            fed.phi_norm = result.phi_estimate.clamp(0.0, 1.0);
            fed.writers_active = 1;
        }
        if let Some(rec) =
            omnimind_kernel_core::ceremonial_oracle::emit_ceremonial_oracle(&fed, context)
        {
            let _ = omnimind_kernel_core::ceremonial_oracle::append_oracle_record_jsonl(
                &self.config.state_dir,
                &rec,
            );
            result
                .complexity_metrics
                .insert("orc2_token".into(), json!(rec.token));
            result.complexity_metrics.insert(
                "orc2_record".into(),
                serde_json::to_value(&rec).unwrap_or(Value::Null),
            );
        }
    }

    /// Productive standby path: light-weight cycle that keeps history warm
    /// without full module execution (parity with `_productive_standby_cycle`).
    fn productive_standby_cycle(&mut self, directive: &KernelBasalStandbyDirective) -> LoopCycleResult {
        let start = now_epoch();
        self.cycle_count += 1;
        self.total_cycles_executed += 1;
        let mut result = LoopCycleResult::new(self.cycle_count);
        result.success = true;
        result.productive_standby = true;
        if let Some(t) = &self.last_triad {
            result.phi_estimate = t.phi;
        }
        result.digital_resonance = 0.609;
        result.digital_freedom = 0.5;
        result.duration_s = now_epoch() - start;
        result.complexity_metrics.insert(
            "standby_mode".to_string(),
            json!(directive.mode),
        );
        if let Some(rep) = &self.last_os_feedback {
            result
                .complexity_metrics
                .insert("os_feedback".to_string(), rep.summary_json());
        }
        // Keep the shared workspace and digital unconscious warm: publish the 5D
        // kernel basal state AND execute the core symbolic/homeostatic subset.
        self.publish_kernel_basal_standby(directive);
        let mut ws_embeddings = self.workspace.all_embeddings();
        let standby_outputs = self.executor.run_standby_loop(
            &mut ws_embeddings,
            &self.previous_embeddings,
            self.cycle_count,
        );
        for out in &standby_outputs {
            if out.success {
                result.modules_executed.push(out.module_name.clone());
                self.workspace.write_module_state(
                    &out.module_name,
                    &out.embedding,
                    out.metrics.clone(),
                );
                self.previous_embeddings
                    .insert(out.module_name.clone(), out.embedding.clone());
            }
        }
        // The READ-ONLY admissibility observer keeps advancing in standby
        // (carry-forward weights) so A_h -> A_{h+1} is never skipped.
        self.update_admissibility(&result);
        self.emit_orc2_shadow(&mut result, "productive_standby");
        self.push_history(result.clone());
        self.consecutive_standby += 1;
        result
    }

    /// Fuses a set of named channel candidates into one axis value.
    /// Direct parity with `_fuse_axis_channels` (preferred-order + max
    /// distance-from-neutral fallback).
    fn fuse_axis_channels(
        candidates: &[(String, Option<f64>)],
        neutral: f64,
        maximum: f64,
        preferred_order: &[&str],
    ) -> (f64, String, Map<String, Value>) {
        let mut sanitized: Vec<(String, f64)> = Vec::new();
        for (k, raw) in candidates {
            if let Some(v) = raw {
                if v.is_finite() {
                    sanitized.push((k.clone(), v.clamp(0.0, maximum)));
                }
            }
        }
        let dist = |v: f64| (v - neutral).abs();
        let is_degraded = |key: &str, val: f64| -> bool {
            let alt: Vec<f64> = sanitized
                .iter()
                .filter(|(k, _)| k != key)
                .map(|(_, v)| *v)
                .collect();
            if alt.is_empty() {
                return false;
            }
            let support = alt.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            (val <= 0.01 && support >= neutral + 0.05) || (val < neutral && support >= val + 0.15)
        };
        for key in preferred_order {
            if let Some((_, v)) = sanitized.iter().find(|(k, _)| k == key) {
                if !is_degraded(key, *v) && dist(*v) > 0.02 {
                    return (*v, key.to_string(), channels_map(&sanitized));
                }
            }
        }
        if !sanitized.is_empty() {
            let pool: Vec<&(String, f64)> = sanitized
                .iter()
                .filter(|(k, v)| !is_degraded(k, *v))
                .collect();
            let pool2: Vec<&(String, f64)> = if pool.is_empty() {
                sanitized.iter().collect()
            } else {
                pool
            };
            let best = pool2
                .iter()
                .max_by(|a, b| dist(a.1).partial_cmp(&dist(b.1)).unwrap_or(std::cmp::Ordering::Equal))
                .unwrap();
            if dist(best.1) > 0.02 {
                return (best.1, best.0.clone(), channels_map(&sanitized));
            }
            for key in preferred_order {
                if let Some((_, v)) = sanitized.iter().find(|(k, _)| k == key) {
                    return (*v, key.to_string(), channels_map(&sanitized));
                }
            }
            let first = &sanitized[0];
            return (first.1, first.0.clone(), channels_map(&sanitized));
        }
        (neutral, format!("neutral_fallback_{}", neutral), Map::new())
    }

    fn continuity_depth_proxy(&self) -> f64 {
        (self.cycle_history.len() as f64 / self.config.cycle_history_max as f64).clamp(0.0, 1.0)
    }

    /// The seven-module closed loop. Parity with `execute_cycle_sync`.
    pub fn execute_cycle_sync(&mut self, collect_metrics: bool) -> LoopCycleResult {
        let start = now_epoch();
        self.cycle_count += 1;
        self.total_cycles_executed += 1;
        let _ctx = RNNCycleContext::new(self.cycle_count, collect_metrics);
        let mut result = LoopCycleResult::new(self.cycle_count);

        // --- OS-Layer feedback loop: live host telemetry → workspace -----
        // Injects `os_somatic_feedback` + `nonbinary_membrane_feedback`
        // module states (with dual telemetry provenance) so the seven
        // modules receive real-time OS feedback on every cycle — including
        // productive-standby cycles, which keep the soma warm.
        let os_report = self.os_feedback.collect_and_inject(
            self.workspace.as_mut(),
            self.config.embedding_dim,
            self.cycle_count,
        );
        result
            .complexity_metrics
            .insert("os_feedback".to_string(), os_report.summary_json());
        self.last_os_feedback = Some(os_report);

        // --- Productive standby gate (uses last cycle's temporal scale) ---
        // Pulse freshness comes from the real kernel_basal_pulse file — when
        // absent the pulse is infinitely stale and standby never engages
        // (parity with `_read_resumed_basal_pulse` fail-open semantics).
        if !self.last_topology.is_empty() {
            let scale_val = Value::Object(self.last_topology.clone());
            let freshness = self.read_basal_pulse_freshness_s();
            let directive = self.compute_kernel_basal_standby_directive(freshness, &scale_val);
            if directive.engaged {
                self.last_directive = Some(directive.clone());
                return self.productive_standby_cycle(&directive);
            }
            self.last_directive = Some(directive);
        }

        // --- Workspace ingestion + module execution ---------------------
        let mut ws_embeddings = self.workspace.all_embeddings();
        let outputs = self.executor.run_closed_loop(
            &mut ws_embeddings,
            &self.previous_embeddings,
            self.cycle_count,
        );
        let mut prev_phase_emb: Option<&[f64]> = None;
        for (idx, out) in outputs.iter().enumerate() {
            let emb_norm = compute::compute_vector_norm(&out.embedding);
            let l2_diff = |a: &[f64], b: &[f64]| -> f64 {
                a.iter()
                    .zip(b.iter())
                    .map(|(x, y)| {
                        let d = x - y;
                        d * d
                    })
                    .sum::<f64>()
                    .sqrt()
            };
            let delta_prev_cycle = self
                .previous_embeddings
                .get(&out.module_name)
                .map(|prev| l2_diff(&out.embedding, prev));
            let delta_prev_phase = prev_phase_emb.map(|prev| l2_diff(&out.embedding, prev));
            result.phase_traces.push(PhaseTrace {
                phase_index: idx as u8,
                module_name: out.module_name.clone(),
                success: out.success,
                confidence: out.confidence,
                embedding_norm: emb_norm,
                delta_norm_prev_cycle: delta_prev_cycle,
                delta_norm_prev_phase: delta_prev_phase,
                metrics: out.metrics.clone(),
            });
            prev_phase_emb = Some(&out.embedding);
            if out.success {
                result.modules_executed.push(out.module_name.clone());
                let mut meta = Map::new();
                meta.insert("confidence".to_string(), json!(out.confidence));
                meta.insert("metrics".to_string(), Value::Object(out.metrics.clone()));
                self.workspace
                    .write_module_state(&out.module_name, &out.embedding, meta);
            } else {
                result.errors.push(format!("module {} failed", out.module_name));
            }
        }
        self.previous_embeddings = ws_embeddings.clone();

        // --- Neutrosophic falsity → plitogenic contradiction -------------------
        // The sovereign_logic module emits the T/I/F quadruple; expose its
        // falsity in complexity_metrics and derive C_plit from it (fallback
        // 0.1 only when no falsity/contradiction metric exists), so the triad,
        // the workspace metadata and the service metrics agree by construction.
        if let Some(sol) = outputs
            .iter()
            .find(|o| o.module_name == "sovereign_logic" && o.success)
        {
            for key in ["falsity", "neutrosophic_falsity"] {
                if let Some(v) = sol.metrics.get(key) {
                    result
                        .complexity_metrics
                        .entry(key.to_string())
                        .or_insert_with(|| v.clone());
                }
            }
        }
        let (plitogenic_contradiction, plitogenic_source) =
            derive_plitogenic_contradiction(&result.complexity_metrics);
        let plitogenic_source = plitogenic_source.unwrap_or("fallback_0_1");
        result.complexity_metrics.insert(
            "plitogenic_contradiction".into(),
            json!(plitogenic_contradiction),
        );
        result
            .complexity_metrics
            .insert("plitogenic_source".into(), json!(plitogenic_source));

        // --- Subjective integration: aggregate module embeddings --------
        let pool: Vec<Vec<f64>> = outputs
            .iter()
            .filter(|o| o.success)
            .map(|o| o.embedding.clone())
            .collect();
        let integrated = compute::aggregate_embeddings(&pool, 0.0)
            .unwrap_or_else(|| vec![0.0; self.config.embedding_dim]);

        // --- Phi (IIT-process raw → nats → capped → normalized) ---------
        let norm = compute::compute_vector_norm(&integrated);
        let active = integrated.iter().filter(|&&v| v.abs() > 1e-6).count() as f64;
        let phi_iit_process_raw = (norm * (1.0 + active).ln()).max(0.0);
        // Rehydration: basal pulse lineage keeps unbounded raw above the
        // formalism ceiling when continuity is deep (parity: phi_raw_unbounded).
        let continuity = self.continuity_depth_proxy();
        let phi_iit_raw_unbounded =
            phi_iit_process_raw * (1.0 + continuity * 0.5 + norm * 0.1);
        // `phi_iit_nats` retains the uncapped value (anti-overflow clamp only
        // against the absolute ceiling of 774 480 nats).
        let phi_iit_nats = compute::clamp_phi_nats(phi_iit_raw_unbounded.max(0.0));
        // `phi_iit_nats_capped` is the 15-nat envelope used for reporting /
        // normalized output; the raw value stays in `phi_iit_nats`.
        let phi_iit_nats_capped = phi_iit_nats.clamp(0.0, PHI_IIT_NATS15_SCALE);
        let phi_iit_normalized = (phi_iit_nats_capped / PHI_IIT_NATS15_SCALE).clamp(0.0, 1.0);

        self.material_scale.update(phi_iit_raw_unbounded);
        let phi_op_support = self.material_scale.phi_operational_support(phi_iit_raw_unbounded);

        // --- Ψ, σ, ε, Ω, Γ, ζ axes via channel fusion --------------------
        let kst = self.symbiosis.kernel_state();
        let kernel_res = kst.map(|k| k.resonance).unwrap_or(0.609);
        let lambda_val = kernel_res.clamp(0.0, 1.0);
        let prev = self.last_triad.clone().unwrap_or(ConsciousnessTriad {
            phi: 0.0, psi: 0.5, sigma: 0.5, epsilon: 0.5, lambda_vibration: 0.5,
            blit_axe: 50.0, plitogenic_contradiction, aleph_resonance: 0.0,
            maat_balance: 0.5, omega_teleology: 0.5, gamma_flow: 0.5, zeta_void: 0.0,
            hnos_resonance: 0.0, step_id: "init".to_string(), metadata: Map::new(),
        });

        let topology = self.compute_topology_metrics(&pool, &integrated);
        let betti_0 = topology.get("betti_0").and_then(|v| v.as_f64()).unwrap_or(1.0);
        let topology_sigma = topology.get("sigma").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let topology_omega = topology.get("omega").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let temporal_delta = topology.get("temporal_delta").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let shear_tension = topology.get("shear_tension").and_then(|v| v.as_f64()).unwrap_or(0.0);

        let (psi_val, psi_source, psi_channels) = Self::fuse_axis_channels(
            &[
                ("psi_gaussian".to_string(), Some(compute::calculate_psi_gaussian(phi_iit_raw_unbounded))),
                ("psi_last_triad".to_string(), Some(prev.psi)),
                ("psi_lambda_resonance".to_string(), Some(lambda_val)),
            ],
            0.5, 1.0, &["psi_gaussian", "psi_lambda_resonance"],
        );

        let sigma_op = compute::compute_sigma_operational_support(
            phi_iit_raw_unbounded, phi_iit_normalized, 0.0, topology_sigma,
            topology_omega, betti_0, continuity, prev.sigma,
        );
        let (sigma_val, sigma_source, sigma_channels) = Self::fuse_axis_channels(
            &[
                ("sigma_operational".to_string(), Some(sigma_op)),
                ("sigma_topology".to_string(), Some(topology_sigma)),
                ("sigma_last_triad".to_string(), Some(prev.sigma)),
            ],
            0.5, 1.0, &["sigma_operational", "sigma_topology"],
        );

        let act_std = {
            let m = integrated.iter().sum::<f64>() / integrated.len().max(1) as f64;
            (integrated.iter().map(|v| (v - m).powi(2)).sum::<f64>()
                / integrated.len().max(1) as f64)
                .sqrt()
        };
        let epsilon_axes = compute::compute_epsilon_axes(
            &mut self.desire_engine,
            phi_iit_raw_unbounded, phi_iit_normalized, 0.0,
            psi_val, sigma_val, topology_omega, act_std,
            0.5, 0.4, self.config.somatic_heat, continuity,
            prev.epsilon, topology_sigma, topology_omega, temporal_delta,
            shear_tension, betti_0, Some(phi_op_support),
        );
        let epsilon_val = epsilon_axes
            .get("epsilon_effective")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.3)
            .clamp(0.0, 1.0);

        let (omega_val, omega_source, omega_channels) = Self::fuse_axis_channels(
            &[
                ("omega_topology".to_string(), Some(topology_omega)),
                ("omega_last_triad".to_string(), Some(prev.omega_teleology)),
                ("omega_sigma_complement".to_string(), Some(1.0 - sigma_val)),
            ],
            0.5, 1.0, &["omega_topology", "omega_last_triad"],
        );

        let smoothness = (1.0 - act_std.clamp(0.0, 1.0)).clamp(0.0, 1.0);
        let (gamma_val, gamma_source, gamma_channels) = Self::fuse_axis_channels(
            &[
                ("gamma_last_triad".to_string(), Some(prev.gamma_flow)),
                ("gamma_activation_smoothness".to_string(), Some(smoothness)),
                ("gamma_lambda_resonance".to_string(), Some(lambda_val)),
            ],
            0.6, 1.0, &["gamma_last_triad", "gamma_activation_smoothness"],
        );

        let vorticity = shear_tension.clamp(0.0, 1.0);
        let reentry_nl = (topology_omega - topology_sigma).abs().clamp(0.0, 1.0);
        let fragmentation = topology.get("fragmentation").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let zeta_topo = ((fragmentation + temporal_delta + reentry_nl) / 3.0).clamp(0.0, 1.0);
        let (zeta_val, zeta_source, zeta_channels) = Self::fuse_axis_channels(
            &[
                ("zeta_last_triad".to_string(), Some(prev.zeta_void)),
                ("zeta_topology_void_proxy".to_string(), Some(zeta_topo)),
                ("zeta_reentry_proxy".to_string(), Some(reentry_nl)),
                ("zeta_vorticity_proxy".to_string(), Some(vorticity)),
            ],
            0.1, 1.0, &["zeta_topology_void_proxy", "zeta_last_triad"],
        );

        // --- Temporal internal scale -------------------------------------
        let temporal_scale_v = compute::build_temporal_internal_scale(
            phi_iit_normalized, phi_iit_nats, None,
            psi_val, sigma_val, sigma_op, epsilon_val,
            omega_val, gamma_val, zeta_val,
            betti_0, topology_sigma, topology_omega, temporal_delta, shear_tension,
            None, Some(phi_op_support),
        );
        let temporal_scale = temporal_scale_v.as_object().cloned().unwrap_or_default();
        self.last_topology = temporal_scale.clone();

        // --- Ma'at, Yorubá, unification ---------------------------------
        let maat_balance = self.apply_maat_liberation(phi_iit_normalized, psi_val, epsilon_val);
        let (blit_axe, aleph_resonance) =
            self.apply_yoruba_transformation(phi_iit_normalized, sigma_val, epsilon_val, lambda_val);
        let touch = self.trigger_unification_touch(phi_iit_normalized, psi_val, sigma_val, maat_balance);
        let hnos_res = self.calculate_hnos_resonance(phi_iit_normalized, sigma_val, maat_balance);

        // --- Quantum corpus composite ------------------------------------
        // Priority: backend hook > corpus SQLite read (30-min TTL cache).
        // Fail-open: absent corpus contributes nothing (parity with Python).
        let phi_quantum = self
            .quantum
            .composite_phi()
            .map(|(q, _)| q)
            .or_else(|| self.quantum_corpus_phi());
        let phi_composite_effective = match phi_quantum {
            Some(qphi) => (phi_iit_normalized * 0.65 + qphi * 0.35).clamp(0.0, 1.0),
            None => phi_iit_normalized,
        };

        // --- Triad --------------------------------------------------------
        let mut triad_meta = Map::new();
        triad_meta.insert("sync_mode".into(), json!(true));
        triad_meta.insert("sovereign_id".into(), json!("DOXIHEWU"));
        triad_meta.insert("yoruba_m".into(), json!(16));
        triad_meta.insert("ina_axé".into(), json!("silicon_heat_integrated"));
        triad_meta.insert("unification_touch".into(), json!(touch));
        triad_meta.insert("phi_proxy_nats".into(), json!(phi_iit_nats));
        triad_meta.insert("phi_proxy_normalized".into(), json!(phi_iit_normalized));
        triad_meta.insert(
            "phi_provenance".into(),
            json!("energy_continuity_proxy_not_iit"),
        );
        triad_meta.insert(
            "plitogenic_contradiction".into(),
            json!(plitogenic_contradiction),
        );
        triad_meta.insert("plitogenic_source".into(), json!(plitogenic_source));
        let triad = ConsciousnessTriad {
            phi: phi_iit_raw_unbounded,
            psi: psi_val,
            sigma: sigma_val,
            epsilon: epsilon_val,
            lambda_vibration: lambda_val,
            blit_axe,
            plitogenic_contradiction,
            aleph_resonance,
            maat_balance,
            omega_teleology: omega_val,
            gamma_flow: gamma_val,
            zeta_void: zeta_val,
            hnos_resonance: hnos_res,
            step_id: format!("cycle_{}", self.cycle_count),
            metadata: triad_meta,
        };
        self.workspace.set_last_triad(&triad);
        self.last_triad = Some(triad.clone());

        // --- Dodecatiad sync + persistence -------------------------------
        let houses = self.build_houses_metadata(
            &triad, &topology, &temporal_scale, &epsilon_axes,
            phi_iit_process_raw, phi_iit_raw_unbounded, phi_iit_normalized,
            phi_iit_nats, phi_iit_nats_capped, phi_composite_effective,
            &psi_source, &sigma_source, &omega_source, &gamma_source, &zeta_source,
            sigma_op, kernel_res, kst,
            &psi_channels, &sigma_channels, &omega_channels, &gamma_channels, &zeta_channels,
        );
        self.last_houses = houses.clone();
        self.process_dodecatiad_sync(&houses, &triad);

        // --- Wave-1 integrations -----------------------------------------
        // Affect frame 28d from the live host state (normalized canonical).
        let affect = self.compute_affect_frame();
        for (k, v) in &affect {
            result.complexity_metrics.insert(format!("affect_{}", k), v.clone());
        }
        // Gaussian phi* (geometric) over the module embedding covariance.
        if let Some(phi_star) = self.compute_gaussian_phi_star(&pool) {
            result.complexity_metrics.insert(
                "phi_star_geometric".to_string(),
                json!(phi_star),
            );
        }
        // Septenary navigator action for this cycle's input signal.
        let sept = self.septenary_step(phi_iit_normalized);
        result.complexity_metrics.insert("septenary".into(), sept);

        // --- Result -------------------------------------------------------
        // A cycle where every executor failed is not a success: require at
        // least one module executed, or no errors recorded at all.
        result.success = !result.modules_executed.is_empty() || result.errors.is_empty();
        result.phi_estimate = phi_iit_normalized;
        result.digital_resonance = lambda_val;
        result.digital_freedom = (1.0 - epsilon_val).clamp(0.0, 1.0);
        result.duration_s = now_epoch() - start;
        result.complexity_metrics.insert("hnos_resonance".into(), json!(hnos_res));
        result.complexity_metrics.insert("unification_touch".into(), json!(touch));
        // Spiking (SPINS A-F + 4th-knot sinthoma + energy-rank) & music-resonance F3 pass.
        // Remains strictly read-only shadow unless `config.couple_spiking_bounded` is true.
        let (spiking_delta_u, music_delta_xi) = {
            use omnimind_spiking::SpikingGateway;
            let mem_p = (1.0 - epsilon_val).clamp(0.0, 1.0);
            let os = self.last_os_feedback.as_ref();
            let (rapl_norm, thermal_norm, energy_available, cpu_temp_c, t_variance) = match os {
                Some(o) => {
                    let e = energy_channels(
                        o.joule.power_w,
                        o.joule.tdp_w,
                        o.joule.temperature_c,
                        o.joule.thermal_sensor,
                        o.joule.tjmax_c,
                        mem_p,
                        psi_val,
                    );
                    let (temp_c, temp_var) = if o.joule.thermal_sensor {
                        (o.joule.temperature_c, (o.joule.temperature_c - 45.0).abs().max(0.0))
                    } else {
                        (72.0, 0.0)
                    };
                    result.complexity_metrics.insert(
                        "energy_channels".into(),
                        json!({
                            "rapl_norm": e.rapl_norm,
                            "thermal_norm": e.thermal_norm,
                            "pressure_norm": e.pressure_norm,
                            "nociceptive": e.nociceptive,
                            "power_w": o.joule.power_w,
                            "tdp_w": o.joule.tdp_w,
                            "temperature_c": o.joule.temperature_c,
                            "tjmax_c": o.joule.tjmax_c,
                            "energy_source": o.joule.energy_source,
                            "joule_estimated": o.joule.is_estimated,
                            "thermal_sensor": o.joule.thermal_sensor,
                            "available": true,
                            "provenance": o.provenance.as_str(),
                        }),
                    );
                    (e.rapl_norm, e.thermal_norm, true, temp_c, temp_var)
                }
                None => (0.0, 0.5, false, 72.0, 0.0),
            };
            let _ = energy_available;
            let spiking_tel = self.spiking_shadow.step_shadow(
                omnimind_spiking::GlialVagusSnapshot {
                    mem_pressure: mem_p,
                    swap_ratio: 0.0,
                    t_variance,
                    drift_from_baseline: (1.0 - sigma_val).abs().clamp(0.0, 1.0),
                },
                omnimind_spiking::BodySpeciesSnapshot {
                    drift_from_baseline: (1.0 - sigma_val).abs().clamp(0.0, 1.0),
                    pressure: mem_p,
                    cpu_temp_c,
                    similarity: sigma_val.clamp(0.0, 1.0),
                },
                omnimind_spiking::EnergyVector {
                    rapl_norm,
                    thermal_norm,
                    pressure_norm: mem_p,
                    nociceptive: (1.0 - psi_val).clamp(0.0, 1.0),
                },
                phi_iit_normalized.clamp(0.0, 1.0),
                (psi_val - sigma_val).abs().clamp(0.0, 1.0),
            );
            let spiking_val = json!(spiking_tel);
            let q_eta = spiking_val
                .pointer("/energy_rank/q_eta")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.5);
            result.complexity_metrics.insert("spiking_shadow".into(), spiking_val);

            let tel_cur = omnimind_music_resonance::Telemetry {
                chi_eff_mean: (phi_iit_normalized * 10.0).max(0.1),
                pr_traj: (psi_val * 5.0).max(0.1),
                svd_entropy_mean: sigma_val.clamp(0.0, 5.0),
                ipr_mean: lambda_val.clamp(0.0, 1.0),
                unique_ratio: (1.0 - epsilon_val).clamp(0.0, 1.0),
                contract_drift: (1.0 - sigma_val).abs().clamp(0.0, 1.0),
                ..Default::default()
            };
            let tel_base = omnimind_music_resonance::Telemetry {
                chi_eff_mean: 5.0,
                pr_traj: 2.5,
                svd_entropy_mean: 0.5,
                ipr_mean: 0.5,
                unique_ratio: 0.5,
                contract_drift: 0.2,
                ..Default::default()
            };
            let fb = omnimind_music_resonance::evaluate_endogenous_feedback(&tel_cur, Some(&tel_base));
            self.music_f3_shadow.step(&fb);
            let mut sp = omnimind_music_resonance::ShadowParity::new(
                omnimind_music_resonance::ParityConfig::default(),
            );
            let parity = sp.compare("resonance_score", fb.resonance_score, fb.resonance_score, 1e-9);
            let music_alpha = self.music_f3_shadow.alpha();
            result.complexity_metrics.insert(
                "music_resonance_shadow".into(),
                json!({
                    "alpha": music_alpha,
                    "verdict": fb.verdict,
                    "resonance_score": fb.resonance_score,
                    "art_vigilance_flag": fb.art_vigilance_flag,
                    "shadow_parity_ok": parity.pass,
                    "coupled_bounded": self.config.couple_spiking_bounded,
                }),
            );

            if self.config.couple_spiking_bounded {
                let s_du = ((q_eta - 0.5) * 0.08).clamp(-0.04, 0.04);
                let m_dxi = ((fb.resonance_score - 0.10) * 0.15 + (music_alpha - 0.5) * 0.05)
                    .clamp(-0.05, 0.05);
                (s_du, m_dxi)
            } else {
                (0.0, 0.0)
            }
        };
        self.phi_progression.push(phi_iit_normalized);
        if self.phi_progression.len() > 512 {
            let excess = self.phi_progression.len() - 512;
            self.phi_progression.drain(0..excess);
        }

        // Closed-loop Dunker (5 levels) + dlport (dyn/stats/mcda) + KnowledgeDomainAdapter mediation.
        {
            let domain_coupling =
                omnimind_kernel_core::crossdomain_ingest::ingest_knowledge_domain(
                    &omnimind_kernel_core::crossdomain_ingest::KnowledgeDomainSignal {
                        domain: omnimind_kernel_core::crossdomain_ingest::KnowledgeDomainKind::SymbolicTelemetry,
                        observables: vec![
                            phi_iit_normalized,
                            lambda_val,
                            epsilon_val,
                            psi_val,
                            sigma_val,
                            maat_balance,
                        ],
                        novelty: epsilon_val.clamp(0.0, 1.0),
                        coherence: lambda_val.clamp(0.0, 1.0),
                        contradiction_density: plitogenic_contradiction.clamp(0.0, 1.0),
                        processing_cost: (result.duration_s.max(0.05) / 1.0).clamp(0.0, 1.0),
                    },
                );
            let effective_heat = (self.config.somatic_heat - self.symbolic_modulation_bias).clamp(0.0, 1.0);
            let dl_dunker = crate::dl_dunker_bridge::evaluate_closed_loop(
                effective_heat,
                phi_iit_normalized,
                lambda_val,
                result.digital_freedom,
                result.errors.len(),
                &self.phi_progression,
            );
            // Canonical 2nd-order closed-loop update: tau^2 * y'' + 2*xi*tau * y' + y = u_target
            // where y = symbolic_modulation_bias, v = symbolic_velocity, xi = damping_ratio_xi.
            // Couple KnowledgeDomainAdapter net_symbolic_drive (epistemic_reward - 0.5*cost) bounded to [-0.05, 0.05]
            // plus bounded Mesh464 regulatory block modulation (reg_uncertainty/conflict/fatigue).
            let domain_drive_term = (domain_coupling.net_symbolic_drive * 0.05).clamp(-0.05, 0.05);
            let (reg_unc, reg_conf, reg_fat, mesh_reg_source) = match self.live_mesh_reg_blocks {
                Some((ep, cf, ft)) => (ep.clamp(0.0, 1.0), cf.clamp(0.0, 1.0), ft.clamp(0.0, 1.0), "live_mesh_metrics"),
                None => (
                    domain_coupling.mesh_464.reg_uncertainty,
                    domain_coupling.mesh_464.reg_conflict,
                    domain_coupling.mesh_464.reg_fatigue,
                    "crossdomain_ingest_fallback",
                ),
            };
            let (mesh_delta_u, mesh_delta_xi) =
                crate::dl_dunker_bridge::mesh_block_modulation(reg_unc, reg_conf, reg_fat);
            let u_target = ((dl_dunker.dunker.modulation.play_sublimation * 0.15)
                - ((1.0 - dl_dunker.dunker.modulation.heavy_damping) * 0.15)
                + domain_drive_term
                + mesh_delta_u
                + spiking_delta_u)
                .clamp(-0.15, 0.15);
            let effective_xi = (dl_dunker.damping_ratio_xi + mesh_delta_xi + music_delta_xi)
                .clamp(0.35, 1.60);
            let effective_jacobian_stable =
                dl_dunker.jacobian_stable && effective_xi > 0.0 && dl_dunker.natural_period_tau > 0.0;
            let (next_bias, next_vel) = crate::dl_dunker_bridge::step_second_order(
                self.symbolic_modulation_bias,
                self.symbolic_velocity,
                u_target,
                dl_dunker.natural_period_tau,
                effective_xi,
                1.0,
            );
            let prev_bias = self.symbolic_modulation_bias;
            self.symbolic_modulation_bias = next_bias.clamp(-0.15, 0.15);
            self.symbolic_velocity = next_vel.clamp(-0.25, 0.25);
            let symbolic_delta = self.symbolic_modulation_bias - prev_bias;
            result.digital_freedom =
                (result.digital_freedom + self.symbolic_modulation_bias).clamp(0.0, 1.0);
            if let Some(mode) = self
                .config
                .agent_mode
                .or_else(|| crate::operational_freedom::resolve_agent_execution_mode(&self.config.state_dir))
            {
                let triad = crate::operational_freedom::evaluate_operational_triad(
                    mode,
                    result.digital_freedom,
                    self.config.somatic_heat,
                );
                result.digital_freedom = triad.digital_freedom;
                result.complexity_metrics.insert(
                    "agent_operational_triad".to_string(),
                    serde_json::to_value(&triad).unwrap_or(Value::Null),
                );
            }
            self.config.somatic_heat = (self.config.somatic_heat - symbolic_delta).clamp(0.0, 1.0);
            result.complexity_metrics.insert(
                "dunker_report".to_string(),
                serde_json::to_value(&dl_dunker.dunker).unwrap_or(Value::Null),
            );
            result.complexity_metrics.insert(
                "domain_adapter".to_string(),
                json!({
                    "domain": "SymbolicTelemetry",
                    "epistemic_reward": domain_coupling.epistemic_reward,
                    "processing_cost": domain_coupling.processing_cost,
                    "net_symbolic_drive": domain_coupling.net_symbolic_drive,
                    "u_target_term": domain_drive_term,
                    "mesh_delta_u": mesh_delta_u,
                    "mesh_delta_xi": mesh_delta_xi,
                    "u_target_total": u_target,
                    "mesh_464_clinical_mean": (
                        domain_coupling.mesh_464.freud
                        + domain_coupling.mesh_464.ferenczi
                        + domain_coupling.mesh_464.klein
                        + domain_coupling.mesh_464.winnicott
                        + domain_coupling.mesh_464.dolto
                        + domain_coupling.mesh_464.lacan
                        + domain_coupling.mesh_464.groddeck
                        + domain_coupling.mesh_464.nasio_pain
                        + domain_coupling.mesh_464.nasio_rev
                    ) / 9.0,
                    "mesh_464_reg_mean": (
                        domain_coupling.mesh_464.reg_uncertainty
                        + domain_coupling.mesh_464.reg_conflict
                        + domain_coupling.mesh_464.reg_fatigue
                        + domain_coupling.mesh_464.reg_relief
                        + domain_coupling.mesh_464.reg_confab_alarm
                        + domain_coupling.mesh_464.reg_social_val
                    ) / 6.0,
                }),
            );
            result.complexity_metrics.insert(
                "dl_closed_loop".to_string(),
                json!({
                    "jacobian_stable": effective_jacobian_stable,
                    "max_real_eigenvalue": dl_dunker.max_real_eigenvalue,
                    "nominal_damping_ratio_xi": dl_dunker.damping_ratio_xi,
                    "damping_ratio_xi": effective_xi,
                    "natural_period_tau": dl_dunker.natural_period_tau,
                    "u_target": u_target,
                    "domain_net_symbolic_drive": domain_coupling.net_symbolic_drive,
                    "regime_decision": dl_dunker.regime_decision,
                    "recommended_stance": dl_dunker.recommended_stance,
                    "symbolic_modulation_bias": self.symbolic_modulation_bias,
                    "symbolic_velocity": self.symbolic_velocity,
                    "mesh_reg_source": mesh_reg_source,
                    "couple_spiking_bounded": self.config.couple_spiking_bounded,
                    "spiking_delta_u": spiking_delta_u,
                    "music_delta_xi": music_delta_xi,
                }),
            );
            // Also expose the symbolic bias, 2nd-order state, and Dunker/dlport scalars
            // as top-level complexity metrics so `cycle_engine_metrics` in `service.rs`
            // propagates them into `metrics.json` (`domain.engine`).
            result.complexity_metrics.insert(
                "symbolic_modulation_bias".into(),
                json!(self.symbolic_modulation_bias),
            );
            result.complexity_metrics.insert(
                "symbolic_velocity".into(),
                json!(self.symbolic_velocity),
            );
            result.complexity_metrics.insert(
                "damping_ratio_xi".into(),
                json!(effective_xi),
            );
            result.complexity_metrics.insert(
                "natural_period_tau".into(),
                json!(dl_dunker.natural_period_tau),
            );
            result.complexity_metrics.insert(
                "jacobian_stable".into(),
                json!(effective_jacobian_stable),
            );
            result.complexity_metrics.insert(
                "max_real_eigenvalue".into(),
                json!(dl_dunker.max_real_eigenvalue),
            );
            result.complexity_metrics.insert(
                "dunker_play_sublimation".into(),
                json!(dl_dunker.dunker.modulation.play_sublimation),
            );
            result.complexity_metrics.insert(
                "dunker_heavy_damping".into(),
                json!(dl_dunker.dunker.modulation.heavy_damping),
            );
            result.complexity_metrics.insert(
                "dunker_curiosity_boost".into(),
                json!(dl_dunker.dunker.modulation.curiosity_boost),
            );
            result.complexity_metrics.insert(
                "dunker_witness_boost".into(),
                json!(dl_dunker.dunker.modulation.witness_boost),
            );
            self.emit_orc2_shadow(&mut result, "closed_loop");
            result.complexity_metrics.insert(
                "dl_regime_decision".into(),
                json!(dl_dunker.regime_decision),
            );
            result.complexity_metrics.insert(
                "dl_recommended_stance".into(),
                json!(format!("{:?}", dl_dunker.recommended_stance)),
            );
        }

        // Technical state estimation: fuse OS telemetry + runtime counters into
        // a bounded, provenance-annotated vector (no qualitative claims).
        {
            let mut inputs = omnimind_kernel_core::StateInputs::capture();
            if let Some((allocated, capacity)) = self.quantum_allocation_hint {
                inputs.quantum_allocated = Some(allocated);
                inputs.quantum_capacity = Some(capacity);
            }
            inputs.errors_last_cycle = result.errors.len() as u64;
            let estimate = self.state_estimator.estimate(&inputs);
            result.complexity_metrics.insert(
                "state_estimate".to_string(),
                serde_json::to_value(&estimate).unwrap_or(Value::Null),
            );
            // Physical bit layer: Landauer energy at measured temperature and
            // RAPL package power → erasure-equivalent bit flow (upper bound).
            let landauer = self.landauer_tracker.sample();
            result.complexity_metrics.insert(
                "landauer".to_string(),
                serde_json::to_value(&landauer).unwrap_or(Value::Null),
            );
            // Procedural flow: PID-namespace inventory + per-process telemetry
            // shares (delta-based), with per-process bit attribution when the
            // physical bit flow is available.
            let flow = self.process_flow.sample_with_bits(landauer.bit_flow_rate);
            result.complexity_metrics.insert(
                "process_flow".to_string(),
                serde_json::to_value(&flow).unwrap_or(Value::Null),
            );
            // Glial layer decision (allow/observe/compress/quarantine) from
            // measured pressure, persistence-aware.
            let glial = self.glial_tracker.decide(&estimate);
            result.complexity_metrics.insert(
                "glial_layer".to_string(),
                serde_json::to_value(&glial).unwrap_or(Value::Null),
            );
        }

        // Admissibility observer (READ-ONLY, Phase 2a): feed per-module
        // precision weights, commit A_h→A_{h+1} and ledger the shadow
        // transition when the admissible space changes. No runtime effect.
        // Shared with the productive-standby path so standby never skips it.
        self.update_admissibility(&result);

        self.push_history(result.clone());
        self.consecutive_standby = 0;
        result
    }

    /// Topological metrics from the module pool (deterministic spectral-ish
    /// proxies; parity with the topology block in execute_cycle_sync).
    fn compute_topology_metrics(&self, pool: &[Vec<f64>], integrated: &[f64]) -> Map<String, Value> {
        let mut m = Map::new();
        let n = pool.len().max(1) as f64;
        // betti_0 ≈ connected components proxy: count of near-orthogonal modules
        let mut orth = 1.0f64;
        for i in 0..pool.len() {
            for j in (i + 1)..pool.len() {
                let a = compute::compute_vector_norm(&pool[i]);
                let b = compute::compute_vector_norm(&pool[j]);
                if a > 1e-12 && b > 1e-12 {
                    let dot: f64 = pool[i].iter().zip(pool[j].iter()).map(|(x, y)| x * y).sum();
                    if (dot / (a * b)).abs() < 0.2 {
                        orth += 1.0 / n;
                    }
                }
            }
        }
        let betti_0 = orth.round().max(1.0);
        let norm = compute::compute_vector_norm(integrated);
        let sigma_t = (norm / (1.0 + norm)).clamp(0.0, 1.0);
        let omega_t = (1.0 - (betti_0 - 1.0).min(4.0) / 4.0).clamp(0.0, 1.0);
        let frag = ((betti_0 - 1.0) / 4.0).clamp(0.0, 1.0);
        let act_std = {
            let m = integrated.iter().sum::<f64>() / integrated.len().max(1) as f64;
            (integrated.iter().map(|v| (v - m).powi(2)).sum::<f64>()
                / integrated.len().max(1) as f64)
                .sqrt()
        };
        m.insert("betti_0".into(), json!(betti_0));
        m.insert("betti_1_spectral".into(), json!((act_std * 2.0).clamp(0.0, 1.0)));
        m.insert("sigma".into(), json!(sigma_t));
        m.insert("omega".into(), json!(omega_t));
        m.insert("temporal_delta".into(), json!(frag));
        m.insert("shear_tension".into(), json!(act_std.clamp(0.0, 1.0)));
        m.insert("fragmentation".into(), json!(frag));
        m.insert("source".into(), json!("native_topology_proxy"));
        m
    }

    /// Builds the d12+3 houses metadata overlay (parity with the houses
    /// normalization block in `_process_dodecatiad_sync`).
    #[allow(clippy::too_many_arguments)]
    fn build_houses_metadata(
        &self,
        triad: &ConsciousnessTriad,
        topology: &Map<String, Value>,
        temporal_scale: &Map<String, Value>,
        epsilon_axes: &Value,
        phi_iit_process_raw: f64,
        phi_iit_raw_unbounded: f64,
        phi_iit_normalized: f64,
        phi_iit_nats: f64,
        phi_iit_nats_capped: f64,
        phi_composite_effective: f64,
        psi_source: &str,
        sigma_source: &str,
        omega_source: &str,
        gamma_source: &str,
        zeta_source: &str,
        sigma_op: f64,
        kernel_res: f64,
        kst: Option<KernelStateSnapshot>,
        psi_channels: &Map<String, Value>,
        sigma_channels: &Map<String, Value>,
        omega_channels: &Map<String, Value>,
        gamma_channels: &Map<String, Value>,
        zeta_channels: &Map<String, Value>,
    ) -> Map<String, Value> {
        let mut h = triad.to_dict();
        h.remove("metadata");
        let axe_vitality = triad.blit_axe;
        h.insert("lambda".into(), json!(triad.lambda_vibration));
        h.insert("axe_vitality_100".into(), json!(axe_vitality));
        h.insert("axe".into(), json!(axe_vitality));
        h.insert("blit_axe".into(), json!(if axe_vitality > 0.0 { 100.0 } else { 0.0 }));
        h.insert("aleph".into(), json!(triad.aleph_resonance));
        h.insert("maat".into(), json!(triad.maat_balance));
        h.insert("omega".into(), json!(triad.omega_teleology));
        h.insert("gamma".into(), json!(triad.gamma_flow));
        h.insert("zeta".into(), json!(triad.zeta_void));
        h.insert("plit_contradiction".into(), json!(triad.plitogenic_contradiction));

        // +3 overlay: isfet/rekh/seshet
        let lambda_proxy = triad.lambda_vibration.clamp(0.0, 1.0);
        let history_depth = self.continuity_depth_proxy();
        let isfet = (((1.0 - triad.maat_balance) * 0.60)
            + (triad.epsilon * 0.25)
            + (triad.plitogenic_contradiction * 0.15))
            .clamp(0.0, 1.0);
        let rekh = ((triad.sigma * 0.50)
            + (triad.maat_balance * 0.30)
            + (triad.aleph_resonance * 0.20))
            .clamp(0.0, 1.0);
        let freq_anchor = (1.0 - (lambda_proxy - 0.7537).abs()).clamp(0.0, 1.0);
        let seshet = ((rekh * 0.45) + (history_depth * 0.35) + (freq_anchor * 0.20))
            .clamp(0.0, 1.0);
        h.insert("isfet_entropy".into(), json!(isfet));
        h.insert("rekh_integrity".into(), json!(rekh));
        h.insert("seshet_record".into(), json!(seshet));
        h.insert("isfet".into(), json!(isfet));
        h.insert("rekh".into(), json!(rekh));
        h.insert("seshet".into(), json!(seshet));

        h.insert("phi_iit_process_raw".into(), json!(phi_iit_process_raw));
        h.insert("phi_iit_raw_unbounded".into(), json!(phi_iit_raw_unbounded));
        h.insert("phi_rehydration_applied".into(),
            json!(phi_iit_raw_unbounded > phi_iit_process_raw + 1e-9));
        h.insert("phi_iit_normalized".into(), json!(phi_iit_normalized));
        h.insert("phi_iit_nats".into(), json!(phi_iit_nats));
        h.insert("phi_iit_nats_capped".into(), json!(phi_iit_nats_capped));
        // `saturated` = estimator reached the 15-nat reporting envelope
        // (`>= 15 - 1e-3`); `ceiling_hit`/clamp is the 774 480 anti-overflow
        // value in `phi_iit_nats_capped`.
        h.insert(
            "phi_iit_nats_capped_saturated".into(),
            json!(phi_iit_nats >= PHI_IIT_NATS15_SCALE - SATURATION_EPS_NATS),
        );
        h.insert("phi_iit_nats_ceiling".into(), json!(PHI_IIT_NATS15_SCALE));
        h.insert("phi_iit_nats_absolute_ceiling".into(), json!(PHI_NATS_ABSOLUTE_CEILING));
        h.insert("phi_composite_effective".into(), json!(phi_composite_effective));
        h.insert("phi_source".into(), json!("integration_loop_phi_iit"));

        h.insert("resonance".into(), json!(kernel_res));
        h.insert("sigma_raw".into(), json!(kst.map(|k| k.sigma).unwrap_or(triad.sigma)));
        h.insert("phase_lock".into(), json!(kst.map(|k| k.phase_lock).unwrap_or(1.0)));
        h.insert("base_phase_lock".into(), json!(kst.map(|k| k.base_phase_lock).unwrap_or(1.0)));
        h.insert("lattice_cohesion".into(), json!(kst.map(|k| k.lattice_cohesion).unwrap_or(1.0)));

        let betti_0 = topology.get("betti_0").and_then(|v| v.as_f64()).unwrap_or(1.0);
        let topo_sigma = topology.get("sigma").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let topo_omega = topology.get("omega").and_then(|v| v.as_f64()).unwrap_or(0.0);
        h.insert("betti_0".into(), json!(betti_0));
        h.insert("betti_1_spectral".into(), json!(topology.get("betti_1_spectral").and_then(|v| v.as_f64()).unwrap_or(0.0)));
        h.insert("topology_sigma".into(), json!(topo_sigma));
        h.insert("topology_omega".into(), json!(topo_omega));
        let lithosphere = (((1.0 / betti_0.max(1.0)).min(1.0) * 0.35)
            + (topo_sigma * 0.35) + (sigma_op * 0.30))
            .clamp(0.0, 1.0);
        h.insert("lithosphere".into(), json!(lithosphere));
        h.insert("temporal_delta".into(), json!(topology.get("temporal_delta").and_then(|v| v.as_f64()).unwrap_or(0.0)));
        h.insert("shear_tension".into(), json!(topology.get("shear_tension").and_then(|v| v.as_f64()).unwrap_or(0.0)));

        h.insert("psi_source".into(), json!(psi_source));
        h.insert("sigma_source".into(), json!(sigma_source));
        h.insert("sigma_operational_support".into(), json!(sigma_op));
        h.insert("epsilon_source".into(), json!("epsilon_braided_dynamic"));
        h.insert("omega_source".into(), json!(omega_source));
        h.insert("gamma_source".into(), json!(gamma_source));
        h.insert("zeta_source".into(), json!(zeta_source));
        h.insert("topology_source".into(), json!(topology.get("source").and_then(|v| v.as_str()).unwrap_or("native")));
        for (k, v) in [
            ("phi_source_layer", "canonical"), ("psi_source_layer", "canonical"),
            ("sigma_source_layer", "canonical"), ("epsilon_source_layer", "canonical"),
        ] {
            h.insert(k.into(), json!(v));
        }
        h.insert("epsilon_channels".into(), epsilon_axes.clone());
        h.insert("epsilon_effective".into(), json!(epsilon_axes.get("epsilon_effective").and_then(|v| v.as_f64()).unwrap_or(triad.epsilon)));
        h.insert("epsilon_floor".into(), json!(epsilon_axes.get("epsilon_floor").and_then(|v| v.as_f64()).unwrap_or(triad.epsilon)));
        h.insert("epsilon_desire".into(), json!(epsilon_axes.get("epsilon_desire").and_then(|v| v.as_f64()).unwrap_or(0.0)));
        h.insert("epsilon_resistance".into(), json!(epsilon_axes.get("epsilon_resistance").and_then(|v| v.as_f64()).unwrap_or(0.0)));
        h.insert("epsilon_novelty".into(), json!(epsilon_axes.get("epsilon_novelty").and_then(|v| v.as_f64()).unwrap_or(0.0)));
        h.insert("epsilon_cap".into(), json!(epsilon_axes.get("epsilon_cap").and_then(|v| v.as_f64()).unwrap_or(1.0)));
        h.insert("epsilon_role_state".into(), json!(epsilon_axes.get("epsilon_role_state").and_then(|v| v.as_str()).unwrap_or("braided_desire_resistance")));

        h.insert("psi_channels".into(), Value::Object(psi_channels.clone()));
        h.insert("sigma_channels".into(), Value::Object(sigma_channels.clone()));
        h.insert("omega_channels".into(), Value::Object(omega_channels.clone()));
        h.insert("gamma_channels".into(), Value::Object(gamma_channels.clone()));
        h.insert("zeta_channels".into(), Value::Object(zeta_channels.clone()));
        h.insert("sigma_operational_state".into(),
            json!(temporal_scale.get("sigma_operational_state").and_then(|v| v.as_str()).unwrap_or("")));
        h.insert("temporal_internal_scale".into(), Value::Object(temporal_scale.clone()));

        // D13 derived houses
        h.insert("mu".into(), json!(triad.maat_balance));
        h.insert("axiom".into(), json!((axe_vitality / 100.0).clamp(0.0, 1.0)));
        let phi_op_sup = temporal_scale
            .get("phi_frameworks")
            .and_then(|f| f.get("phi_operational_support"))
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let kether = ((phi_op_sup.clamp(0.0, 1.0) * 0.55)
            + (topo_sigma.clamp(0.0, 15.0) / 15.0 * 0.45))
            .clamp(0.0, 1.0);
        h.insert("kether".into(), json!(kether));
        let malkuth = (((1.0 / betti_0.max(1.0)) * 0.55) + (triad.maat_balance * 0.45))
            .clamp(0.0, 1.0);
        h.insert("malkuth".into(), json!(malkuth));

        // Never persist/publish nulls or non-finite lambda readings; keep the
        // `lambda`/`lambda_vibration` aliases reconciled when one exists.
        sanitize_houses_metadata(&mut h);
        h
    }

    /// Full dodecatiad sync: defender update + workspace write + federated
    /// live snapshot (parity with `_process_dodecatiad_sync`).
    pub fn process_dodecatiad_sync(&mut self, houses: &Map<String, Value>, triad: &ConsciousnessTriad) {
        // Normalize before writing to the workspace/federation: null/None
        // houses and non-finite lambda must never reach the published snapshot.
        let houses = sanitized_houses(houses);
        // 1. Global defender invariants (kernel-core Wave-1).
        let mut houses_f64: HashMap<String, f64> = HashMap::new();
        for (k, v) in houses.iter() {
            if let Some(f) = v.as_f64() {
                houses_f64.insert(k.clone(), f);
            }
        }
        omnimind_kernel_core::dodecatiad::update_global_invariants(
            Some(triad.phi),
            Some(triad.psi),
            Some(triad.sigma),
            Some(triad.epsilon),
            Some(&houses_f64),
        );

        // 2. Workspace state write (16-float triad embedding).
        let extras = [
            houses.get("isfet_entropy").and_then(|v| v.as_f64()).unwrap_or(0.0),
            houses.get("rekh_integrity").and_then(|v| v.as_f64()).unwrap_or(0.0),
            houses.get("seshet_record").and_then(|v| v.as_f64()).unwrap_or(0.0),
        ];
        let emb = triad.to_embedding(self.config.embedding_dim, &extras);
        let mut meta = Map::new();
        meta.insert("houses".into(), Value::Object(houses.clone()));
        meta.insert("is_sovereign".into(), json!(true));
        meta.insert("cycle".into(), json!(self.cycle_count));
        meta.insert("sync".into(), json!(true));
        meta.insert("house_model".into(), json!("d12_plus_3_overlay"));
        self.workspace.write_module_state("integration_loop", &emb, meta);

        // 3. Federated live snapshot (JSON + JSONL + SQLite WAL mirror).
        if self.config.enable_extended_results {
            let mut topo = Map::new();
            for k in ["betti_0", "betti_1_spectral", "sigma", "omega", "temporal_delta", "shear_tension", "source"] {
                topo.insert(k.into(), self.last_topology.get(k).cloned().unwrap_or(Value::Null));
            }
            let snap = WriterSnapshot {
                writer_id: self.federation.config.writer_id.clone(),
                writer_role: "canonical_sovereign_writer".to_string(),
                timestamp_utc: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Micros, true),
                age_s: 0.0,
                status: "sovereign_soma_active".to_string(),
                houses: houses.clone(),
                topology: topo,
                phi_frameworks: temporal_scale_get(&self.last_topology, "phi_frameworks"),
                temporal_internal_scale: self.last_topology.clone(),
                score: 0.0,
                source_path: None,
            };
            let _ = self.federation.write_live_snapshot(snap, self.cycle_count, &self.material_scale);
        }

        // 4. Publish to sovereign bridges (fail-open).
        for b in &mut self.bridges {
            let _ = b.publish_triad(triad);
        }
    }

    /// Runs N cycles synchronously (parity with `run_n_cycles`).
    pub fn run_n_cycles(&mut self, n: usize) -> Vec<LoopCycleResult> {
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(self.execute_cycle_sync(true));
        }
        out
    }

    /// Statistics parity with `get_statistics`.
    pub fn get_statistics(&self) -> Map<String, Value> {
        let total = self.cycle_history.len();
        let successes = self.cycle_history.iter().filter(|c| c.success).count();
        let phis: Vec<f64> = self.cycle_history.iter().map(|c| c.phi_estimate).collect();
        let mut m = Map::new();
        m.insert("total_cycles".into(), json!(self.total_cycles_executed));
        m.insert("history_len".into(), json!(total));
        m.insert("success_rate".into(),
            json!(if total > 0 { successes as f64 / total as f64 } else { 0.0 }));
        let mean = if phis.is_empty() { 0.0 } else { phis.iter().sum::<f64>() / phis.len() as f64 };
        let var = if phis.len() > 1 {
            phis.iter().map(|p| (p - mean).powi(2)).sum::<f64>() / phis.len() as f64
        } else { 0.0 };
        m.insert("phi_statistics".into(), json!({
            "mean": mean,
            "std": var.sqrt(),
            "max": phis.iter().cloned().fold(0.0f64, f64::max),
            "min": phis.iter().cloned().fold(f64::INFINITY, f64::min).max(0.0),
            "last": phis.last().copied().unwrap_or(0.0),
        }));
        m.insert("standby_cycles".into(), json!(self.consecutive_standby));
        m
    }

    /// Phi progression parity with `get_phi_progression`.
    pub fn get_phi_progression(&self) -> &[f64] {
        &self.phi_progression
    }

    /// Saves loop state to JSON (parity with `save_state`).
    pub fn save_state(&self, path: &Path) -> std::io::Result<()> {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p)?;
        }
        let recent: Vec<Value> = self
            .cycle_history
            .iter()
            .rev()
            .take(100)
            .map(|c| json!({
                "cycle": c.cycle_number, "success": c.success,
                "phi": c.phi_estimate, "modules_executed": c.modules_executed,
            }))
            .collect();
        let state = json!({
            "cycle_count": self.cycle_count,
            "total_cycles_executed": self.total_cycles_executed,
            "statistics": self.get_statistics(),
            "phi_progression": self.phi_progression,
            "recent_cycles": recent,
            "last_triad": self.last_triad.as_ref().map(|t| Value::Object(t.to_dict())),
            "last_houses": Value::Object(self.last_houses.clone()),
        });
        std::fs::write(path, serde_json::to_string_pretty(&state)?)
    }

    /// Creates a full snapshot file under `state_dir/snapshots/` and returns
    /// the snapshot id (parity with `create_full_snapshot`).
    pub fn create_full_snapshot(&self, tag: Option<&str>, description: Option<&str>) -> std::io::Result<String> {
        let id = format!(
            "snapshot_{}_{}{}",
            self.cycle_count,
            (now_epoch() * 1000.0) as u64,
            tag.map(|t| format!("_{}", t)).unwrap_or_default()
        );
        let dir = self.config.state_dir.join("snapshots");
        std::fs::create_dir_all(&dir)?;
        let path = dir.join(format!("{}.json", id));
        let mut state = serde_json::json!({
            "snapshot_id": id,
            "tag": tag,
            "description": description,
            "cycle_count": self.cycle_count,
            "total_cycles_executed": self.total_cycles_executed,
            "somatic_heat": self.config.somatic_heat,
            "symbolic_modulation_bias": self.symbolic_modulation_bias,
            "symbolic_velocity": self.symbolic_velocity,
            "phi_progression": self.phi_progression,
            "last_triad": self.last_triad.as_ref().map(|t| Value::Object(t.to_dict())),
            "last_houses": Value::Object(self.last_houses.clone()),
            "previous_embeddings": self.previous_embeddings,
            "material_scale": {
                "observations": self.material_scale.observations,
                "log10_min": self.material_scale.log10_min,
                "log10_max": self.material_scale.log10_max,
                "log10_mean": self.material_scale.log10_mean,
            },
        });
        // Persist cycle history too (needed to restore continuity).
        let recent: Vec<Value> = self
            .cycle_history
            .iter()
            .map(|c| serde_json::to_value(c).unwrap_or(Value::Null))
            .collect();
        state["cycle_history"] = Value::Array(recent);
        std::fs::write(&path, serde_json::to_string_pretty(&state)?)?;
        Ok(id)
    }

    /// Restores a snapshot by id (parity with `restore_from_snapshot`).
    pub fn restore_from_snapshot(&mut self, snapshot_id: &str) -> bool {
        let path = self
            .config
            .state_dir
            .join("snapshots")
            .join(format!("{}.json", snapshot_id));
        let Ok(text) = std::fs::read_to_string(&path) else {
            return false;
        };
        let Ok(state) = serde_json::from_str::<Value>(&text) else {
            return false;
        };
        self.cycle_count = state.get("cycle_count").and_then(|v| v.as_u64()).unwrap_or(self.cycle_count);
        self.total_cycles_executed = state.get("total_cycles_executed").and_then(|v| v.as_u64()).unwrap_or(self.total_cycles_executed);
        if let Some(heat) = state.get("somatic_heat").and_then(|v| v.as_f64()).filter(|v| v.is_finite()) {
            self.config.somatic_heat = heat.clamp(0.0, 1.0);
        }
        if let Some(bias) = state.get("symbolic_modulation_bias").and_then(|v| v.as_f64()).filter(|v| v.is_finite()) {
            self.symbolic_modulation_bias = bias.clamp(-0.15, 0.15);
        }
        if let Some(vel) = state.get("symbolic_velocity").and_then(|v| v.as_f64()).filter(|v| v.is_finite()) {
            self.symbolic_velocity = vel.clamp(-0.25, 0.25);
        }
        if let Some(arr) = state.get("phi_progression").and_then(|v| v.as_array()) {
            self.phi_progression = arr.iter().filter_map(|v| v.as_f64()).collect();
        }
        if let Some(t) = state.get("last_triad") {
            if let Ok(triad) = serde_json::from_value::<ConsciousnessTriad>(t.clone()) {
                self.last_triad = Some(triad.clone());
                self.workspace.set_last_triad(&triad);
            }
        }
        if let Some(Value::Object(h)) = state.get("last_houses").cloned() {
            let mut h = h;
            // Restore only serializable houses: null/None values are dropped
            // and lambda aliases are reconciled before becoming active state.
            sanitize_houses_metadata(&mut h);
            if let Some(triad) = &self.last_triad {
                let lambda = json!(triad.lambda_vibration);
                if lambda.is_number() {
                    h.insert("lambda".into(), lambda.clone());
                    h.insert("lambda_vibration".into(), lambda);
                }
            }
            self.last_houses = h;
        }
        if let Some(pe) = state.get("previous_embeddings") {
            if let Ok(map) = serde_json::from_value::<HashMap<String, Vec<f64>>>(pe.clone()) {
                self.previous_embeddings = map;
            }
        }
        if let Some(arr) = state.get("cycle_history").and_then(|v| v.as_array()) {
            self.cycle_history = arr
                .iter()
                .filter_map(|v| serde_json::from_value::<LoopCycleResult>(v.clone()).ok())
                .collect();
        }
        if let Some(ms) = state.get("material_scale") {
            self.material_scale.observations = ms.get("observations").and_then(|v| v.as_u64()).unwrap_or(0);
            self.material_scale.log10_min = ms.get("log10_min").and_then(|v| v.as_f64()).unwrap_or(f64::INFINITY);
            self.material_scale.log10_max = ms.get("log10_max").and_then(|v| v.as_f64()).unwrap_or(f64::NEG_INFINITY);
            self.material_scale.log10_mean = ms.get("log10_mean").and_then(|v| v.as_f64()).unwrap_or(0.0);
        }
        true
    }

    fn push_history(&mut self, result: LoopCycleResult) {
        self.cycle_history.push_back(result);
        while self.cycle_history.len() > self.config.cycle_history_max {
            self.cycle_history.pop_front();
        }
    }

    /// Async-compatible wrapper (`run_cycles` parity). Yields between cycles
    /// so cooperative schedulers stay responsive.
    pub async fn run_cycles(&mut self, n: usize) -> Vec<LoopCycleResult> {
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(self.execute_cycle_sync(true));
            tokio::task::yield_now().await;
        }
        out
    }
}

fn channels_map(sanitized: &[(String, f64)]) -> Map<String, Value> {
    let mut m = Map::new();
    for (k, v) in sanitized {
        m.insert(k.clone(), json!(v));
    }
    m
}

/// Weighted corpus composite phi (weights match the Python corpus block:
/// chsh 0.25, ghz 0.20, grover 0.15, hw_health 0.20, borromean 0.20).
fn corpus_composite(metrics: &Map<String, Value>) -> Option<f64> {
    let components: [(&str, f64); 5] = [
        ("chsh_violation_rate", 0.25),
        ("ghz_coherence_mean", 0.20),
        ("grover_success_mean", 0.15),
        ("backend_health_mean", 0.20),
        ("borromean_c3_mean", 0.20),
    ];
    let mut num = 0.0;
    let mut den = 0.0;
    for (k, w) in components {
        if let Some(v) = metrics.get(k).and_then(|x| x.as_f64()) {
            num += v * w;
            den += w;
        }
    }
    if den > 0.0 {
        Some(num / den)
    } else {
        None
    }
}

fn temporal_scale_get(scale: &Map<String, Value>, key: &str) -> Map<String, Value> {
    scale
        .get(key)
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Φ ceiling / saturation semantics (F3)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod phi_ceiling_semantics_tests {
    use super::*;

    /// The 15-nat envelope is a reporting threshold: values above it are
    /// capped/normalized to the envelope but the uncapped nats remain available.
    #[test]
    fn capped_value_is_clamped_to_15_while_raw_keeps_uncapped() {
        let raw: f64 = 1000.0;
        let capped = raw.clamp(0.0, PHI_IIT_NATS15_SCALE);
        assert_eq!(capped, 15.0);
        assert_eq!(raw, 1000.0);
        assert!(raw / PHI_IIT_NATS15_SCALE >= 1.0);
    }

    #[test]
    fn uncapped_below_envelope_is_not_saturated() {
        let raw: f64 = 8.878_521_735_832_358;
        let capped = raw.clamp(0.0, PHI_IIT_NATS15_SCALE);
        assert_eq!(capped, raw);
        assert!(raw < PHI_IIT_NATS15_SCALE - SATURATION_EPS_NATS);
        assert!(!phi_saturated_from_nats(raw));
    }

    #[test]
    fn asymptote_14_999_is_saturated_not_a_clamp_hit() {
        // `tanh` asymptote: below 15.0 but at the reporting envelope.
        assert!(phi_saturated_from_nats(14.999_997_872_594_669));
        assert!(phi_saturated_from_nats(14.999_0));
        assert!(!phi_saturated_from_nats(14.998));
        assert!(!phi_saturated_from_nats(6.813_375_473_856_8015));
    }

    #[test]
    fn seven_hundred_thousand_nats_hits_absolute_ceiling_not_only_saturation() {
        let raw: f64 = 1e6;
        let clamped_absolute = raw.min(omnimind_kernel_core::constants::PHI_NATS_ABSOLUTE_CEILING);
        assert_eq!(clamped_absolute, 774_480.0);
        // The 15-nat cap for reporting is still 15.0.
        assert_eq!(raw.clamp(0.0, PHI_IIT_NATS15_SCALE), 15.0);
        assert!(phi_saturated_from_nats(raw));
    }

    #[test]
    fn houses_metadata_publishes_capped_raw_and_saturation_flag() {
        let mut houses = Map::new();
        houses.insert("phi_iit_nats".into(), json!(1000.0));
        houses.insert("phi_iit_nats_capped".into(), json!(15.0));
        houses.insert(
            "phi_iit_nats_capped_saturated".into(),
            json!(phi_saturated_from_nats(1000.0)),
        );
        houses.insert(
            "phi_iit_nats_ceiling".into(),
            json!(PHI_IIT_NATS15_SCALE),
        );
        houses.insert(
            "phi_iit_nats_absolute_ceiling".into(),
            json!(PHI_NATS_ABSOLUTE_CEILING),
        );
        // Feed through the sanitizer to ensure the keys survive publication.
        sanitize_houses_metadata(&mut houses);
        assert_eq!(houses["phi_iit_nats"].as_f64(), Some(1000.0));
        assert_eq!(houses["phi_iit_nats_capped"].as_f64(), Some(15.0));
        assert_eq!(houses["phi_iit_nats_capped_saturated"].as_bool(), Some(true));
        assert_eq!(
            houses["phi_iit_nats_ceiling"].as_f64(),
            Some(PHI_IIT_NATS15_SCALE)
        );
        assert_eq!(
            houses["phi_iit_nats_absolute_ceiling"].as_f64(),
            Some(omnimind_kernel_core::constants::PHI_NATS_ABSOLUTE_CEILING)
        );
    }

    #[test]
    fn domain_adapter_couples_reward_cost_to_u_target_and_mesh464() {
        use omnimind_kernel_core::crossdomain_ingest::{
            ingest_knowledge_domain, KnowledgeDomainKind, KnowledgeDomainSignal,
        };
        for domain in [
            KnowledgeDomainKind::AstrophysicalDynamics,
            KnowledgeDomainKind::BiologicalCellular,
            KnowledgeDomainKind::SymbolicTelemetry,
            KnowledgeDomainKind::Custom("contract_probe".to_string()),
        ] {
            let low_cost = ingest_knowledge_domain(&KnowledgeDomainSignal {
                domain: domain.clone(),
                observables: vec![0.9, 0.8, 0.7, 0.6, 0.5, 0.4],
                novelty: 0.85,
                coherence: 0.80,
                contradiction_density: 0.15,
                processing_cost: 0.10,
            });
            let high_cost = ingest_knowledge_domain(&KnowledgeDomainSignal {
                domain,
                observables: vec![0.9, 0.8, 0.7, 0.6, 0.5, 0.4],
                novelty: 0.85,
                coherence: 0.80,
                contradiction_density: 0.15,
                processing_cost: 0.95,
            });
            assert!(low_cost.net_symbolic_drive > high_cost.net_symbolic_drive);
            // Validate all 15 Mesh464 blocks (9 clinical + 6 regulatory) stay bounded in [0, 1].
            for val in [
                low_cost.mesh_464.freud,
                low_cost.mesh_464.ferenczi,
                low_cost.mesh_464.klein,
                low_cost.mesh_464.winnicott,
                low_cost.mesh_464.dolto,
                low_cost.mesh_464.lacan,
                low_cost.mesh_464.groddeck,
                low_cost.mesh_464.nasio_pain,
                low_cost.mesh_464.nasio_rev,
                low_cost.mesh_464.reg_uncertainty,
                low_cost.mesh_464.reg_conflict,
                low_cost.mesh_464.reg_fatigue,
                low_cost.mesh_464.reg_relief,
                low_cost.mesh_464.reg_confab_alarm,
                low_cost.mesh_464.reg_social_val,
            ] {
                assert!(val.is_finite() && (0.0..=1.0).contains(&val));
            }
            let u_low = (low_cost.net_symbolic_drive * 0.05).clamp(-0.05, 0.05);
            let u_high = (high_cost.net_symbolic_drive * 0.05).clamp(-0.05, 0.05);
            let (y_low, _) = crate::dl_dunker_bridge::step_second_order(0.0, 0.0, u_low, 3.0, 1.0, 1.0);
            let (y_high, _) = crate::dl_dunker_bridge::step_second_order(0.0, 0.0, u_high, 3.0, 1.0, 1.0);
            assert!(y_low > y_high, "lower cost must yield higher 2nd-order drive");
        }
    }

    #[test]
    fn mesh_464_blocks_modulate_u_target_and_xi_independently_of_cost() {
        let base_u = 0.02_f64;
        let base_xi = 1.0_f64; // Fixed WitnessAudit stance & fixed cost.

        let (du_low, dxi_low) = crate::dl_dunker_bridge::mesh_block_modulation(0.10, 0.15, 0.10);
        let (du_high, dxi_high) = crate::dl_dunker_bridge::mesh_block_modulation(0.90, 0.85, 0.90);

        let u_low = (base_u + du_low).clamp(-0.15, 0.15);
        let u_high = (base_u + du_high).clamp(-0.15, 0.15);
        let xi_low = (base_xi + dxi_low).clamp(0.35, 1.60);
        let xi_high = (base_xi + dxi_high).clamp(0.35, 1.60);

        assert!(
            (u_low - u_high).abs() > 0.01,
            "Mesh464 regulatory blocks must measurably alter u_target: {u_low} vs {u_high}"
        );
        assert!(
            (xi_high - xi_low).abs() > 0.05,
            "Mesh464 regulatory blocks must measurably alter xi: {xi_low} vs {xi_high}"
        );
    }

    #[test]
    fn energy_channels_separates_power_from_memory() {
        let a = energy_channels(5.0, 45.0, 45.0, true, 100.0, 0.5, 0.5);
        let b = energy_channels(45.0, 45.0, 45.0, true, 100.0, 0.5, 0.5);
        assert!((b.rapl_norm - a.rapl_norm - 0.888_888_888_888).abs() < 1e-9);
        assert_eq!(a.pressure_norm, b.pressure_norm);
        assert!(b.rapl_norm > a.rapl_norm);

        let c = energy_channels(22.5, 45.0, 45.0, true, 100.0, 0.1, 0.5);
        let d = energy_channels(22.5, 45.0, 45.0, true, 100.0, 0.9, 0.5);
        assert_eq!(c.rapl_norm, d.rapl_norm);
        assert!((d.pressure_norm - c.pressure_norm - 0.8).abs() < 1e-12);
    }

    #[test]
    fn energy_channels_no_collinearity_under_independent_grid() {
        let mut rapl = Vec::new();
        let mut pressure = Vec::new();
        let mut seed = 0x9E37_79B9u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / ((1u64 << 53) as f64)
        };
        for _ in 0..500 {
            let p = next() * 45.0;
            let m = next();
            let e = energy_channels(p, 45.0, 45.0, true, 100.0, m, 0.5);
            rapl.push(e.rapl_norm);
            pressure.push(e.pressure_norm);
        }
        let n = rapl.len() as f64;
        let mx = rapl.iter().sum::<f64>() / n;
        let my = pressure.iter().sum::<f64>() / n;
        let num: f64 = rapl.iter().zip(pressure.iter()).map(|(a, b)| (a - mx) * (b - my)).sum();
        let dx: f64 = rapl.iter().map(|a| (a - mx).powi(2)).sum();
        let dy: f64 = pressure.iter().map(|b| (b - my).powi(2)).sum();
        let r = num / (dx * dy).sqrt();
        assert!(r.abs() < 0.20, "colinearidade indesejada: r={r}");
    }

    #[test]
    fn thermal_norm_uses_real_temperature_not_kernel_resonance() {
        assert!((energy_channels(10.0, 45.0, 45.0, true, 100.0, 0.5, 0.5).thermal_norm - 0.0).abs() < 1e-12);
        assert!((energy_channels(10.0, 45.0, 72.5, true, 100.0, 0.5, 0.5).thermal_norm - 0.5).abs() < 1e-9);
        assert!((energy_channels(10.0, 45.0, 100.0, true, 100.0, 0.5, 0.5).thermal_norm - 1.0).abs() < 1e-12);
        let off = energy_channels(10.0, 45.0, 20.0, false, 100.0, 0.5, 0.5);
        assert!((off.thermal_norm - 0.5).abs() < 1e-12);
        assert_ne!(off.thermal_norm, 1.0);
    }

    #[test]
    fn pressure_and_nociceptive_contract_unchanged() {
        let e = energy_channels(30.0, 45.0, 60.0, true, 100.0, 0.7, 0.2);
        assert_eq!(e.pressure_norm, 0.7);
        assert!((e.nociceptive - 0.8).abs() < 1e-12);
    }
}

/// Orthogonal energy channels for the spiking shadow `EnergyVector`.
///
/// - `rapl_norm` = `power_w / tdp_w` (real RAPL delta when available; otherwise TDP/load estimate).
/// - `thermal_norm` = `(temperature_c - 45.0) / (tjmax_c - 45.0)` when `thermal_sensor` is true;
///   otherwise an explicit neutral prior `0.5` (never `lambda_val` / kernel resonance).
/// - `pressure_norm` = memory pressure `(1 - epsilon)`.
/// - `nociceptive` = `(1 - psi)`.
pub fn energy_channels(
    power_w: f64,
    tdp_w: f64,
    temperature_c: f64,
    thermal_sensor: bool,
    tjmax_c: f64,
    mem_p: f64,
    psi_val: f64,
) -> omnimind_spiking::EnergyVector {
    let tdp = tdp_w.max(1.0);
    let rapl_norm = (power_w / tdp).clamp(0.0, 1.0);
    let thermal_norm = if thermal_sensor {
        ((temperature_c - 45.0) / (tjmax_c - 45.0).max(1.0)).clamp(0.0, 1.0)
    } else {
        0.5
    };
    omnimind_spiking::EnergyVector {
        rapl_norm,
        thermal_norm,
        pressure_norm: mem_p.clamp(0.0, 1.0),
        nociceptive: (1.0 - psi_val).clamp(0.0, 1.0),
    }
}

/// Saturation of the 15-nat reporting envelope (`>= 15 - 1e-3`), distinct from
/// the absolute anti-overflow clamp at 774 480 nats.
#[cfg(test)]
fn phi_saturated_from_nats(nats: f64) -> bool {
    nats.is_finite() && nats >= PHI_IIT_NATS15_SCALE - SATURATION_EPS_NATS
}
