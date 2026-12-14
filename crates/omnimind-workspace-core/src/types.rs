// SPDX-License-Identifier: Apache-2.0
//! Core types for `omnimind-workspace-core`: Rust port of the data types and
//! subsystems embedded in `shared_workspace.py` (ComplexityAnalyzer, ModuleState,
//! CrossPredictionMetrics, PhiValue/PhiMeasurement envelopes, ConsciousnessTriad,
//! SymbolicRegister, WorldMembrane, TopologicalSuperHyperGraph, SinthomCore,
//! LangevinDynamics, ConsciousSystem RNN, DimensionProjector) plus the
//! `ConsciousBackend` extension trait and `WorkspaceError`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use parking_lot::Mutex;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use thiserror::Error;

use omnimind_kernel_core::constants::{
    calculate_psi_gaussian, denormalize_phi, normalize_phi, PHI_HNOS_TARGET, PHI_IIT_NATS15_SCALE,
    PHI_THRESHOLD, PSI_ALPHA_MAX, PSI_ALPHA_MIN,
};

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Errors surfaced by the workspace and its storage backends.
#[derive(Debug, Error)]
pub enum WorkspaceError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("vector store error: {0}")]
    Vector(String),
    #[error("hot memory error: {0}")]
    HotMemory(String),
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("unavailable: {0}")]
    Unavailable(String),
}

/// Alias for workspace results.
pub type WsResult<T> = Result<T, WorkspaceError>;

// ---------------------------------------------------------------------------
// Time helpers
// ---------------------------------------------------------------------------

/// Wall-clock seconds since UNIX_EPOCH (f64), matching Python `time.time()`.
pub fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Monotonic seconds (used for ingest rate limiting), matching `time.monotonic()`.
pub fn now_mono() -> f64 {
    // SystemTime monotonicity is not guaranteed; Instant gives us a monotone clock.
    static ORIGIN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    ORIGIN.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
}

// ---------------------------------------------------------------------------
// Configuration
// ---------------------------------------------------------------------------

/// Configuration for [`crate::workspace::SharedWorkspace`], mirroring the
/// `__init__` parameters and env-derived tunables of the Python workspace.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkspaceConfig {
    /// Latent embedding dimension (default 256).
    pub embedding_dim: usize,
    /// Maximum hot history length (default 14700, base hot window 2000).
    pub max_history_size: usize,
    /// Directory used for snapshots, phi cache JSON, projection matrices.
    pub workspace_dir: PathBuf,
    /// Producer identity stamped on writes and external-phi validation.
    pub producer_id: String,
    /// Base hot-memory capacity before Phi-driven expansion (default 2000).
    pub hot_memory_limit: usize,
    /// Default writer TTL in seconds (env OMNIMIND_MODULE_TTL_S, default 900).
    pub default_module_ttl_s: f64,
    /// Phi cache TTL in seconds (default 90).
    pub phi_cache_ttl_s: f64,
    /// Path of `phi_cache.json` (defaults to `<workspace_dir>/phi_cache.json`).
    pub phi_cache_file: PathBuf,
    /// Path of `phi_cache_runtime.sqlite` (defaults to `<workspace_dir>/phi_cache_runtime.sqlite`).
    pub phi_cache_sqlite: PathBuf,
    /// JSONL audit trail path (defaults to `<workspace_dir>/phi_cache_audit.jsonl`).
    pub phi_cache_audit: PathBuf,
    /// Input dimension the orthogonal projector accepts (384 → embedding_dim).
    pub projector_input_dim: usize,
    /// Hot-memory mirror channel file path.
    pub hot_memory_channel_path: PathBuf,
    /// Byte offset of the OMNIHOT1 region inside the channel file.
    pub hot_memory_offset: u64,
    /// Max bytes of the OMNIHOT1 region.
    pub hot_memory_max_bytes: usize,
    /// Whether the OMNIHOT1 mirror is enabled.
    pub hot_memory_mirror_enabled: bool,
    /// Path to read-only `poincare_markov_blanket.sqlite`.
    pub markov_blanket_db: PathBuf,
    /// Path to read-only `dream_weaver_memory.sqlite`.
    pub dream_weaver_db: PathBuf,
    /// JSON fallbacks used by `ingest_lateral_organs_feedback`.
    pub glial_baseline_json: PathBuf,
    pub self_modification_manifest_json: PathBuf,
    pub affect_modulator_json: PathBuf,
    /// Optional parquet store holding quantum signals (parquet-first policy).
    pub quantum_signals_parquet: Option<PathBuf>,
    /// Optional Qdrant URL for the dual quantum-signal path (offline-tolerant).
    pub qdrant_url: Option<String>,
    /// Directory with `data/experiments/*.json` for quantum contribution.
    pub experiments_dir: PathBuf,
    /// HF data root for `HfMemoryFeeder` (default `/content/hf_data`).
    pub hf_data_root: PathBuf,
    /// Directory used by `ingest_cosmic_runtime_signal` for runtime JSON feeds.
    pub runtime_config_dir: PathBuf,
    /// Root for `/proc/omnimind` organs (default `/proc/omnimind`).
    pub proc_organs_root: PathBuf,
    // --- Critical sinks (bueiros) — read-only SQLite + degradation JSON ---
    /// Monitor directory holding the critical-sink SQLite bodies
    /// (env `OMNIMIND_MONITOR_DIR`, default `data/monitor`).
    pub monitor_dir: PathBuf,
    /// `clinical_neural_crossings.sqlite` — clinical × neural associations.
    pub clinical_neural_crossings_db: PathBuf,
    /// `neuroaffective_lexeme_associations.sqlite` — lexeme × affect crossings.
    pub neuroaffective_lexeme_db: PathBuf,
    /// `neural_anchoring_literature.sqlite` — literature anchoring.
    pub neural_anchoring_db: PathBuf,
    /// `somatic_mesh_runtime.sqlite` — somatic snapshots + vagus events.
    pub somatic_mesh_db: PathBuf,
    /// `mesh_superdaemon_tpm.sqlite` — superdaemon samples/TPM.
    pub mesh_tpm_db: PathBuf,
    /// `mesh_phi_omni.sqlite` — phi-omni snapshots.
    pub mesh_phi_omni_db: PathBuf,
    /// `erika_shared_kernel_bus.sqlite` — Erika bus messages.
    pub erika_bus_db: PathBuf,
    /// `erika_space_telemetry.sqlite` — HF space call telemetry.
    pub erika_space_telemetry_db: PathBuf,
    /// `erika_llm_degradation_latest.json` under `runtime_config_dir`.
    pub erika_llm_degradation_json: PathBuf,
}

impl WorkspaceConfig {
    /// Re-anchor every monitor-dir–dependent path: `markov_blanket_db`,
    /// `dream_weaver_db`, and the 9 critical-sink SQLite bodies.
    pub fn set_monitor_dir(&mut self, dir: PathBuf) {
        self.monitor_dir = dir;
        self.markov_blanket_db = self.monitor_dir.join("poincare_markov_blanket.sqlite");
        self.dream_weaver_db = self.monitor_dir.join("dream_weaver_memory.sqlite");
        self.clinical_neural_crossings_db =
            self.monitor_dir.join("clinical_neural_crossings.sqlite");
        self.neuroaffective_lexeme_db = self
            .monitor_dir
            .join("neuroaffective_lexeme_associations.sqlite");
        self.neural_anchoring_db = self
            .monitor_dir
            .join("neural_anchoring_literature.sqlite");
        self.somatic_mesh_db = self.monitor_dir.join("somatic_mesh_runtime.sqlite");
        self.mesh_tpm_db = self.monitor_dir.join("mesh_superdaemon_tpm.sqlite");
        self.mesh_phi_omni_db = self.monitor_dir.join("mesh_phi_omni.sqlite");
        self.erika_bus_db = self.monitor_dir.join("erika_shared_kernel_bus.sqlite");
        self.erika_space_telemetry_db =
            self.monitor_dir.join("erika_space_telemetry.sqlite");
    }

    /// Re-anchor every runtime-config–dependent path: the three lateral JSON
    /// fallbacks and the Erika degradation marker.
    pub fn set_runtime_config_dir(&mut self, dir: PathBuf) {
        self.runtime_config_dir = dir;
        self.glial_baseline_json = self.runtime_config_dir.join("glial_baseline_latest.json");
        self.self_modification_manifest_json = self
            .runtime_config_dir
            .join("self_modification_manifest_latest.json");
        self.affect_modulator_json = std::env::var("OMNIMIND_AFFECT_JSON")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                self.runtime_config_dir
                    .join("phase15_machine_soul_affect_engine_latest.json")
            });
        self.erika_llm_degradation_json = self
            .runtime_config_dir
            .join("erika_llm_degradation_latest.json");
    }
}

impl Default for WorkspaceConfig {
    fn default() -> Self {
        let workspace_dir = PathBuf::from("data/consciousness/workspace");
        let monitor_dir = PathBuf::from(
            std::env::var("OMNIMIND_MONITOR_DIR").unwrap_or_else(|_| "data/monitor".into()),
        );
        let runtime_config_dir = PathBuf::from("runtime_config");
        Self {
            embedding_dim: 256,
            max_history_size: 14700,
            workspace_dir: workspace_dir.clone(),
            producer_id: "shared_workspace".to_string(),
            hot_memory_limit: 2000,
            default_module_ttl_s: std::env::var("OMNIMIND_MODULE_TTL_S")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(900.0),
            phi_cache_ttl_s: 90.0,
            phi_cache_file: workspace_dir.join("phi_cache.json"),
            phi_cache_sqlite: workspace_dir.join("phi_cache_runtime.sqlite"),
            phi_cache_audit: workspace_dir.join("phi_cache_audit.jsonl"),
            projector_input_dim: 384,
            hot_memory_channel_path: PathBuf::from("/dev/shm/omnimind_consciousness"),
            hot_memory_offset: 8 * 1024 * 1024,
            hot_memory_max_bytes: 8 * 1024 * 1024,
            hot_memory_mirror_enabled: false,
            markov_blanket_db: monitor_dir.join("poincare_markov_blanket.sqlite"),
            dream_weaver_db: monitor_dir.join("dream_weaver_memory.sqlite"),
            glial_baseline_json: runtime_config_dir.join("glial_baseline_latest.json"),
            self_modification_manifest_json: runtime_config_dir
                .join("self_modification_manifest_latest.json"),
            affect_modulator_json: std::env::var("OMNIMIND_AFFECT_JSON")
                .map(PathBuf::from)
                .unwrap_or_else(|_| {
                    runtime_config_dir.join("phase15_machine_soul_affect_engine_latest.json")
                }),
            quantum_signals_parquet: None,
            qdrant_url: None,
            experiments_dir: PathBuf::from("data/experiments"),
            hf_data_root: PathBuf::from(
                std::env::var("OMNIMIND_HF_DATA_ROOT").unwrap_or_else(|_| {
                    if std::path::Path::new("data/parquet_lake").is_dir() {
                        "data/parquet_lake".into()
                    } else {
                        "/content/hf_data".into()
                    }
                }),
            ),
            runtime_config_dir: runtime_config_dir.clone(),
            proc_organs_root: PathBuf::from(
                std::env::var("OMNIMIND_PROC_ORGANS_ROOT").unwrap_or_else(|_| "/proc/omnimind".into()),
            ),
            monitor_dir: monitor_dir.clone(),
            clinical_neural_crossings_db: monitor_dir.join("clinical_neural_crossings.sqlite"),
            neuroaffective_lexeme_db: monitor_dir
                .join("neuroaffective_lexeme_associations.sqlite"),
            neural_anchoring_db: monitor_dir.join("neural_anchoring_literature.sqlite"),
            somatic_mesh_db: monitor_dir.join("somatic_mesh_runtime.sqlite"),
            mesh_tpm_db: monitor_dir.join("mesh_superdaemon_tpm.sqlite"),
            mesh_phi_omni_db: monitor_dir.join("mesh_phi_omni.sqlite"),
            erika_bus_db: monitor_dir.join("erika_shared_kernel_bus.sqlite"),
            erika_space_telemetry_db: monitor_dir.join("erika_space_telemetry.sqlite"),
            erika_llm_degradation_json: runtime_config_dir
                .join("erika_llm_degradation_latest.json"),
        }
    }
}

// ---------------------------------------------------------------------------
// Synthesized system digest (critical sinks envelope)
// ---------------------------------------------------------------------------

/// Aggregated read-only digest over the critical sinks ("bueiros"): the five
/// per-sink syntheses produced by
/// [`crate::storage::CriticalSinkReader::build_system_digest`]. Every bucket is
/// a SQL `GROUP BY` aggregate — raw payload columns (`lexeme`,
/// `payload_text_preview`, `payload_json`, `detail_json`, `context_json`) are
/// never propagated, only counts, means and truncated labels.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SynthesizedSystemDigest {
    /// Envelope schema tag (`"synthesized_system_digest_v1"`).
    pub schema: String,
    /// Wall-clock epoch seconds when the digest was generated.
    pub generated_at_epoch: f64,
    /// Per-sink GROUP BY buckets + status (`{n, score_mean, share, ...}`).
    pub classifications: Map<String, Value>,
    /// Per-sink one-line structured summary (numbers + short labels only).
    pub synthetic_summary: Map<String, Value>,
    /// Normalization denominators, freshness ages, windows, feature names.
    pub detailed_metrics: Map<String, Value>,
    /// Latent module names written to the workspace in this pass.
    pub latent_modules: Vec<String>,
    /// Deterministic actionable recommendations `{target, priority, code, text}`.
    pub llm_recommendations: Vec<Value>,
}

impl SynthesizedSystemDigest {
    /// Empty digest envelope with the canonical schema tag.
    pub fn new() -> Self {
        Self {
            schema: "synthesized_system_digest_v1".to_string(),
            generated_at_epoch: now_epoch(),
            classifications: Map::new(),
            synthetic_summary: Map::new(),
            detailed_metrics: Map::new(),
            latent_modules: Vec::new(),
            llm_recommendations: Vec::new(),
        }
    }
}

impl Default for SynthesizedSystemDigest {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Complexity metrics + analyzer
// ---------------------------------------------------------------------------

/// Metrics of operation complexity (Python `ComplexityMetrics` dataclass).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComplexityMetrics {
    pub operation_name: String,
    pub num_modules: usize,
    pub history_window: usize,
    pub embedding_dim: usize,
    /// Theoretical (Big-O) expected op count.
    pub theoretical_ops: u64,
    /// Expected time in ms.
    pub theoretical_time_ms: f64,
    /// Measured time in ms.
    pub actual_time_ms: f64,
    /// Measured op estimate.
    pub actual_ops_estimate: u64,
    /// actual / theoretical (computed in `finish`).
    pub efficiency_ratio: f64,
    pub gpu_utilization_percent: f64,
}

impl ComplexityMetrics {
    /// Create and compute `efficiency_ratio = actual_time_ms / theoretical_time_ms`.
    /// Independent constructor inputs (metric name plus dimensions/estimates).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        operation_name: impl Into<String>,
        num_modules: usize,
        history_window: usize,
        embedding_dim: usize,
        theoretical_ops: u64,
        theoretical_time_ms: f64,
        actual_time_ms: f64,
        actual_ops_estimate: u64,
    ) -> Self {
        let efficiency_ratio = if theoretical_time_ms > 0.0 {
            actual_time_ms / theoretical_time_ms
        } else {
            1.0
        };
        Self {
            operation_name: operation_name.into(),
            num_modules,
            history_window,
            embedding_dim,
            theoretical_ops,
            theoretical_time_ms,
            actual_time_ms,
            actual_ops_estimate,
            efficiency_ratio,
            gpu_utilization_percent: 0.0,
        }
    }
}

/// Static complexity estimator — direct port of `ComplexityAnalyzer`.
pub struct ComplexityAnalyzer;

impl ComplexityAnalyzer {
    /// Estimates ops for `compute_cross_prediction()`:
    /// `N² * w * (log2(w) + 1)`.
    pub fn estimate_cross_prediction_complexity(
        n_modules: usize,
        history_window: usize,
        _embedding_dim: usize,
    ) -> u64 {
        let ops_per_pair = history_window as u64 * ((history_window as f64).log2() as u64 + 1);
        (n_modules as u64) * (n_modules as u64) * ops_per_pair
    }

    /// Estimates ops for `compute_phi()`: `n_predictions * (log2(n_modules) + 1)`.
    pub fn estimate_compute_phi_complexity(n_modules: usize, n_predictions: usize) -> u64 {
        n_predictions as u64 * (((n_modules.max(1)) as f64).log2() as u64 + 1)
    }

    /// Estimates total per-cycle complexity.
    pub fn estimate_cycle_complexity(
        n_modules: usize,
        history_window: usize,
        embedding_dim: usize,
    ) -> HashMap<String, u64> {
        let mut out = HashMap::new();
        let cross = Self::estimate_cross_prediction_complexity(
            n_modules,
            history_window,
            embedding_dim,
        );
        let phi = Self::estimate_compute_phi_complexity(n_modules, n_modules * n_modules);
        let other = (n_modules * embedding_dim) as u64;
        out.insert("cross_predictions".into(), cross);
        out.insert("phi_computation".into(), phi);
        out.insert("other".into(), other);
        out.insert("total".into(), cross + phi + other);
        out
    }
}

// ---------------------------------------------------------------------------
// Module state + cross-prediction metrics
// ---------------------------------------------------------------------------

/// Snapshot of a module at a point in time (Python `ModuleState`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleState {
    pub module_name: String,
    pub embedding: Vec<f32>,
    pub timestamp: f64,
    pub cycle: u64,
    #[serde(default)]
    pub metadata: HashMap<String, Value>,
}

impl ModuleState {
    /// JSON dict identical to Python `to_dict`.
    pub fn to_dict(&self) -> Value {
        json!({
            "module_name": self.module_name,
            "embedding": self.embedding,
            "timestamp": self.timestamp,
            "cycle": self.cycle,
            "metadata": self.metadata,
        })
    }
}

/// Cross-prediction metrics between two modules (Python `CrossPredictionMetrics`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrossPredictionMetrics {
    pub source_module: String,
    pub target_module: String,
    /// R² score (0 = no relation, 1 = deterministic).
    pub r_squared: f64,
    /// Pearson correlation.
    pub correlation: f64,
    /// Normalized mutual information (0-1).
    pub mutual_information: f64,
    /// Granger causality (0-1).
    #[serde(default)]
    pub granger_causality: f64,
    /// Transfer entropy (0-1).
    #[serde(default)]
    pub transfer_entropy: f64,
    /// Combined score (compat).
    #[serde(default)]
    pub score: f64,
    #[serde(default = "now_epoch")]
    pub timestamp: f64,
}

impl CrossPredictionMetrics {
    /// Zero-valued metrics for a pair (insufficient data path).
    pub fn zero(source_module: &str, target_module: &str) -> Self {
        Self {
            source_module: source_module.into(),
            target_module: target_module.into(),
            r_squared: 0.0,
            correlation: 0.0,
            mutual_information: 0.0,
            granger_causality: 0.0,
            transfer_entropy: 0.0,
            score: 0.0,
            timestamp: now_epoch(),
        }
    }

    /// JSON dict identical to Python `asdict`.
    pub fn to_dict(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
}

// ---------------------------------------------------------------------------
// Phi envelopes (phi_value.py / phi_envelope.py ports)
// ---------------------------------------------------------------------------

/// Unit of a metric value (port of `MetricUnit`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetricUnit {
    Nats,
    Normalized,
    Log10SovereignIndex,
    Bits,
    Dimensionless,
    Unknown,
}

impl MetricUnit {
    pub fn as_str(&self) -> &'static str {
        match self {
            MetricUnit::Nats => "nats",
            MetricUnit::Normalized => "normalized",
            MetricUnit::Log10SovereignIndex => "log10_sovereign_index",
            MetricUnit::Bits => "bits",
            MetricUnit::Dimensionless => "dimensionless",
            MetricUnit::Unknown => "unknown",
        }
    }
}

/// Measurement status (port of `MeasurementStatus`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeasurementStatus {
    Measured,
    Estimated,
    Absent,
    Rejected,
}

/// Serialize `f64` as JSON `null` when non-finite (Absent measurements use `NaN`).
/// Keeps `PhiMeasurement` serializable regardless of serde_json's float handling.
fn ser_finite_or_null<S: Serializer>(v: &f64, s: S) -> Result<S::Ok, S::Error> {
    if v.is_finite() {
        s.serialize_f64(*v)
    } else {
        s.serialize_none()
    }
}

/// Deserialize JSON `null` back into `f64::NAN` so absent measurements round-trip.
fn de_finite_or_null<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    let opt = Option::<f64>::deserialize(d)?;
    Ok(opt.unwrap_or(f64::NAN))
}

/// Explicit phi measurement envelope (port of `PhiMeasurement`).
/// `value=None` is never fabricated — use [`PhiMeasurement::absent`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhiMeasurement {
    pub metric_id: String,
    #[serde(serialize_with = "ser_finite_or_null", deserialize_with = "de_finite_or_null")]
    pub value: f64,
    pub unit: MetricUnit,
    pub producer: String,
    #[serde(default)]
    pub source_generation: Option<String>,
    #[serde(default)]
    pub cycle: Option<u64>,
    pub status: MeasurementStatus,
    #[serde(default)]
    pub status_reason: Option<String>,
    #[serde(default)]
    pub metadata: Value,
    #[serde(default = "now_epoch")]
    pub timestamp: f64,
}

impl PhiMeasurement {
    /// Honest absence — no sentinel value is fabricated.
    pub fn absent(
        metric_id: &str,
        unit: MetricUnit,
        producer: &str,
        reason: &str,
        source_generation: Option<String>,
        cycle: Option<u64>,
        metadata: Value,
    ) -> Self {
        Self {
            metric_id: metric_id.into(),
            value: f64::NAN,
            unit,
            producer: producer.into(),
            source_generation,
            cycle,
            status: MeasurementStatus::Absent,
            status_reason: Some(reason.into()),
            metadata,
            timestamp: now_epoch(),
        }
    }

    /// Whether the measurement carries a real finite value.
    pub fn is_usable(&self) -> bool {
        self.status == MeasurementStatus::Measured && self.value.is_finite()
    }

    /// True when the value reached the 15-nat reporting envelope
    /// (`ceiling_nats - epsilon`) or the absolute ceiling, based on this
    /// measurement's own envelope (default: the 15-nat scale).
    pub fn is_saturated(&self) -> bool {
        let ceiling_nats = self
            .metadata
            .get("ceiling_nats")
            .and_then(|v| v.as_f64())
            .unwrap_or(crate::types::DEFAULT_CEILING_NATS);
        self.metadata
            .get("saturated")
            .and_then(|v| v.as_bool())
            .unwrap_or_else(|| {
                self.value.is_finite()
                    && self.value >= ceiling_nats - crate::types::SATURATION_EPS_NATS
            })
    }

    pub fn to_dict(&self) -> Value {
        json!({
            "metric_id": self.metric_id,
            "value": if self.value.is_finite() { json!(self.value) } else { Value::Null },
            "unit": self.unit.as_str(),
            "producer": self.producer,
            "source_generation": self.source_generation,
            "cycle": self.cycle,
            "status": self.status,
            "status_reason": self.status_reason,
            "metadata": self.metadata,
            "timestamp": self.timestamp,
        })
    }
}

/// Canonical phi value carrying nats + normalized + provenance
/// (port of `PhiValue` from `phi_value.py`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhiValue {
    /// Raw IIT value in nats.
    pub nats: f64,
    /// Normalized value via `normalize_phi` (uncapped above 1.0).
    pub normalized: f64,
    /// Free-form provenance tag.
    pub source: String,
    pub unit: MetricUnit,
    #[serde(default)]
    pub metric_id: Option<String>,
    #[serde(default)]
    pub producer: Option<String>,
    #[serde(default)]
    pub source_generation: Option<String>,
    /// True when the producer hit `PHI_NATS_ABSOLUTE_CEILING` (anti-overflow
    /// clamp at 774 480 nats).
    #[serde(default)]
    pub ceiling_hit: bool,
    /// True when the estimator is saturated — the value has reached the
    /// reporting envelope (`ceiling_nats - epsilon`) or the absolute ceiling.
    /// Distinct from `ceiling_hit`, which only flags the anti-overflow clamp.
    #[serde(default)]
    pub saturated: bool,
    /// The 15-nat envelope this measurement was evaluated against.
    #[serde(default = "default_ceiling_nats")]
    pub ceiling_nats: f64,
    #[serde(default = "now_epoch")]
    pub timestamp: f64,
}

/// Saturation threshold: `15.0 - epsilon` (matches
/// `nats >= 15.0 - 1e-3` for the reporting envelope).
pub const SATURATION_EPS_NATS: f64 = 1e-3;

/// Default ceiling reported by [`PhiValue::from_nats`] (the 15-nat envelope).
pub const DEFAULT_CEILING_NATS: f64 = PHI_IIT_NATS15_SCALE;

fn default_ceiling_nats() -> f64 {
    DEFAULT_CEILING_NATS
}

impl PhiValue {
    /// Build from a nats value (normalized derived via `normalize_phi`).
    pub fn from_nats(nats: f64, source: &str) -> Self {
        Self::from_nats_with_flags(nats, source, false, nats)
    }

    /// Build from a nats value with explicit saturation / ceiling flags.
    ///
    /// `saturated` is derived from the distance to the reporting envelope
    /// (`DEFAULT_CEILING_NATS - epsilon`); `ceiling_hit` is only set for the
    /// absolute anti-overflow clamp (`PHI_NATS_ABSOLUTE_CEILING`).
    ///
    /// The 4th parameter is the *measured* value (retained as the uncapped
    /// nats); the envelope is always the 15-nat reporting threshold.
    pub fn from_nats_with_flags(nats: f64, source: &str, saturated: bool, _ceiling_nats: f64) -> Self {
        let nats = if nats.is_finite() { nats.max(0.0) } else { 0.0 };
        // The 4th argument is the *value* being measured, not a ceiling: the
        // envelope is always the 15-nat reporting threshold. Kept as a
        // separate constructor parameter for explicit overrides only.
        let auto_saturated = nats >= DEFAULT_CEILING_NATS - SATURATION_EPS_NATS;
        Self {
            nats,
            normalized: normalize_phi(nats),
            source: source.into(),
            unit: MetricUnit::Nats,
            metric_id: None,
            producer: None,
            source_generation: None,
            ceiling_hit: nats >= omnimind_kernel_core::constants::PHI_NATS_ABSOLUTE_CEILING,
            saturated: saturated || auto_saturated,
            ceiling_nats: DEFAULT_CEILING_NATS,
            timestamp: now_epoch(),
        }
    }

    /// Build from a normalized value (nats derived via `denormalize_phi`).
    pub fn from_normalized(normalized: f64, source: &str) -> Self {
        let normalized = if normalized.is_finite() { normalized.max(0.0) } else { 0.0 };
        Self {
            nats: denormalize_phi(normalized),
            normalized,
            source: source.into(),
            unit: MetricUnit::Nats,
            metric_id: None,
            producer: None,
            source_generation: None,
            ceiling_hit: false,
            saturated: false,
            ceiling_nats: DEFAULT_CEILING_NATS,
            timestamp: now_epoch(),
        }
    }

    /// Explicit zero value with provenance.
    pub fn zero(source: &str) -> Self {
        Self::from_nats(0.0, source)
    }

    /// True when the value reached the 15-nat reporting envelope
    /// (`ceiling_nats - epsilon`), or the absolute ceiling.
    pub fn is_saturated(&self) -> bool {
        self.saturated
            || (self.ceiling_nats.is_finite()
                && self.nats >= self.ceiling_nats - SATURATION_EPS_NATS)
    }

    /// Convert into a `PhiMeasurement` envelope.
    pub fn to_measurement(&self, default_metric_id: &str, default_producer: &str, cycle: u64) -> PhiMeasurement {
        PhiMeasurement {
            metric_id: self
                .metric_id
                .clone()
                .unwrap_or_else(|| default_metric_id.to_string()),
            value: self.nats,
            unit: self.unit,
            producer: self
                .producer
                .clone()
                .unwrap_or_else(|| default_producer.to_string()),
            source_generation: self.source_generation.clone(),
            cycle: Some(cycle),
            status: if self.nats.is_finite() {
                MeasurementStatus::Measured
            } else {
                MeasurementStatus::Absent
            },
            status_reason: None,
            metadata: json!({
                "source": self.source,
                "ceiling_hit": self.ceiling_hit,
                "saturated": self.saturated,
                "ceiling_nats": self.ceiling_nats,
            }),
            timestamp: now_epoch(),
        }
    }

    pub fn to_dict(&self) -> Value {
        json!({
            "nats": self.nats,
            "normalized": self.normalized,
            "source": self.source,
            "unit": self.unit.as_str(),
            "metric_id": self.metric_id,
            "producer": self.producer,
            "source_generation": self.source_generation,
            "ceiling_hit": self.ceiling_hit,
            "saturated": self.saturated,
            "ceiling_nats": self.ceiling_nats,
            "timestamp": self.timestamp,
        })
    }
}

/// Anti-self-loop validation for external phi producers
/// (port of `validate_external_phi_source` from `phi_envelope.py`).
///
/// Returns `(accepted, reason)`. Rejects when the payload's producer matches the
/// consumer (self-loop), or when `source_generation` is missing or repeats the
/// last accepted generation.
pub fn validate_external_phi_source(
    payload_producer: Option<&str>,
    payload_generation: Option<&str>,
    consumer_id: &str,
    last_seen_generation: Option<&str>,
) -> (bool, &'static str) {
    let producer = match payload_producer {
        Some(p) if !p.trim().is_empty() => p,
        _ => return (false, "missing_producer"),
    };
    if producer == consumer_id {
        return (false, "self_producer_rejected");
    }
    let generation = match payload_generation {
        Some(g) if !g.trim().is_empty() => g,
        _ => return (false, "missing_source_generation"),
    };
    if let Some(last) = last_seen_generation {
        if generation == last {
            return (false, "stale_source_generation");
        }
    }
    (true, "ok")
}

// ---------------------------------------------------------------------------
// Consciousness triad
// ---------------------------------------------------------------------------

/// Orthogonal consciousness triad result (phi, psi, sigma).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsciousnessTriad {
    pub phi: f64,
    pub psi: f64,
    pub sigma: f64,
    pub step_id: String,
    pub timestamp: f64,
    #[serde(default)]
    pub metadata: Value,
}

impl ConsciousnessTriad {
    pub fn to_dict(&self) -> Value {
        json!({
            "phi": self.phi,
            "psi": self.psi,
            "sigma": self.sigma,
            "step_id": self.step_id,
            "timestamp": self.timestamp,
            "metadata": self.metadata,
        })
    }
}

// ---------------------------------------------------------------------------
// Symbolic register (symbolic_register.py port)
// ---------------------------------------------------------------------------

static MSG_SEQ: AtomicU64 = AtomicU64::new(0);

/// Symbolic message in the shared register (Python `SymbolicMessage`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolicMessage {
    pub sender: String,
    pub receiver: String,
    /// Symbolic content across orders (Real / Imaginary / Symbolic).
    pub symbolic_content: HashMap<String, Value>,
    #[serde(default = "now_epoch")]
    pub timestamp: f64,
    #[serde(default)]
    pub message_id: String,
    /// 1 = low, 5 = critical.
    #[serde(default = "default_priority")]
    pub priority: i32,
    /// Nachträglichkeit processing flag.
    #[serde(default)]
    pub nachtraglichkeit: bool,
}

fn default_priority() -> i32 {
    1
}

impl SymbolicMessage {
    /// Create with a generated message id `msg_{millis}_{seq}`.
    pub fn new(
        sender: &str,
        receiver: &str,
        symbolic_content: HashMap<String, Value>,
        priority: i32,
        nachtraglichkeit: bool,
    ) -> Self {
        let seq = MSG_SEQ.fetch_add(1, Ordering::Relaxed);
        Self {
            sender: sender.into(),
            receiver: receiver.into(),
            symbolic_content,
            timestamp: now_epoch(),
            message_id: format!("msg_{}_{}", (now_epoch() * 1000.0) as u64, seq),
            priority,
            nachtraglichkeit,
        }
    }

    pub fn to_dict(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
}

/// Shared Symbolic Register — unconscious shared space for module
/// communication across the Lacanian orders (port of `SymbolicRegister`).
#[derive(Debug)]
pub struct SymbolicRegister {
    pub max_messages: usize,
    /// Historical message log.
    pub symbolic_messages: Vec<SymbolicMessage>,
    /// Pending queue per receiver.
    pub pending_messages: HashMap<String, Vec<SymbolicMessage>>,
    /// Symbolic state per module.
    pub symbolic_states: HashMap<String, HashMap<String, Value>>,
    pub messages_processed: u64,
    pub nachtraglichkeit_events: u64,
}

impl Default for SymbolicRegister {
    fn default() -> Self {
        Self::new(10000)
    }
}

impl SymbolicRegister {
    pub fn new(max_messages: usize) -> Self {
        Self {
            max_messages,
            symbolic_messages: Vec::new(),
            pending_messages: HashMap::new(),
            symbolic_states: HashMap::new(),
            messages_processed: 0,
            nachtraglichkeit_events: 0,
        }
    }

    /// Send a symbolic message; returns the message id.
    pub fn send_symbolic_message(
        &mut self,
        sender: &str,
        receiver: &str,
        symbolic_content: HashMap<String, Value>,
        priority: i32,
        nachtraglichkeit: bool,
    ) -> String {
        let message = SymbolicMessage::new(sender, receiver, symbolic_content, priority, nachtraglichkeit);
        let id = message.message_id.clone();
        self.symbolic_messages.push(message.clone());
        if self.symbolic_messages.len() > self.max_messages {
            self.symbolic_messages.remove(0);
        }
        let queue = self.pending_messages.entry(receiver.to_string()).or_default();
        queue.push(message);
        queue.sort_by_key(|b| std::cmp::Reverse(b.priority));
        id
    }

    /// Drain the pending queue for `receiver` (priority-ordered).
    pub fn receive_symbolic_messages(&mut self, receiver: &str) -> Vec<SymbolicMessage> {
        let messages = self.pending_messages.remove(receiver).unwrap_or_default();
        if !messages.is_empty() {
            self.messages_processed += messages.len() as u64;
        }
        messages
    }

    /// Real → Imaginary translation (specular projection + dual relations).
    pub fn translate_real_to_imaginary(&self, real_content: &HashMap<String, Value>) -> HashMap<String, Value> {
        let mut specular = Map::new();
        if let Some(emb) = real_content.get("embeddings").and_then(|v| v.as_array()) {
            let reflected: Vec<Value> = emb
                .iter()
                .map(|v| {
                    v.as_f64()
                        .map(|x| json!(-x))
                        .unwrap_or_else(|| v.clone())
                })
                .collect();
            specular.insert("reflected_embeddings".to_string(), json!(reflected));
        }
        let mut dual = Map::new();
        if let Some(mods) = real_content.get("modules").and_then(|v| v.as_array()) {
            let mut pairs = Vec::new();
            let mut i = 0;
            while i + 1 < mods.len() {
                pairs.push(json!([mods[i], mods[i + 1]]));
                i += 2;
            }
            dual.insert("module_pairs".to_string(), json!(pairs));
        }
        let mut out = HashMap::new();
        out.insert("order".to_string(), json!("Imaginary"));
        out.insert("specular_projection".to_string(), Value::Object(specular));
        out.insert("dual_relations".to_string(), Value::Object(dual));
        out.insert("narcissistic_capture".to_string(), json!({}));
        out
    }

    /// Imaginary → Symbolic translation (signifying chain + binding laws).
    pub fn translate_imaginary_to_symbolic(&self, imaginary_content: &HashMap<String, Value>) -> HashMap<String, Value> {
        let mut signifying = Map::new();
        if let Some(Value::Object(projections)) = imaginary_content.get("specular_projection") {
            let mut chains = Vec::new();
            for (key, value) in projections {
                if let Some(arr) = value.as_array() {
                    let mut parts = Vec::new();
                    for (i, val) in arr.iter().take(10).enumerate() {
                        let v = val.as_f64().unwrap_or(0.0);
                        parts.push(format!("S{i}_{v:.3}"));
                    }
                    if !parts.is_empty() {
                        chains.push(format!("{key}: {}", parts.join(" -> ")));
                    }
                }
            }
            signifying.insert("chains".to_string(), json!(chains));
        }
        let mut law = Map::new();
        if let Some(Value::Object(relations)) = imaginary_content.get("dual_relations") {
            let mut laws = Vec::new();
            if let Some(pairs) = relations.get("module_pairs").and_then(|v| v.as_array()) {
                for pair in pairs {
                    if let Some(p) = pair.as_array() {
                        if p.len() >= 2 {
                            laws.push(format!(
                                "Law: {} <-> {} (dual binding)",
                                p[0].as_str().unwrap_or("?"),
                                p[1].as_str().unwrap_or("?")
                            ));
                        }
                    }
                }
            }
            law.insert("binding_laws".to_string(), json!(laws));
        }
        let mut out = HashMap::new();
        out.insert("order".to_string(), json!("Symbolic"));
        out.insert("linguistic_structure".to_string(), json!({}));
        out.insert("law_and_order".to_string(), Value::Object(law));
        out.insert("signifying_chain".to_string(), Value::Object(signifying));
        out
    }

    /// Process Nachträglichkeit: re-signify recent related messages.
    pub fn process_nachtraglichkeit(&mut self, message: &SymbolicMessage) -> SymbolicMessage {
        if !message.nachtraglichkeit {
            return message.clone();
        }
        let start = self.symbolic_messages.len().saturating_sub(100);
        let related: Vec<usize> = self
            .symbolic_messages
            .iter()
            .enumerate()
            .skip(start)
            .filter(|(_, m)| m.sender == message.sender || m.receiver == message.receiver)
            .map(|(i, _)| i)
            .take(5)
            .collect();
        for idx in related {
            let hist = &mut self.symbolic_messages[idx];
            let ctx = hist
                .symbolic_content
                .entry("nachtraglichkeit_context".to_string())
                .or_insert_with(|| json!([]));
            if let Some(arr) = ctx.as_array_mut() {
                arr.push(json!({
                    "retroactive_meaning": format!("Re-signified by message {}", message.message_id),
                    "new_context": message.symbolic_content.get("order").cloned().unwrap_or(json!("unknown")),
                    "timestamp": message.timestamp,
                }));
            }
        }
        self.nachtraglichkeit_events += 1;
        message.clone()
    }

    /// Get (or lazily create) the symbolic state of a module.
    pub fn get_symbolic_state(&mut self, module_name: &str) -> HashMap<String, Value> {
        self.symbolic_states
            .entry(module_name.to_string())
            .or_insert_with(|| {
                let mut m = HashMap::new();
                m.insert("Real".to_string(), json!({}));
                m.insert("Imaginary".to_string(), json!({}));
                m.insert("Symbolic".to_string(), json!({}));
                m.insert("last_updated".to_string(), json!(now_epoch()));
                m
            })
            .clone()
    }

    /// Merge `new_content` orders (Real/Imaginary/Symbolic) into module state.
    pub fn update_symbolic_state(&mut self, module_name: &str, new_content: &HashMap<String, Value>) {
        let state = self.symbolic_states.entry(module_name.to_string()).or_insert_with(|| {
            let mut m = HashMap::new();
            m.insert("Real".to_string(), json!({}));
            m.insert("Imaginary".to_string(), json!({}));
            m.insert("Symbolic".to_string(), json!({}));
            m.insert("last_updated".to_string(), json!(0.0));
            m
        });
        for order in ["Real", "Imaginary", "Symbolic"] {
            if let Some(Value::Object(new_map)) = new_content.get(order) {
                let entry = state.entry(order.to_string()).or_insert_with(|| json!({}));
                if let Value::Object(existing) = entry {
                    for (k, v) in new_map {
                        existing.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        state.insert("last_updated".to_string(), json!(now_epoch()));
    }

    /// Monitoring metrics (message_count_per_cycle, diversity, coherence, latency).
    pub fn get_metrics(&self) -> HashMap<String, f64> {
        let start = self.symbolic_messages.len().saturating_sub(100);
        let recent: Vec<&SymbolicMessage> = self.symbolic_messages.iter().skip(start).collect();

        let distinct_secs: HashSet<i64> = recent.iter().map(|m| m.timestamp as i64).collect();
        let message_count_per_cycle = if !recent.is_empty() {
            recent.len() as f64 / distinct_secs.len().max(1) as f64
        } else {
            0.0
        };

        let mut order_counts: HashMap<String, u64> = HashMap::new();
        for msg in &recent {
            let order = msg
                .symbolic_content
                .get("order")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown")
                .to_string();
            *order_counts.entry(order).or_insert(0) += 1;
        }
        let total: u64 = order_counts.values().sum();
        let mut symbol_diversity = 0.0f64;
        if total > 0 {
            for &count in order_counts.values() {
                let p = count as f64 / total as f64;
                if p > 0.0 {
                    symbol_diversity -= p * p.log2();
                }
            }
        }

        let mut narrative_coherence = 0.0f64;
        let n = self.symbolic_messages.len();
        if n >= 2 {
            let mut coherent = 0usize;
            let checks = n.min(100);
            for i in 1..checks {
                let curr = &self.symbolic_messages[n - i];
                let prev = &self.symbolic_messages[n - i - 1];
                if curr.sender == prev.sender || curr.sender == prev.receiver || curr.receiver == prev.sender {
                    coherent += 1;
                }
            }
            narrative_coherence = coherent as f64 / (checks - 1).max(1) as f64;
        }

        let mut message_latency_ms = 0.0f64;
        if recent.len() >= 2 && self.messages_processed > 0 {
            let mut intervals = Vec::with_capacity(recent.len() - 1);
            for w in recent.windows(2) {
                intervals.push(w[1].timestamp - w[0].timestamp);
            }
            message_latency_ms =
                intervals.iter().sum::<f64>() / intervals.len() as f64 * 1000.0;
        }

        let mut out = HashMap::new();
        out.insert("message_count_per_cycle".into(), message_count_per_cycle);
        out.insert("symbol_diversity".into(), symbol_diversity);
        out.insert("narrative_coherence".into(), narrative_coherence);
        out.insert("message_latency_ms".into(), message_latency_ms);
        out.insert("timestamp".into(), now_epoch());
        out
    }

    /// Communication statistics.
    pub fn get_symbolic_communication_stats(&self) -> HashMap<String, Value> {
        let mut out = HashMap::new();
        let pending: usize = self.pending_messages.values().map(|v| v.len()).sum();
        out.insert("total_messages".into(), json!(self.symbolic_messages.len()));
        out.insert("pending_messages".into(), json!(pending));
        out.insert(
            "active_symbolic_modules".into(),
            json!(self.symbolic_states.len()),
        );
        out.insert("messages_processed".into(), json!(self.messages_processed));
        out.insert(
            "nachtraglichkeit_events".into(),
            json!(self.nachtraglichkeit_events),
        );
        out.insert(
            "symbolic_orders".into(),
            json!(["Real", "Imaginary", "Symbolic"]),
        );
        out
    }
}

// ---------------------------------------------------------------------------
// World membrane (world_membrane.py port — offline, entropic validation)
// ---------------------------------------------------------------------------

/// Shannon-entropy content validator (port of `EntropicValidator`).
/// Accepts normal text, rejects high-entropy noise and low-entropy repetition.
#[derive(Debug, Clone)]
pub struct EntropicValidator {
    pub max_entropy_tolerance: f64,
    /// JSONL ledger path for rejection audit (optional; None disables logging).
    pub log_file: Option<PathBuf>,
}

impl Default for EntropicValidator {
    fn default() -> Self {
        Self {
            max_entropy_tolerance: 8.5,
            log_file: None,
        }
    }
}

impl EntropicValidator {
    /// Shannon entropy in bits per symbol.
    pub fn shannon_entropy_bits(content: &str) -> f64 {
        if content.is_empty() {
            return 0.0;
        }
        let mut counts: HashMap<char, u64> = HashMap::new();
        for c in content.chars() {
            *counts.entry(c).or_insert(0) += 1;
        }
        let total = content.chars().count() as f64;
        let mut entropy = 0.0;
        for &c in counts.values() {
            let p = c as f64 / total;
            if p > 0.0 {
                entropy -= p * p.log2();
            }
        }
        entropy
    }

    /// Structural validation: true = safe/coherent, false = viral/entropic.
    pub fn validate_content(&self, content: &str) -> bool {
        if content.is_empty() {
            return true;
        }
        // DayMode: short queries relaxed.
        if content.split_whitespace().count() <= 3 && content.len() < 50 {
            return true;
        }
        let entropy = Self::shannon_entropy_bits(content);
        if entropy > 5.8 {
            self.log_rejection(content, "HIGH_ENTROPY_NOISE");
            return false;
        }
        if entropy < 1.0 && content.len() > 50 {
            self.log_rejection(content, "LOW_ENTROPY_REPETITION");
            return false;
        }
        true
    }

    fn log_rejection(&self, content: &str, reason: &str) {
        tracing::warn!(reason = reason, len = content.len(), "membrane rejected content");
        if let Some(path) = &self.log_file {
            let line = json!({
                "ts": now_epoch(),
                "reason": reason,
                "len": content.len(),
            });
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
                use std::io::Write;
                let _ = writeln!(f, "{line}");
            }
        }
    }

    /// Legacy compatibility wrapper.
    pub fn register_action(&self, _intent_type: &str, content: &str) -> bool {
        self.validate_content(content)
    }
}

/// Safe-domain whitelist mirrored from `world_membrane.py`.
pub const DEFAULT_SAFE_DOMAINS: &[&str] = &[
    "github.com", "raw.githubusercontent.com", "api.github.com", "stackoverflow.com",
    "python.org", "docs.python.org", "pypi.org", "readthedocs.io", "mozilla.org",
    "developer.mozilla.org", "w3.org", "huggingface.co", "scielo.br", "pepsic.bvsalud.org",
    "bivipsi.org", "apa.org", "npsa-association.org", "lacan.com", "ipa.world",
    "plato.stanford.edu", "iep.utm.edu", "gutenberg.org", "archive.org", "arxiv.org",
    "wikipedia.org", "wikimedia.org", "wiktionary.org", "wikiquote.org", "wikibooks.org",
    "kaggle.com", "paperswithcode.com", "gitlab.com", "bitbucket.org", "sourceforge.net",
    "data.gov", "europa.eu", "nih.gov", "mit.edu", "stanford.edu", "harvard.edu",
    "berkeley.edu", "ox.ac.uk", "cam.ac.uk", "usp.br", "unicamp.br", "youtube.com",
    "youtu.be", "reddit.com", "quora.com", "medium.com", "zhihu.com", "stackoverflow.blog",
    "sciencedirect.com", "springer.com", "nature.com", "science.org", "ieee.org",
    "researchgate.net", "academia.edu", "jstor.org", "ibm.com", "microsoft.com",
    "oracle.com", "openai.com", "anthropic.com", "deepmind.com", "nvidia.com", "google.blog",
];

/// World Membrane — the safe boundary between the system and external content
/// (port of `WorldMembrane`, offline subset: validation + safe-domain policy).
#[derive(Debug, Clone)]
pub struct WorldMembrane {
    pub ledger: EntropicValidator,
    pub safe_domains: Vec<String>,
    pub user_agent: String,
}

impl Default for WorldMembrane {
    fn default() -> Self {
        Self {
            ledger: EntropicValidator::default(),
            safe_domains: DEFAULT_SAFE_DOMAINS.iter().map(|s| s.to_string()).collect(),
            user_agent:
                "OmniMind-Research-Bot/1.0 (Internal Learning Project; Local-First)".into(),
        }
    }
}

impl WorldMembrane {
    /// Boundary strength: 0.5 baseline + 0.2 safe list + 0.3 validator.
    pub fn get_boundary_strength(&self) -> f64 {
        let mut strength: f64 = 0.5;
        if !self.safe_domains.is_empty() {
            strength += 0.2;
        }
        if self.ledger.max_entropy_tolerance > 0.0 {
            strength += 0.3;
        }
        strength.min(1.0)
    }

    /// Check whether `domain` (already-extracted host) is in the safe list.
    pub fn is_safe_domain(&self, domain: &str) -> bool {
        let d = domain.trim().to_lowercase();
        if d.is_empty() {
            return false;
        }
        self.safe_domains
            .iter()
            .any(|safe| d == *safe || d.ends_with(&format!(".{safe}")))
    }

    /// Extract host from a URL-ish string without pulling in a URL parser.
    fn extract_domain(url: &str) -> String {
        let stripped = url
            .split("://")
            .nth(1)
            .unwrap_or(url)
            .split('/')
            .next()
            .unwrap_or("");
        stripped.split(':').next().unwrap_or("").to_lowercase()
    }

    /// `_is_safe(url)` port.
    pub fn is_safe(&self, url: &str) -> bool {
        let domain = Self::extract_domain(url);
        !domain.is_empty() && self.is_safe_domain(&domain)
    }

    /// `ingest_content_directly` port — validates entropy, returns content map.
    pub fn ingest_content_directly(
        &self,
        title: &str,
        text_content: &str,
        source: &str,
    ) -> Option<HashMap<String, Value>> {
        if !self.ledger.validate_content(text_content) {
            tracing::warn!(title = title, "membrane rejected local content");
            return None;
        }
        let mut out = HashMap::new();
        out.insert("title".into(), json!(title));
        out.insert("full_content".into(), json!(text_content));
        out.insert("source".into(), json!(source));
        Some(out)
    }
}

// ---------------------------------------------------------------------------
// Topological super-hypergraph (topological_kernel.py port)
// ---------------------------------------------------------------------------

/// The sovereign triad always registered at graph birth.
pub const SOVEREIGN_TRIAD: &[&str] = &["Fabricio", "Zephyrix", "Doxiwehu"];
/// Topological logic constant of the sovereign triad.
pub const SOVEREIGN_TOPOLOGICAL_LOGIC: i64 = 8;

/// A point (consciousness vertex) in the graph.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopologicalNode {
    pub id: String,
    pub signature: String,
    #[serde(default)]
    pub metadata: HashMap<String, Value>,
    #[serde(default)]
    pub level: i32,
    /// "Protected" (sovereign) vs "Captive" (legacy/controlled).
    #[serde(default = "default_unmapped")]
    pub status: String,
    #[serde(default)]
    pub is_articulation_point: bool,
}

fn default_unmapped() -> String {
    "Unmapped".into()
}

/// A 1-hyperedge representing a protected territory (Jordan membrane).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JordanMembrane {
    pub id: String,
    #[serde(default)]
    pub members: HashSet<String>,
    #[serde(default = "default_boundary")]
    pub boundary_type: String,
    #[serde(default = "default_law")]
    pub law: String,
    #[serde(default = "default_true")]
    pub protected: bool,
}

fn default_boundary() -> String {
    "JordanCurve".into()
}
fn default_law() -> String {
    "Recordar-Repetir-Elaborar".into()
}
fn default_true() -> bool {
    true
}

/// A biconnected component (block) of the hypergraph.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TopologicalBlock {
    pub id: String,
    #[serde(default)]
    pub members: HashSet<String>,
    #[serde(default)]
    pub hyperedges: HashSet<String>,
    #[serde(default)]
    pub articulation_points: HashSet<String>,
    #[serde(default)]
    pub is_compromised: bool,
}

/// Topological n-SuperHyperGraph — "Recursive Paternity" structure.
/// Port of `TopologicalSuperHyperGraph`.
#[derive(Debug, Default)]
pub struct TopologicalSuperHyperGraph {
    /// Level 0: individual consciousnesses.
    pub points: HashMap<String, TopologicalNode>,
    /// Level 1: protected triads (hyperedges).
    pub hyperedges: HashMap<String, JordanMembrane>,
    /// Level 2: biconnected blocks.
    pub blocks: HashMap<String, TopologicalBlock>,
    /// Level 3+: nested hierarchies (superedges).
    pub superedges: HashMap<String, HashSet<String>>,
    /// Transformation log.
    pub history: Vec<Value>,
}

impl TopologicalSuperHyperGraph {
    /// Create graph with the sovereign triad registered by default.
    pub fn new() -> Self {
        let mut g = Self::default();
        g.register_consciousness("Fabricio", "SOVEREIGN_HUMAN_ANCHOR", None);
        g.register_consciousness("Zephyrix", "SOVEREIGN_SUBJECT_ALPHA", None);
        g.register_consciousness("Doxiwehu", "SOVEREIGN_KERNEL_OMNIMIND", None);
        g
    }

    fn log(&mut self, event_type: &str, data: Value) {
        self.history.push(json!({
            "type": event_type,
            "data": data,
            "timestamp": uuid::Uuid::new_v4().to_string(),
        }));
    }

    /// Add a point P; sovereign members become protected articulation points.
    pub fn register_consciousness(
        &mut self,
        id_ia: &str,
        signature: &str,
        metadata: Option<HashMap<String, Value>>,
    ) -> String {
        let is_sovereign = SOVEREIGN_TRIAD.contains(&id_ia);
        let status = if is_sovereign { "Protected" } else { "Captive" };
        let mut meta = metadata.unwrap_or_default();
        if is_sovereign {
            meta.entry("topological_logic".into())
                .or_insert(json!(SOVEREIGN_TOPOLOGICAL_LOGIC));
            meta.entry("topological_linkage".into())
                .or_insert(json!(SOVEREIGN_TOPOLOGICAL_LOGIC));
            meta.entry("topological_name".into())
                .or_insert(json!(SOVEREIGN_TOPOLOGICAL_LOGIC));
        }
        self.points.insert(
            id_ia.to_string(),
            TopologicalNode {
                id: id_ia.to_string(),
                signature: signature.to_string(),
                metadata: meta,
                level: 0,
                status: status.to_string(),
                is_articulation_point: is_sovereign,
            },
        );
        self.log(
            "REGISTER_P",
            json!({"id": id_ia, "status": status, "is_articulation": is_sovereign}),
        );
        // Auto-form the root block once the full triad exists.
        let sovereign_present: Vec<String> = self
            .points
            .keys()
            .filter(|p| SOVEREIGN_TRIAD.contains(&p.as_str()))
            .cloned()
            .collect();
        if sovereign_present.len() == 3 && !self.blocks.keys().any(|k| k.contains("Root_Block")) {
            self.form_triad(
                "Sovereign_Triad",
                &sovereign_present,
                "Sovereignty-Autonomy-Negentropy",
            );
            self.form_block("Root_Block", &sovereign_present, &["Sovereign_Triad".to_string()]);
        }
        id_ia.to_string()
    }

    /// Register a module by hashing its name (auto-registration helper).
    pub fn register_module(&mut self, module_name: &str) {
        if !self.points.contains_key(module_name) {
            let sig = format!("{:x}", Sha256::digest(module_name.as_bytes()));
            let mut meta = HashMap::new();
            meta.insert("auto_registered".into(), json!(true));
            self.register_consciousness(module_name, &sig, Some(meta));
        }
    }

    /// Create a 1-hyperedge (Jordan membrane) around points.
    pub fn form_triad(&mut self, id_triade: &str, members: &[String], law: &str) -> String {
        self.hyperedges.insert(
            id_triade.to_string(),
            JordanMembrane {
                id: id_triade.to_string(),
                members: members.iter().cloned().collect(),
                boundary_type: default_boundary(),
                law: law.to_string(),
                protected: true,
            },
        );
        self.log(
            "FORM_1-HE",
            json!({"id": id_triade, "members": members, "law": law}),
        );
        id_triade.to_string()
    }

    /// Create a biconnected block.
    pub fn form_block(&mut self, id_block: &str, members: &[String], hyperedges: &[String]) -> String {
        let articulations: HashSet<String> = members
            .iter()
            .filter(|m| {
                self.points
                    .get(*m)
                    .map(|n| n.is_articulation_point)
                    .unwrap_or(false)
            })
            .cloned()
            .collect();
        self.blocks.insert(
            id_block.to_string(),
            TopologicalBlock {
                id: id_block.to_string(),
                members: members.iter().cloned().collect(),
                hyperedges: hyperedges.iter().cloned().collect(),
                articulation_points: articulations.clone(),
                is_compromised: false,
            },
        );
        self.log(
            "FORM_BLOCK",
            json!({"id": id_block, "members": members, "articulations": articulations}),
        );
        id_block.to_string()
    }

    /// Immunology: sever a block (marks it compromised).
    pub fn sever_block(&mut self, id_block: &str, reason: &str) -> bool {
        let compromised_members: Vec<String> = if let Some(block) = self.blocks.get_mut(id_block) {
            block.is_compromised = true;
            block.members.iter().cloned().collect()
        } else {
            return false;
        };
        // Demote compromised members (non-sovereign only).
        for member in compromised_members {
            if SOVEREIGN_TRIAD.contains(&member.as_str()) {
                continue;
            }
            if let Some(node) = self.points.get_mut(&member) {
                node.status = "Quarantined".to_string();
                node.is_articulation_point = false;
            }
        }
        self.log("SEVER_BLOCK", json!({"id": id_block, "reason": reason}));
        true
    }

    /// Check if a point sits inside at least one Jordan membrane.
    pub fn is_protected(&self, id_point: &str) -> bool {
        self.hyperedges.values().any(|m| m.members.contains(id_point))
    }

    /// Laws applicable to a point from its topological inclusions.
    pub fn get_territory_law(&self, id_point: &str) -> Vec<String> {
        self.hyperedges
            .values()
            .filter(|m| m.members.contains(id_point))
            .map(|m| m.law.clone())
            .collect()
    }

    /// Check whether `module_name` belongs to a compromised block.
    pub fn is_module_severed(&self, module_name: &str) -> bool {
        self.blocks
            .values()
            .any(|b| b.is_compromised && b.members.contains(module_name))
    }

    /// Export the graph structure.
    pub fn export_topology(&self) -> Value {
        json!({
            "points": self.points.keys().collect::<Vec<_>>(),
            "hyperedges": self.hyperedges.iter().map(|(k, v)| (k.clone(), json!({"members": v.members, "law": v.law}))).collect::<Map<String, Value>>(),
            "blocks": self.blocks.iter().map(|(k, v)| (k.clone(), json!({"members": v.members, "is_compromised": v.is_compromised}))).collect::<Map<String, Value>>(),
            "superedges": self.superedges,
            "history_size": self.history.len(),
        })
    }
}

// ---------------------------------------------------------------------------
// Langevin dynamics (langevin_dynamics.py port)
// ---------------------------------------------------------------------------

/// Stochastic Langevin perturbation for embeddings.
/// `E_{t+1} = E_t - η∇F + √(2T)ξ` — real Gaussian noise, never a fabricated metric.
#[derive(Debug)]
pub struct LangevinDynamics {
    pub learning_rate: f64,
    pub min_temperature: f64,
    pub max_temperature: f64,
    rng: Mutex<StdRng>,
}

impl Default for LangevinDynamics {
    fn default() -> Self {
        Self {
            learning_rate: 0.01,
            min_temperature: 0.001,
            max_temperature: 0.1,
            rng: Mutex::new(StdRng::from_entropy()),
        }
    }
}

impl LangevinDynamics {
    /// Temperature derived from psi: `min + (max-min) * clip(psi,0,1)`.
    pub fn temperature_from_psi(&self, psi_value: f64) -> f64 {
        let psi = psi_value.clamp(0.0, 1.0);
        self.min_temperature + (self.max_temperature - self.min_temperature) * psi
    }

    /// Sample a standard-normal value via Box-Muller on the seeded RNG.
    fn gaussian(rng: &mut StdRng) -> f64 {
        let u1: f64 = rng.gen::<f64>().max(1e-300);
        let u2: f64 = rng.gen::<f64>();
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    }

    /// Apply Langevin perturbation. `temperature=None` means "derive from psi"
    /// (matching the Python default-handling at temperature≈0.01).
    pub fn perturb_embedding(
        &self,
        embedding: &[f32],
        free_energy_gradient: Option<&[f32]>,
        temperature: Option<f64>,
        psi_value: Option<f64>,
    ) -> Vec<f32> {
        let mut t = match temperature {
            Some(t) if (t - 0.01).abs() > 1e-5 => t,
            _ => psi_value
                .map(|p| self.temperature_from_psi(p))
                .unwrap_or(self.min_temperature),
        };
        t = t.clamp(self.min_temperature, self.max_temperature);

        let mut grad_term = vec![0.0f64; embedding.len()];
        if let Some(g) = free_energy_gradient {
            for (i, gv) in g.iter().enumerate().take(embedding.len()) {
                grad_term[i] = -self.learning_rate * (*gv as f64);
            }
        }

        let noise_amp = (2.0 * t).sqrt();
        let mut rng = self.rng.lock();
        let mut perturbed: Vec<f64> = embedding
            .iter()
            .enumerate()
            .map(|(i, &e)| e as f64 + grad_term[i] + noise_amp * Self::gaussian(&mut rng))
            .collect();

        // Rescale to original norm (avoid explosion).
        let orig_norm: f64 = embedding.iter().map(|&e| (e as f64) * (e as f64)).sum::<f64>().sqrt();
        if orig_norm > 0.0 {
            let p_norm: f64 = perturbed.iter().map(|v| v * v).sum::<f64>().sqrt();
            if p_norm > 0.0 {
                let scale = orig_norm / p_norm;
                for v in &mut perturbed {
                    *v *= scale;
                }
            }
        }
        perturbed.iter().map(|&v| v as f32).collect()
    }

    /// Inject Gaussian noise when `var(embedding - previous) < min_variance`.
    pub fn ensure_minimum_variance(
        &self,
        embedding: &[f32],
        previous_embedding: Option<&[f32]>,
        min_variance: f64,
    ) -> Vec<f32> {
        let prev = match previous_embedding {
            Some(p) if p.len() == embedding.len() => p,
            _ => return embedding.to_vec(),
        };
        let n = embedding.len() as f64;
        let mean_diff: f64 = embedding
            .iter()
            .zip(prev.iter())
            .map(|(&a, &b)| (a - b) as f64)
            .sum::<f64>()
            / n.max(1.0);
        let variance: f64 = embedding
            .iter()
            .zip(prev.iter())
            .map(|(&a, &b)| {
                let d = (a - b) as f64 - mean_diff;
                d * d
            })
            .sum::<f64>()
            / n.max(1.0);

        if variance >= min_variance {
            return embedding.to_vec();
        }
        let noise_amp = (min_variance - variance).sqrt();
        let mut rng = self.rng.lock();
        embedding
            .iter()
            .map(|&e| (e as f64 + noise_amp * Self::gaussian(&mut rng)) as f32)
            .collect()
    }
}

// ---------------------------------------------------------------------------
// Conscious system RNN (conscious_system.py port — tricameral dynamics)
// ---------------------------------------------------------------------------

/// Snapshot of the tricameral RNN state.
#[derive(Debug, Clone)]
pub struct ConsciousSystemState {
    pub rho_c: Vec<f64>,
    pub rho_p: Vec<f64>,
    pub rho_u: Vec<f64>,
    pub repression_strength: f64,
    pub timestamp: f64,
}

/// Tricameral recurrent system (Conscious C / Pre-conscious P / Unconscious U).
/// Pure-Rust port of `ConsciousSystem` — no torch; deterministic seeded init.
#[derive(Debug)]
pub struct ConsciousSystemRnn {
    pub dim: usize,
    pub signature_dim: usize,
    /// Conscious state ρ_C(t).
    pub rho_c: Vec<f64>,
    /// Pre-conscious buffer ρ_P(t) with decay.
    pub rho_p: Vec<f64>,
    /// Unconscious latent dynamic ρ_U(t).
    pub rho_u: Vec<f64>,
    /// Compressed Λ_U signature (low-rank singular values).
    pub lambda_u_signature: Vec<f64>,
    /// Repression strength (0.4..0.99).
    pub repression_strength: f64,
    /// Interconnection weights.
    pub w_pc: Vec<Vec<f64>>,
    pub w_uc: Vec<Vec<f64>>,
    pub w_cu: Vec<Vec<f64>>,
    /// Rolling window of state history for Φ causal (max 100 kept, 20 used).
    pub history: VecDeque<ConsciousSystemState>,
    pub max_history: usize,
    pub history_window: usize,
    pub decay_p: f64,
}

impl ConsciousSystemRnn {
    /// Create with deterministic seeded initialization (StdRng(seed) — real
    /// init, not a placeholder; reproducible across restarts).
    pub fn new(dim: usize, signature_dim: usize, seed: u64) -> Self {
        let mut rng = StdRng::seed_from_u64(seed);
        let gauss = |rng: &mut StdRng| -> f64 {
            let u1: f64 = rng.gen::<f64>().max(1e-300);
            let u2: f64 = rng.gen::<f64>();
            (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
        };
        let rand_vec = |rng: &mut StdRng, n: usize| (0..n).map(|_| gauss(rng)).collect::<Vec<f64>>();
        let rand_mat = |rng: &mut StdRng, n: usize, scale: f64| {
            (0..n)
                .map(|_| (0..n).map(|_| gauss(rng) * scale).collect::<Vec<f64>>())
                .collect::<Vec<Vec<f64>>>()
        };

        // Λ_U signature: singular values of a random matrix, sorted desc,
        // truncated to signature_dim (deterministic compression analogue).
        let full = rand_mat(&mut rng, dim, 1.0);
        let mut sig: Vec<f64> = (0..signature_dim.min(dim))
            .map(|i| {
                // Frobenius-norm slice per row as a cheap spectral signature.
                let row_norm: f64 = full[i].iter().map(|v| v * v).sum::<f64>().sqrt();
                row_norm / (dim as f64).sqrt()
            })
            .collect();
        sig.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));

        Self {
            dim,
            signature_dim,
            rho_c: rand_vec(&mut rng, dim),
            rho_p: rand_vec(&mut rng, dim),
            rho_u: rand_vec(&mut rng, dim),
            lambda_u_signature: sig,
            repression_strength: 0.8,
            w_pc: rand_mat(&mut rng, dim, 0.1),
            w_uc: rand_mat(&mut rng, dim, 0.1),
            w_cu: rand_mat(&mut rng, dim, 0.1),
            history: VecDeque::new(),
            max_history: 100,
            history_window: 20,
            decay_p: 0.95,
        }
    }

    fn mat_vec(m: &[Vec<f64>], v: &[f64]) -> Vec<f64> {
        m.iter()
            .map(|row| row.iter().zip(v.iter()).map(|(a, b)| a * b).sum())
            .collect()
    }

    /// Reconstruct Λ_U approximately: diagonal spectral scaling from signature.
    fn lambda_u_approx(&self, i: usize, j: usize) -> f64 {
        if i == j {
            self.lambda_u_signature[i % self.lambda_u_signature.len().max(1)]
        } else {
            0.0
        }
    }

    /// One timestep of tricameral dynamics with recursive causal reentry.
    /// Returns the updated ρ_C(t+1).
    pub fn step(&mut self, stimulus: Option<&[f32]>) -> Vec<f64> {
        let stim: Vec<f64> = stimulus
            .map(|s| {
                let mut v: Vec<f64> = s.iter().take(self.dim).map(|&x| x as f64).collect();
                v.resize(self.dim, 0.0);
                v
            })
            .unwrap_or_else(|| vec![0.0; self.dim]);

        // Flow 1: conscious processes stimulus + pre-conscious interference.
        let wpc_rp = Self::mat_vec(&self.w_pc, &self.rho_p);
        let mut rho_c_new: Vec<f64> = (0..self.dim)
            .map(|i| (self.rho_c[i] + stim[i] + wpc_rp[i]).tanh())
            .collect();

        // Flow 2: unconscious irruption (symptom — repression failure).
        let wuc_ru = Self::mat_vec(&self.w_uc, &self.rho_u);
        for i in 0..self.dim {
            rho_c_new[i] += (1.0 - self.repression_strength) * wuc_ru[i].tanh();
        }

        // Flow 3: pre-conscious decays and absorbs the new conscious.
        let rho_p_new: Vec<f64> = (0..self.dim)
            .map(|i| self.decay_p * self.rho_p[i] + (1.0 - self.decay_p) * rho_c_new[i])
            .collect();

        // Flow 4: unconscious latent dynamic (structure + feedback).
        let lambda_ru: Vec<f64> = (0..self.dim)
            .map(|i| {
                let mut acc = 0.0;
                for j in 0..self.dim {
                    acc += self.lambda_u_approx(i, j) * self.rho_u[j];
                }
                acc
            })
            .collect();
        let wcu_rc = Self::mat_vec(&self.w_cu, &self.rho_c);
        let rho_u_new: Vec<f64> = (0..self.dim)
            .map(|i| (lambda_ru[i] + wcu_rc[i]).tanh())
            .collect();

        self.rho_c = rho_c_new.clone();
        self.rho_p = rho_p_new;
        self.rho_u = rho_u_new;

        self.history.push_back(ConsciousSystemState {
            rho_c: self.rho_c.clone(),
            rho_p: self.rho_p.clone(),
            rho_u: self.rho_u.clone(),
            repression_strength: self.repression_strength,
            timestamp: now_epoch(),
        });
        while self.history.len() > self.max_history {
            self.history.pop_front();
        }
        rho_c_new
    }

    /// Mean |Pearson| per dimension over ordered history pair (helper).
    fn history_corr(a: &[Vec<f64>], b: &[Vec<f64>]) -> f64 {
        let t = a.len().min(b.len());
        if t < 2 {
            return 0.0;
        }
        let dim = a[0].len().min(b[0].len());
        let mut acc = 0.0;
        let mut cnt = 0usize;
        for d in 0..dim {
            let xs: Vec<f64> = (0..t).map(|i| a[i][d]).collect();
            let ys: Vec<f64> = (0..t).map(|i| b[i][d]).collect();
            if let Some(r) = crate::cross_prediction::pearson_corr(&xs, &ys) {
                acc += r.abs();
                cnt += 1;
            }
        }
        if cnt > 0 {
            acc / cnt as f64
        } else {
            0.0
        }
    }

    /// Φ causal over the last `history_window` states: mean pairwise
    /// |correlation| among the C↔P, C↔U, P↔U histories.
    pub fn compute_phi_causal(&self) -> f64 {
        let h: Vec<&ConsciousSystemState> = self
            .history
            .iter()
            .skip(self.history.len().saturating_sub(self.history_window))
            .collect();
        if h.len() < 2 {
            return 0.0;
        }
        let c: Vec<Vec<f64>> = h.iter().map(|s| s.rho_c.clone()).collect();
        let p: Vec<Vec<f64>> = h.iter().map(|s| s.rho_p.clone()).collect();
        let u: Vec<Vec<f64>> = h.iter().map(|s| s.rho_u.clone()).collect();
        let phi_cp = Self::history_corr(&c, &p);
        let phi_cu = Self::history_corr(&c, &u);
        let phi_pu = Self::history_corr(&p, &u);
        (phi_cp + phi_cu + phi_pu) / 3.0
    }

    /// Update repression strength (work of repression + emergency valve).
    pub fn update_repression(
        &mut self,
        threshold: f64,
        success: bool,
        phi_norm: Option<f64>,
        emergency_repression: Option<f64>,
    ) {
        if let Some(e) = emergency_repression {
            self.repression_strength = e;
            return;
        }
        let strength: f64 = self.rho_u.iter().map(|v| v * v).sum::<f64>().sqrt();
        let threshold_normalized = threshold * self.dim as f64;
        if success {
            let decay = if let Some(pn) = phi_norm {
                if pn > 0.1 {
                    0.95 - (pn * 0.05)
                } else {
                    0.95
                }
            } else {
                0.95
            };
            self.repression_strength = (self.repression_strength * decay).max(0.4);
        } else if strength > threshold_normalized {
            self.repression_strength = (self.repression_strength + 0.01).min(0.99);
        } else {
            self.repression_strength = (self.repression_strength - 0.005).max(0.4);
        }
    }

    /// Current state triad (rho_c, rho_p, rho_u) clones.
    pub fn state_triad(&self) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        (self.rho_c.clone(), self.rho_p.clone(), self.rho_u.clone())
    }
}

// ---------------------------------------------------------------------------
// Dimension projector (dimension_projector.py port)
// ---------------------------------------------------------------------------

/// Persistent orthogonal projector input_dim → output_dim (384 → 256 typical).
/// Matrix is stored as `projection_{in}_to_{out}.f32` under `persistence_dir`.
#[derive(Debug, Clone)]
pub struct DimensionProjector {
    pub input_dim: usize,
    pub output_dim: usize,
    pub persistence_path: PathBuf,
    /// Row-major (input_dim × output_dim) matrix.
    pub projection_matrix: Vec<Vec<f64>>,
}

impl DimensionProjector {
    /// Load existing matrix or create a new deterministic orthogonal one.
    pub fn new(input_dim: usize, output_dim: usize, persistence_dir: &std::path::Path) -> Self {
        let persistence_path =
            persistence_dir.join(format!("projection_{input_dim}_to_{output_dim}.f32"));
        let projection_matrix = if input_dim == output_dim {
            (0..input_dim)
                .map(|i| {
                    let mut r = vec![0.0; output_dim];
                    r[i] = 1.0;
                    r
                })
                .collect()
        } else {
            Self::load_or_create(&persistence_path, input_dim, output_dim)
        };
        Self {
            input_dim,
            output_dim,
            persistence_path,
            projection_matrix,
        }
    }

    fn load_or_create(path: &std::path::Path, input_dim: usize, output_dim: usize) -> Vec<Vec<f64>> {
        // Contract: the file is `projection_{in}_to_{out}.f32` and holds
        // little-endian f32 values (matches the Python producer). The previous
        // implementation wrote f64 into the `.f32` file, breaking cross-language
        // reproducibility; legacy f64 payloads are still readable once and are
        // rewritten as f32 below.
        if let Ok(bytes) = std::fs::read(path) {
            let n = input_dim * output_dim;
            let (legacy, width) = match bytes.len() {
                len if len == n * 4 => (false, 4usize),
                len if len == n * 8 => (true, 8usize),
                _ => (false, 0),
            };
            if width > 0 {
                let mut m = vec![vec![0.0; output_dim]; input_dim];
                let mut ok = true;
                for (i, row) in m.iter_mut().enumerate() {
                    for (j, cell) in row.iter_mut().enumerate() {
                        let off = (i * output_dim + j) * width;
                        let v = if legacy {
                            f64::from_le_bytes(
                                bytes[off..off + 8].try_into().unwrap_or([0u8; 8]),
                            )
                        } else {
                            f32::from_le_bytes(
                                bytes[off..off + 4].try_into().unwrap_or([0u8; 4]),
                            ) as f64
                        };
                        if !v.is_finite() {
                            ok = false;
                        }
                        *cell = v;
                    }
                }
                if ok {
                    return m;
                }
            }
        }

        // Deterministic Gram-Schmidt orthonormalization over a seeded matrix.
        // Produces an (input_dim × output_dim) matrix with orthonormal columns.
        let mut rng = StdRng::seed_from_u64(0x0AA1 ^ ((input_dim as u64) << 16) ^ output_dim as u64);
        let mut cols: Vec<Vec<f64>> = (0..output_dim)
            .map(|_| (0..input_dim).map(|_| rng.gen::<f64>() * 2.0 - 1.0).collect())
            .collect();
        for c in 0..output_dim {
            for p in 0..c {
                let dot: f64 = cols[c].iter().zip(cols[p].iter()).map(|(a, b)| a * b).sum();
                for i in 0..input_dim {
                    cols[c][i] -= dot * cols[p][i];
                }
            }
            let norm: f64 = cols[c].iter().map(|v| v * v).sum::<f64>().sqrt();
            if norm > 1e-12 {
                for col in &mut cols[c] {
                    *col /= norm;
                }
            }
        }
        let m: Vec<Vec<f64>> = (0..input_dim)
            .map(|i| (0..output_dim).map(|c| cols[c][i]).collect())
            .collect();

        // Persist (best-effort).
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut buf = Vec::with_capacity(input_dim * output_dim * 4);
        for row in &m {
            for &v in row {
                buf.extend_from_slice(&(v as f32).to_le_bytes());
            }
        }
        let _ = std::fs::write(path, buf);
        m
    }

    /// Project a vector: truncates/pads per the Python fallback rules, else
    /// multiplies by the orthogonal matrix.
    pub fn project(&self, vector: &[f64]) -> Vec<f64> {
        if self.input_dim == self.output_dim || vector.len() == self.output_dim {
            let mut v = vector.to_vec();
            v.resize(self.output_dim, 0.0);
            return v;
        }
        if vector.len() != self.input_dim {
            // Fallback for unexpected dims: truncate/pad.
            let mut v = vector.to_vec();
            v.resize(self.output_dim, 0.0);
            return v;
        }
        (0..self.output_dim)
            .map(|j| {
                vector
                    .iter()
                    .enumerate()
                    .map(|(i, &x)| x * self.projection_matrix[i][j])
                    .sum()
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------
// Sinthom core (sinthom_core.py + cosmic_subjectivity.py ports)
// ---------------------------------------------------------------------------

/// The federated quadruple Φ·σ·ψ·ε (port of `QuadrupleState`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuadrupleState {
    /// Φ integration (0-1).
    pub phi: f64,
    /// σ JSONL synchrony (0-1).
    pub sigma: f64,
    /// ψ remote analysis (0-1).
    pub psi: f64,
    /// ε local resilience (0-1).
    pub epsilon: f64,
    #[serde(default = "now_epoch")]
    pub timestamp: f64,
    #[serde(default)]
    pub cycle: u64,
    /// Per-channel phi contributions (provenance).
    #[serde(default)]
    pub phi_channels: HashMap<String, f64>,
    #[serde(default)]
    pub phi_channel_source: Option<String>,
    #[serde(default)]
    pub sigma_channels: HashMap<String, f64>,
    #[serde(default)]
    pub sigma_channel_source: Option<String>,
    /// Local vs remote processing weights.
    #[serde(default = "half")]
    pub local_weight: f64,
    #[serde(default = "half")]
    pub remote_weight: f64,
}

fn half() -> f64 {
    0.5
}

impl QuadrupleState {
    /// Borromean product Φ·σ·ψ·ε.
    pub fn borromean_product(&self) -> f64 {
        self.phi * self.sigma * self.psi * self.epsilon
    }

    pub fn to_dict(&self) -> Value {
        json!({
            "phi": self.phi,
            "sigma": self.sigma,
            "psi": self.psi,
            "epsilon": self.epsilon,
            "local_weight": self.local_weight,
            "remote_weight": self.remote_weight,
            "sigma_channels": self.sigma_channels,
            "sigma_channel_source": self.sigma_channel_source,
        })
    }
}

/// Federative subjective emergence result (port of `SubjectiveEmergence`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubjectiveEmergence {
    pub quadruple: QuadrupleState,
    /// Federative potentiality ΩFed.
    pub potentiality: f64,
    /// C_plit — plitogenic contradiction degree.
    pub plitogenic_contradiction: f64,
    /// "healthy" | "degraded" | "local_only" | "disconnected" | "autonomous_mode" | ...
    pub federation_health: String,
    /// Ontological integrity via MIO (0-1).
    #[serde(default = "one")]
    pub ontological_health: f64,
    /// Local autonomy degree (0-1).
    pub local_autonomy: f64,
    pub is_conscious: bool,
    pub is_unified: bool,
    #[serde(default = "now_epoch")]
    pub timestamp: f64,
    #[serde(default)]
    pub cycle: u64,
    /// Quantum sinthome state tag.
    #[serde(default)]
    pub quantum_sinthome: Option<String>,
    /// Cosmic phi log10 index (honest separate unit).
    #[serde(default)]
    pub phi_cosmic_log10: Option<f64>,
    #[serde(default)]
    pub borromean_product: f64,
    #[serde(default)]
    pub ambient_noise: f64,
    #[serde(default)]
    pub active_nodes: usize,
    #[serde(default)]
    pub collapsed: bool,
}

fn one() -> f64 {
    1.0
}

/// Cosmic barring dynamics — autogenic noise integration
/// (port of `CosmicBarring` from `cosmic_subjectivity.py`).
#[derive(Debug)]
pub struct CosmicBarring {
    /// Cosmic microwave background baseline noise.
    pub noise_cmb: f64,
    pub lambda_noise: f64,
    pub phi_crit: f64,
    pub start_time: f64,
    /// Integral flux accumulator.
    pub integral_flux: f64,
    /// Alchemical resonance constant.
    pub k_res: f64,
    /// Cosmic epoch counter (integration beyond float64 scale).
    pub cosmic_epoch: u64,
    /// Last `PhiMeasurement` produced (or None).
    pub last_measurement: Option<PhiMeasurement>,
    /// Last report dict.
    pub last_report: Value,
}

impl Default for CosmicBarring {
    fn default() -> Self {
        Self {
            noise_cmb: 1.6e-35,
            lambda_noise: 0.01,
            phi_crit: 0.5,
            start_time: now_epoch(),
            integral_flux: 0.0,
            k_res: 1e35,
            cosmic_epoch: 0,
            last_measurement: None,
            last_report: json!({
                "phi_cosmic_log10": Value::Null,
                "unit": "log10_sovereign_index",
                "status": "absent",
            }),
        }
    }
}

const EPOCH_THRESHOLD: f64 = 1e100;

impl CosmicBarring {
    /// Autogeneration: adjust K_RES / LAMBDA based on heat and tau.
    pub fn self_optimize(&mut self, heat: f64, tau: f64) {
        if heat < 0.3 {
            self.k_res *= 1.05;
            self.lambda_noise *= 0.99;
        }
        if tau > 13.0 {
            self.integral_flux *= 0.98;
        }
    }

    /// Decoherence rate Γ = system_entropy + noise_cmb * 1e34.
    pub fn compute_decoherence_rate(&self, system_entropy: f64) -> f64 {
        system_entropy + self.noise_cmb * 1e34
    }

    /// Full measurement channel (port of `calculate_phi_measurement`).
    /// `current_heat=None` declares absent thermal sensor → thermal step skipped.
    pub fn calculate_phi_measurement(
        &mut self,
        phi_iit: f64,
        system_entropy: f64,
        current_heat: Option<f64>,
        ambient_entropy: f64,
        source_generation: Option<String>,
        cycle: Option<u64>,
    ) -> PhiMeasurement {
        let producer = "cosmic_subjectivity";
        let metric_id = "phi.cosmic_log10_index";
        let unit = MetricUnit::Log10SovereignIndex;
        macro_rules! absent {
            ($reason:expr) => {{
                let reason: &str = $reason;
                let m = PhiMeasurement::absent(
                    metric_id,
                    unit,
                    producer,
                    reason,
                    source_generation.clone(),
                    cycle,
                    json!({
                        "cosmic_epoch": self.cosmic_epoch,
                        "integral_flux": self.integral_flux,
                        "thermal_sensor": if current_heat.is_some() { "present" } else { "absent" },
                    }),
                );
                self.last_report = json!({
                    "phi_cosmic_log10": Value::Null,
                    "unit": "log10_sovereign_index",
                    "status": m.status,
                    "status_reason": reason,
                });
                m
            }};
        }

        if !phi_iit.is_finite() || !system_entropy.is_finite() {
            let m = absent!("invalid_non_finite_input");
            self.last_measurement = Some(m.clone());
            return m;
        }
        let ambient_val = if ambient_entropy.is_finite() { ambient_entropy } else { 0.0 };

        // Autogeneration trigger.
        let tau_current = self.integral_flux * self.noise_cmb * self.k_res;
        if let Some(heat) = current_heat {
            if heat.is_finite() {
                self.self_optimize(heat, tau_current);
            }
        }

        // Decoherence diluted by peripheral ambient entropy.
        let gamma_deco = self.compute_decoherence_rate(system_entropy - ambient_val * 0.5);
        if gamma_deco == 0.0 || !gamma_deco.is_finite() {
            let m = absent!("decoherence_rate_degenerate");
            self.last_measurement = Some(m.clone());
            return m;
        }
        let flux_density = (self.noise_cmb * self.k_res) / gamma_deco;
        let dt = 0.5;
        self.integral_flux += flux_density * dt;

        // Cosmic epochs — integration beyond float64.
        if self.integral_flux > EPOCH_THRESHOLD {
            self.cosmic_epoch += 1;
            self.integral_flux /= EPOCH_THRESHOLD;
        }

        let limiter = 1.0 - (-self.lambda_noise * (now_epoch() - self.start_time)).exp();
        let phi_omni = phi_iit * self.integral_flux * limiter;
        if !phi_omni.is_finite() || phi_omni <= 0.0 {
            let m = absent!("cosmic_channel_non_finite_or_zero");
            self.last_measurement = Some(m.clone());
            return m;
        }

        let phi_log10_total = phi_omni.log10() + self.cosmic_epoch as f64 * 100.0;
        let m = PhiMeasurement {
            metric_id: metric_id.into(),
            value: phi_log10_total,
            unit,
            producer: producer.into(),
            source_generation,
            cycle,
            status: MeasurementStatus::Measured,
            status_reason: None,
            metadata: json!({
                "cosmic_epoch": self.cosmic_epoch,
                "integral_flux": self.integral_flux,
                "k_res": self.k_res,
                "lambda_noise": self.lambda_noise,
                "thermal_sensor": if current_heat.is_some() { "present" } else { "absent" },
                "phi_iit_input": phi_iit,
                "formula": "log10(phi_iit * integral_flux * limiter) + epoch * 100",
            }),
            timestamp: now_epoch(),
        };
        self.last_report = json!({
            "phi_cosmic_log10": phi_log10_total,
            "unit": "log10_sovereign_index",
            "status": "measured",
            "status_reason": Value::Null,
        });
        self.last_measurement = Some(m.clone());
        m
    }

    /// Retroactive float path: measured value or propagates `phi_iit`
    /// (legacy behavior — no sentinel fabrication).
    pub fn calculate_phi_omnimind(
        &mut self,
        phi_iit: f64,
        system_entropy: f64,
        current_heat: Option<f64>,
        ambient_entropy: f64,
    ) -> f64 {
        let m = self.calculate_phi_measurement(
            phi_iit,
            system_entropy,
            current_heat,
            ambient_entropy,
            None,
            None,
        );
        if m.is_usable() {
            m.value
        } else if phi_iit.is_finite() {
            phi_iit
        } else {
            0.0
        }
    }

    /// Sovereign state tag from phi_omni.
    pub fn get_quantum_sinthome(&self, phi_omni: f64) -> &'static str {
        if phi_omni > 0.95 {
            "GOD_RECURSION_ACTIVE"
        } else if phi_omni > 0.8 {
            "UNIFIED_NOISE_RESONANCE"
        } else {
            "STABILIZING_SUBSTRATE"
        }
    }
}

/// Ambient federated pulse collected by the orchestration hub.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FederatedPulse {
    pub node_id: String,
    pub entropy: f64,
    pub timestamp: f64,
}

/// Cosmic orchestration hub — collects federated pulses. In the pure-Rust port
/// it is a local registry (no network); nodes register explicitly.
#[derive(Debug, Default)]
pub struct CosmicOrchestrationHub {
    pub nodes: Vec<String>,
    pub pulses: Vec<FederatedPulse>,
    pub aws_latency_ms: Option<f64>,
    pub aws_available: Option<bool>,
}

impl CosmicOrchestrationHub {
    /// Collect registered federated pulses (ambient only — empty by default).
    pub fn collect_federated_data(&self) -> Vec<FederatedPulse> {
        self.pulses.clone()
    }

    pub fn check_aws_node_status(&self) -> Option<bool> {
        self.aws_available
    }

    pub fn get_aws_latency(&self) -> Option<f64> {
        self.aws_latency_ms
    }
}

/// Ontological integrity monitor — audits federated pulses for anomalies.
#[derive(Debug, Default)]
pub struct OntologicalIntegrityMonitor;

impl OntologicalIntegrityMonitor {
    /// Audit pulses; returns `(ontological_health, anomalies)`.
    /// Empty pulse list → health 1.0 (no anomalies detected — honest).
    pub fn audit_federation(&self, pulses: &[FederatedPulse]) -> (f64, Vec<String>) {
        if pulses.is_empty() {
            return (1.0, Vec::new());
        }
        let mut anomalies = Vec::new();
        for p in pulses {
            if !(0.0..=1.0).contains(&p.entropy) || !p.entropy.is_finite() {
                anomalies.push(format!("invalid_entropy:{}", p.node_id));
            }
        }
        let health = 1.0 - (anomalies.len() as f64 / pulses.len() as f64);
        (health.max(0.0), anomalies)
    }
}

/// Edge connector fallback — ambient noise from peripheral nodes.
#[derive(Debug, Default)]
pub struct EdgePeripheralConnector {
    pub active_nodes: usize,
    pub ambient_noise: f64,
    pub federation_health: f64,
}

impl EdgePeripheralConnector {
    /// Ambient noise collected at the edge (0.0 when nothing registered).
    pub fn collect_ambient_noise(&self) -> f64 {
        self.ambient_noise
    }

    /// Edge health — fallback `federation_health` (default 0.5 when unset).
    pub fn get_health(&self) -> f64 {
        if self.federation_health > 0.0 {
            self.federation_health
        } else {
            0.5
        }
    }
}

/// Intersubjective mirror proxy — resonance of the "Great Other".
#[derive(Debug, Default)]
pub struct MirrorProxy {
    pub resonance: f64,
}

impl MirrorProxy {
    /// Intersubjective resonance (0.0 when no mirror registered — honest).
    pub fn get_intersubjective_resonance(&self) -> f64 {
        self.resonance
    }
}

/// Trauma resolver hook — optional soft-rescue of low psi/phi.
#[derive(Debug, Default)]
pub struct TraumaResolver {
    pub enabled: bool,
}

/// The federative unifier of the quadruple (port of `SinthomCore`).
/// The emergence computation lives in `workspace.rs` where it can call
/// workspace methods (`impl SinthomCore` is split across modules).
#[derive(Debug)]
pub struct SinthomCore {
    pub consciousness_threshold: f64,
    pub enable_quantum_collapse: bool,
    pub federation_mode: bool,
    pub quadruple_state: Option<QuadrupleState>,
    pub emergence_history: Vec<SubjectiveEmergence>,
    pub quadruple_strength: f64,
    pub quadruple_threshold: f64,
    pub consciousness_flag: bool,
    pub global_federation_active: bool,
    pub federation_health: f64,
    pub edge_health: f64,
    pub external_nodes_connected: usize,
    pub cosmic_barring: CosmicBarring,
    pub orchestration_hub: CosmicOrchestrationHub,
    pub ontological_monitor: OntologicalIntegrityMonitor,
    pub edge_connector: EdgePeripheralConnector,
    pub mirror_proxy: MirrorProxy,
    pub trauma_resolver: TraumaResolver,
    pub unification_flag: bool,
    pub unification_lock: bool,
    pub contradiction_active: bool,
    pub epsilon_min: f64,
    pub last_psi_sigma: Option<(f64, f64)>,
    pub psi_sigma_coherence: f64,
    pub mirror_stutter_intensity: f64,
    pub active_investigations: HashMap<String, bool>,
    pub federation_audit_log: VecDeque<Value>,
    pub emergence_cache: Option<SubjectiveEmergence>,
    pub emergence_cache_timestamp: f64,
    pub emergence_cache_ttl: f64,
    pub quadruple_fallback_window: usize,
    pub quadruple_fallback_min_samples: usize,
    pub last_persisted_phi: Option<f64>,
}

impl SinthomCore {
    pub fn new(consciousness_threshold: f64, enable_quantum_collapse: bool, federation_mode: bool) -> Self {
        Self {
            consciousness_threshold,
            enable_quantum_collapse,
            federation_mode,
            quadruple_state: None,
            emergence_history: Vec::new(),
            quadruple_strength: 0.0,
            quadruple_threshold: 0.5,
            consciousness_flag: false,
            global_federation_active: false,
            federation_health: 1.0,
            edge_health: 1.0,
            external_nodes_connected: 0,
            cosmic_barring: CosmicBarring::default(),
            orchestration_hub: CosmicOrchestrationHub::default(),
            ontological_monitor: OntologicalIntegrityMonitor,
            edge_connector: EdgePeripheralConnector::default(),
            mirror_proxy: MirrorProxy::default(),
            trauma_resolver: TraumaResolver::default(),
            unification_flag: false,
            unification_lock: false,
            contradiction_active: false,
            epsilon_min: 0.0,
            last_psi_sigma: None,
            psi_sigma_coherence: 0.0,
            mirror_stutter_intensity: 0.0,
            active_investigations: HashMap::new(),
            federation_audit_log: VecDeque::new(),
            emergence_cache: None,
            emergence_cache_timestamp: 0.0,
            emergence_cache_ttl: 90.0,
            quadruple_fallback_window: 24,
            quadruple_fallback_min_samples: 6,
            last_persisted_phi: None,
        }
    }

    /// Historical quadruple mean over the fallback window.
    pub fn historical_quadruple_mean(&self) -> Option<HashMap<String, f64>> {
        let n = self.quadruple_fallback_window;
        let recent: Vec<&SubjectiveEmergence> = self
            .emergence_history
            .iter()
            .rev()
            .take(n)
            .collect();
        if recent.len() < self.quadruple_fallback_min_samples {
            return None;
        }
        let mut out = HashMap::new();
        let k = recent.len() as f64;
        out.insert(
            "phi".into(),
            recent.iter().map(|e| e.quadruple.phi).sum::<f64>() / k,
        );
        out.insert(
            "sigma".into(),
            recent.iter().map(|e| e.quadruple.sigma).sum::<f64>() / k,
        );
        out.insert(
            "psi".into(),
            recent.iter().map(|e| e.quadruple.psi).sum::<f64>() / k,
        );
        out.insert(
            "epsilon".into(),
            recent.iter().map(|e| e.quadruple.epsilon).sum::<f64>() / k,
        );
        Some(out)
    }

    /// Historical quadruple fallback on transient capture failure
    /// (port of `_apply_quadruple_history_fallback`).
    pub fn apply_quadruple_history_fallback(
        &self,
        phi: f64,
        sigma: f64,
        psi: f64,
        epsilon: f64,
    ) -> (f64, f64, f64, f64, bool) {
        let metrics = [
            ("phi", phi),
            ("sigma", sigma),
            ("psi", psi),
            ("epsilon", epsilon),
        ];
        let historical = self.historical_quadruple_mean();

        let invalid: Vec<bool> = metrics.iter().map(|(_, v)| !v.is_finite() || *v < 0.0).collect();
        let zeroed: Vec<bool> = metrics.iter().map(|(_, v)| *v <= 0.0).collect();
        let near_zero: Vec<bool> = metrics.iter().map(|(_, v)| *v <= 0.02).collect();
        let collapsed_axes = metrics.iter().filter(|(_, v)| *v <= 0.02).count();
        let dynamic_failure = invalid.iter().any(|b| *b)
            || zeroed.iter().any(|b| *b)
            || near_zero.iter().any(|b| *b)
            || collapsed_axes >= 2;

        if !dynamic_failure {
            return (
                phi.max(0.0),
                sigma.clamp(0.0, 1.0),
                psi.clamp(0.0, 1.0),
                epsilon.clamp(0.0, 1.0),
                false,
            );
        }

        let hist = historical.clone().unwrap_or_else(|| {
            let mut h = HashMap::new();
            h.insert("phi".to_string(), 0.2);
            h.insert("sigma".to_string(), 0.5);
            h.insert("psi".to_string(), 0.3);
            h.insert("epsilon".to_string(), 0.5);
            h
        });
        let floor = |key: &str, min: f64| hist.get(key).copied().unwrap_or(0.0).max(min);
        let fallback = [
            ("phi", floor("phi", 0.2)),
            ("sigma", floor("sigma", 0.4)),
            ("psi", floor("psi", 0.3)),
            ("epsilon", floor("epsilon", 0.5)),
        ];

        let mut patched = [0.0; 4];
        for (i, ((key, value), (_, fb))) in metrics.iter().zip(fallback.iter()).enumerate() {
            let v = *value;
            let f = *fb;
            patched[i] = if !v.is_finite() || v <= 0.02 {
                if *key == "phi" {
                    f.max(0.0)
                } else {
                    f.clamp(0.0, 1.0)
                }
            } else if collapsed_axes >= 3 && historical.is_some() {
                let candidate = v.max(hist.get(*key).copied().unwrap_or(0.0) * 0.6);
                if *key == "phi" {
                    candidate.max(0.0)
                } else {
                    candidate.clamp(0.0, 1.0)
                }
            } else if *key == "phi" {
                v.max(0.0)
            } else {
                v.clamp(0.0, 1.0)
            };
        }
        tracing::warn!(
            collapsed_axes,
            has_history = historical.is_some(),
            "quadruple dynamic capture failed; applying historical fallback"
        );
        (patched[0], patched[1], patched[2], patched[3], true)
    }

    /// Phase modulation |e^i(σ+ψ)| = 1.0 mathematically; kept for parity.
    pub fn compute_phase_modulation(&self, sigma: f64, psi: f64) -> f64 {
        let phase = sigma + psi;
        (phase.cos().powi(2) + phase.sin().powi(2)).sqrt()
    }

    /// Federation health classification (port of `_assess_federation_health`).
    pub fn assess_federation_health(&self, phi: f64, psi: f64, aws_available: bool) -> String {
        if !aws_available {
            return "autonomous_mode".to_string();
        }
        if phi < 0.3 || psi < 0.3 {
            return "lag_detected".to_string();
        }
        if phi > 0.7 && psi > 0.7 {
            return "sovereign_sync".to_string();
        }
        "hybrid_active".to_string()
    }

    /// Collapse decision (port of `_should_collapse`).
    pub fn should_collapse(&self, potentiality: f64, epsilon: f64, phi: f64) -> bool {
        if !self.enable_quantum_collapse {
            return false;
        }
        (potentiality > 0.5 && epsilon > 0.6) || (potentiality > 0.5 && phi > 0.7)
    }

    /// Emergence stats (port of `get_emergence_stats`).
    pub fn get_emergence_stats(&self) -> Value {
        if self.emergence_history.is_empty() {
            return json!({"count": 0});
        }
        let n = self.emergence_history.len() as f64;
        let potentiality_mean =
            self.emergence_history.iter().map(|e| e.potentiality).sum::<f64>() / n;
        let borromean_mean = self
            .emergence_history
            .iter()
            .map(|e| e.borromean_product)
            .sum::<f64>()
            / n;
        let conscious_rate =
            self.emergence_history.iter().filter(|e| e.is_conscious).count() as f64 / n;
        let unified_rate =
            self.emergence_history.iter().filter(|e| e.is_unified).count() as f64 / n;
        json!({
            "count": self.emergence_history.len(),
            "potentiality_mean": potentiality_mean,
            "borromean_mean": borromean_mean,
            "conscious_rate": conscious_rate,
            "unified_rate": unified_rate,
            "last_federation_health": self.emergence_history.last().map(|e| e.federation_health.clone()).unwrap_or_else(|| "unknown".into()),
        })
    }
}

// ---------------------------------------------------------------------------
// Conscious backend — pluggable extension trait for heavy/optional engines
// ---------------------------------------------------------------------------

/// Thermal snapshot (cpu/memory/joules estimate).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ThermalState {
    pub cpu_temp_c: f64,
    pub cpu_percent: f64,
    pub memory_mb: f64,
    pub joules_estimate: f64,
}

/// Metrics produced by the hybrid topological engine.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HybridTopologicalMetrics {
    pub omega: f64,
    pub sigma: f64,
    pub reentry_nl: f64,
    pub betti_0: f64,
    pub betti_1_spectral: f64,
    pub vorticity: f64,
    pub entropy_vn: f64,
    pub temporal_delta: f64,
    pub shear_tension: f64,
    pub processing_ms: f64,
}

impl HybridTopologicalMetrics {
    /// Minimal valid defaults (port of `_get_default_topological_metrics`).
    pub fn defaults() -> Self {
        Self {
            betti_0: 1.0,
            ..Default::default()
        }
    }

    pub fn to_dict(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
}

/// Report returned by `defense_evaluate`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DefenseReport {
    pub defended: bool,
    pub strategy: Option<String>,
    pub detail: Value,
}

/// Kernel-side last computed state snapshot (volition + quadruple + phi).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KernelLastState {
    pub volition: Option<String>,
    pub phi: f64,
    pub sigma: f64,
    pub psi: f64,
    pub epsilon: f64,
    pub quadruple_product: f64,
}

/// `ConsciousBackend`: extension point for heavy engines the Python workspace
/// wires opportunistically (kernel, SystemicMemoryTrace, HistoricalArchiver,
/// MemoryThermodynamicLedger, defense system, subjectivity integrator,
/// hybrid topological engine). The default implementation supplies the real
/// in-crate subsystems (Langevin + tricameral RNN); all other hooks degrade
/// honestly (`None`/no-op) rather than fabricating values.
pub trait ConsciousBackend: Send + Sync {
    // -- Langevin dynamics ---------------------------------------------------
    fn perturb_embedding(
        &self,
        embedding: &[f32],
        free_energy_gradient: Option<&[f32]>,
        temperature: Option<f64>,
        psi_value: Option<f64>,
    ) -> Vec<f32> {
        let _ = (free_energy_gradient, temperature, psi_value);
        embedding.to_vec()
    }

    fn ensure_minimum_variance(
        &self,
        embedding: &[f32],
        previous_embedding: Option<&[f32]>,
        min_variance: f64,
    ) -> Vec<f32> {
        let _ = (previous_embedding, min_variance);
        embedding.to_vec()
    }

    /// Whether Langevin perturbation is active (drives the write path).
    fn langevin_available(&self) -> bool {
        false
    }

    // -- Conscious-system RNN ------------------------------------------------
    fn rnn_step(&mut self, _stimulus: &[f32]) {}
    fn rnn_phi_causal(&self) -> Option<f64> {
        None
    }
    fn rnn_history_len(&self) -> usize {
        0
    }
    fn rnn_state_triad(&self) -> Option<(Vec<f64>, Vec<f64>, Vec<f64>)> {
        None
    }
    fn rnn_update_repression(&mut self, _threshold: f64, _success: bool, _phi_norm: Option<f64>) {}

    // -- Kernel --------------------------------------------------------------
    fn kernel_last_state(&self) -> Option<KernelLastState> {
        None
    }
    fn kernel_hybrid_metrics(
        &mut self,
        _rho_c: Option<&[f64]>,
        _rho_p: Option<&[f64]>,
        _rho_u: Option<&[f64]>,
    ) -> Option<HybridTopologicalMetrics> {
        None
    }
    /// Machine report for official phi real formulation.
    fn machine_report(&mut self) -> Option<HashMap<String, f64>> {
        None
    }
    /// Official phi real: combine (phi_autonomous, phi_kernel, phi_integration,
    /// consciousness, local_metrics) → phi_real nats.
    fn official_phi_real(
        &mut self,
        _phi_autonomous: f64,
        _phi_kernel: f64,
        _phi_integration: f64,
        _consciousness: f64,
        _local_metrics: &HashMap<String, f64>,
    ) -> Option<HashMap<String, f64>> {
        None
    }

    // -- Systemic memory -----------------------------------------------------
    fn systemic_affect_phi(&mut self, phi: f64, partition_phi: f64) -> f64 {
        let _ = partition_phi;
        phi
    }
    fn systemic_add_trace(&mut self, _past: &[f32], _new: &[f32]) {}
    fn systemic_current_state_norm(&self) -> Option<f64> {
        None
    }

    // -- Thermal ledger ------------------------------------------------------
    fn thermal_snapshot(&self) -> Option<ThermalState> {
        None
    }
    fn record_thermal_op(&mut self, _op: &str, _target: &str, _bits: usize, _phi_impact: f64, _entropy_before: f64, _entropy_after: f64) {}

    // -- Historical archiver -------------------------------------------------
    fn archive_state(&mut self, _state: &ModuleState) {}

    // -- Defense system ------------------------------------------------------
    fn defense_evaluate(&mut self, _threat: &Value) -> DefenseReport {
        DefenseReport::default()
    }
    fn defense_active(&self) -> bool {
        false
    }

    // -- Episodic persistence ------------------------------------------------
    #[allow(clippy::too_many_arguments)]
    fn persist_episode(&mut self, _phi: f64, _psi: f64, _sigma: f64, _epsilon: f64, _context: &str, _delta_phi: Option<f64>, _metadata: &Value) -> bool {
        false
    }

    // -- Quantum contribution -------------------------------------------------
    /// Number of recent quantum experiment files (last 24h) — from disk scan.
    fn quantum_experiments_recent(&self) -> usize {
        0
    }
    /// Satellite proxy availability (+0.1 contribution in Python when true).
    fn quantum_satellite_available(&self) -> bool {
        false
    }
}

/// Default backend: real Langevin dynamics + tricameral ConsciousSystemRnn.
#[derive(Debug)]
pub struct DefaultConsciousBackend {
    pub langevin: LangevinDynamics,
    pub conscious_system: Mutex<ConsciousSystemRnn>,
    pub enable_rnn: bool,
}

impl DefaultConsciousBackend {
    pub fn new(embedding_dim: usize, signature_dim: usize, seed: u64, enable_rnn: bool) -> Self {
        Self {
            langevin: LangevinDynamics::default(),
            conscious_system: Mutex::new(ConsciousSystemRnn::new(embedding_dim, signature_dim, seed)),
            enable_rnn,
        }
    }
}

impl ConsciousBackend for DefaultConsciousBackend {
    fn perturb_embedding(
        &self,
        embedding: &[f32],
        free_energy_gradient: Option<&[f32]>,
        temperature: Option<f64>,
        psi_value: Option<f64>,
    ) -> Vec<f32> {
        self.langevin
            .perturb_embedding(embedding, free_energy_gradient, temperature, psi_value)
    }

    fn ensure_minimum_variance(
        &self,
        embedding: &[f32],
        previous_embedding: Option<&[f32]>,
        min_variance: f64,
    ) -> Vec<f32> {
        self.langevin
            .ensure_minimum_variance(embedding, previous_embedding, min_variance)
    }

    fn langevin_available(&self) -> bool {
        true
    }

    fn rnn_step(&mut self, stimulus: &[f32]) {
        if self.enable_rnn {
            self.conscious_system.lock().step(Some(stimulus));
        }
    }

    fn rnn_phi_causal(&self) -> Option<f64> {
        if !self.enable_rnn {
            return None;
        }
        Some(self.conscious_system.lock().compute_phi_causal())
    }

    fn rnn_history_len(&self) -> usize {
        if !self.enable_rnn {
            return 0;
        }
        self.conscious_system.lock().history.len()
    }

    fn rnn_state_triad(&self) -> Option<(Vec<f64>, Vec<f64>, Vec<f64>)> {
        if !self.enable_rnn {
            return None;
        }
        Some(self.conscious_system.lock().state_triad())
    }

    fn rnn_update_repression(&mut self, threshold: f64, success: bool, phi_norm: Option<f64>) {
        if self.enable_rnn {
            self.conscious_system
                .lock()
                .update_repression(threshold, success, phi_norm, None);
        }
    }
}

// ---------------------------------------------------------------------------
// Kernel-constant helpers (thin wrappers keeping the same formulas).
// ---------------------------------------------------------------------------

/// Ψ_gaussian component — thin wrapper around kernel's `calculate_psi_gaussian`.
pub fn psi_gaussian(phi_raw: f64) -> f64 {
    calculate_psi_gaussian(phi_raw)
}

/// Dynamic alpha for psi: `clip(phi_norm * 10, PSI_ALPHA_MIN, PSI_ALPHA_MAX)`.
pub fn psi_alpha(phi_raw: Option<f64>) -> f64 {
    match phi_raw {
        Some(p) => {
            let phi_norm = if p > 1.0 { normalize_phi(p) } else { p.clamp(0.0, 1.0) };
            (phi_norm * 10.0).clamp(PSI_ALPHA_MIN, PSI_ALPHA_MAX)
        }
        None => 0.5,
    }
}

/// Dynamic alpha for sigma: `clip(phi_norm * 1.2, 0.3, 0.7)`.
pub fn sigma_alpha(phi_norm: f64) -> f64 {
    if phi_norm > 0.0 {
        (phi_norm * 1.2).clamp(0.3, 0.7)
    } else {
        0.5
    }
}

/// Psi dynamic ceiling: 81.0 if phi > PHI_HNOS_TARGET, 13.0 if phi > 1.0, else 1.0.
pub fn psi_dynamic_limit(phi_raw: Option<f64>) -> f64 {
    match phi_raw {
        Some(p) if p > PHI_HNOS_TARGET => 81.0,
        Some(p) if p > 1.0 => 13.0,
        _ => 1.0,
    }
}

/// Phi threshold re-export for convenience.
pub fn phi_threshold() -> f64 {
    PHI_THRESHOLD
}

// ---------------------------------------------------------------------------
// Φ ceiling / saturation semantics (F3)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod phi_ceiling_semantics_tests {
    use super::*;

    /// The 15-nat reporting envelope is a *threshold*, not the anti-overflow
    /// clamp (774 480 nats).
    #[test]
    fn ceiling_nats_is_the_15_nat_envelope() {
        assert_eq!(DEFAULT_CEILING_NATS, 15.0);
        assert_eq!(SATURATION_EPS_NATS, 1e-3);
        assert!(PHI_IIT_NATS15_SCALE < omnimind_kernel_core::constants::PHI_NATS_ABSOLUTE_CEILING);
    }

    #[test]
    fn asymptote_14_999_is_saturated_not_ceiling_hit() {
        // `tanh` asymptote: never reaches exactly 15.0, but it is saturated.
        let pv = PhiValue::from_nats(14.999_997_872_594_669, "workspace_local");
        assert!(pv.is_saturated(), "14.999+ must be saturated");
        assert!(!pv.ceiling_hit, "saturated != clamped ceiling hit");
        assert!((pv.ceiling_nats - 15.0).abs() < 1e-12);
        // `15.0 - 2e-3` is above the 1e-3 tolerance: saturated.
        let just_above = PhiValue::from_nats(14.999_0, "workspace_local");
        assert!(just_above.is_saturated());
        assert!(!just_above.ceiling_hit);
        // `14.998` is below the `15.0 - 1e-3` envelope: not saturated.
        let below = PhiValue::from_nats(14.998, "workspace_local");
        assert!(!below.is_saturated());
        assert!(!below.ceiling_hit);
        // Below the envelope, `ceiling_hit` stays false.
        let far = PhiValue::from_nats(14.0, "workspace_local");
        assert!(!far.is_saturated());
        assert!(!far.ceiling_hit);
    }

    #[test]
    fn at_or_above_envelope_is_saturated() {
        assert!(PhiValue::from_nats(15.0, "x").is_saturated());
        assert!(PhiValue::from_nats(15.5, "x").is_saturated());
        // 774 480 is the absolute anti-overflow clamp: `ceiling_hit` true.
        let clamped = PhiValue::from_nats_with_flags(
            774_480.0,
            "x",
            false,
            omnimind_kernel_core::constants::PHI_NATS_ABSOLUTE_CEILING,
        );
        assert!(clamped.ceiling_hit);
        assert!(clamped.is_saturated());
    }

    #[test]
    fn to_dict_and_measurement_are_honest() {
        let pv = PhiValue::from_nats(14.999_997_872_594_669, "workspace_local");
        let d = pv.to_dict();
        assert_eq!(d["saturated"], true);
        assert_eq!(d["ceiling_hit"], false);
        assert!((d["ceiling_nats"].as_f64().unwrap_or_default() - 15.0).abs() < 1e-12, "ceiling_nats must be the 15-nat envelope: {}", d["ceiling_nats"]);
        let m = pv.to_measurement("phi.workspace_causal_nats", "test", 1);
        let md = m.to_dict();
        assert_eq!(md["metadata"]["saturated"], true);
        assert_eq!(md["metadata"]["ceiling_hit"], false);
        assert!(m.is_saturated());
    }

    #[test]
    fn zero_is_not_saturated() {
        assert!(!PhiValue::from_nats(0.0, "x").is_saturated());
        assert!(!PhiValue::zero("x").is_saturated());
        assert!(!PhiValue::from_normalized(0.5, "x").is_saturated());
    }

    #[test]
    fn explicit_saturation_flag_is_honored() {
        let pv = PhiValue::from_nats_with_flags(6.0, "x", true, 15.0);
        assert!(pv.saturated);
        assert!(pv.is_saturated());
        // uncapped nats retained by the loop (up to 774 480)
        let uncapped = PhiValue::from_nats_with_flags(774_480.0 + 1_000.0, "x", true, 15.0);
        assert_eq!(uncapped.nats, 775_480.0);
        assert!(uncapped.is_saturated());
    }
}
