// SPDX-License-Identifier: Apache-2.0
//! `omnimind-workspace-core` — native Rust port of the Python
//! `SharedWorkspace` (`shared_workspace.py`, ~6.3k lines).
//!
//! Layout mirrors the Python module:
//! - [`types`]: data types — `ModuleState`, `CrossPredictionMetrics`,
//!   `PhiValue`, `ConsciousnessTriad`, `SymbolicRegister`, `WorldMembrane`,
//!   `SinthomCore`, `WorkspaceConfig`, `WorkspaceError`, `ConsciousBackend`.
//! - [`cross_prediction`]: `VectorizedCrossPredictor` (LRU+TTL cache, nalgebra
//!   PCA, rayon batching), VAR(p) Granger with `statrs` beta-reg p-values,
//!   Gaussian/discrete transfer entropy, Gaussian MI, Gaussian Phi*.
//! - [`storage`]: `PhiCacheStore` (SQLite+JSON+JSONL), `QuantumSignalReader`
//!   (parquet-first, optional Qdrant), `LateralOrganSqliteReader`,
//!   `HfMemoryFeeder` (`/content/hf_data` parquet).
//! - [`hot_memory`]: OMNIHOT1 wire format (8B magic + BE lens + JSON header +
//!   gzip payload, SHA-256 verified), channel publish/read.
//! - [`workspace`]: `SharedWorkspace` — module state, history, TTL pruning,
//!   kernel `/proc` ingestion, cosmic/lateral signals, symbolic messaging,
//!   cross-prediction, Φ/Ψ/σ, Sinthom emergence, cycles, snapshots, metrics.

pub mod cross_prediction;
pub mod hot_memory;
pub mod service;
pub mod storage;
pub mod types;
pub mod workspace;

pub use service::{
    atomic_write, build_id, default_mesh_state_path, default_run_root, default_service_state_dir,
    default_state_dir, default_workspace_state_dir, dodecatiad_live_path_from_env,
    frame_len_from_file, install_signal_handlers, mesh_state_path_from_env, sleep_interruptible,
    status_report, stop_requested, workspace_config_for, ServiceConfig, ServiceResult,
    TickOutcome, WorkspaceService, DEFAULT_SHM_MAX_BYTES, DEFAULT_SHM_PATH, DEFAULT_STATE_DIR,
    SERVICE_NAME,
};

pub use cross_prediction::{
    embedding_scalar, gaussian_phi_star, granger_causality_var_p, granger_lagged_corr,
    mutual_information_discrete, mutual_information_gaussian, pearson_corr, r_squared,
    transfer_entropy_discrete, transfer_entropy_gaussian, GrangerVarPResult,
    VectorizedCrossPredictor, VectorizedConfig, VectorizedStats,
};
pub use hot_memory::{
    build_hot_snapshot, decode_omnihot1, encode_omnihot1, HotMemory, HotMemoryStats,
    HotSnapshot, WriterMeta, OMNIHOT1_MAGIC,
};
pub use storage::{
    CriticalSinkReader, HfMemoryFeeder, HfMemoryRecord, LateralFeedback,
    LateralOrganSqliteReader, PhiCacheRow, PhiCacheStore, QuantumSignal,
    QuantumSignalReader, SinkSynthesis,
};
pub use types::*;
pub use workspace::{
    gaussian_mi_normalized, std_dev, SharedWorkspace, FREUD10D_AXES, GRAVITY_SPEED_AT,
    KERNEL_PROC_ORGANS, PLANCK_MASS_KG,
};
