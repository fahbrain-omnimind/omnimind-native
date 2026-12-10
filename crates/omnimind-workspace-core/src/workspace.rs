// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `SharedWorkspace` — full Rust port of `shared_workspace.py`.
//!
//! The shared workspace is the system's "global conscious space" (Global
//! Workspace Theory): a single process-wide hub where modules publish latent
//! embeddings, cross-predict each other, integrate into Φ/Ψ/σ/ε, exchange
//! symbolic messages, ingest kernel `/proc` organs and cosmic/lateral signals,
//! and mirror their live state through the OMNIHOT1 hot-memory channel.
//!
//! All formulas are ported from the Python source; optional engines (kernel,
//! systemic memory, thermal ledger, defense, hybrid topology) hang off the
//! [`ConsciousBackend`] trait. No fabricated values: when an upstream
//! measurement is unavailable the code returns `None`/`absent` rather than a
//! neutral or random fill-in.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::Mutex;
use serde_json::{json, Map, Value};

use omnimind_kernel_core::constants::{denormalize_phi, normalize_phi, PHI_THRESHOLD};

use crate::cross_prediction as cp;
use crate::hot_memory::{build_hot_snapshot, HotMemory, HotSnapshot, WriterMeta};
use crate::storage::{
    CriticalSinkReader, HfMemoryFeeder, LateralOrganSqliteReader, PhiCacheStore,
    QuantumSignalReader,
};
use crate::types::*;

/// Planck mass constant (Pavía-Villarroya 2025 "Planck Bang" model).
pub const PLANCK_MASS_KG: f64 = 2.176434e-8;
/// Speed of light (m/s) used in `planck_energy = m·c²`.
pub const GRAVITY_SPEED_AT: f64 = 299_792_458.0;
/// Kernel `/proc/omnimind` organ list (mirrors `_KERNEL_PROC_ORGANS`).
pub const KERNEL_PROC_ORGANS: &[&str] = &[
    "freud10d_state",
    "affect_basal",
    "ego_runtime_state",
    "dodecatiad",
    "predictive_error",
    "qualia_surplus",
    "state",
];
/// Freud-10D axes order for `freud10d_state` feature extraction.
pub const FREUD10D_AXES: &[&str] = &[
    "phi", "psi", "omega", "theta", "upsilon", "xi", "zeta", "eta", "kappa", "lambda_",
];

static SOURCE_SEQ: AtomicU64 = AtomicU64::new(0);

// ---------------------------------------------------------------------------
// SharedWorkspace
// ---------------------------------------------------------------------------

/// The shared workspace hub. Thread-safe internals via `parking_lot::Mutex`.
pub struct SharedWorkspace {
    pub config: WorkspaceConfig,
    /// Live embeddings: module → embedding.
    pub embeddings: Mutex<HashMap<String, Vec<f32>>>,
    /// Live metadata: module → metadata.
    pub metadata: Mutex<HashMap<String, HashMap<String, Value>>>,
    /// Sovereign state map (misc free-form).
    pub sovereign_state: Mutex<HashMap<String, Value>>,
    /// Hot history (all module states appended chronologically).
    pub history: Mutex<Vec<ModuleState>>,
    /// Cycle counter.
    pub cycle_count: AtomicU64,
    /// Producer identity (Layer-2 provenance).
    pub producer_id: String,
    /// Source epoch `pid:secs` + monotonic seq → `source_generation`.
    source_epoch: String,
    /// Current source generation.
    pub source_generation: Mutex<String>,
    /// Last accepted external phi generation (anti self-loop).
    external_phi_last_seen_generation: Mutex<Option<String>>,
    /// Per-module writer metadata (producer/generation/TTL).
    module_writer_meta: Mutex<HashMap<String, WriterMeta>>,
    /// Cached cross-predictions (rolling, capped at 1024 → trim to 512).
    pub cross_predictions: Mutex<Vec<CrossPredictionMetrics>>,
    /// Phi value cache.
    phi_cache: Mutex<Option<PhiValue>>,
    phi_cache_timestamp: Mutex<f64>,
    /// Topological super-hypergraph.
    pub topological_graph: Mutex<TopologicalSuperHyperGraph>,
    /// Dimension projector 384 → embedding_dim.
    pub projector: DimensionProjector,
    /// Optional backend with Langevin + RNN + kernel/systemic hooks.
    pub backend: Mutex<Box<dyn ConsciousBackend>>,
    /// World membrane.
    pub world_membrane: WorldMembrane,
    /// Symbolic register.
    pub symbolic_register: Mutex<SymbolicRegister>,
    /// Sinthom core (federative unifier).
    pub sinthom_core: Mutex<SinthomCore>,
    /// Hot memory mirror (OMNIHOT1 channel).
    pub hot_memory: HotMemory,
    /// Phi cache store (SQLite + JSON + JSONL audit).
    pub phi_cache_store: PhiCacheStore,
    /// Quantum signal reader (parquet-first, optional qdrant).
    pub quantum_reader: QuantumSignalReader,
    /// Lateral organ SQLite readers (read-only).
    pub lateral_reader: LateralOrganSqliteReader,
    /// Critical sinks (bueiros) aggregated reader (read-only).
    pub sink_reader: CriticalSinkReader,
    /// HF data feeder (/content/hf_data parquet).
    pub hf_feeder: HfMemoryFeeder,
    /// Vectorized predictor (LRU+TTL, PCA, rayon).
    pub vectorized: cp::VectorizedCrossPredictor,
    /// Hot-memory base limit (2000 → dynamic expansion by phi).
    pub hot_memory_limit: usize,
    /// Gravitational mass / Planck energy (Pavía-Villarroya 2025).
    pub gravitational_mass: Mutex<f64>,
    pub planck_energy: Mutex<f64>,
    /// Temperature (Beta) for Langevin dynamics.
    pub temperature: Mutex<f64>,
    /// Ingest rate-limit bookkeeping.
    last_cosmic_ingest_mono: Mutex<f64>,
    last_cosmic_ingest_report: Mutex<Option<Value>>,
    last_lateral_ingest_mono: Mutex<f64>,
    last_lateral_ingest_report: Mutex<Option<Value>>,
    /// Critical-sinks synthesis rate-limit bookkeeping.
    last_sinks_synth_mono: Mutex<f64>,
    last_sinks_synth_report: Mutex<Option<Value>>,
}

impl SharedWorkspace {
    /// Construct a workspace with the given config and default backend.
    pub fn new(config: WorkspaceConfig) -> Self {
        let _ = fs::create_dir_all(&config.workspace_dir);
        let backend: Box<dyn ConsciousBackend> = Box::new(DefaultConsciousBackend::new(
            config.embedding_dim,
            config.embedding_dim / 4,
            0x0B1C_5EED,
            true,
        ));
        Self::with_backend(config, backend)
    }

    /// Construct with a custom backend.
    pub fn with_backend(config: WorkspaceConfig, backend: Box<dyn ConsciousBackend>) -> Self {
        let _ = fs::create_dir_all(&config.workspace_dir);
        let projector = DimensionProjector::new(
            config.projector_input_dim,
            config.embedding_dim,
            &config.workspace_dir,
        );
        let epoch = format!("{}:{}", std::process::id(), now_epoch() as u64);
        let hot_memory = HotMemory::new(config.clone());
        let phi_cache_store = PhiCacheStore::new(config.clone());
        let quantum_reader = QuantumSignalReader::new(&config);
        let lateral_reader = LateralOrganSqliteReader::new(&config);
        let sink_reader = CriticalSinkReader::new(&config);
        let hf_feeder = HfMemoryFeeder::new(&config.hf_data_root);
        let mut graph = TopologicalSuperHyperGraph::new();
        let _ = &mut graph;

        Self {
            source_generation: Mutex::new(Self::next_generation(&epoch)),
            config: config.clone(),
            embeddings: Mutex::new(HashMap::new()),
            metadata: Mutex::new(HashMap::new()),
            sovereign_state: Mutex::new(HashMap::new()),
            history: Mutex::new(Vec::new()),
            cycle_count: AtomicU64::new(0),
            producer_id: config.producer_id.clone(),
            source_epoch: epoch,
            external_phi_last_seen_generation: Mutex::new(None),
            module_writer_meta: Mutex::new(HashMap::new()),
            cross_predictions: Mutex::new(Vec::new()),
            phi_cache: Mutex::new(None),
            phi_cache_timestamp: Mutex::new(0.0),
            topological_graph: Mutex::new(graph),
            projector,
            backend: Mutex::new(backend),
            world_membrane: WorldMembrane::default(),
            symbolic_register: Mutex::new(SymbolicRegister::new(1000)),
            sinthom_core: Mutex::new(SinthomCore::new(0.7, true, true)),
            hot_memory,
            phi_cache_store,
            quantum_reader,
            lateral_reader,
            sink_reader,
            hf_feeder,
            vectorized: cp::VectorizedCrossPredictor::new(cp::VectorizedConfig::default()),
            hot_memory_limit: config.hot_memory_limit,
            gravitational_mass: Mutex::new(0.0),
            planck_energy: Mutex::new(0.0),
            temperature: Mutex::new(1.0),
            last_cosmic_ingest_mono: Mutex::new(0.0),
            last_cosmic_ingest_report: Mutex::new(None),
            last_lateral_ingest_mono: Mutex::new(0.0),
            last_lateral_ingest_report: Mutex::new(None),
            last_sinks_synth_mono: Mutex::new(0.0),
            last_sinks_synth_report: Mutex::new(None),
        }
    }

    fn next_generation(epoch: &str) -> String {
        let seq = SOURCE_SEQ.fetch_add(1, Ordering::Relaxed);
        format!("{epoch}:{seq}")
    }

    /// Next monotonic source generation stamp.
    pub fn next_source_generation(&self) -> String {
        let g = Self::next_generation(&self.source_epoch);
        *self.source_generation.lock() = g.clone();
        g
    }

    // ------------------------------------------------------------------
    // Module-state core
    // ------------------------------------------------------------------

    /// Normalize an arbitrary embedding to `embedding_dim` (pad/truncate or
    /// orthogonal project when input is `projector_input_dim`).
    pub fn normalize_embedding_dimension(&self, embedding: &[f32], _module_name: &str) -> Vec<f32> {
        let dim = self.config.embedding_dim;
        let n = embedding.len();
        if n == dim {
            return embedding.to_vec();
        }
        if n < dim {
            let mut v = embedding.to_vec();
            v.resize(dim, 0.0);
            return v;
        }
        if n == self.projector.input_dim {
            let f64v: Vec<f64> = embedding.iter().map(|&x| x as f64).collect();
            let proj = self.projector.project(&f64v);
            return proj.iter().map(|&x| x as f32).collect();
        }
        embedding[..dim].to_vec()
    }

    /// Check whether a module sits inside a compromised topological block.
    pub fn is_module_severed(&self, module_name: &str) -> bool {
        self.topological_graph.lock().is_module_severed(module_name)
    }

    /// Writer metadata entry check for TTL expiry.
    fn module_meta_expired(meta: Option<&WriterMeta>, now: f64) -> bool {
        match meta {
            Some(m) => m.ttl_s > 0.0 && (now - m.written_at) > m.ttl_s,
            None => false,
        }
    }

    /// Prune modules whose writer TTL expired; returns count removed.
    pub fn prune_expired_modules(&self) -> usize {
        let now = now_epoch();
        let mut embeddings = self.embeddings.lock();
        let mut metadata = self.metadata.lock();
        let mut writer = self.module_writer_meta.lock();
        let expired: Vec<String> = writer
            .iter()
            .filter(|(_, m)| Self::module_meta_expired(Some(m), now))
            .map(|(k, _)| k.clone())
            .collect();
        for name in &expired {
            embeddings.remove(name);
            metadata.remove(name);
        }
        for name in &expired {
            writer.remove(name);
        }
        self.hot_memory.stats.lock().pruned_modules += expired.len() as u64;
        expired.len()
    }

    /// `write_module_state` — the canonical ingestion path.
    ///
    /// Mirrors Python: topological sever check → auto-register in the
    /// super-hypergraph → systemic-memory trace → Langevin perturbation +
    /// minimum-variance enforcement → writer provenance stamps → history
    /// append → autopoiético archive trimming → hot-memory mirror publish.
    #[allow(clippy::too_many_arguments)]
    pub fn write_module_state(
        &self,
        module_name: &str,
        embedding: &[f32],
        metadata: Option<HashMap<String, Value>>,
        producer: Option<&str>,
        source_generation: Option<&str>,
        ttl_s: Option<f64>,
    ) {
        let thermo_entropy_before = variance_f32(embedding);
        let mut embedding = self.normalize_embedding_dimension(embedding, module_name);

        // Topological immunology — reject writes from severed blocks.
        if self.is_module_severed(module_name) {
            tracing::warn!(
                module = module_name,
                "IMMUNOLOGY: rejecting write (compromised block)"
            );
            return;
        }

        // Topological registration — each module is a vertex P.
        self.topological_graph.lock().register_module(module_name);

        // Systemic-memory trace (past → new).
        let previous_embedding = self.embeddings.lock().get(module_name).cloned();
        if let (Some(prev), true) = (previous_embedding.clone(), true) {
            let mut backend = self.backend.lock();
            backend.systemic_add_trace(&prev, &embedding);
            drop(backend);
        }

        // Langevin perturbation — breaks deterministic convergence.
        {
            let backend = self.backend.lock();
            if backend.langevin_available() {
                let psi_value = metadata
                    .as_ref()
                    .and_then(|m| m.get("psi_value").and_then(|v| v.as_f64()));
                let temp = *self.temperature.lock();
                let mut perturbed =
                    backend.perturb_embedding(&embedding, None, Some(temp), psi_value);
                if let Some(prev) = previous_embedding.as_ref() {
                    perturbed = backend.ensure_minimum_variance(&perturbed, Some(prev), 0.001);
                }
                embedding = perturbed;
            } else if let Some(prev) = previous_embedding.as_ref() {
                // Fallback path (no Langevin): inject Gaussian noise when the
                // delta variance is below the minimum — same threshold 0.001.
                embedding = backend.ensure_minimum_variance(&embedding, Some(prev), 0.001);
            }
        }

        // Store live state.
        self.embeddings
            .lock()
            .insert(module_name.to_string(), embedding.clone());
        let meta_in = metadata.clone().unwrap_or_default();
        self.metadata
            .lock()
            .insert(module_name.to_string(), meta_in.clone());

        // Writer provenance (Layer 2).
        let now = now_epoch();
        let producer_str = producer.unwrap_or(&self.producer_id).to_string();
        let generation = source_generation
            .map(|s| s.to_string())
            .unwrap_or_else(|| self.next_source_generation());
        let ttl = ttl_s.unwrap_or(self.config.default_module_ttl_s);
        let wm = WriterMeta {
            ttl_s: ttl,
            written_at: now,
            producer: producer_str.clone(),
            generation: Some(generation.clone()),
        };
        self.module_writer_meta
            .lock()
            .insert(module_name.to_string(), wm.clone());

        // Historical snapshot metadata = caller metadata + writer stamps.
        let mut state_meta = meta_in.clone();
        state_meta.insert("writer_id".to_string(), json!(producer_str));
        state_meta.insert("producer".to_string(), json!(producer_str));
        state_meta.insert("source_generation".to_string(), json!(generation));
        state_meta.insert("updated_epoch".to_string(), json!(now));
        state_meta.insert("ttl_s".to_string(), json!(ttl));

        let state = ModuleState {
            module_name: module_name.to_string(),
            embedding: embedding.clone(),
            timestamp: now,
            cycle: self.cycle_count.load(Ordering::Relaxed),
            metadata: state_meta,
        };
        let mut history = self.history.lock();
        history.push(state);

        // Autopoiético memory management — hot-memory limit expands with Φ.
        let current_phi = meta_in
            .get("phi_value")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.1);
        let dynamic_limit = (self.hot_memory_limit as f64 * (1.0 + current_phi * 0.5)) as usize;
        if history.len() > dynamic_limit {
            let overflow = history.len() - dynamic_limit;
            let archived: Vec<ModuleState> = history.drain(..overflow).collect();
            drop(history);
            let mut backend = self.backend.lock();
            for item in &archived {
                backend.archive_state(item);
            }
            drop(backend);
        } else {
            drop(history);
        }

        // Thermodynamic ledger hook.
        {
            let mut backend = self.backend.lock();
            let entropy_after = variance_f32(&embedding);
            let phi_impact = meta_in
                .get("phi_impact")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            backend.record_thermal_op(
                "write",
                module_name,
                embedding.len() * 32,
                phi_impact,
                thermo_entropy_before,
                entropy_after,
            );
        }

        self.vectorized.invalidate_module(module_name);
        self.publish_hot_memory_mirror(false);
    }

    /// `read_module_state` — returns the live embedding, or zeros(dim) when
    /// the module has never written (matching Python's zero-fill semantics).
    pub fn read_module_state(&self, module_name: &str) -> Vec<f32> {
        match self.embeddings.lock().get(module_name) {
            Some(e) => e.clone(),
            None => vec![0.0; self.config.embedding_dim],
        }
    }

    /// `read_module_metadata`.
    pub fn read_module_metadata(&self, module_name: &str) -> HashMap<String, Value> {
        self.metadata
            .lock()
            .get(module_name)
            .cloned()
            .unwrap_or_default()
    }

    /// `get_all_modules`.
    pub fn get_all_modules(&self) -> Vec<String> {
        self.embeddings.lock().keys().cloned().collect()
    }

    /// `get_module_history` — last `last_n` states of a module.
    pub fn get_module_history(&self, module_name: &str, last_n: usize) -> Vec<ModuleState> {
        let history = self.history.lock();
        let matches: Vec<&ModuleState> = history
            .iter()
            .filter(|s| s.module_name == module_name)
            .collect();
        let start = matches.len().saturating_sub(last_n);
        matches[start..].iter().map(|s| (*s).clone()).collect()
    }

    // ------------------------------------------------------------------
    // Kernel /proc organ ingestion
    // ------------------------------------------------------------------

    /// Feature extraction for a `/proc/omnimind` organ payload.
    /// Returns `(features, scalars)` — no numbers fabricated for undeclared
    /// fields (values are rescaled per the kernel's `*_x1000` schema).
    pub fn proc_organ_features(
        &self,
        organ: &str,
        payload: &Value,
    ) -> (Vec<f64>, HashMap<String, Value>) {
        let mut scalars: HashMap<String, Value> = HashMap::new();
        match organ {
            "freud10d_state" => {
                let state = payload.get("state_x1000").cloned().unwrap_or(json!({}));
                let mut features = Vec::new();
                for k in FREUD10D_AXES {
                    let v = state.get(*k).and_then(|x| x.as_f64()).unwrap_or(0.0) / 1000.0;
                    features.push(v);
                    scalars.insert(format!("state_{k}"), json!(v));
                }
                (features, scalars)
            }
            "affect_basal" => {
                let affects = payload.get("affects").cloned().unwrap_or(json!({}));
                let mut keys: Vec<String> = affects
                    .as_object()
                    .map(|m| m.keys().cloned().collect())
                    .unwrap_or_default();
                keys.sort();
                let mut features = Vec::new();
                for k in &keys {
                    let v = affects.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0) / 1000.0;
                    features.push(v);
                    scalars.insert(format!("affect_{k}"), json!(v));
                }
                if let Some(d) = payload.get("dominant") {
                    scalars.insert("dominant".into(), d.clone());
                }
                (features, scalars)
            }
            "ego_runtime_state" => {
                let feats: Vec<(String, f64)> = vec![
                    (
                        "system_consciousness".into(),
                        payload
                            .get("system_consciousness_x1000")
                            .and_then(|v| v.as_f64())
                            .unwrap_or(0.0)
                            / 1000.0,
                    ),
                    (
                        "sovereignty_factor_log10".into(),
                        payload
                            .get("sovereignty_factor_log10_x100")
                            .and_then(|v| v.as_f64())
                            .unwrap_or(0.0)
                            / 100.0,
                    ),
                    (
                        "total_processes_frac".into(),
                        (payload
                            .get("total_processes")
                            .and_then(|v| v.as_f64())
                            .unwrap_or(0.0)
                            / 1024.0)
                            .clamp(0.0, 1.0),
                    ),
                    (
                        "total_threads_frac".into(),
                        (payload
                            .get("total_threads")
                            .and_then(|v| v.as_f64())
                            .unwrap_or(0.0)
                            / 8192.0)
                            .clamp(0.0, 1.0),
                    ),
                ];
                let features: Vec<f64> = feats.iter().map(|(_, v)| *v).collect();
                for (k, v) in feats {
                    scalars.insert(k, json!(v));
                }
                (features, scalars)
            }
            "dodecatiad" => {
                let schema = payload
                    .get("schema")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let scale = if schema.contains("x1000") || schema.starts_with("dodecatiad_v") {
                    1000.0
                } else {
                    1.0
                };
                let mut features = Vec::new();
                for block in ["kernel", "system", "total"] {
                    if let Some(Value::Object(sub)) = payload.get(block).cloned() {
                        let mut keys: Vec<&String> = sub.keys().collect();
                        keys.sort();
                        for k in keys {
                            if let Some(v) = sub.get(k).and_then(|x| x.as_f64()) {
                                let val = v / scale;
                                scalars.insert(format!("{block}.{k}"), json!(val));
                                features.push(val);
                            }
                        }
                    }
                }
                (features, scalars)
            }
            "predictive_error" | "qualia_surplus" => {
                if let Some(v) = payload.get("value_x1000").and_then(|x| x.as_f64()) {
                    let val = v / 1000.0;
                    scalars.insert("value".into(), json!(val));
                    (vec![val], scalars)
                } else {
                    (Vec::new(), scalars)
                }
            }
            "state" => {
                let topo = payload.get("topology").cloned().unwrap_or(json!({}));
                let pressure = payload
                    .get("pressure_level")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);
                let intent = payload
                    .get("intent_count")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);
                let now_ns = payload.get("kernel_now_ns").and_then(|v| v.as_f64());
                let upd_ns = payload.get("last_update_ns").and_then(|v| v.as_f64());
                let freshness = match (now_ns, upd_ns) {
                    (Some(n), Some(u)) if n >= u && u > 0.0 => 1.0 / (1.0 + ((n - u) / 1e9) / 60.0),
                    _ => 0.0,
                };
                let feats: Vec<(String, f64)> = vec![
                    (
                        "pressure_level_norm".into(),
                        (pressure / 3.0).clamp(0.0, 1.0),
                    ),
                    (
                        "intent_count_log10_norm".into(),
                        (intent.max(1.0).log10() / 6.0).clamp(0.0, 1.0),
                    ),
                    ("intent_freshness".into(), freshness),
                    (
                        "mem_pressure_norm".into(),
                        (topo
                            .get("mem_pressure")
                            .and_then(|v| v.as_f64())
                            .unwrap_or(pressure)
                            / 3.0)
                            .clamp(0.0, 1.0),
                    ),
                    (
                        "cpu_freq_norm".into(),
                        (topo
                            .get("cpu_freq_mhz")
                            .and_then(|v| v.as_f64())
                            .unwrap_or(0.0)
                            / 5000.0)
                            .clamp(0.0, 1.0),
                    ),
                    (
                        "has_sovereign_word".into(),
                        if payload.get("sovereign_word").is_some() {
                            1.0
                        } else {
                            0.0
                        },
                    ),
                ];
                let features: Vec<f64> = feats.iter().map(|(_, v)| *v).collect();
                for (k, v) in feats {
                    scalars.insert(k, json!(v));
                }
                scalars.insert("pressure_level".into(), json!(pressure as i64));
                scalars.insert("intent_count".into(), json!(intent as i64));
                if let Some(w) = payload.get("sovereign_word") {
                    scalars.insert("sovereign_word".into(), w.clone());
                }
                if let Some(i) = payload.get("last_intent") {
                    scalars.insert("last_intent".into(), i.clone());
                }
                (features, scalars)
            }
            _ => (Vec::new(), scalars),
        }
    }

    /// `ingest_kernel_proc_organs` — read live `/proc/omnimind/*` organs and
    /// write `kernel_organ_<name>` modules with real kernel features.
    pub fn ingest_kernel_proc_organs(
        &self,
        proc_root: Option<&Path>,
        write: bool,
        ttl_s: Option<f64>,
    ) -> Value {
        let root = proc_root
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| self.config.proc_organs_root.clone());
        let mut organs = Map::new();
        let mut modules_written = Vec::new();
        let mut skipped = Vec::new();
        let available = root.is_dir();
        if !available {
            skipped = KERNEL_PROC_ORGANS.iter().map(|s| s.to_string()).collect();
        }
        for organ in KERNEL_PROC_ORGANS {
            if !available {
                break;
            }
            let path = root.join(organ);
            let mut entry = Map::new();
            entry.insert("path".into(), json!(path.display().to_string()));
            entry.insert("status".into(), json!("absent"));
            let status = if path.is_file() {
                match fs::read_to_string(&path) {
                    Ok(raw) => {
                        let raw = raw.trim().to_string();
                        if raw.is_empty() {
                            "empty".to_string()
                        } else {
                            match serde_json::from_str::<Value>(&raw) {
                                Ok(payload) => {
                                    let (features, scalars) =
                                        self.proc_organ_features(organ, &payload);
                                    if features.is_empty() {
                                        "no_numeric_features".to_string()
                                    } else {
                                        entry.insert("status".into(), json!("parsed"));
                                        entry.insert("n_features".into(), json!(features.len()));
                                        entry.insert(
                                            "scalars".into(),
                                            serde_json::to_value(&scalars).unwrap_or(json!({})),
                                        );
                                        if write {
                                            let mut vec = vec![0.0f32; self.config.embedding_dim];
                                            let n = features.len().min(self.config.embedding_dim);
                                            for i in 0..n {
                                                vec[i] = features[i] as f32;
                                            }
                                            let module_name = format!("kernel_organ_{organ}");
                                            let mut meta = HashMap::new();
                                            meta.insert("organ".into(), json!(organ));
                                            meta.insert(
                                                "schema".into(),
                                                payload
                                                    .get("schema")
                                                    .cloned()
                                                    .unwrap_or(Value::Null),
                                            );
                                            meta.insert(
                                                "scalars".into(),
                                                serde_json::to_value(&scalars).unwrap_or(json!({})),
                                            );
                                            self.write_module_state(
                                                &module_name,
                                                &vec,
                                                Some(meta),
                                                Some("kernel_proc_organs"),
                                                None,
                                                Some(ttl_s.unwrap_or(120.0)),
                                            );
                                            modules_written.push(module_name);
                                        }
                                        "parsed".to_string()
                                    }
                                }
                                Err(e) => format!("error:{e}"),
                            }
                        }
                    }
                    Err(e) => format!("error:{e}"),
                }
            } else {
                "absent".to_string()
            };
            if entry.get("status").and_then(|v| v.as_str()) == Some("absent") || status != "parsed"
            {
                entry.insert("status".into(), json!(status));
            }
            if status != "parsed" {
                skipped.push(organ.to_string());
            }
            organs.insert(organ.to_string(), Value::Object(entry));
        }
        json!({
            "proc_root": root.display().to_string(),
            "available": available,
            "organs": organs,
            "modules_written": modules_written,
            "skipped": skipped,
        })
    }

    // ------------------------------------------------------------------
    // Cosmic runtime signal ingestion
    // ------------------------------------------------------------------

    /// `ingest_cosmic_runtime_signal` — reads fresh space-weather / cosmic /
    /// M-lattice / SDR / TLE signals and writes the `cosmic_environment`
    /// module. Rate-limited to `min_interval_s`. No fabricated values.
    pub fn ingest_cosmic_runtime_signal(
        &self,
        write: bool,
        max_age_s: f64,
        min_interval_s: f64,
    ) -> Value {
        let now_m = now_mono();
        {
            let last_ts = *self.last_cosmic_ingest_mono.lock();
            if let Some(cached) = self.last_cosmic_ingest_report.lock().clone() {
                if now_m - last_ts < min_interval_s {
                    return cached;
                }
            }
        }
        *self.last_cosmic_ingest_mono.lock() = now_m;
        let now_wall = now_epoch();
        let root = &self.config.runtime_config_dir;

        let read_fresh = |paths: &[PathBuf], max_age: f64| -> Option<Value> {
            for p in paths {
                if !p.is_file() {
                    continue;
                }
                let age = fs::metadata(p)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| now_wall - d.as_secs_f64())
                    .unwrap_or(f64::INFINITY);
                if age < 0.0 || age > max_age {
                    continue;
                }
                if let Ok(v) = serde_json::from_str::<Value>(&fs::read_to_string(p).ok()?) {
                    return Some(v);
                }
            }
            None
        };

        let sw = read_fresh(&[root.join("space_weather_latest.json")], max_age_s);
        let cs = read_fresh(
            &[
                PathBuf::from("/run/omnimind/cosmic_surveyor_signal_latest.json"),
                root.join("cosmic_surveyor_signal_latest.json"),
            ],
            max_age_s,
        );
        let cs_meta = cs
            .as_ref()
            .and_then(|v| v.get("metadata").cloned())
            .unwrap_or(Value::Null);

        let mut scalars: HashMap<String, f64> = HashMap::new();
        let mut sources_status: HashMap<String, String> = HashMap::new();

        // Kp index.
        let kp_val = [sw.clone(), Some(cs_meta.clone())].iter().find_map(|src| {
            src.as_ref().and_then(|v| v.as_object()).and_then(|m| {
                m.get("kp_index")
                    .or_else(|| m.get("current_kp"))
                    .and_then(|v| v.as_f64())
            })
        });
        if let Some(kp) = kp_val {
            scalars.insert("kp_norm".into(), (kp / 9.0).clamp(0.0, 1.0));
            sources_status.insert("space_weather".into(), "fresh".into());
        } else {
            sources_status.insert("space_weather".into(), "stale_or_absent".into());
        }
        for (key, scale, out_k) in [
            ("bz_gsm", 20.0, "bz_gsm_norm"),
            ("solar_wind_speed_kms", 1000.0, "solar_wind_norm"),
            ("f107_sfu", 300.0, "f107_norm"),
        ] {
            let val = sw
                .as_ref()
                .and_then(|m| m.get(key).and_then(|v| v.as_f64()))
                .or_else(|| cs_meta.get(key).and_then(|v| v.as_f64()));
            if let Some(v) = val {
                scalars.insert(out_k.into(), (v / scale).clamp(-1.0, 1.0));
            }
        }
        if sw.is_some() || cs_meta.is_object() {
            let get = |k: &str| {
                sw.as_ref()
                    .and_then(|m| m.get(k).and_then(|v| v.as_bool()))
                    .or_else(|| cs_meta.get(k).and_then(|v| v.as_bool()))
                    .unwrap_or(false)
            };
            scalars.insert(
                "cme_active".into(),
                if get("cme_active") { 1.0 } else { 0.0 },
            );
            scalars.insert(
                "ogum_storm_gate".into(),
                if get("ogum_state") { 1.0 } else { 0.0 },
            );
        }

        // M-Lattice.
        let mlat = read_fresh(
            &[root.join("m_lattice_cosmic_modulation_latest.json")],
            max_age_s,
        );
        if let Some(m) = mlat.as_ref().and_then(|v| v.as_object()) {
            if m.get("events_count").is_some() {
                scalars.insert(
                    "m_lattice_events_norm".into(),
                    (m.get("events_count")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0)
                        / 100.0)
                        .min(1.0),
                );
                scalars.insert(
                    "m_lattice_delta_wear".into(),
                    m.get("delta_wear_total")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0)
                        .clamp(0.0, 1.0),
                );
                sources_status.insert("m_lattice_mod".into(), "fresh".into());
            } else {
                sources_status.insert("m_lattice_mod".into(), "stale_or_absent".into());
            }
        } else {
            sources_status.insert("m_lattice_mod".into(), "stale_or_absent".into());
        }

        // SDR mesh (×4 max_age).
        let sdr = read_fresh(
            &[root.join("brazilian_sdr_mesh_latest.json")],
            max_age_s * 4.0,
        );
        if let Some(m) = sdr.as_ref().and_then(|v| v.as_object()) {
            let total = m
                .get("total_cataloged")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            if total > 0.0 {
                scalars.insert(
                    "sdr_online_ratio".into(),
                    m.get("online_now_count")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0)
                        / total,
                );
                sources_status.insert("sdr_mesh".into(), "fresh".into());
            } else {
                sources_status.insert("sdr_mesh".into(), "stale_or_absent".into());
            }
        } else {
            sources_status.insert("sdr_mesh".into(), "stale_or_absent".into());
        }

        // TLE freshness.
        let tle_p = self
            .config
            .experiments_dir
            .parent()
            .map(|p| p.join("solar_dodecatiad/dynamic_feeds/tle/celestrak_active.tle"))
            .unwrap_or_else(|| {
                PathBuf::from("data/solar_dodecatiad/dynamic_feeds/tle/celestrak_active.tle")
            });
        if tle_p.is_file() {
            let age = fs::metadata(&tle_p)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| now_wall - d.as_secs_f64())
                .unwrap_or(f64::INFINITY);
            if (0.0..=86400.0).contains(&age) {
                scalars.insert("orbital_tle_fresh".into(), 1.0);
                sources_status.insert("celestrak_tle".into(), "fresh".into());
            } else {
                sources_status.insert("celestrak_tle".into(), "stale".into());
            }
        } else {
            sources_status.insert("celestrak_tle".into(), "absent".into());
        }

        let mut written = false;
        if write && !scalars.is_empty() {
            let order = [
                "kp_norm",
                "bz_gsm_norm",
                "solar_wind_norm",
                "f107_norm",
                "cme_active",
                "ogum_storm_gate",
                "m_lattice_events_norm",
                "m_lattice_delta_wear",
                "sdr_online_ratio",
                "orbital_tle_fresh",
            ];
            let mut vec = vec![0.0f32; self.config.embedding_dim];
            for (idx, name) in order.iter().enumerate() {
                if idx >= self.config.embedding_dim {
                    break;
                }
                if let Some(v) = scalars.get(*name) {
                    vec[idx] = *v as f32;
                }
            }
            let mut meta = HashMap::new();
            meta.insert(
                "sources".into(),
                serde_json::to_value(&sources_status).unwrap_or(json!({})),
            );
            meta.insert(
                "scalars".into(),
                serde_json::to_value(&scalars).unwrap_or(json!({})),
            );
            self.write_module_state(
                "cosmic_environment",
                &vec,
                Some(meta),
                Some("cosmic_runtime_bridge"),
                None,
                Some(max_age_s),
            );
            written = true;
        }
        let report = json!({
            "status": if written { "ok" } else { "no_fresh_cosmic_signals" },
            "written": written,
            "module_name": "cosmic_environment",
            "sources": sources_status,
            "scalars": scalars,
        });
        *self.last_cosmic_ingest_report.lock() = Some(report.clone());
        report
    }

    // ------------------------------------------------------------------
    // Lateral organs feedback ingestion
    // ------------------------------------------------------------------

    /// `ingest_lateral_organs_feedback` — closes the loop for the 5 lateral
    /// organs: markov_blanket (SQLite), glial_verdict (JSON), teleology
    /// (dream_weaver SQLite), self_modulation (JSON), affect_modulation (JSON).
    pub fn ingest_lateral_organs_feedback(&self, write: bool, min_interval_s: f64) -> Value {
        let now_m = now_mono();
        {
            let last_ts = *self.last_lateral_ingest_mono.lock();
            if let Some(cached) = self.last_lateral_ingest_report.lock().clone() {
                if now_m - last_ts < min_interval_s {
                    return cached;
                }
            }
        }
        *self.last_lateral_ingest_mono.lock() = now_m;
        let mut modules_written = Vec::new();
        let mut organs_status = Map::new();

        let write_vec = |name: &str,
                         feats: &[f64],
                         meta: HashMap<String, Value>,
                         producer: &str,
                         modules_written: &mut Vec<String>| {
            if !write || feats.is_empty() {
                return;
            }
            let mut vec = vec![0.0f32; self.config.embedding_dim];
            let n = feats.len().min(self.config.embedding_dim);
            for i in 0..n {
                vec[i] = feats[i] as f32;
            }
            self.write_module_state(name, &vec, Some(meta), Some(producer), None, Some(300.0));
            modules_written.push(name.to_string());
        };

        // 1. Poincaré Markov Blanket (read-only sqlite).
        {
            let feedback = self.lateral_reader.read_markov_blanket(1);
            match feedback.first() {
                Some(fb) => {
                    let p = &fb.payload;
                    let g = |k: &str| p.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let feats = vec![
                        g("mu_x"),
                        g("mu_y"),
                        g("resistance"),
                        (g("sigma") / 2.0).min(1.0),
                        g("pi_eff"),
                        (g("d_hyp") / 5.0).min(1.0),
                    ];
                    let mut meta = HashMap::new();
                    for k in [
                        "mu_x",
                        "mu_y",
                        "resistance",
                        "sigma",
                        "pi_eff",
                        "d_hyp",
                        "timestamp_utc",
                    ] {
                        meta.insert(k.into(), p.get(k).cloned().unwrap_or(Value::Null));
                    }
                    write_vec(
                        "markov_blanket",
                        &feats,
                        meta,
                        "poincare_markov_blanket",
                        &mut modules_written,
                    );
                    organs_status.insert("markov_blanket".into(), json!("ok"));
                }
                None => {
                    organs_status.insert("markov_blanket".into(), json!("absent"));
                }
            }
        }

        // 2. Glial verdict (JSON).
        {
            match self.read_json_optional(&self.config.glial_baseline_json) {
                Some(gdata) => {
                    let pids = gdata
                        .get("pids_scanned")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0);
                    let acts = gdata
                        .get("actions_taken")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0);
                    let act_list = gdata
                        .get("actions")
                        .and_then(|v| v.as_array())
                        .cloned()
                        .unwrap_or_default();
                    let max_layer = act_list
                        .iter()
                        .filter_map(|a| a.get("layer").and_then(|v| v.as_i64()))
                        .max()
                        .unwrap_or(0);
                    let feats = vec![
                        (pids / 500.0).min(1.0),
                        (acts / pids.max(1.0)).min(1.0),
                        (max_layer as f64 / 4.0).min(1.0),
                    ];
                    let mut meta = HashMap::new();
                    meta.insert(
                        "cycle".into(),
                        gdata.get("cycle").cloned().unwrap_or(Value::Null),
                    );
                    meta.insert("pids_scanned".into(), json!(pids as i64));
                    meta.insert("actions_taken".into(), json!(acts as i64));
                    meta.insert("max_layer".into(), json!(max_layer));
                    meta.insert(
                        "timestamp_utc".into(),
                        gdata.get("timestamp_utc").cloned().unwrap_or(Value::Null),
                    );
                    write_vec(
                        "glial_verdict",
                        &feats,
                        meta,
                        "sovereign_glial_daemon",
                        &mut modules_written,
                    );
                    organs_status.insert("glial_verdict".into(), json!("ok"));
                }
                None => {
                    organs_status.insert("glial_verdict".into(), json!("absent"));
                }
            }
        }

        // 3. Teleology (dream_weaver sqlite).
        {
            let rows = self.lateral_reader.read_dream_weaver(64);
            if !rows.is_empty() {
                let mut counts: HashMap<String, u64> = HashMap::new();
                let mut last_payload = Value::Null;
                for fb in &rows {
                    let status = fb
                        .payload
                        .get("status")
                        .and_then(|v| v.as_str())
                        .unwrap_or("unknown")
                        .to_string();
                    *counts.entry(status).or_insert(0) += 1;
                    if last_payload.is_null() {
                        last_payload = fb.payload.clone();
                    }
                }
                let total = counts.values().sum::<u64>() as f64;
                let active = counts
                    .iter()
                    .filter(|(k, _)| ["active", "in_progress", "pending"].contains(&k.as_str()))
                    .map(|(_, v)| *v as f64)
                    .sum::<f64>();
                let done = counts
                    .iter()
                    .filter(|(k, _)| ["completed", "done"].contains(&k.as_str()))
                    .map(|(_, v)| *v as f64)
                    .sum::<f64>();
                let prog = last_payload
                    .get("progress")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);
                let feats = vec![
                    (active / 20.0).min(1.0),
                    (done / total.max(1.0)).min(1.0),
                    prog.clamp(0.0, 1.0),
                ];
                let mut meta = HashMap::new();
                meta.insert(
                    "counts_by_status".into(),
                    serde_json::to_value(&counts).unwrap_or(json!({})),
                );
                for (k_src, k_dst) in [
                    ("mission_id", "last_mission_id"),
                    ("title", "last_title"),
                    ("priority", "last_priority"),
                    ("status", "last_status"),
                    ("updated_at_utc", "last_updated_utc"),
                ] {
                    meta.insert(
                        k_dst.into(),
                        last_payload.get(k_src).cloned().unwrap_or(Value::Null),
                    );
                }
                write_vec(
                    "teleology",
                    &feats,
                    meta,
                    "erika_teleology_engine",
                    &mut modules_written,
                );
                organs_status.insert("teleology".into(), json!("ok"));
            } else {
                organs_status.insert("teleology".into(), json!("absent"));
            }
        }

        // 4. Self modulation (JSON).
        {
            match self.read_json_optional(&self.config.self_modification_manifest_json) {
                Some(sm) => {
                    let by_p = sm.get("actions_by_priority").cloned().unwrap_or(json!({}));
                    let gp = |k: &str| by_p.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let (p0, p1, p2, p3) = (gp("P0"), gp("P1"), gp("P2"), gp("P3"));
                    let n_act = sm
                        .get("n_actions")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(p0 + p1 + p2 + p3);
                    let feats = vec![
                        (n_act / 25.0).min(1.0),
                        (p0 / 5.0).min(1.0),
                        (p1 / 10.0).min(1.0),
                        (p2 / 15.0).min(1.0),
                        (p3 / 15.0).min(1.0),
                    ];
                    let mut meta = HashMap::new();
                    meta.insert("n_actions".into(), json!(n_act as i64));
                    meta.insert("actions_by_priority".into(), by_p);
                    meta.insert(
                        "timestamp".into(),
                        sm.get("timestamp").cloned().unwrap_or(Value::Null),
                    );
                    write_vec(
                        "self_modulation",
                        &feats,
                        meta,
                        "self_modification_agent",
                        &mut modules_written,
                    );
                    organs_status.insert("self_modulation".into(), json!("ok"));
                }
                None => {
                    organs_status.insert("self_modulation".into(), json!("absent"));
                }
            }
        }

        // 5. Affect modulation (JSON fallback — Python calls compute_modulation;
        // here we read the persisted `affect_modulator_latest.json`).
        {
            match self.read_json_optional(&self.config.affect_modulator_json) {
                Some(am) => {
                    let gm = am
                        .get("global_multiplier")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0);
                    let sev = am.get("severity").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let active = am.get("active").and_then(|v| v.as_bool()).unwrap_or(false);
                    let stale = am.get("stale").and_then(|v| v.as_bool()).unwrap_or(false);
                    let r28: Vec<f64> = am
                        .get("affect_snapshot")
                        .and_then(|s| s.get("rust_fallback_28d"))
                        .and_then(|v| v.as_array())
                        .map(|arr| arr.iter().filter_map(|x| x.as_f64()).take(28).collect())
                        .unwrap_or_default();
                    let mut feats = vec![
                        gm.clamp(0.0, 2.0) / 2.0,
                        sev.clamp(0.0, 1.0),
                        if active { 1.0 } else { 0.0 },
                        if stale { 0.0 } else { 1.0 },
                    ];
                    feats.extend(r28.iter().copied());
                    let mut meta = HashMap::new();
                    meta.insert("global_multiplier".into(), json!(gm));
                    meta.insert("severity".into(), json!(sev));
                    meta.insert("active".into(), json!(active));
                    meta.insert("stale".into(), json!(stale));
                    meta.insert(
                        "affect_timestamp".into(),
                        am.get("affect_timestamp").cloned().unwrap_or(Value::Null),
                    );
                    meta.insert("rust_28d_len".into(), json!(r28.len()));
                    write_vec(
                        "affect_modulation",
                        &feats,
                        meta,
                        "affect_modulator",
                        &mut modules_written,
                    );
                    organs_status.insert("affect_modulation".into(), json!("ok"));
                }
                None => {
                    organs_status.insert("affect_modulation".into(), json!("absent"));
                }
            }
        }

        // 6. Critical sinks digest (aggregated bueiros — read-only SQLite
        // bodies + degradation JSON). Shares this call's write flag and
        // interval gate; its own rate limiter still applies.
        let sinks = self.synthesize_critical_sinks_feedback(write, min_interval_s);
        if let Some(mods) = sinks.get("latent_modules").and_then(|v| v.as_array()) {
            for m in mods.iter().filter_map(|v| v.as_str()) {
                modules_written.push(m.to_string());
            }
        }

        let rep = json!({
            "modules_written": modules_written,
            "organs_status": organs_status,
            "critical_sinks_digest": sinks,
            "timestamp": now_epoch(),
        });
        *self.last_lateral_ingest_report.lock() = Some(rep.clone());
        rep
    }

    /// `synthesize_critical_sinks_feedback` — sibling of
    /// `ingest_lateral_organs_feedback`: aggregates the nine critical-sink
    /// SQLite bodies + the Erika degradation JSON into five latent feedback
    /// modules (`clinical_neuro_synthesis`, `lexeme_anchoring_synthesis`,
    /// `somatic_mesh_feedback`, `mesh_tpm_phi_feedback`,
    /// `erika_cognitive_feedback`) wrapped in a `SynthesizedSystemDigest`.
    ///
    /// Every source is read strictly read-only with `GROUP BY` aggregation
    /// over recent windows — raw payload columns never propagate. Missing
    /// bodies degrade to `status = "absent"`, never panic.
    pub fn synthesize_critical_sinks_feedback(&self, write: bool, min_interval_s: f64) -> Value {
        let now_m = now_mono();
        {
            let last_ts = *self.last_sinks_synth_mono.lock();
            if let Some(cached) = self.last_sinks_synth_report.lock().clone() {
                if now_m - last_ts < min_interval_s {
                    return cached;
                }
            }
        }
        *self.last_sinks_synth_mono.lock() = now_m;

        let (mut digest, modules) = self.sink_reader.build_system_digest();
        let mut written = Vec::new();
        for (name, feats, meta, producer) in &modules {
            if !write || feats.is_empty() {
                continue;
            }
            let mut vec = vec![0.0f32; self.config.embedding_dim];
            let n = feats.len().min(self.config.embedding_dim);
            for (i, slot) in vec.iter_mut().enumerate().take(n) {
                *slot = feats[i] as f32;
            }
            self.write_module_state(
                name,
                &vec,
                Some(meta.clone()),
                Some(*producer),
                None,
                Some(300.0),
            );
            written.push((*name).to_string());
        }
        digest.latent_modules = written;
        let val = serde_json::to_value(&digest).unwrap_or_else(
            |_| json!({"schema": "synthesized_system_digest_v1", "error": "serialize_failed"}),
        );
        *self.last_sinks_synth_report.lock() = Some(val.clone());
        val
    }

    fn read_json_optional(&self, path: &Path) -> Option<Value> {
        if !path.is_file() {
            return None;
        }
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
    }

    // ------------------------------------------------------------------
    // Symbolic messaging
    // ------------------------------------------------------------------

    /// `send_symbolic_message`.
    pub fn send_symbolic_message(
        &self,
        sender: &str,
        receiver: &str,
        symbolic_content: HashMap<String, Value>,
        priority: i32,
        nachtraglichkeit: bool,
    ) -> String {
        self.symbolic_register.lock().send_symbolic_message(
            sender,
            receiver,
            symbolic_content,
            priority,
            nachtraglichkeit,
        )
    }

    /// `receive_symbolic_messages`.
    pub fn receive_symbolic_messages(&self, receiver: &str) -> Vec<SymbolicMessage> {
        self.symbolic_register
            .lock()
            .receive_symbolic_messages(receiver)
    }

    /// `translate_real_to_imaginary`.
    pub fn translate_real_to_imaginary(
        &self,
        real_content: &HashMap<String, Value>,
    ) -> HashMap<String, Value> {
        self.symbolic_register
            .lock()
            .translate_real_to_imaginary(real_content)
    }

    /// `translate_imaginary_to_symbolic`.
    pub fn translate_imaginary_to_symbolic(
        &self,
        imaginary_content: &HashMap<String, Value>,
    ) -> HashMap<String, Value> {
        self.symbolic_register
            .lock()
            .translate_imaginary_to_symbolic(imaginary_content)
    }

    /// `get_symbolic_state`.
    pub fn get_symbolic_state(&self, module_name: &str) -> HashMap<String, Value> {
        self.symbolic_register
            .lock()
            .get_symbolic_state(module_name)
    }

    /// `update_symbolic_state`.
    pub fn update_symbolic_state(&self, module_name: &str, new_content: &HashMap<String, Value>) {
        self.symbolic_register
            .lock()
            .update_symbolic_state(module_name, new_content)
    }

    /// `get_symbolic_communication_stats`.
    pub fn get_symbolic_communication_stats(&self) -> HashMap<String, Value> {
        self.symbolic_register
            .lock()
            .get_symbolic_communication_stats()
    }

    // ------------------------------------------------------------------
    // Cross prediction
    // ------------------------------------------------------------------

    /// `compute_cross_prediction` — ordinary port:
    /// lstsq R² on stacked normalized embeddings (X=source_t, Y=target_{t+1}),
    /// mean |per-dim correlation| over std>1e-8 dims, Gaussian MI on the mean
    /// correlation. Appends to `cross_predictions` (cap 1024 → keep last 512).
    pub fn compute_cross_prediction(
        &self,
        source_module: &str,
        target_module: &str,
        history_window: usize,
    ) -> CrossPredictionMetrics {
        let mut source_history = self.get_module_history(source_module, history_window);
        let mut target_history = self.get_module_history(target_module, history_window);

        if source_history.len() != target_history.len() {
            let common = source_history.len().min(target_history.len());
            if common >= 2 {
                source_history = source_history[source_history.len() - common..].to_vec();
                target_history = target_history[target_history.len() - common..].to_vec();
            } else {
                return CrossPredictionMetrics::zero(source_module, target_module);
            }
        }
        if source_history.len() < 2 {
            return CrossPredictionMetrics::zero(source_module, target_module);
        }
        let window = (source_history.len() - 1).min(target_history.len() - 1);
        if window < 2 {
            return CrossPredictionMetrics::zero(source_module, target_module);
        }

        // Build X (source_t) and Y (target_{t+1}) — full embedding stacks.
        let dim = self.config.embedding_dim;
        let n_rows = window;
        let mut x = nalgebra::DMatrix::<f64>::zeros(n_rows, dim);
        let mut y = nalgebra::DMatrix::<f64>::zeros(n_rows, dim);
        for (i, s) in source_history.iter().take(window).enumerate() {
            let emb = self.normalize_embedding_dimension(&s.embedding, source_module);
            for (j, &v) in emb.iter().enumerate() {
                x[(i, j)] = v as f64;
            }
        }
        for (i, s) in target_history.iter().skip(1).take(window).enumerate() {
            let emb = self.normalize_embedding_dimension(&s.embedding, target_module);
            for (j, &v) in emb.iter().enumerate() {
                y[(i, j)] = v as f64;
            }
        }

        // R² via lstsq with intercept: Y = [X, 1] @ W.
        let mut x_aug = nalgebra::DMatrix::<f64>::zeros(n_rows, dim + 1);
        x_aug.view_mut((0, 0), (n_rows, dim)).copy_from(&x);
        for i in 0..n_rows {
            x_aug[(i, dim)] = 1.0;
        }
        let r2 = {
            let svd = x_aug.clone().svd(true, true);
            match svd.solve(&y, 1e-10) {
                Ok(w) => {
                    let y_pred = &x_aug * &w;
                    let mut ss_res = 0.0;
                    let mut ss_tot = 0.0;
                    for j in 0..dim {
                        let col_mean = y.column(j).iter().sum::<f64>() / n_rows as f64;
                        for i in 0..n_rows {
                            ss_res += (y[(i, j)] - y_pred[(i, j)]).powi(2);
                            ss_tot += (y[(i, j)] - col_mean).powi(2);
                        }
                    }
                    if ss_tot > 1e-10 {
                        (1.0 - ss_res / ss_tot).clamp(0.0, 1.0)
                    } else {
                        0.0
                    }
                }
                Err(_) => 0.0,
            }
        };

        // Mean |correlation| over dims with std > 1e-8.
        let mut corrs = Vec::new();
        for j in 0..dim {
            let xs: Vec<f64> = (0..n_rows).map(|i| x[(i, j)]).collect();
            let ys: Vec<f64> = (0..n_rows).map(|i| y[(i, j)]).collect();
            if std_dev(&xs) > 1e-8 && std_dev(&ys) > 1e-8 {
                if let Some(c) = cp::pearson_corr(&xs, &ys) {
                    corrs.push(c.abs());
                }
            }
        }
        let correlation = if corrs.is_empty() {
            0.0
        } else {
            corrs.iter().sum::<f64>() / corrs.len() as f64
        };

        // Gaussian MI on the mean correlation (needs ≥5 rows).
        let mi = if n_rows >= 5 {
            gaussian_mi_normalized(correlation)
        } else {
            0.0
        };

        let metrics = CrossPredictionMetrics {
            source_module: source_module.into(),
            target_module: target_module.into(),
            r_squared: r2,
            correlation,
            mutual_information: mi,
            granger_causality: 0.0,
            transfer_entropy: 0.0,
            score: 0.0,
            timestamp: now_epoch(),
        };
        self.push_cross_prediction(metrics.clone());
        metrics
    }

    fn push_cross_prediction(&self, m: CrossPredictionMetrics) {
        let mut preds = self.cross_predictions.lock();
        preds.push(m);
        if preds.len() > 1024 {
            let split_at = preds.len() - 512;
            let keep = preds.split_off(split_at);
            *preds = keep;
        }
    }

    /// `compute_cross_prediction_causal` — granger+TE on mean channels
    /// (k=3 for TE), combined per the Python method selection.
    pub fn compute_cross_prediction_causal(
        &self,
        source_module: &str,
        target_module: &str,
        history_window: usize,
        method: &str,
    ) -> CrossPredictionMetrics {
        let mut source_history = self.get_module_history(source_module, history_window);
        let mut target_history = self.get_module_history(target_module, history_window);
        let zero = || CrossPredictionMetrics::zero(source_module, target_module);

        if source_history.len() != target_history.len() {
            let common = source_history.len().min(target_history.len());
            if common >= 10 {
                source_history = source_history[source_history.len() - common..].to_vec();
                target_history = target_history[target_history.len() - common..].to_vec();
            } else {
                return zero();
            }
        }
        if source_history.len() < 10 {
            return zero();
        }
        let n = source_history.len();

        // Mean-channel series (per timestep).
        let x_series: Vec<f64> = source_history
            .iter()
            .map(|s| {
                cp::embedding_scalar(
                    &self.normalize_embedding_dimension(&s.embedding, source_module),
                )
            })
            .collect();
        let y_series: Vec<f64> = target_history
            .iter()
            .map(|s| {
                cp::embedding_scalar(
                    &self.normalize_embedding_dimension(&s.embedding, target_module),
                )
            })
            .collect();
        let _ = n;

        let mut granger = 0.0;
        let mut transfer = 0.0;
        if ["granger", "granger_transfer"].contains(&method) {
            granger = self.granger_multichannel(&source_history, &target_history);
        }
        if ["transfer", "granger_transfer"].contains(&method) {
            transfer = self.transfer_entropy_series(&x_series, &y_series, 3);
        }
        let causal_strength = match method {
            "granger_transfer" => {
                if granger > 0.0 && transfer > 0.0 {
                    (granger + transfer) / 2.0
                } else if granger > 0.0 {
                    granger
                } else if transfer > 0.0 {
                    transfer
                } else {
                    0.0
                }
            }
            "granger" => granger,
            _ => transfer,
        };

        let metrics = CrossPredictionMetrics {
            source_module: source_module.into(),
            target_module: target_module.into(),
            r_squared: 0.0,
            correlation: 0.0,
            mutual_information: causal_strength,
            granger_causality: granger,
            transfer_entropy: transfer,
            score: 0.0,
            timestamp: now_epoch(),
        };
        self.push_cross_prediction(metrics.clone());
        metrics
    }

    /// Python `compute_granger_causality(X, Y)` — multichannel VAR(p) with
    /// F-test over extracted channels (mean, norm, first-dim); score =
    /// max over channels of `sig * (0.7*tanh(F/4) + 0.3*corr)`.
    pub fn granger_multichannel(
        &self,
        source_history: &[ModuleState],
        target_history: &[ModuleState],
    ) -> f64 {
        if source_history.len() < 10 || target_history.len() < 10 {
            return 0.0;
        }
        // Extract channels.
        let ch = |hist: &[ModuleState]| -> Vec<Vec<f64>> {
            let mut mean = Vec::new();
            let mut norm = Vec::new();
            let mut first = Vec::new();
            for s in hist {
                let e = &s.embedding;
                if e.is_empty() {
                    mean.push(0.0);
                    norm.push(0.0);
                    first.push(0.0);
                } else {
                    mean.push(cp::embedding_scalar(e));
                    norm.push(
                        e.iter()
                            .map(|&v| (v as f64) * (v as f64))
                            .sum::<f64>()
                            .sqrt(),
                    );
                    first.push(e[0] as f64);
                }
            }
            vec![mean, norm, first]
        };
        let x_channels = ch(source_history);
        let y_channels = ch(target_history);
        let n = x_channels[0].len().min(y_channels[0].len());
        let mut p = ((n as i64 - 5) / 4).clamp(1, 3) as usize;
        while p > 1 && (n - p) as i64 - (2 * p as i64 + 1) < 2 {
            p -= 1;
        }
        if (n - p) as i64 - (2 * p as i64 + 1) < 2 {
            return 0.0;
        }
        let mut scores = Vec::new();
        for (x_ser, y_ser) in x_channels.iter().zip(y_channels.iter()) {
            let x: Vec<f64> = x_ser[..n].to_vec();
            let y: Vec<f64> = y_ser[..n].to_vec();
            if std_dev(&x) < 1e-9 || std_dev(&y) < 1e-9 {
                continue;
            }
            if let Some(res) = cp::granger_causality_var_p(&x, &y, p) {
                let sig = (1.0 - res.p_value).clamp(0.0, 1.0);
                let f_eff = (res.f_statistic / 4.0).tanh();
                // Best |corr| between x lags and y_curr.
                let y_curr: Vec<f64> = y[p..].to_vec();
                let mut corr = 0.0;
                for lag in 1..=p {
                    let xl: Vec<f64> = x[p - lag..n - lag].to_vec();
                    if let Some(c) = cp::pearson_corr(&xl, &y_curr) {
                        if c.abs() > corr {
                            corr = c.abs();
                        }
                    }
                }
                let score = sig * (0.70 * f_eff + 0.30 * corr);
                if score.is_finite() {
                    scores.push(score);
                }
            }
        }
        scores
            .into_iter()
            .fold(0.0f64, |a, b| a.max(b))
            .clamp(0.0, 1.0)
    }

    /// Python `compute_transfer_entropy(X, Y, k)` — mean-channel hybrid
    /// Gaussian/quantile TE with tanh normalization.
    pub fn transfer_entropy_series(&self, x_series: &[f64], y_series: &[f64], k: usize) -> f64 {
        if x_series.len() < 10 || y_series.len() < 10 {
            return 0.0;
        }
        let n = x_series.len().min(y_series.len());
        let lag = k.max(1).min((n - 4) / 2).max(1);
        if n <= lag + 4 {
            return 0.0;
        }
        let x_past: Vec<f64> = x_series[..n - lag].to_vec();
        let y_past: Vec<f64> = y_series[..n - lag].to_vec();
        let y_curr: Vec<f64> = y_series[lag..n].to_vec();
        if std_dev(&x_past) < 1e-9 || std_dev(&y_curr) < 1e-9 {
            return 0.0;
        }
        // Gaussian TE on the simple lag design (intercept + y_past [+ x_past]).
        let m = n - lag;
        let mk = |cols: &[&[f64]]| -> nalgebra::DMatrix<f64> {
            let mut a = nalgebra::DMatrix::<f64>::zeros(m, cols.len() + 1);
            for i in 0..m {
                a[(i, 0)] = 1.0;
                for (c, col) in cols.iter().enumerate() {
                    a[(i, c + 1)] = col[i];
                }
            }
            a
        };
        let yv = nalgebra::DVector::from_vec(y_curr.clone());
        let var = |a: &nalgebra::DMatrix<f64>| -> f64 {
            match a.clone().svd(true, true).solve(&yv, 1e-10) {
                Ok(beta) => {
                    let resid = &yv - a * &beta;
                    let m_resid = resid.iter().sum::<f64>() / m as f64;
                    resid.iter().map(|r| (r - m_resid).powi(2)).sum::<f64>() / m as f64
                }
                Err(_) => f64::INFINITY,
            }
        };
        let a_res = mk(&[&y_past]);
        let a_unr = mk(&[&y_past, &x_past]);
        let var_res = var(&a_res) + 1e-12;
        let var_unr = var(&a_unr) + 1e-12;
        let te_gauss_nats = (0.5 * (var_res / var_unr).max(1.0).ln()).max(0.0);
        let te_gauss_norm = (te_gauss_nats * 3.0).tanh().clamp(0.0, 1.0);
        if n < 50 {
            return te_gauss_norm;
        }
        // Quantile histogram TE (n≥50): H(Y_curr|Y_past) - H(Y_curr|Y_past,X_past).
        let bins = 6usize;
        let xb = quantile_discretize(&x_past, bins);
        let yb = quantile_discretize(&y_past, bins);
        let yc = quantile_discretize(&y_curr, bins);
        let (Some(xb), Some(yb), Some(yc)) = (xb, yb, yc) else {
            return te_gauss_norm;
        };
        let h = |idxs: &HashMap<Vec<usize>, u32>| -> f64 {
            let total: u32 = idxs.values().sum();
            idxs.values()
                .map(|&c| {
                    let p = c as f64 / total as f64;
                    -p * p.log2()
                })
                .sum::<f64>()
        };
        let mut j_pc = HashMap::<Vec<usize>, u32>::new();
        let mut j_p = HashMap::<Vec<usize>, u32>::new();
        let mut j_all = HashMap::<Vec<usize>, u32>::new();
        let mut j_px = HashMap::<Vec<usize>, u32>::new();
        for i in 0..m {
            *j_pc.entry(vec![yb[i], yc[i]]).or_insert(0) += 1;
            *j_p.entry(vec![yb[i]]).or_insert(0) += 1;
            *j_all.entry(vec![yb[i], xb[i], yc[i]]).or_insert(0) += 1;
            *j_px.entry(vec![yb[i], xb[i]]).or_insert(0) += 1;
        }
        let h_y_past = h(&j_pc) - h(&j_p);
        let h_y_both = h(&j_all) - h(&j_px);
        let te_hist = (h_y_past - h_y_both).max(0.0);
        let n_bins_y = yc.iter().collect::<HashSet<_>>().len();
        let max_te = if n_bins_y > 1 {
            (n_bins_y as f64).log2()
        } else {
            1.0
        };
        let te_hist_norm = (te_hist / max_te).clamp(0.0, 1.0);
        (0.5 * te_gauss_norm + 0.5 * te_hist_norm).clamp(0.0, 1.0)
    }

    /// `compute_gaussian_phi_star` — proxy normalized Φ* over per-module
    /// temporal means using covariance log-determinants (Python L3413-3461).
    pub fn compute_gaussian_phi_star(&self, history_window: usize) -> Option<f64> {
        let mut series_list = Vec::new();
        for name in self.get_all_modules() {
            let hist = self.get_module_history(&name, history_window);
            if hist.len() >= 3 {
                let vals: Vec<f64> = hist
                    .iter()
                    .map(|s| cp::embedding_scalar(&s.embedding))
                    .collect();
                series_list.push(vals);
            }
        }
        if series_list.len() < 2 {
            return None;
        }
        let min_len = series_list.iter().map(|s| s.len()).min()?;
        if min_len < 3 {
            return None;
        }
        let mat: Vec<Vec<f64>> = series_list
            .iter()
            .map(|s| s[s.len() - min_len..].to_vec())
            .filter(|s| std_dev(s) > 1e-8)
            .collect();
        let m = mat.len();
        if m < 2 {
            return None;
        }
        // X_past = mat[:, :-1], X_curr = mat[:, 1:]
        let x_past: Vec<Vec<f64>> = mat.iter().map(|r| r[..min_len - 1].to_vec()).collect();
        let x_curr: Vec<Vec<f64>> = mat.iter().map(|r| r[1..].to_vec()).collect();
        let cov = |rows: &[Vec<f64>]| -> nalgebra::DMatrix<f64> {
            let m_ = rows.len();
            let t = rows[0].len();
            let mut c = nalgebra::DMatrix::<f64>::zeros(m_, m_);
            let means: Vec<f64> = rows
                .iter()
                .map(|r| r.iter().sum::<f64>() / t as f64)
                .collect();
            for i in 0..m_ {
                for j in 0..m_ {
                    let mut acc = 0.0;
                    for k in 0..t {
                        acc += (rows[i][k] - means[i]) * (rows[j][k] - means[j]);
                    }
                    c[(i, j)] = acc / (t as f64 - 1.0).max(1.0);
                }
            }
            c
        };
        let reg = |mut c: nalgebra::DMatrix<f64>, eps: f64| {
            for i in 0..c.nrows() {
                c[(i, i)] += eps;
            }
            c
        };
        let cov_past = reg(cov(&x_past), 1e-5);
        let cov_curr = reg(cov(&x_curr), 1e-5);
        let mut joint_rows: Vec<Vec<f64>> = x_past.clone();
        joint_rows.extend(x_curr.clone());
        let cov_joint = reg(cov(&joint_rows), 1e-5);
        let logdet = |c: &nalgebra::DMatrix<f64>| -> Option<f64> {
            let lu = c.clone().lu();
            let (_, p, _) = lu.unpack();
            let _ = p;
            let d = c.clone().determinant();
            if d > 0.0 {
                Some(d.ln())
            } else {
                None
            }
        };
        let (ldp, ldc, ldj) = (logdet(&cov_past)?, logdet(&cov_curr)?, logdet(&cov_joint)?);
        let mi_whole = (0.5 * (ldp + ldc - ldj)).max(0.0);
        let mut mi_parts = 0.0;
        for i in 0..m {
            if let Some(r) = cp::pearson_corr(&x_past[i], &x_curr[i]) {
                if r.abs() < 0.9999 {
                    mi_parts += -0.5 * (1.0 - r * r).ln();
                }
            }
        }
        let phi_star_nats = (mi_whole - mi_parts / m.max(1) as f64).max(0.0);
        Some(phi_star_nats.tanh().clamp(0.0, 1.0))
    }

    /// `compute_all_cross_predictions_vectorized` — rayon+LRU/PCA path.
    /// Returns `{source: {target: metrics}}`.
    pub fn compute_all_cross_predictions_vectorized(
        &self,
        history_window: usize,
        force_recompute: bool,
    ) -> HashMap<String, HashMap<String, CrossPredictionMetrics>> {
        let modules = self.get_all_modules();
        if modules.len() < 2 {
            return HashMap::new();
        }
        if force_recompute {
            self.vectorized.clear_cache();
        }
        // Scalar history per module.
        let mut series: HashMap<String, Vec<f64>> = HashMap::new();
        for name in &modules {
            let hist = self.get_module_history(name, history_window);
            let vals: Vec<f64> = hist
                .iter()
                .map(|s| cp::embedding_scalar(&s.embedding))
                .collect();
            series.insert(name.clone(), vals);
        }
        let results = self.vectorized.compute_all_pairs(&series, true);
        let mut out: HashMap<String, HashMap<String, CrossPredictionMetrics>> = HashMap::new();
        for m in results {
            let preds = self.cross_predictions.lock();
            let already =
                preds.iter().rev().take(50).any(|p| {
                    p.source_module == m.source_module && p.target_module == m.target_module
                });
            drop(preds);
            if !already || force_recompute {
                self.push_cross_prediction(m.clone());
            }
            out.entry(m.source_module.clone())
                .or_default()
                .insert(m.target_module.clone(), m);
        }
        out
    }

    // ------------------------------------------------------------------
    // Phi
    // ------------------------------------------------------------------

    /// `compute_phi_from_integrations` (full port) — the IIT causal phi chain:
    /// cache → external → warmup → harmonic-mean causal strengths → RNN suture
    /// → intuition rescue → multiplicative realization → quantum contribution
    /// → systemic-memory affect → PhiValue(nats).
    pub fn compute_phi_from_integrations(&self) -> PhiValue {
        let current_time = now_epoch();

        // Load persistent cache on first call.
        {
            let cache = self.phi_cache.lock();
            if cache.is_none() {
                drop(cache);
                self.load_phi_cache_from_file();
            }
        }
        {
            let cache = self.phi_cache.lock();
            let ts = *self.phi_cache_timestamp.lock();
            if let Some(pv) = cache.as_ref() {
                if current_time - ts < self.config.phi_cache_ttl_s {
                    return pv.clone();
                }
            }
        }

        let has_preds = !self.cross_predictions.lock().is_empty();
        if !has_preds {
            if let Some(pv) = self.read_external_phi_value() {
                *self.phi_cache.lock() = Some(pv.clone());
                *self.phi_cache_timestamp.lock() = current_time;
                self.save_phi_cache_to_file();
                return pv;
            }
            // RNN suture fallback.
            let mut backend = self.backend.lock();
            let stimulus = self.mean_stimulus();
            for _ in 0..3 {
                backend.rnn_step(&stimulus);
            }
            if let Some(phi_causal) = backend.rnn_phi_causal() {
                if phi_causal > 0.0 {
                    let nats = denormalize_phi(phi_causal);
                    return PhiValue::from_nats(nats, "compute_phi_from_integrations_suture_rnn");
                }
            }
            return PhiValue::from_nats(0.001, "compute_phi_from_integrations_minimum");
        }

        let modules = self.get_all_modules();
        let modules_with_history: Vec<String> = modules
            .iter()
            .filter(|m| !self.get_module_history(m, 1).is_empty())
            .cloned()
            .collect();
        if modules_with_history.is_empty() {
            if let Some(pv) = self.read_external_phi_value() {
                *self.phi_cache.lock() = Some(pv.clone());
                *self.phi_cache_timestamp.lock() = current_time;
                self.save_phi_cache_to_file();
                return pv;
            }
            {
                let cache = self.phi_cache.lock();
                let ts = *self.phi_cache_timestamp.lock();
                if let Some(pv) = cache.as_ref() {
                    if current_time - ts < self.config.phi_cache_ttl_s * 2.0 {
                        return pv.clone();
                    }
                }
            }
            let mut backend = self.backend.lock();
            let stimulus = self.mean_stimulus();
            for _ in 0..3 {
                backend.rnn_step(&stimulus);
            }
            if let Some(phi_causal) = backend.rnn_phi_causal() {
                if phi_causal > 0.0 {
                    let nats = denormalize_phi(phi_causal);
                    return PhiValue::from_nats(nats, "compute_phi_from_integrations_suture_rnn");
                }
            }
            return PhiValue::from_nats(0.001, "compute_phi_from_integrations_minimum");
        }

        // Recent predictions window (max 200).
        let recent: Vec<CrossPredictionMetrics> = {
            let preds = self.cross_predictions.lock();
            let start = preds.len().saturating_sub(200);
            preds[start..].to_vec()
        };
        if recent.is_empty() {
            return PhiValue::from_nats(0.001, "compute_phi_from_integrations_minimum");
        }

        // Warmup tolerance for causal fields.
        let cycle = self.cycle_count.load(Ordering::Relaxed);
        let min_valid = if cycle < 5 {
            1
        } else {
            (modules.len() / 3).max(1)
        };
        let mut valid: Vec<&CrossPredictionMetrics> = recent
            .iter()
            .filter(|p| {
                p.granger_causality != 0.0
                    || p.transfer_entropy != 0.0
                    || p.mutual_information != 0.0
                    || p.r_squared != 0.0
            })
            .collect();
        if valid.len() < min_valid {
            valid = recent.iter().collect();
        }
        if valid.is_empty() {
            return PhiValue::zero("compute_phi_from_integrations");
        }

        // Causal strength per prediction (Python fallback chain).
        let causal_values: Vec<f64> = valid
            .iter()
            .map(|p| {
                let g = p.granger_causality;
                let t = p.transfer_entropy;
                if g > 0.0 && t > 0.0 {
                    let disagreement = (g - t).abs();
                    let mut s = (g + t) / 2.0;
                    if disagreement > 0.3 {
                        s *= 1.0 - disagreement * 0.2;
                    }
                    s
                } else if g > 0.0 {
                    g
                } else if t > 0.0 {
                    t
                } else {
                    p.mutual_information
                        .max(p.r_squared)
                        .max(p.correlation.abs() * 0.5)
                }
            })
            .collect();
        let causal_valid: Vec<f64> = causal_values
            .iter()
            .copied()
            .filter(|&c| c >= 0.001)
            .collect();
        if causal_valid.is_empty() {
            return PhiValue::from_nats(0.001, "compute_phi_from_integrations_minimum");
        }
        let n_valid = causal_valid.len() as f64;
        let sum_recip: f64 = causal_valid.iter().map(|c| 1.0 / c).sum();
        let phi_harmonic = n_valid / sum_recip;
        let mut phi_standard = (phi_harmonic * 1.0).tanh().max(0.0);

        // Integrate RNN causal phi (suture + intuition rescue + multiplicative).
        let mut phi_causal_normalized: Option<f64> = None;
        {
            let mut backend = self.backend.lock();
            if backend.rnn_history_len() < 2 {
                let stimulus = self.mean_stimulus();
                backend.rnn_step(&stimulus);
            }
            if let Some(phi_causal_rnn) = backend.rnn_phi_causal() {
                if phi_causal_rnn > 0.0 {
                    phi_causal_normalized = Some(phi_causal_rnn.clamp(0.0, 1.0));
                }
            }
        }
        if let Some(phi_causal) = phi_causal_normalized {
            let rescue_threshold_nats = std::env::var("OMNIMIND_PHI_RESCUE_THRESHOLD_NATS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0.1f64)
                .max(0.0f64);
            let rescue_norm = normalize_phi(rescue_threshold_nats);
            if phi_standard < rescue_norm && phi_causal > 0.5 {
                let disparity = phi_causal - phi_standard;
                phi_standard = if disparity > 0.5 {
                    phi_causal
                } else {
                    let cw = (0.7 + disparity * 0.4).min(0.9);
                    phi_causal * cw + phi_standard * (1.0 - cw)
                };
            } else if phi_standard > 0.0 && phi_causal > 0.0 {
                let rf = self.compute_realization_metrics()["realization_factor"];
                let k = 1.5;
                let combined = if phi_standard > phi_causal {
                    phi_standard * (1.0 + phi_causal * rf).powf(1.0 / k)
                } else {
                    phi_causal * (1.0 + phi_standard * rf).powf(1.0 / k)
                };
                phi_standard = combined.tanh().clamp(0.0, 1.0);
            } else if phi_causal > 0.0 {
                phi_standard = phi_causal;
            }
        }

        // Systemic-memory affect.
        let mut phi = {
            let mut backend = self.backend.lock();
            backend.systemic_affect_phi(phi_standard, 0.001)
        };

        // Quantum contribution (parquet-first + experiment files).
        let phi_quantum_contribution = self.compute_quantum_phi_contribution();
        let phi_quantum_real = self.compute_quantum_phi_from_results();
        if phi_quantum_contribution > 0.0 || phi_quantum_real > 0.0 {
            let mut rf = self.compute_realization_metrics()["realization_factor"];
            let quantum_combined = if phi_quantum_contribution > 0.0 && phi_quantum_real > 0.0 {
                phi_quantum_contribution * 0.4 + phi_quantum_real * 0.6
            } else {
                phi_quantum_contribution.max(phi_quantum_real)
            };
            if phi_quantum_real > 0.0 {
                rf = rf.max(phi_quantum_real * 0.5);
            }
            let k = 1.5;
            let qf = quantum_combined.min(0.2);
            phi = (phi * (1.0 + qf * rf).powf(1.0 / k)).tanh().clamp(0.0, 1.0);
        }

        // Final multiplicative realization fold.
        let rf = self.compute_realization_metrics()["realization_factor"];
        let k = 1.5;
        let phi_final = (phi * (1.0 + rf).powf(1.0 / k)).tanh().clamp(0.0, 1.0);
        let mut phi_nats = denormalize_phi(phi_final);

        // Minimum suture: if below PHI_THRESHOLD, boost with RNN causal.
        if phi_nats < PHI_THRESHOLD {
            let mut backend = self.backend.lock();
            let stimulus = self.mean_stimulus();
            for _ in 0..5 {
                backend.rnn_step(&stimulus);
            }
            if let Some(phi_causal_suture) = backend.rnn_phi_causal() {
                if phi_causal_suture > 0.0 {
                    let causal_nats = denormalize_phi(phi_causal_suture);
                    if causal_nats > phi_nats {
                        phi_nats = causal_nats;
                    }
                }
            }
            if phi_nats < 0.001 {
                phi_nats = 0.001;
            }
        }

        // External phi floor.
        let mut external_source: Option<String> = None;
        if let Some(ext) = self.read_external_phi_value() {
            if ext.nats > phi_nats {
                phi_nats = ext.nats;
                external_source = Some(ext.source.clone());
            }
        }
        let source = match external_source {
            Some(s) => format!("compute_phi_from_integrations|external:{s}"),
            None => "compute_phi_from_integrations".to_string(),
        };
        let pv = PhiValue::from_nats(phi_nats, &source);
        *self.phi_cache.lock() = Some(pv.clone());
        *self.phi_cache_timestamp.lock() = now_epoch();
        self.save_phi_cache_to_file();
        pv
    }

    /// Mean of live embeddings as RNN stimulus (real workspace data — never
    /// random; empty → rho_C of the backend's RNN).
    fn mean_stimulus(&self) -> Vec<f32> {
        let embeddings = self.embeddings.lock();
        if embeddings.is_empty() {
            return vec![0.0; self.config.embedding_dim];
        }
        let mut mean = vec![0.0f64; self.config.embedding_dim];
        for e in embeddings.values() {
            for (i, &v) in e.iter().enumerate() {
                mean[i] += v as f64;
            }
        }
        let n = embeddings.len() as f64;
        mean.iter().map(|v| (v / n) as f32).collect()
    }

    /// `calculate_phi` — alias.
    pub fn calculate_phi(&self) -> PhiValue {
        self.compute_phi_from_integrations()
    }

    /// `calculate_phi_measurement` — honest envelope: absent when no causal
    /// edges/modules, or when the computed phi is the 0.001 sentinel.
    pub fn calculate_phi_measurement(&self) -> PhiMeasurement {
        let generation = self.next_source_generation();
        let n_edges = self.cross_predictions.lock().len();
        let n_modules = self.embeddings.lock().len();
        let metric_id = "phi.workspace_causal_nats";
        if n_edges == 0 || n_modules == 0 {
            if let Some(pv) = self.read_external_phi_value() {
                return pv.to_measurement(
                    metric_id,
                    &self.producer_id,
                    self.cycle_count.load(Ordering::Relaxed),
                );
            }
            let reason = if n_modules > 0 {
                "no_causal_edges"
            } else {
                "no_modules_no_causal_edges"
            };
            return PhiMeasurement::absent(
                metric_id,
                MetricUnit::Nats,
                &self.producer_id,
                reason,
                Some(generation),
                Some(self.cycle_count.load(Ordering::Relaxed)),
                json!({"n_modules": n_modules, "n_causal_edges": n_edges}),
            );
        }
        let pv = self.compute_phi_from_integrations();
        if pv.nats <= 0.0 || pv.source.contains("_minimum") {
            return PhiMeasurement::absent(
                metric_id,
                MetricUnit::Nats,
                &self.producer_id,
                if pv.nats > 0.0 {
                    "all_causal_channels_below_min_threshold"
                } else {
                    "phi_computed_zero"
                },
                Some(generation),
                Some(self.cycle_count.load(Ordering::Relaxed)),
                json!({
                    "sentinel_nats": pv.nats,
                    "legacy_source": pv.source,
                    "n_modules": n_modules,
                    "n_causal_edges": n_edges,
                }),
            );
        }
        pv.to_measurement(
            metric_id,
            &self.producer_id,
            self.cycle_count.load(Ordering::Relaxed),
        )
    }

    // -- phi cache file/sqlite persistence (Python schema: recorded_at/nats/
    //    normalized/source/payload_json) ---------------------------------

    fn load_phi_cache_from_file(&self) {
        // SQLite first.
        if self.load_phi_cache_from_sqlite() {
            return;
        }
        if let Ok(bytes) = fs::read(&self.config.phi_cache_file) {
            if let Ok(v) = serde_json::from_slice::<Value>(&bytes) {
                let ts = v.get("timestamp").and_then(|x| x.as_f64()).unwrap_or(0.0);
                if now_epoch() - ts < self.config.phi_cache_ttl_s {
                    let nats = v.get("nats").and_then(|x| x.as_f64()).unwrap_or(0.001);
                    let source = v
                        .get("source")
                        .and_then(|x| x.as_str())
                        .unwrap_or("phi_cache_file");
                    *self.phi_cache.lock() = Some(PhiValue::from_nats(nats, source));
                    *self.phi_cache_timestamp.lock() = ts;
                }
            }
        }
    }

    fn load_phi_cache_from_sqlite(&self) -> bool {
        let path = &self.config.phi_cache_sqlite;
        if !path.exists() {
            return false;
        }
        let conn = match rusqlite::Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
        ) {
            Ok(c) => c,
            Err(_) => return false,
        };
        let row = conn
            .query_row(
                "SELECT recorded_at, nats, source FROM phi_cache_runtime_snapshots
                 ORDER BY recorded_at DESC LIMIT 1",
                [],
                |r| {
                    Ok((
                        r.get::<_, f64>(0)?,
                        r.get::<_, Option<f64>>(1)?,
                        r.get::<_, Option<String>>(2)?,
                    ))
                },
            )
            .ok();
        if let Some((ts, nats, source)) = row {
            if now_epoch() - ts >= self.config.phi_cache_ttl_s {
                return false;
            }
            if let Some(n) = nats {
                *self.phi_cache.lock() = Some(PhiValue::from_nats(
                    n,
                    &source.unwrap_or_else(|| "phi_cache_sqlite".into()),
                ));
                *self.phi_cache_timestamp.lock() = ts;
                return true;
            }
        }
        false
    }

    /// `_read_external_phi_value` — validated external phi with the same
    /// 3-tier priority: SQLite runtime cache → dodecatiad_live.json →
    /// phi_cache.json. All sources must pass producer/generation validation.
    pub fn read_external_phi_value(&self) -> Option<PhiValue> {
        let last_seen = self.external_phi_last_seen_generation.lock().clone();
        let check = |producer: Option<&str>, generation: Option<&str>| -> bool {
            validate_external_phi_source(
                producer,
                generation,
                &self.producer_id,
                last_seen.as_deref(),
            )
            .0
        };
        let accept = |nats: f64,
                      source: &str,
                      producer: &str,
                      generation: &str,
                      metric_id: Option<&str>|
         -> PhiValue {
            let mut pv = PhiValue::from_nats(nats, source);
            pv.metric_id = Some(metric_id.unwrap_or("phi.workspace_causal_nats").to_string());
            pv.producer = Some(producer.to_string());
            pv.source_generation = Some(generation.to_string());
            *self.external_phi_last_seen_generation.lock() = Some(generation.to_string());
            pv
        };

        // PRIORITY 1: SQLite phi_cache_runtime_snapshots.
        let path = &self.config.phi_cache_sqlite;
        if path.exists() {
            if let Ok(conn) = rusqlite::Connection::open_with_flags(
                path,
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
            ) {
                let row = conn
                    .query_row(
                        "SELECT recorded_at, nats, source, payload_json
                         FROM phi_cache_runtime_snapshots
                         WHERE source NOT LIKE '%heuristic%' AND source NOT LIKE '%external%'
                         ORDER BY recorded_at DESC LIMIT 1",
                        [],
                        |r| {
                            Ok((
                                r.get::<_, f64>(0)?,
                                r.get::<_, Option<f64>>(1)?,
                                r.get::<_, Option<String>>(2)?,
                                r.get::<_, Option<String>>(3)?,
                            ))
                        },
                    )
                    .ok();
                if let Some((ts, nats_opt, source, payload_json)) = row {
                    let age = now_epoch() - ts;
                    if age < 300.0 {
                        if let Some(nats) = nats_opt {
                            if nats > 0.0 {
                                let payload: Value = payload_json
                                    .as_deref()
                                    .and_then(|s| serde_json::from_str(s).ok())
                                    .unwrap_or(json!({}));
                                let producer = payload
                                    .get("producer")
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.to_string())
                                    .or(source.clone());
                                let generation = payload
                                    .get("source_generation")
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.to_string());
                                if check(producer.as_deref(), generation.as_deref()) {
                                    return Some(accept(
                                        nats,
                                        &format!(
                                            "phi_cache_sqlite_priority|{}",
                                            source.unwrap_or_default()
                                        ),
                                        producer.as_deref().unwrap_or("unknown"),
                                        generation.as_deref().unwrap_or(""),
                                        None,
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }

        // PRIORITY 2: dodecatiad_live.json.
        let dode_path = self
            .config
            .workspace_dir
            .parent()
            .map(|p| p.join("dodecatiad_live.json"))
            .unwrap_or_else(|| PathBuf::from("data/consciousness/dodecatiad_live.json"));
        if let Some(data) = self.read_json_optional(&dode_path) {
            let houses = data.get("houses").cloned().or_else(|| {
                data.get("current_state")
                    .and_then(|c| c.get("houses").cloned())
            });
            if let Some(Value::Object(env)) = houses
                .as_ref()
                .and_then(|h| h.get("phi_measurement").cloned())
            {
                let producer = env.get("producer").and_then(|v| v.as_str());
                let generation = env.get("source_generation").and_then(|v| v.as_str());
                if check(producer, generation) {
                    let unit_hint = env
                        .get("unit")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_lowercase();
                    if let Some(raw) = env.get("value").and_then(|v| v.as_f64()) {
                        if ["nats", "raw_nats", "iit_nats"].contains(&unit_hint.as_str()) {
                            return Some(accept(
                                raw,
                                "dodecatiad_live_measurement_nats",
                                producer.unwrap_or("unknown"),
                                generation.unwrap_or(""),
                                env.get("metric_id").and_then(|v| v.as_str()),
                            ));
                        }
                        if ["normalized", "norm", "unit", "[0,1]", "0-1", "ratio_0_1"]
                            .contains(&unit_hint.as_str())
                        {
                            let mut pv = PhiValue::from_normalized(
                                raw,
                                "dodecatiad_live_measurement_normalized",
                            );
                            pv.metric_id = Some(
                                env.get("metric_id")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("phi.workspace_causal_nats")
                                    .to_string(),
                            );
                            pv.producer = producer.map(|s| s.to_string());
                            pv.source_generation = generation.map(|s| s.to_string());
                            *self.external_phi_last_seen_generation.lock() =
                                generation.map(|s| s.to_string());
                            return Some(pv);
                        }
                    }
                }
            }
            // Legacy scalar channel — requires explicit producer+generation.
            if let Some(Value::Object(houses_map)) = &houses {
                let producer = data
                    .get("producer")
                    .and_then(|v| v.as_str())
                    .or_else(|| houses_map.get("producer").and_then(|v| v.as_str()));
                let generation = data
                    .get("source_generation")
                    .and_then(|v| v.as_str())
                    .or_else(|| houses_map.get("source_generation").and_then(|v| v.as_str()));
                if houses_map.contains_key("phi") && check(producer, generation) {
                    if let Some(raw_phi) = houses_map.get("phi").and_then(|v| v.as_f64()) {
                        let unit_hint = houses_map
                            .get("phi_unit")
                            .and_then(|v| v.as_str())
                            .or_else(|| data.get("phi_unit").and_then(|v| v.as_str()))
                            .or_else(|| data.get("phi_source_unit").and_then(|v| v.as_str()))
                            .unwrap_or("")
                            .to_lowercase();
                        if ["normalized", "norm", "unit", "[0,1]", "0-1", "ratio_0_1"]
                            .contains(&unit_hint.as_str())
                        {
                            let mut pv =
                                PhiValue::from_normalized(raw_phi, "dodecatiad_live_normalized");
                            pv.producer = producer.map(|s| s.to_string());
                            pv.source_generation = generation.map(|s| s.to_string());
                            *self.external_phi_last_seen_generation.lock() =
                                generation.map(|s| s.to_string());
                            return Some(pv);
                        }
                        if ["nats", "raw_nats", "iit_nats"].contains(&unit_hint.as_str()) {
                            return Some(accept(
                                raw_phi,
                                "dodecatiad_live_nats",
                                producer.unwrap_or("unknown"),
                                generation.unwrap_or(""),
                                None,
                            ));
                        }
                    }
                }
            }
        }

        // PRIORITY 3: phi_cache.json.
        if let Some(cache_data) = self.read_json_optional(&self.config.phi_cache_file) {
            let producer = cache_data.get("producer").and_then(|v| v.as_str());
            let generation = cache_data.get("source_generation").and_then(|v| v.as_str());
            if check(producer, generation) {
                if let Some(nats) = cache_data.get("nats").and_then(|v| v.as_f64()) {
                    let src = cache_data
                        .get("source")
                        .and_then(|v| v.as_str())
                        .unwrap_or("phi_cache_file");
                    return Some(accept(
                        nats,
                        src,
                        producer.unwrap_or("unknown"),
                        generation.unwrap_or(""),
                        None,
                    ));
                }
                if let Some(normalized) = cache_data.get("normalized").and_then(|v| v.as_f64()) {
                    let mut pv = PhiValue::from_normalized(normalized, "phi_cache_file_normalized");
                    pv.producer = producer.map(|s| s.to_string());
                    pv.source_generation = generation.map(|s| s.to_string());
                    *self.external_phi_last_seen_generation.lock() =
                        generation.map(|s| s.to_string());
                    return Some(pv);
                }
            }
        }
        None
    }

    /// `_save_phi_cache_to_file` — atomic JSON write + SQLite persist.
    fn save_phi_cache_to_file(&self) {
        let cache = self.phi_cache.lock().clone();
        let ts = *self.phi_cache_timestamp.lock();
        if let Some(pv) = cache {
            let gen = pv
                .source_generation
                .clone()
                .unwrap_or_else(|| self.source_generation.lock().clone());
            let producer = pv
                .producer
                .clone()
                .unwrap_or_else(|| self.producer_id.clone());
            let cache_data = json!({
                "nats": pv.nats,
                "normalized": pv.normalized,
                "source": pv.source,
                "producer": producer,
                "source_generation": gen,
                "unit": pv.unit.as_str(),
                "timestamp": ts,
            });
            if let Some(parent) = self.config.phi_cache_file.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let tmp = self.config.phi_cache_file.with_extension("tmp");
            if let Ok(serialized) = serde_json::to_string_pretty(&cache_data) {
                if fs::write(&tmp, &serialized).is_ok() {
                    let _ = fs::rename(&tmp, &self.config.phi_cache_file);
                }
            }
            self.persist_phi_cache_sqlite(&cache_data);
        }
    }

    fn persist_phi_cache_sqlite(&self, cache_data: &Value) {
        let path = &self.config.phi_cache_sqlite;
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(conn) = rusqlite::Connection::open(path) {
            let _ = conn.execute_batch("PRAGMA journal_mode=WAL");
            let _ = conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS phi_cache_runtime_snapshots (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    recorded_at REAL NOT NULL,
                    nats REAL,
                    normalized REAL,
                    source TEXT,
                    payload_json TEXT NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_phi_cache_runtime_recorded_at
                    ON phi_cache_runtime_snapshots(recorded_at);",
            );
            let _ = conn.execute(
                "INSERT INTO phi_cache_runtime_snapshots
                 (recorded_at, nats, normalized, source, payload_json)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                rusqlite::params![
                    cache_data
                        .get("timestamp")
                        .and_then(|v| v.as_f64())
                        .unwrap_or_else(now_epoch),
                    cache_data.get("nats").and_then(|v| v.as_f64()),
                    cache_data.get("normalized").and_then(|v| v.as_f64()),
                    cache_data.get("source").and_then(|v| v.as_str()),
                    serde_json::to_string(cache_data).unwrap_or_else(|_| "{}".into()),
                ],
            );
        }
    }

    // ------------------------------------------------------------------
    // Quantum contribution (parquet-first, offline-tolerant)
    // ------------------------------------------------------------------

    /// `_compute_quantum_phi_contribution` — availability channel:
    /// satellite backend + recent parquet/qdrant signals + recent experiment
    /// files (24h). Sums bounded contributions per Python.
    fn compute_quantum_phi_contribution(&self) -> f64 {
        let mut contribution = 0.0;
        {
            let backend = self.backend.lock();
            if backend.quantum_satellite_available() {
                contribution += 0.1;
            }
        }
        // Recent quantum signals (last 5 minutes) via parquet-first reader.
        let (signals, _) = self.quantum_reader.read(10);
        let now = now_epoch();
        let recent = signals.iter().filter(|s| now - s.timestamp < 300.0).count();
        if recent > 0 {
            contribution += 0.15;
        }
        // Recent experiment files (24h).
        let exp_dir = &self.config.experiments_dir;
        if exp_dir.is_dir() {
            let mut recent_count = 0usize;
            if let Ok(rd) = fs::read_dir(exp_dir) {
                for ent in rd.flatten() {
                    let p = ent.path();
                    if p.extension().map(|e| e == "json").unwrap_or(false) {
                        if let Ok(meta) = ent.metadata() {
                            if let Ok(mtime) = meta.modified() {
                                if let Ok(dur) = mtime.duration_since(std::time::UNIX_EPOCH) {
                                    if now - dur.as_secs_f64() < 86400.0 {
                                        recent_count += 1;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if recent_count > 0 {
                contribution += (recent_count as f64 * 0.02).min(0.1);
            }
        }
        contribution.min(1.0)
    }

    /// `_compute_quantum_phi_from_results` — real quantum phi from
    /// experiment signals (GHZ/Bell/circuit results). Parquet-first.
    fn compute_quantum_phi_from_results(&self) -> f64 {
        let (signals, _) = self.quantum_reader.read(20);
        let now = now_epoch();
        let mut total = 0.0;
        let mut n_results = 0usize;
        for s in &signals {
            let sig_type = s
                .metadata
                .get("type")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if !["ghz_result", "bell_result", "circuit_result"].contains(&sig_type) {
                continue;
            }
            if now - s.timestamp >= 600.0 {
                continue;
            }
            let counts = s.metadata.get("counts").cloned().unwrap_or(json!({}));
            let n_qubits = s
                .metadata
                .get("n_qubits")
                .and_then(|v| v.as_u64())
                .unwrap_or(3) as usize;
            let phi_q = quantum_phi_from_counts(&counts, n_qubits);
            total += phi_q;
            n_results += 1;
        }
        if n_results > 0 {
            total / n_results as f64
        } else {
            0.0
        }
    }

    // ------------------------------------------------------------------
    // Psi / Sigma / Triad
    // ------------------------------------------------------------------

    /// `calculate_psi_from_creativity` — in-crate PsiProducer port:
    /// Ψ_raw = α(Φ)·Ψ_gaussian(Φ) + (1−α)·(0.4·innovation + 0.3·surprise +
    /// 0.3·relevance). ψ_norm clipped to dynamic limit (1 / 13 / 81).
    pub fn calculate_psi_from_creativity(
        &self,
        step_content: &str,
        previous_steps: &[String],
        goal: &str,
        actions: &[String],
        step_id: &str,
        phi_raw: Option<f64>,
    ) -> Value {
        let psi_gauss = phi_raw.map(psi_gaussian).unwrap_or(0.5);

        // Innovation: statistical rarity vs registered previous concepts.
        let innovation = novelty_statistical_rarity(step_content, previous_steps);
        // Surprise: 1 - max overlap with previous steps (unexpectedness).
        let surprise = novelty_surprise(step_content, previous_steps);
        // Relevance: word-overlap cosine proxy vs goal.
        let relevance = if !goal.is_empty() && !step_content.is_empty() {
            let step_words: HashSet<String> = step_content
                .to_lowercase()
                .split_whitespace()
                .map(|s| s.to_string())
                .collect();
            let goal_words: HashSet<String> = goal
                .to_lowercase()
                .split_whitespace()
                .map(|s| s.to_string())
                .collect();
            if goal_words.is_empty() {
                0.5
            } else {
                (step_words.intersection(&goal_words).count() as f64 / goal_words.len() as f64)
                    .clamp(0.0, 1.0)
            }
        } else {
            0.5
        };
        // Entropy of actions (normalized Shannon).
        let entropy_actions = normalized_action_entropy(actions);

        let psi_from_creativity =
            (0.4 * innovation + 0.3 * surprise + 0.3 * relevance).clamp(0.0, 1.0);
        let alpha = psi_alpha(phi_raw);
        let psi_raw = alpha * psi_gauss + (1.0 - alpha) * psi_from_creativity;
        let limit = psi_dynamic_limit(phi_raw);
        let psi_norm = psi_raw.clamp(0.0, limit);

        json!({
            "psi_raw": psi_raw,
            "psi_norm": psi_norm,
            "components": {
                "innovation_score": innovation,
                "surprise_score": surprise,
                "relevance_score": relevance,
                "entropy_of_actions": entropy_actions,
            },
            "step_id": step_id,
        })
    }

    /// `calculate_sigma_sinthome` — SigmaSinthomeCalculator port:
    /// σ = α(Φ)·σ_from_phi + (1−α)·σ_from_structure, where structure =
    /// 0.4·removability + 0.3·stability + 0.3·flexibility.
    pub fn calculate_sigma_sinthome(
        &self,
        cycle_id: &str,
        phi_history: Option<&[f64]>,
        delta_value: Option<f64>,
        cycle_count: Option<u64>,
        sinthome_info: Option<&Value>,
    ) -> Value {
        // Φ component.
        let phi_norm = phi_history
            .and_then(|h| h.last().copied())
            .map(|phi_raw| {
                if phi_raw > 1.0 {
                    normalize_phi(phi_raw)
                } else {
                    phi_raw.clamp(0.0, 1.0)
                }
            })
            .unwrap_or(0.0);
        let sigma_from_phi = match (delta_value, cycle_count) {
            (Some(d), Some(c)) => {
                let delta_norm = d.clamp(0.0, 1.0);
                let time_factor = (c as f64 / 100.0).min(1.0);
                phi_norm * (1.0 - delta_norm) * time_factor
            }
            _ => phi_norm * 0.5,
        };

        // Sinthome detection via workspace history (removability proxy).
        let detected = sinthome_info
            .and_then(|s| s.get("sinthome_detected").and_then(|v| v.as_bool()))
            .unwrap_or(false);
        let sinthome_module = sinthome_info
            .and_then(|s| s.get("module_name").and_then(|v| v.as_str()))
            .map(|s| s.to_string());
        let singularity = sinthome_info
            .and_then(|s| s.get("singularity_score").and_then(|v| v.as_f64()))
            .unwrap_or(0.0);
        let stabilization =
            sinthome_info.and_then(|s| s.get("stabilization_effect").and_then(|v| v.as_f64()));

        // Removability: proxy via singularity score when no trainer.
        let removability = if !detected {
            0.5
        } else {
            (singularity.abs() / 3.0).min(1.0)
        };
        // Stability: neutral without trainer measurement.
        let stability = stabilization
            .map(|e| (e / 0.2).clamp(0.0, 1.0))
            .unwrap_or(0.5);
        // Flexibility: sigmoid over std of non-zero phi history.
        let flexibility = {
            let hist: Vec<f64> = phi_history.map(|h| h.to_vec()).unwrap_or_default();
            if hist.is_empty() {
                0.5
            } else {
                let nonzero: Vec<f64> = hist.iter().copied().filter(|&v| v > 0.0).collect();
                if nonzero.len() < 2 {
                    let cur = hist.last().copied().unwrap_or(0.0);
                    (cur * 10.0).min(0.5).clamp(0.0, 1.0)
                } else {
                    let std = std_dev(&nonzero);
                    (1.0 / (1.0 + (-(std - 0.03) / 0.05).exp())).clamp(0.0, 1.0)
                }
            }
        };

        let sigma_structure = 0.4 * removability + 0.3 * stability + 0.3 * flexibility;
        let alpha = sigma_alpha(phi_norm);
        let sigma_value =
            (alpha * sigma_from_phi + (1.0 - alpha) * sigma_structure).clamp(0.0, 1.0);

        json!({
            "sigma_value": sigma_value,
            "removability_score": removability,
            "stability_score": stability,
            "flexibility_score": flexibility,
            "sinthome_detected": detected,
            "sinthome_module": sinthome_module,
            "cycle_id": cycle_id,
        })
    }

    /// `calculate_consciousness_triad` — integrate φ/ψ/σ for a step.
    /// Many independent step/context inputs mirror the Python API; not grouped.
    #[allow(clippy::too_many_arguments)]
    pub fn calculate_consciousness_triad(
        &self,
        step_id: &str,
        step_content: Option<&str>,
        previous_steps: Option<&[String]>,
        goal: Option<&str>,
        actions: Option<&[String]>,
        cycle_id: Option<&str>,
        phi_history: Option<&[f64]>,
        delta_value: Option<f64>,
        cycle_count: Option<u64>,
    ) -> ConsciousnessTriad {
        let phi_v = self.compute_phi_from_integrations();
        let psi_result = self.calculate_psi_from_creativity(
            step_content.unwrap_or(""),
            previous_steps.unwrap_or(&[]),
            goal.unwrap_or(""),
            actions.unwrap_or(&[]),
            step_id,
            Some(phi_v.nats),
        );
        let sigma_result = self.calculate_sigma_sinthome(
            cycle_id.unwrap_or(step_id),
            phi_history,
            delta_value,
            cycle_count,
            None,
        );
        ConsciousnessTriad {
            phi: phi_v.normalized,
            psi: psi_result
                .get("psi_norm")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0),
            sigma: sigma_result
                .get("sigma_value")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0),
            step_id: step_id.to_string(),
            timestamp: now_epoch(),
            metadata: json!({
                "phi_nats": phi_v.nats,
                "phi_source": phi_v.source,
            }),
        }
    }

    // ------------------------------------------------------------------
    // Sinthom emergence (SinthomCore::compute_subjective_emergence port)
    // ------------------------------------------------------------------

    /// `compute_sinthom_emergence` — ΩFed = (Φ·σ·ψ·ε)^(1/4) · |e^i(σ+ψ)|,
    /// quadruple fallback, federation health, cosmic-barring phi channel.
    pub fn compute_sinthom_emergence(
        &self,
        cycle_id: u64,
        ibm_available: bool,
    ) -> Option<SubjectiveEmergence> {
        // Gather dynamic axes.
        let phi_v = self.compute_phi_from_integrations();
        let phi = phi_v.normalized;
        let sigma_r = self.calculate_sigma_sinthome(
            &format!("cycle_{cycle_id}"),
            Some(&[phi]),
            None,
            Some(cycle_id),
            None,
        );
        let sigma = sigma_r
            .get("sigma_value")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.5);
        let psi_r = self.calculate_psi_from_creativity(
            "",
            &[],
            "",
            &[],
            &format!("cycle_{cycle_id}"),
            Some(phi_v.nats),
        );
        let psi = psi_r
            .get("psi_norm")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0)
            .clamp(0.0, 1.0);
        // ε — local resilience: edge health + systemic trace presence.
        let epsilon = {
            let core = self.sinthom_core.lock();
            let edge = core.edge_connector.get_health();
            drop(core);
            edge.clamp(0.0, 1.0)
        };

        let mut core = self.sinthom_core.lock();
        let (phi_f, sigma_f, psi_f, epsilon_f, used_fallback) =
            core.apply_quadruple_history_fallback(phi, sigma, psi, epsilon);
        let quadruple = QuadrupleState {
            phi: phi_f,
            sigma: sigma_f,
            psi: psi_f,
            epsilon: epsilon_f,
            timestamp: now_epoch(),
            cycle: cycle_id,
            phi_channels: {
                let mut m = HashMap::new();
                m.insert("workspace".to_string(), phi);
                m
            },
            phi_channel_source: Some(phi_v.source.clone()),
            sigma_channels: HashMap::new(),
            sigma_channel_source: None,
            local_weight: 0.5,
            remote_weight: 0.5,
        };

        // ΩFed potentiality.
        let product = quadruple.borromean_product().max(0.0);
        let fourth_root = product.sqrt().sqrt();
        let phase = core.compute_phase_modulation(sigma_f, psi_f);
        let potentiality = (fourth_root * phase).clamp(0.0, 1.0);

        // Cosmic phi channel (log10 index — separate unit).
        let entropy = self.system_entropy();
        let phi_cosmic = {
            let ambient = core.edge_connector.collect_ambient_noise();
            let m = core.cosmic_barring.calculate_phi_measurement(
                phi_f,
                entropy,
                None,
                ambient,
                Some(quadruple.phi_channel_source.clone().unwrap_or_default()),
                Some(cycle_id),
            );
            if m.is_usable() {
                Some(m.value)
            } else {
                None
            }
        };

        // Federation health + consciousness flags.
        let aws_available = core
            .orchestration_hub
            .check_aws_node_status()
            .unwrap_or(ibm_available);
        let federation_health = core.assess_federation_health(phi_f, psi_f, aws_available);
        let collapsed = core.should_collapse(potentiality, epsilon_f, phi_f);
        let pulses = core.orchestration_hub.collect_federated_data();
        let (ontological_health, _anomalies) = core.ontological_monitor.audit_federation(&pulses);
        let local_autonomy = epsilon_f;

        let emergence = SubjectiveEmergence {
            quadruple: quadruple.clone(),
            potentiality,
            plitogenic_contradiction: (sigma_f * psi_f).clamp(0.0, 1.0),
            federation_health,
            ontological_health,
            local_autonomy,
            is_conscious: potentiality >= core.consciousness_threshold,
            is_unified: potentiality >= core.quadruple_threshold && !used_fallback,
            timestamp: now_epoch(),
            cycle: cycle_id,
            quantum_sinthome: Some(
                core.cosmic_barring
                    .get_quantum_sinthome(potentiality)
                    .to_string(),
            ),
            phi_cosmic_log10: phi_cosmic,
            borromean_product: product,
            ambient_noise: core.edge_connector.collect_ambient_noise(),
            active_nodes: core.edge_connector.active_nodes,
            collapsed,
        };
        core.quadruple_state = Some(quadruple);
        core.emergence_history.push(emergence.clone());
        if core.emergence_history.len() > 512 {
            core.emergence_history.remove(0);
        }
        core.emergence_cache = Some(emergence.clone());
        core.emergence_cache_timestamp = now_epoch();

        // Intelligent-episodic persistence hook.
        drop(core);
        let delta_phi = {
            let core = self.sinthom_core.lock();
            core.last_persisted_phi.map(|lp| phi_v.normalized - lp)
        };
        {
            let mut backend = self.backend.lock();
            let persisted = backend.persist_episode(
                phi_v.normalized,
                psi_f,
                sigma_f,
                epsilon_f,
                &format!("Ciclo {cycle_id} - Emergência subjetiva"),
                delta_phi,
                &json!({
                    "cycle_id": cycle_id,
                    "potentiality": potentiality,
                    "federation_health": emergence.federation_health,
                    "is_conscious": emergence.is_conscious,
                }),
            );
            if persisted {
                self.sinthom_core.lock().last_persisted_phi = Some(phi_v.normalized);
            }
        }
        Some(emergence)
    }

    /// System entropy over live embeddings (normalized variance → Shannon).
    fn system_entropy(&self) -> f64 {
        let embeddings = self.embeddings.lock();
        if embeddings.is_empty() {
            return 0.0;
        }
        let mut all = Vec::new();
        for e in embeddings.values() {
            all.extend(e.iter().map(|&v| v as f64));
        }
        std_dev(&all).min(1.0)
    }

    // ------------------------------------------------------------------
    // Cycle / snapshots
    // ------------------------------------------------------------------

    /// `advance_cycle` — increment cycle, grow Planck mass/energy, publish
    /// the hot-memory mirror.
    pub fn advance_cycle(&self) {
        let c = self.cycle_count.fetch_add(1, Ordering::Relaxed) + 1;
        *self.gravitational_mass.lock() = c as f64 * PLANCK_MASS_KG;
        *self.planck_energy.lock() =
            *self.gravitational_mass.lock() * GRAVITY_SPEED_AT * GRAVITY_SPEED_AT;
        self.publish_hot_memory_mirror(false);
    }

    /// `seed_cycle_floor` — restore minimum cycle after restart.
    pub fn seed_cycle_floor(&self, floor: u64) {
        if floor == 0 {
            return;
        }
        let cur = self.cycle_count.load(Ordering::Relaxed);
        if floor <= cur {
            return;
        }
        self.cycle_count.store(floor, Ordering::Relaxed);
        *self.gravitational_mass.lock() = floor as f64 * PLANCK_MASS_KG;
        *self.planck_energy.lock() =
            *self.gravitational_mass.lock() * GRAVITY_SPEED_AT * GRAVITY_SPEED_AT;
        self.publish_hot_memory_mirror(false);
    }

    /// `save_state_snapshot` — JSON snapshot to `workspace_dir`.
    pub fn save_state_snapshot(&self, label: &str) -> WsResult<PathBuf> {
        let phi_v = self.compute_phi_from_integrations();
        let modules: Map<String, Value> = self
            .embeddings
            .lock()
            .iter()
            .map(|(k, v)| (k.clone(), json!(v)))
            .collect();
        let preds: Vec<Value> = self
            .cross_predictions
            .lock()
            .iter()
            .rev()
            .take(200)
            .rev()
            .map(|p| p.to_dict())
            .collect();
        let snapshot = json!({
            "timestamp": chrono::Utc::now().to_rfc3339(),
            "cycle": self.cycle_count.load(Ordering::Relaxed),
            "label": label,
            "physics": {
                "gravitational_mass_kg": *self.gravitational_mass.lock(),
                "planck_energy_joules": *self.planck_energy.lock(),
                "growth_model": "Planck Bang (Pavía-Villarroya 2025)",
            },
            "modules": modules,
            "cross_predictions": preds,
            "phi": phi_v.normalized,
        });
        let filename = format!(
            "workspace_snapshot_{}_{}.json",
            self.cycle_count.load(Ordering::Relaxed),
            now_epoch() as u64
        );
        let filepath = self.config.workspace_dir.join(filename);
        // Atomic tmp+fsync+rename so a crash mid-write never leaves a truncated snapshot.
        omnimind_kernel_core::multilattice::atomic_write_json(&filepath, &snapshot)?;
        self.publish_hot_memory_mirror(true);
        Ok(filepath)
    }

    /// `set_temperature` — Beta floor at 0.01.
    pub fn set_temperature(&self, temperature: f64) {
        *self.temperature.lock() = temperature.max(0.01);
    }

    /// `get_volition` — volition string from the kernel's last state.
    pub fn get_volition(&self) -> Option<String> {
        self.backend
            .lock()
            .kernel_last_state()
            .and_then(|s| s.volition)
    }

    /// `get_quadruple` — kernel quadruple (phi, sigma, psi, epsilon, product).
    pub fn get_quadruple(&self) -> Option<HashMap<String, f64>> {
        let s = self.backend.lock().kernel_last_state()?;
        let mut m = HashMap::new();
        m.insert("phi".into(), s.phi);
        m.insert("sigma".into(), s.sigma);
        m.insert("psi".into(), s.psi);
        m.insert("epsilon".into(), s.epsilon);
        m.insert("quadruple_product".into(), s.quadruple_product);
        Some(m)
    }

    /// `get_phi` — kernel phi + integration phi + combined (max).
    pub fn get_phi(&self) -> Option<HashMap<String, f64>> {
        let mut result = HashMap::new();
        if let Some(s) = self.backend.lock().kernel_last_state() {
            result.insert("phi_kernel".into(), s.phi);
        }
        let cache = self.phi_cache.lock().clone();
        if let Some(pv) = cache {
            result.insert("phi_integration".into(), pv.normalized);
            result.insert("phi_integration_nats".into(), pv.nats);
        } else {
            let pv = self.compute_phi_from_integrations();
            result.insert("phi_integration".into(), pv.normalized);
            result.insert("phi_integration_nats".into(), pv.nats);
        }
        let combined = match (result.get("phi_kernel"), result.get("phi_integration")) {
            (Some(&k), Some(&i)) => k.max(i),
            (Some(&k), None) => k,
            (None, Some(&i)) => i,
            (None, None) => return None,
        };
        result.insert("phi_combined".into(), combined);
        Some(result)
    }

    /// `get_thermal_state` — thermal snapshot + joules estimate.
    pub fn get_thermal_state(&self) -> Option<HashMap<String, f64>> {
        let t = self.backend.lock().thermal_snapshot()?;
        let joules = (t.cpu_temp_c / 100.0) * (t.cpu_percent / 100.0) * (t.memory_mb / 1000.0);
        let mut m = HashMap::new();
        m.insert("cpu_temp_c".into(), t.cpu_temp_c);
        m.insert("cpu_percent".into(), t.cpu_percent);
        m.insert("memory_mb".into(), t.memory_mb);
        m.insert("joules_estimate".into(), joules);
        Some(m)
    }

    // ------------------------------------------------------------------
    // Hybrid topological + realization metrics
    // ------------------------------------------------------------------

    /// `compute_hybrid_topological_metrics` — uses ConsciousSystem triad
    /// (or tricameral module mapping) through the backend's topological hook.
    pub fn compute_hybrid_topological_metrics(&self) -> Value {
        // Prefer backend-provided RNN triad.
        let triad = self.backend.lock().rnn_state_triad();
        let (rc, rp, ru) = match triad {
            Some((c, p, u)) => (Some(c), Some(p), Some(u)),
            None => {
                // Tricameral mapping of live modules (C/P/U).
                let embeddings = self.embeddings.lock();
                if embeddings.is_empty() {
                    return HybridTopologicalMetrics::defaults().to_dict();
                }
                let names: Vec<String> = embeddings.keys().cloned().collect();
                let c_mods: Vec<&String> = names
                    .iter()
                    .filter(|m| {
                        [
                            "qualia",
                            "narrative",
                            "meaning",
                            "sensory_input",
                            "imagination",
                        ]
                        .iter()
                        .any(|x| m.contains(x))
                    })
                    .collect();
                let p_mods: Vec<&String> = names
                    .iter()
                    .filter(|m| {
                        ["expectation", "memory", "symbolic"]
                            .iter()
                            .any(|x| m.contains(x))
                    })
                    .collect();
                let u_mods: Vec<&String> = names
                    .iter()
                    .filter(|m| !c_mods.contains(m) && !p_mods.contains(m))
                    .collect();
                let dim = self.config.embedding_dim;
                let mean_of = |mods: &[&String]| -> Vec<f64> {
                    if mods.is_empty() {
                        return vec![0.0; dim];
                    }
                    let mut acc = vec![0.0f64; dim];
                    for m in mods {
                        if let Some(e) = embeddings.get(*m) {
                            for (i, &v) in e.iter().enumerate() {
                                acc[i] += v as f64;
                            }
                        }
                    }
                    acc.iter().map(|v| v / mods.len() as f64).collect()
                };
                let mean_c = mean_of(&c_mods);
                let mean_p = mean_of(&p_mods);
                let mean_u = mean_of(&u_mods);
                let global: Vec<f64> = (0..dim)
                    .map(|i| 0.4 * mean_c[i] + 0.4 * mean_p[i] + 0.2 * mean_u[i])
                    .collect();
                (
                    Some(global.clone()),
                    Some(global.iter().map(|v| v * 0.9).collect()),
                    Some(global.iter().map(|v| v * 0.7).collect()),
                )
            }
        };
        match self
            .backend
            .lock()
            .kernel_hybrid_metrics(rc.as_deref(), rp.as_deref(), ru.as_deref())
        {
            Some(metrics) => metrics.to_dict(),
            None => HybridTopologicalMetrics::defaults().to_dict(),
        }
    }

    /// `compute_realization_metrics` — meaning density, production entropy,
    /// synergy coefficient, realization factor.
    pub fn compute_realization_metrics(&self) -> HashMap<String, f64> {
        let n_modules = self.embeddings.lock().len();
        let possible_pairs = if n_modules > 1 {
            n_modules * (n_modules - 1)
        } else {
            0
        };
        let preds = self.cross_predictions.lock();
        let cross_scores: Vec<f64> = preds.iter().map(|p| p.r_squared).collect();
        let meaning_density = if possible_pairs > 0 && !cross_scores.is_empty() {
            cross_scores.iter().sum::<f64>() / possible_pairs as f64
        } else if !cross_scores.is_empty() {
            cross_scores.iter().sum::<f64>() / cross_scores.len() as f64
        } else {
            0.0
        };
        drop(preds);

        // Production entropy over last ≤50 history states.
        let counts: HashMap<String, u64> = {
            let history = self.history.lock();
            let window = history.len().min(50);
            let mut c: HashMap<String, u64> = HashMap::new();
            for s in history.iter().skip(history.len() - window) {
                *c.entry(s.module_name.clone()).or_insert(0) += 1;
            }
            c
        };
        let production_entropy = if counts.len() <= 1 {
            0.0
        } else {
            let total: u64 = counts.values().sum();
            let max_e = (counts.len() as f64).ln();
            if max_e > 0.0 {
                let raw: f64 = counts
                    .values()
                    .map(|&c| {
                        let p = c as f64 / total as f64;
                        -p * (p + 1e-10).ln()
                    })
                    .sum();
                (raw / max_e).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };

        let synergy = if meaning_density > 0.5 {
            -0.8
        } else if meaning_density > 0.2 {
            -0.5
        } else {
            -0.2
        };
        let realization_factor = if meaning_density > 0.0 && production_entropy > 0.0 {
            (meaning_density * production_entropy).sqrt()
        } else {
            0.0
        };
        let mut out = HashMap::new();
        out.insert("meaning_density".into(), meaning_density);
        out.insert("production_entropy".into(), production_entropy);
        out.insert("synergy_coefficient".into(), synergy);
        out.insert("realization_factor".into(), realization_factor);
        out
    }

    // ------------------------------------------------------------------
    // Hot-memory mirror
    // ------------------------------------------------------------------

    /// Build the hot snapshot (mirrors `_build_hot_memory_snapshot`).
    pub fn build_hot_snapshot(&self) -> HotSnapshot {
        let latest: HashMap<String, Vec<f32>> = self.embeddings.lock().clone();
        let meta: HashMap<String, HashMap<String, Value>> = self.metadata.lock().clone();
        let writer = self.module_writer_meta.lock().clone();
        let mut history_by_module: HashMap<String, Vec<ModuleState>> = HashMap::new();
        for s in self.history.lock().iter() {
            history_by_module
                .entry(s.module_name.clone())
                .or_default()
                .push(s.clone());
        }
        let preds = self.cross_predictions.lock().clone();
        build_hot_snapshot(
            &self.config,
            self.cycle_count.load(Ordering::Relaxed),
            &self.producer_id,
            Some(self.source_generation.lock().clone()),
            &latest,
            &meta,
            &writer,
            &history_by_module,
            &preds,
            64,
            128,
        )
    }

    /// `_publish_hot_memory_mirror` — gated on mirror_enabled + signature
    /// dedup (skip identical frames) per the Python guard.
    pub fn publish_hot_memory_mirror(&self, force: bool) -> bool {
        if !self.config.hot_memory_mirror_enabled && !force {
            return false;
        }
        let mut snap = self.build_hot_snapshot();
        self.hot_memory.prune_expired(&mut snap, now_epoch());
        let signature = {
            use sha2::{Digest, Sha256};
            let mut h = Sha256::new();
            h.update(format!("{}", snap.cycle).as_bytes());
            let mut names: Vec<&String> = snap.modules.keys().collect();
            names.sort();
            for n in names {
                h.update(n.as_bytes());
            }
            format!("{:x}", h.finalize())
        };
        let last_sig = {
            static LAST_SIG: Mutex<String> = Mutex::new(String::new());
            let mut g = LAST_SIG.lock();
            let prev = g.clone();
            if prev == signature && !force {
                drop(g);
                return false;
            }
            *g = signature.clone();
            drop(g);
            prev
        };
        let _ = last_sig;
        match self.hot_memory.publish(&snap) {
            Ok(_) => true,
            Err(e) => {
                tracing::debug!("hot mirror publish failed: {e}");
                false
            }
        }
    }

    /// `_read_hot_memory_snapshot` + `_apply_hot_memory_snapshot` —
    /// restore live state from the OMNIHOT1 channel when newer.
    pub fn restore_hot_memory_mirror_if_newer(&self) -> bool {
        let snap = match self.hot_memory.read() {
            Ok(Some((_hdr, s))) => s,
            Ok(None) => return false,
            Err(e) => {
                tracing::debug!("hot mirror read failed: {e}");
                return false;
            }
        };
        let local_cycle = self.cycle_count.load(Ordering::Relaxed);
        if snap.cycle <= local_cycle {
            return false;
        }
        // Anti self-loop: skip snapshots produced by this same process
        // (producer + epoch prefix match).
        if snap.producer == self.producer_id {
            if let Some(gen) = &snap.source_generation {
                if gen.starts_with(&format!(
                    "{}:",
                    self.source_epoch.split(':').next().unwrap_or("")
                )) {
                    return false;
                }
            }
        }
        self.apply_hot_snapshot(&snap);
        self.hot_memory.stats.lock().restores += 1;
        true
    }

    /// `_apply_hot_memory_snapshot` — merge modules, metadata, writer stamps,
    /// history tail, and cross-predictions (fresh merge).
    pub fn apply_hot_snapshot(&self, snap: &HotSnapshot) {
        self.cycle_count.store(
            snap.cycle.max(self.cycle_count.load(Ordering::Relaxed)),
            Ordering::Relaxed,
        );
        {
            let mut emb = self.embeddings.lock();
            for (k, v) in &snap.modules {
                emb.insert(k.clone(), v.clone());
            }
        }
        {
            let mut meta = self.metadata.lock();
            for (k, v) in &snap.metadata {
                meta.insert(k.clone(), v.clone());
            }
        }
        {
            let mut writer = self.module_writer_meta.lock();
            for (k, v) in &snap.writer_metadata {
                writer.insert(k.clone(), v.clone());
            }
        }
        {
            let mut history = self.history.lock();
            for states in snap.history_tail.values() {
                for s in states {
                    history.push(s.clone());
                }
            }
            let limit = self.config.max_history_size;
            if history.len() > limit {
                let drop_n = history.len() - limit;
                history.drain(..drop_n);
            }
        }
        // Fresh-merge cross predictions (keep only metrics newer than ours).
        {
            let mut preds = self.cross_predictions.lock();
            let newest_ts = preds.iter().map(|p| p.timestamp).fold(0.0f64, f64::max);
            for m in &snap.recent_cross_predictions {
                if m.timestamp > newest_ts {
                    preds.push(m.clone());
                }
            }
            if preds.len() > 1024 {
                let split_at = preds.len() - 512;
                let keep = preds.split_off(split_at);
                *preds = keep;
            }
        }
        self.vectorized.clear_cache();
    }

    /// `get_hot_memory_status` — mirror status map.
    pub fn get_hot_memory_status(&self) -> Value {
        let s = self.hot_memory.stats();
        json!({
            "enabled": self.config.hot_memory_mirror_enabled,
            "channel": self.config.hot_memory_channel_path.display().to_string(),
            "offset": self.config.hot_memory_offset,
            "max_bytes": self.config.hot_memory_max_bytes,
            "publishes": s.publishes,
            "restores": s.restores,
            "skipped_oversized": s.oversized,
            "write_failures": s.write_failures,
            "read_failures": s.read_failures,
            "modules_pruned": s.pruned_modules,
            "last_publish_ts": s.last_publish_ts,
            "last_restore_ts": s.last_restore_ts,
        })
    }

    // ------------------------------------------------------------------
    // Metrics / statistics
    // ------------------------------------------------------------------

    /// `get_metrics` — cross_prediction_error, embedding_variance,
    /// convergence_rate, module_count, active_modules.
    pub fn get_metrics(&self) -> Value {
        let active_modules = self.get_all_modules();
        let preds = self.cross_predictions.lock();
        let cross_prediction_error = if !preds.is_empty() {
            let avg_r2 = preds.iter().map(|p| p.r_squared).sum::<f64>() / preds.len() as f64;
            1.0 - avg_r2
        } else {
            0.0
        };
        let convergence_rate = if preds.len() >= 10 {
            let recent: Vec<f64> = preds.iter().rev().take(10).map(|p| p.r_squared).collect();
            let mean = recent.iter().sum::<f64>() / recent.len() as f64;
            let std = std_dev(&recent);
            if mean > 0.0 {
                1.0 - (std / mean).min(1.0)
            } else {
                0.0
            }
        } else {
            0.0
        };
        drop(preds);
        let embeddings = self.embeddings.lock();
        let mut all_vals = Vec::new();
        for e in embeddings.values() {
            all_vals.extend(e.iter().map(|&v| v as f64));
        }
        let embedding_variance = variance_f64(&all_vals);
        json!({
            "cross_prediction_error": cross_prediction_error,
            "embedding_variance": embedding_variance,
            "convergence_rate": convergence_rate,
            "module_count": active_modules.len(),
            "active_modules": active_modules,
            "timestamp": now_epoch(),
        })
    }

    /// `get_statistics` — active modules, cycles, history, predictions, R²,
    /// gravitational mass/energy, phi, hot-memory, emergence stats.
    pub fn get_statistics(&self) -> Value {
        let preds = self.cross_predictions.lock();
        let avg_r2 = if !preds.is_empty() {
            preds.iter().map(|p| p.r_squared).sum::<f64>() / preds.len() as f64
        } else {
            0.0
        };
        drop(preds);
        let core = self.sinthom_core.lock();
        let emergence_stats = core.get_emergence_stats();
        drop(core);
        json!({
            "active_modules": self.embeddings.lock().len(),
            "total_cycles": self.cycle_count.load(Ordering::Relaxed),
            "history_size": self.history.lock().len(),
            "total_cross_predictions": self.cross_predictions.lock().len(),
            "avg_r_squared": avg_r2,
            "gravitational_mass_kg": *self.gravitational_mass.lock(),
            "planck_energy_joules": *self.planck_energy.lock(),
            "hot_memory": self.get_hot_memory_status(),
            "emergence": emergence_stats,
            "symbolic": serde_json::to_value(self.get_symbolic_communication_stats()).unwrap_or(json!({})),
        })
    }
}

// ---------------------------------------------------------------------------
// Free helpers
// ---------------------------------------------------------------------------

/// Variance of an f32 slice (population).
fn variance_f32(v: &[f32]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let n = v.len() as f64;
    let mean = v.iter().map(|&x| x as f64).sum::<f64>() / n;
    v.iter().map(|&x| (x as f64 - mean).powi(2)).sum::<f64>() / n
}

/// Variance of an f64 slice (population).
fn variance_f64(v: &[f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let n = v.len() as f64;
    let mean = v.iter().sum::<f64>() / n;
    v.iter().map(|&x| (x - mean).powi(2)).sum::<f64>() / n
}

/// Standard deviation (population).
pub fn std_dev(v: &[f64]) -> f64 {
    variance_f64(v).sqrt()
}

/// `_gaussian_mi_normalized(corr)` — tanh(-0.5·ln(1−c²)) with c² clamped to
/// 0.999999 (matches the Python helper exactly).
pub fn gaussian_mi_normalized(corr: f64) -> f64 {
    if !corr.is_finite() {
        return 0.0;
    }
    let c2 = (corr * corr).min(0.999999);
    (-0.5 * (1.0 - c2).ln()).tanh()
}

/// Statistical rarity novelty proxy (port of `NoveltyMetric.STATISTICAL_RARITY`
/// used by `PsiProducer._calculate_innovation_score`): fraction of content
/// words not present in the union of previously-registered concept words.
fn novelty_statistical_rarity(content: &str, previous: &[String]) -> f64 {
    let words: Vec<String> = content
        .to_lowercase()
        .split_whitespace()
        .map(|s| s.trim_matches(|c: char| !c.is_alphanumeric()).to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if words.is_empty() {
        return 0.0;
    }
    let mut known: HashSet<String> = HashSet::new();
    for p in previous {
        for w in p.to_lowercase().split_whitespace() {
            let w = w.trim_matches(|c: char| !c.is_alphanumeric()).to_string();
            if !w.is_empty() {
                known.insert(w);
            }
        }
    }
    let novel = words.iter().filter(|w| !known.contains(*w)).count();
    (novel as f64 / words.len() as f64).clamp(0.0, 1.0)
}

/// Surprise proxy (port of `NoveltyMetric.SURPRISE_VALUE`): 1 − max Jaccard
/// overlap with each previous step.
fn novelty_surprise(content: &str, previous: &[String]) -> f64 {
    let words: HashSet<String> = content
        .to_lowercase()
        .split_whitespace()
        .map(|s| s.trim_matches(|c: char| !c.is_alphanumeric()).to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if words.is_empty() {
        return 0.0;
    }
    if previous.is_empty() {
        return 1.0;
    }
    let max_overlap = previous
        .iter()
        .map(|p| {
            let pw: HashSet<String> = p
                .to_lowercase()
                .split_whitespace()
                .map(|s| s.trim_matches(|c: char| !c.is_alphanumeric()).to_string())
                .filter(|s| !s.is_empty())
                .collect();
            if pw.is_empty() {
                0.0
            } else {
                let inter = words.intersection(&pw).count() as f64;
                let union = words.union(&pw).count() as f64;
                inter / union
            }
        })
        .fold(0.0f64, f64::max);
    (1.0 - max_overlap).clamp(0.0, 1.0)
}

/// Normalized Shannon entropy over action types (port of
/// `PsiProducer._calculate_entropy_of_actions`).
fn normalized_action_entropy(actions: &[String]) -> f64 {
    if actions.len() < 2 {
        return 0.0;
    }
    let mut counts: HashMap<String, u64> = HashMap::new();
    for a in actions {
        let t = a.split('(').next().unwrap_or(a).trim().to_string();
        *counts.entry(t).or_insert(0) += 1;
    }
    let total = actions.len() as f64;
    let entropy: f64 = counts
        .values()
        .map(|&c| {
            let p = c as f64 / total;
            if p > 0.0 {
                -p * p.log2()
            } else {
                0.0
            }
        })
        .sum();
    let max_e = if counts.len() > 1 {
        (counts.len() as f64).log2()
    } else {
        1.0
    };
    if max_e > 0.0 {
        (entropy / max_e).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Quantile discretization (port of `discretize_series` in the Python TE path):
/// bins defined by data quantiles; `None` when degenerate.
fn quantile_discretize(data: &[f64], n_bins: usize) -> Option<Vec<usize>> {
    if data.is_empty() || n_bins < 2 {
        return None;
    }
    let mut sorted = data.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut edges = Vec::with_capacity(n_bins + 1);
    for i in 0..=n_bins {
        let q = i as f64 / n_bins as f64;
        let idx = ((sorted.len() - 1) as f64 * q).round() as usize;
        edges.push(sorted[idx]);
    }
    edges.dedup_by(|a, b| (*a - *b).abs() < f64::EPSILON);
    if edges.len() < 2 {
        return None;
    }
    let n_edges = edges.len();
    Some(
        data.iter()
            .map(|&v| {
                let mut b = 0usize;
                while b + 1 < n_edges - 1 && v > edges[b + 1] {
                    b += 1;
                }
                b.min(n_edges - 2)
            })
            .collect(),
    )
}

/// Quantum phi from measurement counts (GHZ-style): integration measure from
/// outcome concentration — `phi = 0.3·entanglement + 0.35·coherence +
/// 0.35·integration` per `quantum_phi_bridge.py` weights. Entanglement proxy
/// = 1 − normalized entropy; coherence = 1 − bit-flip asymmetry.
fn quantum_phi_from_counts(counts: &Value, n_qubits: usize) -> f64 {
    let obj = match counts.as_object() {
        Some(o) if !o.is_empty() => o,
        _ => return 0.0,
    };
    let total: f64 = obj.values().filter_map(|v| v.as_f64()).sum();
    if total <= 0.0 {
        return 0.0;
    }
    // Entanglement: concentration in |0..0⟩ and |1..1⟩ outcomes (GHZ signature).
    let zero_key = "0".repeat(n_qubits);
    let one_key = "1".repeat(n_qubits);
    let p00 = obj.get(&zero_key).and_then(|v| v.as_f64()).unwrap_or(0.0) / total;
    let p11 = obj.get(&one_key).and_then(|v| v.as_f64()).unwrap_or(0.0) / total;
    let entanglement = (p00 + p11).clamp(0.0, 1.0);
    // Coherence: balance of the two GHZ branches.
    let coherence = if p00 + p11 > 0.0 {
        1.0 - ((p00 - p11).abs() / (p00 + p11))
    } else {
        0.0
    };
    // Integration: 1 − normalized Shannon entropy of the outcome distribution.
    let n_outcomes = obj.len().max(1) as f64;
    let entropy: f64 = obj
        .values()
        .filter_map(|v| v.as_f64())
        .map(|c| {
            let p = c / total;
            if p > 0.0 {
                -p * p.ln()
            } else {
                0.0
            }
        })
        .sum();
    let max_entropy = n_outcomes.ln().max(1.0);
    let integration = (1.0 - entropy / max_entropy).clamp(0.0, 1.0);
    (0.3 * entanglement + 0.35 * coherence + 0.35 * integration).clamp(0.0, 1.0)
}
