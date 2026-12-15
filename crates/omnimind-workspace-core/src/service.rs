// SPDX-License-Identifier: Apache-2.0
//! `omnimind-workspace-service` runtime — the long-lived service body for the
//! shared workspace + `OMNIHOT1` shared-memory mirror.
//!
//! This module owns everything the binary needs so it can also be exercised
//! from integration tests without spawning a process:
//!
//! - [`ServiceConfig`] — state dir, `state.sqlite`, `metrics.json`, shm frame
//!   path/offset/region.
//! - [`WorkspaceService`] — owns a real [`SharedWorkspace`], executes one tick
//!   per call (`advance_cycle` → ingest real sources → write real module
//!   states → cross-prediction → Φ measurement → forced `OMNIHOT1` publish →
//!   SQLite rows → atomic `metrics.json`).
//! - [`status_report`] — strictly read-only status (DB opened
//!   `SQLITE_OPEN_READ_ONLY`, frame verified through
//!   [`omnimind_shm::read_omnihot1_file`], no file created or modified).
//!
//! Honesty rules from `docs/RUNTIME_CONTRACT.md` §2:
//! `status=operational` only when at least one mandated upstream producer is
//! really present; otherwise `degraded` with the explicit reasons. Values that
//! cannot be measured are `null` + `reason`, never invented.

use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use rusqlite::{params, Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::types::{now_epoch, ModuleState, WorkspaceConfig};
use crate::workspace::SharedWorkspace;

/// Resolve a raiz padrão de estado (`$OMNIMIND_RUN_ROOT` →
/// `~/.local/share/omnimind/run`) via helper compartilhado do kernel.
pub fn default_run_root() -> std::path::PathBuf {
    omnimind_kernel_core::runtime_root::default_run_root()
}

/// Canonical service name written into `metrics.json` and `service_runs`.
pub const SERVICE_NAME: &str = "omnimind-workspace-service";

/// Raiz padrão de estado por serviço, sem hardcode de `/tmp/omnimind/run`:
/// `$OMNIMIND_RUN_ROOT` (senão `~/.local/share/omnimind/run`) concat com
/// `<run_id>`.
pub fn default_service_state_dir(run_id: &str) -> PathBuf {
    default_run_root().join(run_id)
}

/// Raiz padrão do estado do workspace: `$OMNIMIND_RUN_ROOT/workspace` (senão
/// `~/.local/share/omnimind/run/workspace`).
pub fn default_workspace_state_dir() -> PathBuf {
    default_service_state_dir("workspace")
}

/// Default state dir (contract §1).
pub fn default_state_dir() -> PathBuf {
    default_workspace_state_dir()
}

/// Compatibilidade: alias de [`default_state_dir`] para chamadores que usam o
/// nome antigo.
pub const DEFAULT_STATE_DIR: &str = "workspace";

/// Default `OMNIHOT1` region (contract task: `/dev/shm/omnimind_workspace.bin`).
pub const DEFAULT_SHM_PATH: &str = "/dev/shm/omnimind_workspace.bin";

/// Default size of the `OMNIHOT1` region in the shm file (8 MiB, same as the
/// Python `_publish_hot_snapshot` mailbox).
pub const DEFAULT_SHM_MAX_BYTES: usize = 8 * 1024 * 1024;

/// Default embedding dimension of the workspace.
pub const DEFAULT_EMBEDDING_DIM: usize = 256;

// ---------------------------------------------------------------------------
// Dodecatíade ingest contract
// ---------------------------------------------------------------------------

/// Env var that points the service at the federation snapshot written by
/// `omnimind-integration-loop-service`.
pub const OMNI_DODECATIAD_LIVE_ENV: &str = "OMNI_DODECATIAD_LIVE";

/// Default federation snapshot: `$OMNIMIND_RUN_ROOT/integration-loop/
/// federation/dodecatiad_live.json` (senão
/// `~/.local/share/omnimind/run/integration-loop/...`); `OMNI_DODECATIAD_LIVE`
/// sobrepor. Sem hardcode de `/tmp/omnimind/run`.
pub fn dodecatiad_live_path_from_env() -> PathBuf {
    match std::env::var(OMNI_DODECATIAD_LIVE_ENV) {
        Ok(v) if !v.trim().is_empty() => PathBuf::from(v),
        _ => default_service_state_dir("integration-loop")
            .join("federation/dodecatiad_live.json"),
    }
}

/// Module prefix used to publish each house into the `SharedWorkspace`.
pub const DODECATIAD_MODULE_PREFIX: &str = "dodeca.";

/// The 12 Dodecatíade houses published as live modules, in DKMS axis order
/// (`Phi Psi Sigma Epsilon Lambda Ax C_plit Aleph Mu Omega Gamma Zeta`).
/// The 13th axis (`Sinthome` / kernel house `malkuth`) is the Sinthoma, not one
/// of the 12 houses; its value is carried in the snapshot metadata only.
pub const DODECATIAD_HOUSES: [&str; 12] = [
    "phi", "psi", "sigma", "epsilon", "lambda", "axiom", "kether", "aleph", "mu", "omega", "gamma",
    "zeta",
];

/// Kernel house key of the 13th axis (Lacanian Sinthoma) — never published as a
/// `dodeca.*` module, only reported in provenance/metrics when present.
pub const DODECATIAD_SINTHOMA_HOUSE: &str = "malkuth";

/// Expand a house key into its workspace module name (`dodeca.phi`).
pub fn dodecatiad_module_name(house: &str) -> String {
    format!("{DODECATIAD_MODULE_PREFIX}{house}")
}

// ---------------------------------------------------------------------------
// Malha 464D ingest contract (omnimind-mesh → SharedWorkspace)
// ---------------------------------------------------------------------------
//
// The mesh crate is an island: no crate depends on it and it publishes only
// aggregates (`mesh_cycles` rows + `metrics.json`), not `z_464`. The workspace
// therefore reads the *published state* over the filesystem contract
// (`OMNI_MESH_STATE` → `state.sqlite`, plus the sibling `metrics.json`) and a
// vector artefact when one is published (`OMNI_MESH_VECTOR`). Nothing here
// invents a value: see `docs/RUNTIME_MESH_WORKSPACE.md`.

/// Env var that points the service at the mesh `state.sqlite`.
pub const OMNI_MESH_STATE_ENV: &str = "OMNI_MESH_STATE";

/// Default mesh state DB: `$OMNIMIND_RUN_ROOT/mesh/state.sqlite` (senão
/// `~/.local/share/omnimind/run/mesh/state.sqlite`); `OMNI_MESH_STATE` sobrepor.
/// Sem hardcode de `/tmp/omnimind/run`.
pub fn default_mesh_state_path() -> PathBuf {
    default_service_state_dir("mesh").join("state.sqlite")
}

/// Env var for an explicitly published 464D vector artefact (JSON).
pub const OMNI_MESH_VECTOR_ENV: &str = "OMNI_MESH_VECTOR";

/// Workspace module that carries the live mesh state (`mesh.464d`).
pub const MESH_MODULE_NAME: &str = "mesh.464d";

/// Dimension of the native psychoanalytic mesh vector (`Mesh464::DIM`).
pub const MESH_VECTOR_DIM: usize = 464;

/// Fixed seed of the deterministic 464→N projector (never time/pid derived, so
/// every host and every run project the same vector to the same bytes).
pub const MESH_PROJECTION_SEED: u64 = 0x2026_1112_4640_0256;

/// Fixed seed of the block-norm expansion basis (see
/// [`mesh_expand_block_norms`]).
pub const MESH_EXPANSION_SEED: u64 = 0x0DEC_0DE4_640B_10C0;

/// One canonical block of the 464D vector.
///
/// Read-only mirror of `omnimind-mesh/src/structure.rs` (`BLOCKS`): the
/// workspace crate must not depend on the mesh crate (it is an island and not
/// a dependency of this crate), so the 15 block offsets are declared here and
/// pinned by `tests/mesh_464d_workspace_ingestion.rs` (sum = 464, contiguous
/// offsets, 368 clinical + 96 regulatory).
#[derive(Debug, Clone, Copy)]
pub struct MeshBlockSpec {
    /// Canonical block name (`blocks_json` key of `mesh_cycles`).
    pub name: &'static str,
    /// Dimension of the block.
    pub dim: usize,
    /// Offset inside the 464D vector.
    pub offset: usize,
    /// `true` = clinical (368), `false` = regulatory (96).
    pub clinical: bool,
}

/// The 15 sub-networks, in canonical kilombo order.
pub const MESH_BLOCKS: [MeshBlockSpec; 15] = [
    MeshBlockSpec { name: "freud", dim: 64, offset: 0, clinical: true },
    MeshBlockSpec { name: "ferenczi", dim: 64, offset: 64, clinical: true },
    MeshBlockSpec { name: "klein", dim: 32, offset: 128, clinical: true },
    MeshBlockSpec { name: "winnicott", dim: 32, offset: 160, clinical: true },
    MeshBlockSpec { name: "dolto", dim: 64, offset: 192, clinical: true },
    MeshBlockSpec { name: "lacan", dim: 16, offset: 256, clinical: true },
    MeshBlockSpec { name: "groddeck", dim: 32, offset: 272, clinical: true },
    MeshBlockSpec { name: "nasio_pain", dim: 32, offset: 304, clinical: true },
    MeshBlockSpec { name: "nasio_rev", dim: 32, offset: 336, clinical: true },
    MeshBlockSpec { name: "epistemic", dim: 16, offset: 368, clinical: false },
    MeshBlockSpec { name: "conflict", dim: 16, offset: 384, clinical: false },
    MeshBlockSpec { name: "operational_fatigue", dim: 16, offset: 400, clinical: false },
    MeshBlockSpec { name: "recovery_relief", dim: 16, offset: 416, clinical: false },
    MeshBlockSpec { name: "confabulation_alarm", dim: 16, offset: 432, clinical: false },
    MeshBlockSpec { name: "social_validation", dim: 16, offset: 448, clinical: false },
];

/// Resolve the mesh DB path: `OMNI_MESH_STATE` when set and non-empty,
/// otherwise the contract default.
pub fn mesh_state_path_from_env() -> PathBuf {
    match std::env::var(OMNI_MESH_STATE_ENV) {
        Ok(v) if !v.trim().is_empty() => PathBuf::from(v),
        _ => default_mesh_state_path(),
    }
}

/// `<mesh_dir>/metrics.json` for a `state.sqlite` path (or a state dir).
pub fn mesh_metrics_path(state_path: &Path) -> PathBuf {
    if state_path.is_dir() {
        return state_path.join("metrics.json");
    }
    state_path
        .parent()
        .map(|d| d.join("metrics.json"))
        .unwrap_or_else(|| PathBuf::from("metrics.json"))
}

/// `<mesh_dir>/state.sqlite` when `state_path` is a directory.
pub fn mesh_db_path(state_path: &Path) -> PathBuf {
    if state_path.is_dir() {
        state_path.join("state.sqlite")
    } else {
        state_path.to_path_buf()
    }
}

/// Published 464D vector artefact: `OMNI_MESH_VECTOR` when set, else
/// `mesh_z_464.json` / `z_464.json` next to the mesh `state.sqlite`.
/// `None` means the mesh publishes no vector (the common case today).
pub fn mesh_vector_artifact_path(state_path: &Path) -> Option<PathBuf> {
    if let Ok(v) = std::env::var(OMNI_MESH_VECTOR_ENV) {
        let v = v.trim().to_string();
        if !v.is_empty() {
            return Some(PathBuf::from(v));
        }
    }
    let dir = if state_path.is_dir() {
        state_path.to_path_buf()
    } else {
        state_path.parent()?.to_path_buf()
    };
    for name in ["mesh_z_464.json", "z_464.json"] {
        let cand = dir.join(name);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Φ honesty contract (docs/RUNTIME_PHI_HONESTY.md)
// ---------------------------------------------------------------------------

/// Scale of every Φ value published in nats (the 15-nat IIT envelope). Values
/// at or above this scale are saturated; the flag is derived from the value,
/// never hardcoded.
pub const PHI_NATS_SCALE: f64 = omnimind_kernel_core::constants::PHI_IIT_NATS15_SCALE;

/// Metric id of the Φ this workspace measures itself (local causal
/// integration over its own module series). Distinct from the federated Φ so
/// two estimators with different provenance are never merged.
pub const PHI_WORKSPACE_METRIC_ID: &str = "phi.workspace_causal_nats";

/// Metric id of the federated Dodecatíade Φ (`houses.phi_iit_nats` published
/// by `omnimind-integration-loop-service`). This is the canonical Φ of the
/// machine — the workspace measure never overrides it.
pub const PHI_FEDERATED_METRIC_ID: &str = "phi.dodecatiad_federated_nats";

/// True when `nats` reached the 15-nat ceiling. `None` when there is no value
/// (unknown is not the same as "not saturated").
pub fn phi_at_ceiling(nats: Option<f64>) -> Option<bool> {
    nats.filter(|v| v.is_finite())
        .map(|v| v >= PHI_NATS_SCALE)
}

/// Honest Φ document shared by every consumer (`metrics.json`, module
/// metadata, DB `text_value`).
///
/// Carries identity (`metric_id`), scale (`unit`, `ceiling_nats`), the derived
/// ceiling state (`ceiling_hit`/`saturated` — never a constant) and the
/// canonical metric it must not be confused with.
#[allow(clippy::too_many_arguments)]
pub fn phi_honesty(
    nats: Option<f64>,
    normalized: Option<f64>,
    ceiling_nats: f64,
    metric_id: &str,
    canonical_metric_id: &str,
    is_canonical: bool,
    status: &str,
    reason: Option<&str>,
    estimator: &str,
) -> Value {
    let nats = nats.filter(|v| v.is_finite());
    let normalized = normalized.filter(|v| v.is_finite());
    let ceiling_hit = nats.map(|v| v >= ceiling_nats);
    json!({
        "nats": nats.map_or(Value::Null, |v| json!(v)),
        "normalized": normalized.map_or(Value::Null, |v| json!(v)),
        "unit": "nats",
        "scale": "nats[0,15]",
        "metric_id": metric_id,
        "canonical": canonical_metric_id,
        "is_canonical": is_canonical,
        "canonical_metric_id": canonical_metric_id,
        "ceiling_nats": ceiling_nats,
        "ceiling_hit": ceiling_hit.map_or(Value::Null, |v| json!(v)),
        "saturated": ceiling_hit.map_or(Value::Null, |v| json!(v)),
        "status": status,
        "reason": reason.map_or(Value::Null, |v| json!(v)),
        "estimator": estimator,
    })
}

/// Precedence declaration published next to every Φ (metrics + DB): one
/// canonical Φ per machine, no mixing of estimators or scales.
pub fn phi_precedence(workspace_ceiling_hit: Option<bool>, federated_ceiling_hit: Option<bool>) -> Value {
    json!({
        "canonical_metric_id": PHI_FEDERATED_METRIC_ID,
        "canonical_source": "dodecatiad_live.json → houses.phi_iit_nats (omnimind-integration-loop-service)",
        "workspace_metric_id": PHI_WORKSPACE_METRIC_ID,
        "not_phi_sources": ["host_signal (telemetria /proc; nunca Φ)", "workspace_state (triad do workspace; Φ vai em domain.phi)"],
        "mixing_allowed": false,
        "comparison_rule": "Φ values are comparable only when metric_id, unit and scale coincide; the workspace causal measure and the federated Dodecatíade Φ are different estimators",
        "ceiling_rule": format!(
            "ceiling_hit=true iff nats >= {PHI_NATS_SCALE} (or the producer's own saturated flag)"
        ),
        "saturated": {
            PHI_WORKSPACE_METRIC_ID: workspace_ceiling_hit.map_or(Value::Null, |v| json!(v)),
            PHI_FEDERATED_METRIC_ID: federated_ceiling_hit.map_or(Value::Null, |v| json!(v)),
        },
    })
}

// ---------------------------------------------------------------------------
// Machine identity (never the container hostname)
// ---------------------------------------------------------------------------

/// Stable identity of the machine this runtime serves.
///
/// The federated document is authoritative when it declares `machine_id`; the
/// fallback is a SHA-256 over hardware attributes (DMI UUID/vendor/model, CPU
/// model, kernel, memory), following the kilombo `local_machine_identity`
/// (DMI) rule. The container hostname is kept only as a diagnostic field —
/// it changes on every container recreation and must never identify a machine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MachineIdentity {
    pub id: Option<String>,
    /// `federated_document` | `local_stable_dmi` | `unavailable`.
    pub source: String,
    /// Components that entered a locally derived id (empty for doc-provided).
    pub basis: Vec<String>,
    /// Docker/container hostname — diagnostics only, never the identity.
    pub container_hostname: Option<String>,
}

fn read_trimmed(path: &str) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn cpu_model() -> Option<String> {
    let raw = fs::read_to_string("/proc/cpuinfo").ok()?;
    raw.lines()
        .find(|l| l.to_ascii_lowercase().starts_with("model name"))
        .and_then(|l| l.split(':').nth(1))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn mem_total_mib() -> Option<u64> {
    let raw = fs::read_to_string("/proc/meminfo").ok()?;
    let kb: u64 = raw
        .lines()
        .find(|l| l.starts_with("MemTotal:"))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()?;
    Some(kb / 1024)
}

/// Locally derived machine identity (hardware, not hostname).
pub fn local_machine_identity() -> MachineIdentity {
    let mut basis: Vec<String> = Vec::new();
    for (tag, path) in [
        ("dmi.sys_vendor", "/sys/devices/virtual/dmi/id/sys_vendor"),
        ("dmi.product_name", "/sys/devices/virtual/dmi/id/product_name"),
        ("dmi.product_version", "/sys/devices/virtual/dmi/id/product_version"),
        ("dmi.product_uuid", "/sys/devices/virtual/dmi/id/product_uuid"),
        ("dmi.board_name", "/sys/devices/virtual/dmi/id/board_name"),
    ] {
        if let Some(v) = read_trimmed(path) {
            basis.push(format!("{tag}={v}"));
        }
    }
    if let Some(model) = cpu_model() {
        basis.push(format!("cpu.model={model}"));
    }
    basis.push(format!(
        "cpu.count={}",
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(0)
    ));
    if let Some(kernel) = read_trimmed("/proc/sys/kernel/osrelease") {
        basis.push(format!("kernel={kernel}"));
    }
    if let Some(mib) = mem_total_mib() {
        basis.push(format!("mem_total_mib={mib}"));
    }
    // Hostname alone is never sufficient: require at least one hardware tag.
    let has_hardware = basis
        .iter()
        .any(|b| b.starts_with("dmi.") || b.starts_with("cpu.model="));
    let id = if has_hardware {
        Some(format!(
            "omnimind-machine-v1:{}",
            &sha256_hex(basis.join("|").as_bytes())[..32]
        ))
    } else {
        None
    };
    MachineIdentity {
        id,
        source: if has_hardware { "local_stable_dmi" } else { "unavailable" }.to_string(),
        basis,
        container_hostname: read_hostname(),
    }
}

/// Machine identity declared by the federated document, if any. Only explicit
/// `machine_id` fields count (`machine` alone is a legacy label, not an id).
fn federated_machine_id(obj: &Map<String, Value>) -> Option<String> {
    fn pick(v: &Value) -> Option<String> {
        v.as_str().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    }
    if let Some(id) = obj.get("machine_id").and_then(pick) {
        return Some(id);
    }
    if let Some(id) = obj
        .get("machine")
        .and_then(|m| m.as_object())
        .and_then(|m| m.get("machine_id").or_else(|| m.get("id")))
        .and_then(pick)
    {
        return Some(id);
    }
    if let Some(id) = obj
        .get("origin")
        .and_then(|o| o.as_object())
        .and_then(|o| o.get("machine_id"))
        .and_then(pick)
    {
        return Some(id);
    }
    if let Some(writers) = obj.get("writers").and_then(|w| w.as_object()) {
        for entry in writers.values() {
            if let Some(id) = entry
                .as_object()
                .and_then(|e| e.get("machine_id"))
                .and_then(pick)
            {
                return Some(id);
            }
        }
    }
    None
}

/// Fallible service operations.
pub type ServiceResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

// ---------------------------------------------------------------------------
// Signal handling (SIGTERM/SIGINT → graceful stop, exit 0)
// ---------------------------------------------------------------------------

mod signals {
    use std::sync::atomic::{AtomicBool, Ordering};

    static STOP: AtomicBool = AtomicBool::new(false);

    const SIGINT: i32 = 2;
    const SIGTERM: i32 = 15;

    type SignalHandler = usize;

    extern "C" {
        // POSIX `signal(2)`; glibc exposes BSD semantics (SA_RESTART). Rust's
        // std has no signal API and adding a crate for two handlers would grow
        // the dependency surface, so the two libc symbols are declared here.
        fn signal(signum: i32, handler: SignalHandler) -> SignalHandler;
    }

    extern "C" fn on_signal(_signum: i32) {
        // async-signal-safe: a single atomic store.
        STOP.store(true, Ordering::SeqCst);
    }

    /// Install the SIGTERM/SIGINT handlers. Idempotent.
    pub fn install() {
        let handler = on_signal as extern "C" fn(i32) as usize;
        unsafe {
            signal(SIGTERM, handler);
            signal(SIGINT, handler);
        }
    }

    /// True once SIGTERM/SIGINT was delivered.
    pub fn stop_requested() -> bool {
        STOP.load(Ordering::SeqCst)
    }
}

/// Install SIGTERM/SIGINT handlers for the service process.
pub fn install_signal_handlers() {
    signals::install();
}

/// True when a graceful shutdown was requested.
pub fn stop_requested() -> bool {
    signals::stop_requested()
}

/// Sleep `ms` in short slices, returning `false` as soon as a stop is
/// requested (bounded shutdown latency regardless of `--interval-ms`).
pub fn sleep_interruptible(ms: u64) -> bool {
    let deadline = Instant::now() + Duration::from_millis(ms);
    loop {
        if signals::stop_requested() {
            return false;
        }
        let now = Instant::now();
        if now >= deadline {
            return true;
        }
        let left = deadline - now;
        std::thread::sleep(left.min(Duration::from_millis(10)));
    }
}

// ---------------------------------------------------------------------------
// Configuration
// ---------------------------------------------------------------------------

/// Everything the service needs to locate state, DB, metrics and the frame.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceConfig {
    /// `$OMNIMIND_RUN_ROOT/workspace` (senão
    /// `~/.local/share/omnimind/run/workspace`) by default.
    pub state_dir: PathBuf,
    /// Workspace latent dimension.
    pub embedding_dim: usize,
    /// `OMNIHOT1` region file (`/dev/shm/omnimind_workspace.bin`).
    pub shm_path: PathBuf,
    /// Byte offset of the frame inside `shm_path`.
    pub shm_offset: u64,
    /// Size of the `OMNIHOT1` region.
    pub shm_max_bytes: usize,
    /// `/proc/omnimind` organs root (absent in this container → degraded).
    pub proc_organs_root: PathBuf,
    /// Critical-sink / lateral SQLite monitor dir (`data/monitor`).
    pub monitor_dir: PathBuf,
    /// Runtime JSON feeds dir (`runtime_config`).
    pub runtime_config_dir: PathBuf,
    /// HF parquet lake root (`/content/hf_data`).
    pub hf_data_root: PathBuf,
    /// Producer identity stamped on every module write.
    pub producer_id: String,
    /// Federation snapshot (`dodecatiad_live.json`) written by the
    /// integration loop. `OMNI_DODECATIAD_LIVE` overrides the default.
    #[serde(default = "dodecatiad_live_path_from_env")]
    pub dodecatiad_live_path: PathBuf,
    /// Mesh 464D `state.sqlite` written by `omnimind-mesh-service`.
    /// `OMNI_MESH_STATE` overrides the default
    /// (`$OMNIMIND_RUN_ROOT/mesh/state.sqlite`).
    #[serde(default = "mesh_state_path_from_env")]
    pub mesh_state_path: PathBuf,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        let defaults = WorkspaceConfig::default();
        Self {
            state_dir: default_state_dir(),
            embedding_dim: DEFAULT_EMBEDDING_DIM,
            shm_path: PathBuf::from(DEFAULT_SHM_PATH),
            shm_offset: 0,
            shm_max_bytes: DEFAULT_SHM_MAX_BYTES,
            proc_organs_root: defaults.proc_organs_root,
            monitor_dir: defaults.monitor_dir,
            runtime_config_dir: defaults.runtime_config_dir,
            hf_data_root: defaults.hf_data_root,
            producer_id: SERVICE_NAME.to_string(),
            dodecatiad_live_path: dodecatiad_live_path_from_env(),
            mesh_state_path: mesh_state_path_from_env(),
        }
    }
}

impl ServiceConfig {
    /// `<state_dir>/state.sqlite`.
    pub fn db_path(&self) -> PathBuf {
        self.state_dir.join("state.sqlite")
    }
    /// `<state_dir>/metrics.json`.
    pub fn metrics_path(&self) -> PathBuf {
        self.state_dir.join("metrics.json")
    }
    /// `<state_dir>/service.json` — run configuration persisted at startup so
    /// `--status` can verify the frame without guessing.
    pub fn service_json_path(&self) -> PathBuf {
        self.state_dir.join("service.json")
    }
    /// The `SharedWorkspace` workspace dir. It is exactly `--state-dir`
    /// (default `$OMNIMIND_RUN_ROOT/workspace`), as the contract requires the
    /// `WorkspaceConfig` to point at that path; the phi cache and the service
    /// DB/metrics live side by side there.
    pub fn workspace_dir(&self) -> PathBuf {
        self.state_dir.clone()
    }
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

fn fin(v: f64) -> Value {
    if v.is_finite() {
        json!(v)
    } else {
        Value::Null
    }
}

fn fin_opt(v: Option<f64>) -> Value {
    match v {
        Some(x) if x.is_finite() => json!(x),
        _ => Value::Null,
    }
}

fn sql_opt(v: Option<f64>) -> Option<f64> {
    v.filter(|x| x.is_finite())
}

/// Feature-safe f32: non-finite measurements become `0.0` with the reason
/// recorded in metadata, so a NaN never reaches the OMNIHOT1 payload (JSON has
/// no NaN and the reader would reject the frame).
fn feat(v: f64) -> f32 {
    if v.is_finite() {
        v as f32
    } else {
        0.0
    }
}

/// `git rev-parse --short HEAD`, else the crate version. Never invents a sha.
pub fn build_id() -> String {
    use std::sync::OnceLock;
    static CACHE: OnceLock<String> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let out = std::process::Command::new("git")
                .args(["rev-parse", "--short=12", "HEAD"])
                .current_dir(env!("CARGO_MANIFEST_DIR"))
                .output();
            match out {
                Ok(o) if o.status.success() => {
                    let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                    if !s.is_empty() {
                        return s;
                    }
                    format!("v{}", env!("CARGO_PKG_VERSION"))
                }
                _ => format!("v{}", env!("CARGO_PKG_VERSION")),
            }
        })
        .clone()
}

/// Atomic write: `<path>.tmp` → fsync → rename.
pub fn atomic_write(path: &Path, body: &[u8]) -> std::io::Result<()> {
    let tmp = PathBuf::from(format!("{}.tmp", path.display()));
    {
        let mut f = File::create(&tmp)?;
        f.write_all(body)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    // Best-effort directory fsync so the rename itself is durable.
    if let Some(dir) = path.parent() {
        if let Ok(d) = File::open(dir) {
            let _ = d.sync_all();
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Host telemetry sampler (real /proc + cgroup measurements)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
struct CpuTimes {
    idle: u64,
    total: u64,
}

#[derive(Debug, Clone)]
struct HostSample {
    collected_at: f64,
    ncpu: usize,
    cpu_util: Option<f64>,
    load1: Option<f64>,
    load5: Option<f64>,
    load15: Option<f64>,
    mem_total_kb: Option<f64>,
    mem_available_kb: Option<f64>,
    mem_cached_kb: Option<f64>,
    swap_total_kb: Option<f64>,
    swap_free_kb: Option<f64>,
    cgroup_mem_current: Option<f64>,
    cgroup_mem_max: Option<f64>,
    uptime_s: Option<f64>,
    /// Fields that could not be read, with the reason.
    unavailable: BTreeMap<String, String>,
}

/// Stateful sampler: CPU utilisation needs two `/proc/stat` samples.
#[derive(Debug, Default)]
struct HostSampler {
    prev_cpu: Option<CpuTimes>,
}

impl HostSampler {
    fn read_cpu_times() -> Option<CpuTimes> {
        let raw = fs::read_to_string("/proc/stat").ok()?;
        let line = raw.lines().next()?;
        let mut it = line.split_whitespace();
        if it.next()? != "cpu" {
            return None;
        }
        let vals: Vec<u64> = it.filter_map(|v| v.parse::<u64>().ok()).collect();
        if vals.len() < 4 {
            return None;
        }
        let total: u64 = vals.iter().sum();
        // idle + iowait are both "not doing work" for utilisation purposes.
        let idle = vals[3] + vals.get(4).copied().unwrap_or(0);
        Some(CpuTimes { idle, total })
    }

    fn read_meminfo() -> Option<HashMap<String, f64>> {
        let raw = fs::read_to_string("/proc/meminfo").ok()?;
        let mut out = HashMap::new();
        for line in raw.lines() {
            let mut it = line.split_whitespace();
            let key = match it.next() {
                Some(k) => k.trim_end_matches(':'),
                None => continue,
            };
            if let Some(v) = it.next().and_then(|v| v.parse::<f64>().ok()) {
                out.insert(key.to_string(), v);
            }
        }
        if out.is_empty() {
            None
        } else {
            Some(out)
        }
    }

    fn read_loadavg() -> Option<(f64, f64, f64)> {
        let raw = fs::read_to_string("/proc/loadavg").ok()?;
        let mut it = raw.split_whitespace();
        let l1 = it.next()?.parse::<f64>().ok()?;
        let l5 = it.next()?.parse::<f64>().ok()?;
        let l15 = it.next()?.parse::<f64>().ok()?;
        Some((l1, l5, l15))
    }

    fn read_uptime() -> Option<f64> {
        let raw = fs::read_to_string("/proc/uptime").ok()?;
        raw.split_whitespace().next()?.parse::<f64>().ok()
    }

    fn read_u64_file(path: &str) -> Option<f64> {
        let raw = fs::read_to_string(path).ok()?;
        let v = raw.trim();
        if v.is_empty() || v == "max" {
            return None;
        }
        v.parse::<f64>().ok()
    }

    fn sample(&mut self) -> HostSample {
        let mut unavailable = BTreeMap::new();
        let ncpu = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);

        let cpu_now = Self::read_cpu_times();
        let cpu_util = match (self.prev_cpu, cpu_now) {
            (Some(prev), Some(now)) if now.total > prev.total => {
                let d_total = (now.total - prev.total) as f64;
                let d_idle = now.idle.saturating_sub(prev.idle) as f64;
                Some(((d_total - d_idle) / d_total).clamp(0.0, 1.0))
            }
            (None, Some(_)) => {
                unavailable.insert(
                    "cpu_util".into(),
                    "primeira amostra de /proc/stat: delta ainda indisponível".into(),
                );
                None
            }
            _ => {
                unavailable.insert("cpu_util".into(), "/proc/stat ilegível".into());
                None
            }
        };
        if let Some(now) = cpu_now {
            self.prev_cpu = Some(now);
        }

        let load = Self::read_loadavg();
        if load.is_none() {
            unavailable.insert("loadavg".into(), "/proc/loadavg ilegível".into());
        }
        let mem = Self::read_meminfo();
        if mem.is_none() {
            unavailable.insert("meminfo".into(), "/proc/meminfo ilegível".into());
        }
        let mem_total_kb = mem.as_ref().and_then(|m| m.get("MemTotal").copied());
        let mem_available_kb = mem.as_ref().and_then(|m| m.get("MemAvailable").copied());
        let mem_cached_kb = mem.as_ref().and_then(|m| m.get("Cached").copied());
        let swap_total_kb = mem.as_ref().and_then(|m| m.get("SwapTotal").copied());
        let swap_free_kb = mem.as_ref().and_then(|m| m.get("SwapFree").copied());
        if matches!(swap_total_kb, Some(0.0)) {
            unavailable.insert("swap".into(), "sem swap configurado (SwapTotal=0)".into());
        }

        let cgroup_mem_current = Self::read_u64_file("/sys/fs/cgroup/memory.current");
        let cgroup_mem_max = Self::read_u64_file("/sys/fs/cgroup/memory.max");
        if cgroup_mem_current.is_none() || cgroup_mem_max.is_none() {
            unavailable.insert(
                "cgroup_memory".into(),
                "memory.current/memory.max v1 ou ilegível".into(),
            );
        }
        let uptime_s = Self::read_uptime();
        if uptime_s.is_none() {
            unavailable.insert("uptime".into(), "/proc/uptime ilegível".into());
        }

        HostSample {
            collected_at: now_epoch(),
            ncpu,
            cpu_util,
            load1: load.map(|l| l.0),
            load5: load.map(|l| l.1),
            load15: load.map(|l| l.2),
            mem_total_kb,
            mem_available_kb,
            mem_cached_kb,
            swap_total_kb,
            swap_free_kb,
            cgroup_mem_current,
            cgroup_mem_max,
            uptime_s,
            unavailable,
        }
    }

    /// Normalised 8-slot feature vector + audit metadata.
    fn features(sample: &HostSample) -> (Vec<f32>, HashMap<String, Value>) {
        let ncpu = sample.ncpu.max(1) as f64;
        let load_frac = |l: Option<f64>| l.map(|v| (v / ncpu).clamp(0.0, 1.0));
        let ratio = |num: Option<f64>, den: Option<f64>| match (num, den) {
            (Some(n), Some(d)) if d > 0.0 => Some((n / d).clamp(0.0, 1.0)),
            _ => None,
        };

        let avail_frac = ratio(sample.mem_available_kb, sample.mem_total_kb);
        let cached_frac = ratio(sample.mem_cached_kb, sample.mem_total_kb);
        let cgroup_frac = ratio(sample.cgroup_mem_current, sample.cgroup_mem_max);
        let swap_free_frac = match (sample.swap_free_kb, sample.swap_total_kb) {
            (Some(f), Some(t)) if t > 0.0 => Some((f / t).clamp(0.0, 1.0)),
            _ => None,
        };
        let uptime_norm = sample.uptime_s.map(|s| (s / 86_400.0).clamp(0.0, 1.0));

        let vec_f64 = [
            sample.cpu_util,
            load_frac(sample.load1),
            load_frac(sample.load5),
            avail_frac,
            cgroup_frac,
            swap_free_frac,
            cached_frac,
            uptime_norm,
        ];
        let features: Vec<f32> = vec_f64.iter().map(|v| v.unwrap_or(0.0) as f32).collect();

        let mut meta: HashMap<String, Value> = HashMap::new();
        meta.insert("source".into(), json!([
            "/proc/stat",
            "/proc/loadavg",
            "/proc/meminfo",
            "/proc/uptime",
            "/sys/fs/cgroup/memory.current",
            "/sys/fs/cgroup/memory.max"
        ]));
        meta.insert("method".into(), json!("delta de jiffies /proc/stat + leitura direta"));
        meta.insert("status".into(), json!("real"));
        meta.insert("collected_at".into(), fin(sample.collected_at));
        meta.insert("ncpu".into(), json!(sample.ncpu));
        meta.insert(
            "features".into(),
            json!({
                "cpu_util": fin_opt(sample.cpu_util),
                "load1_per_cpu": fin_opt(load_frac(sample.load1)),
                "load5_per_cpu": fin_opt(load_frac(sample.load5)),
                "load15_per_cpu": fin_opt(load_frac(sample.load15)),
                "mem_available_frac": fin_opt(avail_frac),
                "cgroup_mem_frac": fin_opt(cgroup_frac),
                "swap_free_frac": fin_opt(swap_free_frac),
                "mem_cached_frac": fin_opt(cached_frac),
                "uptime_days_frac": fin_opt(uptime_norm),
            }),
        );
        if !sample.unavailable.is_empty() {
            meta.insert(
                "unavailable".into(),
                serde_json::to_value(&sample.unavailable).unwrap_or(json!({})),
            );
        }
        (features, meta)
    }
}

// ---------------------------------------------------------------------------
// Dodecatíade live snapshot parsing
// ---------------------------------------------------------------------------

/// Provenance of one `dodecatiad_live` read: where it came from and what the
/// bytes hashed to. `machine`/`writer_id` are `None` only when the source
/// really does not carry them (never invented).
#[derive(Debug, Clone, Default)]
pub struct DodecatiadOrigin {
    /// File actually read (may be the `.json` sibling of a `.parquet` request).
    pub path: PathBuf,
    /// `json` (Parquet reading is not yet implemented by the producing loop).
    pub format: String,
    /// SHA-256 of the exact bytes parsed.
    pub sha256: String,
    pub bytes: usize,
    pub timestamp_utc: Option<String>,
    pub canonical_source: Option<String>,
    /// Legacy label declared by the document (often the container hostname).
    pub machine: Option<String>,
    /// Stable machine identity declared by the document (`machine_id`), if any.
    pub machine_id: Option<String>,
    pub writer_id: Option<String>,
    pub writers: Vec<String>,
    /// Env var value that selected the path (diagnostics only).
    pub env_var: Option<String>,
}

/// One parsed federation snapshot: the canonical house map plus the aggregate
/// signals (Φ/Ψ/σ/Ω/ε) that the loop already publishes.
#[derive(Debug, Clone, Default)]
pub struct DodecatiadLive {
    pub cycle: u64,
    pub houses: Map<String, Value>,
    pub phi_nats: Option<f64>,
    pub phi_normalized: Option<f64>,
    /// Ceiling declared by the producer (`phi_iit_nats_ceiling`), else 15.
    pub phi_ceiling_nats: Option<f64>,
    /// Producer's own saturation flag (`phi_iit_nats_capped_saturated`).
    pub phi_saturated: Option<bool>,
    /// Producer-declared Φ source label (`phi_source`, e.g.
    /// `integration_loop_phi_iit`), carried verbatim — never rewritten.
    pub phi_source: Option<String>,
    pub psi: Option<f64>,
    pub sigma: Option<f64>,
    pub omega: Option<f64>,
    pub epsilon: Option<f64>,
    /// 13th axis (Sinthoma/`malkuth`), reported but never published as a house.
    pub sinthoma: Option<f64>,
    pub federation: Option<Value>,
    pub origin: DodecatiadOrigin,
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn read_hostname() -> Option<String> {
    fs::read_to_string("/proc/sys/kernel/hostname")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn as_f64_opt(v: Option<&Value>) -> Option<f64> {
    v.and_then(|x| x.as_f64()).filter(|x| x.is_finite())
}

/// Parse the federation snapshot. Accepts the canonical top-level `houses`
/// object and the per-writer layout (`writers.<id>.houses`) the loop also
/// emits. Errors carry the exact reason; callers turn them into `degraded`.
fn parse_dodecatiad_live(
    path: &Path,
    raw: &str,
    format: &str,
    env_var: Option<String>,
) -> Result<DodecatiadLive, String> {
    let root: Value = serde_json::from_str(raw).map_err(|e| format!("JSON inválido: {e}"))?;
    let obj = root
        .as_object()
        .ok_or_else(|| "raiz do dodecatiad_live não é um objeto JSON".to_string())?;

    let cycle = obj
        .get("cycle")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| "campo 'cycle' ausente ou não inteiro".to_string())?;

    let canonical_source = obj
        .get("canonical_source")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let writers_obj = obj.get("writers").and_then(|v| v.as_object());
    let writers: Vec<String> = writers_obj
        .map(|w| w.keys().cloned().collect())
        .unwrap_or_default();

    // Top-level houses are the canonical publication copy. Fall back to the
    // writer entry that matches `canonical_source` (or the first non-empty) so
    // a federation file without the copy still yields real houses.
    let mut houses = obj
        .get("houses")
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();
    let mut writer_id = canonical_source.clone();
    if houses.is_empty() {
        if let Some(w) = writers_obj {
            let preferred = canonical_source
                .as_ref()
                .and_then(|c| w.get(c))
                .or_else(|| w.values().next());
            if let Some(entry) = preferred {
                if let Some(h) = entry.get("houses").and_then(|v| v.as_object()) {
                    if !h.is_empty() {
                        houses = h.clone();
                    }
                }
                writer_id = entry
                    .get("writer_id")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .or_else(|| writer_id.clone());
            }
        }
    }
    if houses.is_empty() {
        return Err("objeto 'houses' ausente/vazio — nenhuma casa publicável".to_string());
    }

    let machine = obj
        .get("machine")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let machine_id = federated_machine_id(obj);
    let timestamp_utc = obj
        .get("timestamp_utc")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let g = |k: &str| as_f64_opt(houses.get(k));
    let phi_nats = g("phi_iit_nats").or_else(|| g("phi"));
    let phi_normalized = g("phi_iit_normalized").or_else(|| g("phi_composite_effective"));
    // 15-nat reporting envelope (honest threshold, not the 774 480 clamp).
    let phi_ceiling_nats = g("phi_iit_nats_ceiling").or_else(|| g("phi_ceiling_nats"));
    // The producer publishes its own saturation flag; derive it when missing so
    // a `14.999+` (tanh asymptote) is never reported as `saturated: false`.
    let phi_saturated = houses
        .get("phi_iit_nats_capped_saturated")
        .and_then(|v| v.as_bool())
        .or_else(|| phi_nats.map(|v| v >= phi_ceiling_nats.unwrap_or(15.0) - 1e-3));
    let phi_source = houses
        .get("phi_source")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let psi = g("psi");
    let sigma = g("sigma").or_else(|| g("sigma_raw")).or_else(|| g("topology_sigma"));
    let omega = g("omega").or_else(|| g("topology_omega"));
    let epsilon = g("epsilon").or_else(|| g("epsilon_effective"));
    let sinthoma = g(DODECATIAD_SINTHOMA_HOUSE);

    let federation = obj
        .get("polyphonic_coherence")
        .cloned()
        .or_else(|| obj.get("federation").cloned());

    Ok(DodecatiadLive {
        cycle,
        houses,
        phi_nats,
        phi_normalized,
        phi_ceiling_nats,
        phi_saturated,
        phi_source,
        psi,
        sigma,
        omega,
        epsilon,
        sinthoma,
        federation,
        origin: DodecatiadOrigin {
            path: path.to_path_buf(),
            format: format.to_string(),
            sha256: sha256_hex(raw.as_bytes()),
            bytes: raw.len(),
            timestamp_utc,
            canonical_source,
            machine,
            machine_id,
            writer_id,
            writers,
            env_var,
        },
    })
}

/// Recursively collect `.parquet` parts under `root` (bounded depth so a stray
/// tree can never stall a tick).
fn collect_parquet_parts(root: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 4 {
        return;
    }
    let is_pq = |p: &Path| {
        p.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("parquet"))
            .unwrap_or(false)
    };
    if root.is_file() {
        if is_pq(root) {
            out.push(root.to_path_buf());
        }
        return;
    }
    let rd = match fs::read_dir(root) {
        Ok(r) => r,
        Err(_) => return,
    };
    for ent in rd.flatten() {
        let p = ent.path();
        if p.is_dir() {
            collect_parquet_parts(&p, depth + 1, out);
        } else if is_pq(&p) {
            out.push(p);
        }
    }
}

/// Newest part by mtime, then by name (`part-<epoch_ms>-<pid>-<seq>` sorts
/// chronologically as a tiebreak).
fn latest_parquet_part(root: &Path) -> Option<PathBuf> {
    let mut parts = Vec::new();
    collect_parquet_parts(root, 0, &mut parts);
    parts.sort_by(|a, b| {
        let ma = fs::metadata(a).and_then(|m| m.modified()).ok();
        let mb = fs::metadata(b).and_then(|m| m.modified()).ok();
        ma.cmp(&mb).then_with(|| a.cmp(b))
    });
    parts.pop()
}

/// Parse one federation Parquet row payload (the loop writes the whole
/// snapshot — houses, cycle, Φ/Ψ/σ/ε, writer identity — into `payload`).
fn parse_dodecatiad_parquet_payload(
    path: &Path,
    payload: &Value,
    sha256: String,
    bytes: usize,
    env_var: Option<String>,
) -> Result<DodecatiadLive, String> {
    let obj = payload
        .as_object()
        .ok_or_else(|| "payload Parquet não é um objeto JSON".to_string())?;
    let mut houses = obj
        .get("houses")
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();
    if houses.is_empty() {
        if let Some(raw) = obj.get("houses_json").and_then(|v| v.as_str()) {
            if let Ok(Value::Object(map)) = serde_json::from_str::<Value>(raw) {
                houses = map;
            }
        }
    }
    if houses.is_empty() {
        return Err("payload Parquet sem 'houses'/'houses_json' — nenhuma casa publicável".into());
    }
    let cycle = obj
        .get("cycle")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| "payload Parquet sem 'cycle' inteiro".to_string())?;

    let writer_id = obj
        .get("writer_id")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .or_else(|| {
            obj.get("id")
                .and_then(|v| v.as_str())
                .and_then(|id| id.rsplit(':').next())
                .map(|s| s.to_string())
        });
    let canonical_source = obj
        .get("canonical_source")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let machine = obj
        .get("machine")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let machine_id = federated_machine_id(obj);
    let timestamp_utc = obj
        .get("ts")
        .or_else(|| obj.get("timestamp_utc"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let g_house = |k: &str| as_f64_opt(houses.get(k));
    let g_top = |k: &str| as_f64_opt(obj.get(k));
    let phi_nats = g_top("phi").or_else(|| g_house("phi_iit_nats")).or_else(|| g_house("phi"));
    let phi_normalized = g_top("phi_operational_support")
        .or_else(|| g_house("phi_iit_normalized"))
        .or_else(|| g_house("phi_composite_effective"));
    let phi_ceiling_nats = g_top("phi_iit_nats_ceiling")
        .or_else(|| g_house("phi_iit_nats_ceiling"))
        .or_else(|| g_top("phi_ceiling_nats"));
    let phi_saturated = obj
        .get("phi_iit_nats_capped_saturated")
        .or_else(|| houses.get("phi_iit_nats_capped_saturated"))
        .and_then(|v| v.as_bool());
    let phi_source = obj
        .get("phi_source")
        .or_else(|| houses.get("phi_source"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let psi = g_top("psi").or_else(|| g_house("psi"));
    let sigma = g_top("sigma")
        .or_else(|| g_house("sigma"))
        .or_else(|| g_house("sigma_raw"));
    let epsilon = g_top("epsilon").or_else(|| g_house("epsilon"));
    let omega = g_house("omega").or_else(|| g_house("topology_omega"));
    let sinthoma = g_house(DODECATIAD_SINTHOMA_HOUSE);

    let mut federation = Map::new();
    for key in [
        "writer_count",
        "writer_role",
        "canonical",
        "provenance",
        "build",
        "status",
        "schema_version",
    ] {
        if let Some(v) = obj.get(key) {
            federation.insert(key.to_string(), v.clone());
        }
    }

    let writers = writer_id.iter().cloned().collect();
    Ok(DodecatiadLive {
        cycle,
        houses,
        phi_nats,
        phi_normalized,
        phi_ceiling_nats,
        phi_saturated,
        phi_source,
        psi,
        sigma,
        omega,
        epsilon,
        sinthoma,
        federation: (!federation.is_empty()).then_some(Value::Object(federation)),
        origin: DodecatiadOrigin {
            path: path.to_path_buf(),
            format: "parquet".to_string(),
            sha256,
            bytes,
            timestamp_utc,
            canonical_source,
            machine,
            machine_id,
            writer_id,
            writers,
            env_var,
        },
    })
}

/// Read the newest federation Parquet part (`root` may be a single part, a
/// `dt=*/` lake dir, or the federation dir). Uses the crate's existing
/// `omnimind-vector` reader (no new dependency): every part carries the
/// Neuro-Bio `id/vector/payload/...` columns plus the full snapshot payload.
fn read_dodecatiad_parquet(
    root: &Path,
    env_var: Option<String>,
) -> Result<DodecatiadLive, String> {
    let part = latest_parquet_part(root).ok_or_else(|| {
        format!("nenhuma partição .parquet em {}", root.display())
    })?;
    let raw = fs::read(&part)
        .map_err(|e| format!("falha ao ler partição Parquet {}: {e}", part.display()))?;
    let sha = sha256_hex(&raw);
    let bytes = raw.len();

    let mut store = omnimind_vector::ParquetVectorStore::new();
    store
        .load_parquet(&part, Some(1))
        .map_err(|e| format!("partição Parquet ilegível em {}: {e}", part.display()))?;
    let record = store
        .records()
        .first()
        .ok_or_else(|| format!("partição Parquet {} sem linha legível", part.display()))?;
    parse_dodecatiad_parquet_payload(&part, &record.payload, sha, bytes, env_var)
}

/// Read + parse the federation snapshot. Resolution order:
/// 1. the configured path when it is JSON (canonical mirror the loop writes);
/// 2. a `.parquet` configured path → newest part inside it;
/// 3. when JSON is absent: `<stem>.parquet` sibling, then the federation lake
///    (`<dir>/parquet/dodecatiad_live`, `<dir>/parquet`);
/// 4. nothing readable → explicit reason (no invented houses).
fn read_dodecatiad_live(
    path: &Path,
    env_var: Option<String>,
) -> Result<DodecatiadLive, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext == "parquet" {
        return read_dodecatiad_parquet(path, env_var);
    }
    if path.is_dir() {
        // Env pointed at the lake directory itself.
        return read_dodecatiad_parquet(path, env_var);
    }

    match fs::read(path) {
        Ok(bytes) => {
            let raw = String::from_utf8(bytes)
                .map_err(|e| format!("{} não é UTF-8 válido: {e}", path.display()))?;
            parse_dodecatiad_live(path, &raw, "json", env_var)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // Parquet sibling of the JSON path.
            let mut pq = path.to_path_buf();
            pq.set_extension("parquet");
            if pq.is_file() {
                return read_dodecatiad_parquet(&pq, env_var);
            }
            // Federation lake next to the JSON document.
            let mut lake_err: Option<String> = None;
            if let Some(dir) = path.parent() {
                for cand in [
                    dir.join("parquet").join("dodecatiad_live"),
                    dir.join("parquet"),
                ] {
                    if cand.is_dir() {
                        match read_dodecatiad_parquet(&cand, env_var.clone()) {
                            Ok(live) => return Ok(live),
                            Err(err) => lake_err = Some(err),
                        }
                    }
                }
            }
            Err(lake_err.unwrap_or_else(|| {
                format!(
                    "arquivo não existe: {} (JSON, .parquet irmão e lake Parquet ausentes)",
                    path.display()
                )
            }))
        }
        Err(e) => Err(format!("falha ao ler {}: {e}", path.display())),
    }
}

// ---------------------------------------------------------------------------
// Malha 464D: published state readout (`mesh_cycles` and/or `metrics.json`)
// ---------------------------------------------------------------------------

/// One published mesh cycle, read from the mesh service's own storage.
///
/// Every field is optional-on-purpose: the mesh schema evolved and the
/// `metrics.json` fallback carries fewer numbers than `mesh_cycles`. Missing
/// data is `None`, never zero-filled by the reader.
#[derive(Debug, Clone, Default)]
pub struct MeshCycleState {
    /// Mesh DB actually read.
    pub db_path: PathBuf,
    /// Sibling `metrics.json` path (fallback / diagnostics).
    pub metrics_path: PathBuf,
    /// `mesh_cycles` | `metrics.json`.
    pub source: String,
    pub table: Option<String>,
    pub run_id: Option<String>,
    pub cycle: u64,
    pub ts: Option<f64>,
    /// `operational` | `degraded` | `simulated` (mesh cycle status).
    pub status: String,
    pub dim: usize,
    pub proj_dim: usize,
    pub norm_s: Option<f64>,
    pub norm_r: Option<f64>,
    pub norm_c: Option<f64>,
    pub norm_proj64: Option<f64>,
    pub norm_lift: Option<f64>,
    pub projection_residual: Option<f64>,
    pub res_n2: Option<f64>,
    pub res_rc: Option<f64>,
    pub w_orth: Option<f64>,
    pub norm_ratio: Option<f64>,
    pub n2_dev: Option<f64>,
    pub r2_dev: Option<f64>,
    pub c_fixed_point: Option<f64>,
    pub c_lipschitz: Option<f64>,
    pub clinical_norm: Option<f64>,
    pub regulatory_norm: Option<f64>,
    /// `blocks_json` → per-block L2 norm (15 entries in the canonical layout).
    pub blocks: BTreeMap<String, f64>,
    /// `map10d_json` → clinical 10D map.
    pub map10d: Vec<f64>,
    pub operator: Option<String>,
    pub anchor_source: Option<String>,
    pub state_source: Option<String>,
    pub parquet_path: Option<String>,
    pub contracts_ok: Option<bool>,
    /// Degradation reason declared by the mesh producer itself.
    pub reason: Option<String>,
}

fn sql_f64(v: Option<f64>) -> Option<f64> {
    v.filter(|x| x.is_finite())
}

/// Open the mesh DB strictly read-only. A live mesh writer keeps a non-empty
/// WAL, so the URI carries `mode=ro` (never `immutable`, which would ignore
/// committed WAL frames); a cleanly closed DB uses `immutable=1` so no
/// `-wal`/`-shm` sidecar is ever created by the reader.
fn open_mesh_db_readonly(path: &Path) -> Result<(Connection, &'static str), String> {
    let wal = PathBuf::from(format!("{}-wal", path.display()));
    let wal_has_data = fs::metadata(&wal).map(|m| m.len() > 0).unwrap_or(false);
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_URI
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let mut last_err = String::new();
    let mut modes: Vec<(&'static str, String)> = Vec::new();
    if !wal_has_data {
        modes.push((
            "immutable",
            format!("file:{}?mode=ro&immutable=1", path.display()),
        ));
    }
    modes.push(("wal_read_only", format!("file:{}?mode=ro", path.display())));
    for (mode, uri) in modes {
        match Connection::open_with_flags(&uri, flags) {
            Ok(conn) => {
                let _ = conn.busy_timeout(Duration::from_secs(2));
                return Ok((conn, mode));
            }
            Err(e) => last_err = format!("{mode}: {e}"),
        }
    }
    Err(format!(
        "não foi possível abrir {} em modo somente-leitura ({last_err})",
        path.display()
    ))
}

fn json_to_map(raw: Option<&str>) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    let Some(text) = raw else { return out };
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(text) else {
        return out;
    };
    for (k, v) in map {
        if let Some(x) = v.as_f64().filter(|x| x.is_finite()) {
            out.insert(k, x);
        }
    }
    out
}

fn json_to_vec(raw: Option<&str>) -> Vec<f64> {
    let Some(text) = raw else { return Vec::new() };
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Array(a)) => a
            .iter()
            .filter_map(|v| v.as_f64().filter(|x| x.is_finite()))
            .collect(),
        _ => Vec::new(),
    }
}

/// Last `mesh_cycles` row (highest `id`) as a [`MeshCycleState`].
fn read_mesh_state_from_db(path: &Path) -> Result<MeshCycleState, String> {
    if !path.is_file() {
        return Err(format!("state.sqlite da malha não existe: {}", path.display()));
    }
    let (conn, _mode) = open_mesh_db_readonly(path)?;
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='mesh_cycles'",
            [],
            |r| r.get(0),
        )
        .map_err(|e| format!("consulta ao schema da malha falhou: {e}"))?;
    if exists == 0 {
        return Err(format!(
            "tabela mesh_cycles ausente em {}",
            path.display()
        ));
    }
    let row = conn
        .query_row(
            "SELECT run_id, cycle, ts, status, dim, proj_dim,
                    norm_s, norm_r, norm_c, norm_proj64, norm_lift,
                    projection_residual, res_n2, res_rc, w_orth, norm_ratio,
                    operator, clinical_norm, regulatory_norm,
                    n2_dev, r2_dev, c_fixed_point, c_lipschitz,
                    blocks_json, map10d_json, anchor_source, state_source,
                    parquet_path, contracts_ok, reason
             FROM mesh_cycles ORDER BY id DESC LIMIT 1",
            [],
            |r| {
                Ok(MeshCycleState {
                    db_path: path.to_path_buf(),
                    metrics_path: mesh_metrics_path(path),
                    source: "mesh_cycles".to_string(),
                    table: Some("mesh_cycles".to_string()),
                    run_id: r.get::<_, Option<String>>(0).ok().flatten(),
                    cycle: r.get::<_, i64>(1)? as u64,
                    ts: sql_f64(r.get::<_, Option<f64>>(2)?),
                    status: r.get::<_, String>(3)?,
                    dim: r.get::<_, i64>(4)? as usize,
                    proj_dim: r.get::<_, i64>(5)? as usize,
                    norm_s: sql_f64(r.get::<_, Option<f64>>(6)?),
                    norm_r: sql_f64(r.get::<_, Option<f64>>(7)?),
                    norm_c: sql_f64(r.get::<_, Option<f64>>(8)?),
                    norm_proj64: sql_f64(r.get::<_, Option<f64>>(9)?),
                    norm_lift: sql_f64(r.get::<_, Option<f64>>(10)?),
                    projection_residual: sql_f64(r.get::<_, Option<f64>>(11)?),
                    res_n2: sql_f64(r.get::<_, Option<f64>>(12)?),
                    res_rc: sql_f64(r.get::<_, Option<f64>>(13)?),
                    w_orth: sql_f64(r.get::<_, Option<f64>>(14)?),
                    norm_ratio: sql_f64(r.get::<_, Option<f64>>(15)?),
                    operator: r.get::<_, Option<String>>(16).ok().flatten(),
                    clinical_norm: sql_f64(r.get::<_, Option<f64>>(17)?),
                    regulatory_norm: sql_f64(r.get::<_, Option<f64>>(18)?),
                    n2_dev: sql_f64(r.get::<_, Option<f64>>(19)?),
                    r2_dev: sql_f64(r.get::<_, Option<f64>>(20)?),
                    c_fixed_point: sql_f64(r.get::<_, Option<f64>>(21)?),
                    c_lipschitz: sql_f64(r.get::<_, Option<f64>>(22)?),
                    blocks: json_to_map(r.get::<_, Option<String>>(23).ok().flatten().as_deref()),
                    map10d: json_to_vec(r.get::<_, Option<String>>(24).ok().flatten().as_deref()),
                    anchor_source: r.get::<_, Option<String>>(25).ok().flatten(),
                    state_source: r.get::<_, Option<String>>(26).ok().flatten(),
                    parquet_path: r.get::<_, Option<String>>(27).ok().flatten(),
                    contracts_ok: r.get::<_, Option<i64>>(28).ok().flatten().map(|v| v != 0),
                    reason: r.get::<_, Option<String>>(29).ok().flatten(),
                })
            },
        )
        .map_err(|e| format!("nenhuma linha legível em mesh_cycles ({}): {e}", path.display()))?;
    Ok(row)
}

fn metric_number(v: Option<&Value>) -> Option<f64> {
    let v = v?;
    if let Some(x) = v.as_f64() {
        return x.is_finite().then_some(x);
    }
    let inner = v.get("value")?;
    inner.as_f64().filter(|x| x.is_finite())
}

fn metric_of<'a>(dom: &'a Value, key: &str) -> Option<&'a Value> {
    dom.get(key)
}

/// Fallback: parse the mesh `metrics.json` (`domain.*` carries the same
/// measurements as the `mesh_cycles` row).
fn read_mesh_state_from_metrics(path: &Path) -> Result<MeshCycleState, String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("metrics.json da malha ilegível ({}): {e}", path.display()))?;
    let root: Value =
        serde_json::from_str(&raw).map_err(|e| format!("metrics.json da malha inválido: {e}"))?;
    if root.get("service").and_then(|v| v.as_str()) != Some("omnimind-mesh-service") {
        return Err(format!(
            "{} não é um metrics.json do omnimind-mesh-service",
            path.display()
        ));
    }
    let dom = root.get("domain").cloned().unwrap_or(json!({}));
    let structure = dom.get("structure").cloned().unwrap_or(json!({}));
    let run = dom.get("run").cloned().unwrap_or(json!({}));
    let cycle = root
        .get("last_cycle")
        .and_then(|v| v.as_u64())
        .or_else(|| run.get("cycles_total").and_then(|v| v.as_u64()))
        .ok_or_else(|| "metrics.json da malha sem 'last_cycle'".to_string())?;

    let mut blocks = BTreeMap::new();
    if let Some(map) = structure.get("per_block").and_then(|v| v.as_object()) {
        for (k, v) in map {
            if let Some(x) = v.as_f64().filter(|x| x.is_finite()) {
                blocks.insert(k.clone(), x);
            }
        }
    }
    let map10d: Vec<f64> = structure
        .get("map_10d")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_f64().filter(|x| x.is_finite()))
                .collect()
        })
        .unwrap_or_default();

    Ok(MeshCycleState {
        db_path: mesh_db_path(path),
        metrics_path: path.to_path_buf(),
        source: "metrics.json".to_string(),
        table: None,
        run_id: run.get("run_id").and_then(|v| v.as_str()).map(String::from),
        cycle,
        ts: root.get("updated_at").and_then(|v| v.as_f64()),
        status: root
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string(),
        dim: metric_number(metric_of(&dom, "dim"))
            .map(|v| v as usize)
            .unwrap_or(MESH_VECTOR_DIM),
        proj_dim: metric_number(metric_of(&dom, "proj_dim"))
            .map(|v| v as usize)
            .unwrap_or(0),
        norm_s: metric_number(metric_of(&dom, "norm_s")),
        norm_r: metric_number(metric_of(&dom, "norm_R")),
        norm_c: metric_number(metric_of(&dom, "norm_C")),
        norm_proj64: metric_number(metric_of(&dom, "norm_proj64")),
        norm_lift: metric_number(metric_of(&dom, "norm_lift")),
        projection_residual: metric_number(metric_of(&dom, "projection_residual")),
        res_n2: metric_number(metric_of(&dom, "res_N2")),
        res_rc: metric_number(metric_of(&dom, "res_RC")),
        w_orth: metric_number(metric_of(&dom, "w_orth")),
        norm_ratio: metric_number(metric_of(&dom, "norm_ratio")),
        n2_dev: metric_number(structure.get("n2_dev")),
        r2_dev: metric_number(structure.get("r2_dev")),
        c_fixed_point: metric_number(structure.get("c_fixed_point")),
        c_lipschitz: metric_number(structure.get("c_lipschitz")),
        clinical_norm: metric_number(structure.get("clinical_norm")),
        regulatory_norm: metric_number(structure.get("regulatory_norm")),
        blocks,
        map10d,
        operator: structure
            .get("operator")
            .and_then(|v| v.get("value"))
            .and_then(|v| v.as_str())
            .map(String::from),
        anchor_source: dom
            .get("anchor_source")
            .and_then(|v| v.get("value"))
            .and_then(|v| v.as_str())
            .map(String::from),
        state_source: dom
            .get("anchor_source")
            .and_then(|v| v.get("state_source"))
            .and_then(|v| v.as_str())
            .map(String::from),
        parquet_path: dom
            .get("parquet")
            .and_then(|v| v.get("last_file"))
            .and_then(|v| v.as_str())
            .map(String::from),
        contracts_ok: dom
            .get("contracts")
            .and_then(|v| v.get("ok"))
            .and_then(|v| v.as_bool()),
        reason: root
            .get("last_error")
            .and_then(|v| v.as_str())
            .map(String::from)
            .or_else(|| dom.get("reason").and_then(|v| v.as_str()).map(String::from)),
    })
}

/// Read the mesh state: `mesh_cycles` first, `metrics.json` as the documented
/// fallback. Errors name every path tried — the caller turns them into an
/// explicit `degraded` reason (never an invented cycle).
pub fn read_mesh_state(state_path: &Path) -> Result<MeshCycleState, String> {
    let db_path = mesh_db_path(state_path);
    let metrics_path = if state_path.is_dir() {
        state_path.join("metrics.json")
    } else {
        mesh_metrics_path(state_path)
    };
    let mut errors: Vec<String> = Vec::new();
    if db_path.is_file() {
        match read_mesh_state_from_db(&db_path) {
            Ok(state) => return Ok(state),
            Err(e) => errors.push(e),
        }
    } else {
        errors.push(format!("{} não existe", db_path.display()));
    }
    if metrics_path.is_file() {
        match read_mesh_state_from_metrics(&metrics_path) {
            Ok(state) => return Ok(state),
            Err(e) => errors.push(e),
        }
    } else {
        errors.push(format!("{} não existe", metrics_path.display()));
    }
    Err(errors.join("; "))
}

// ---------------------------------------------------------------------------
// Malha 464D: vector, deterministic expansion and 464→N projection
// ---------------------------------------------------------------------------

/// SplitMix64 — self-contained deterministic bit source (no `rand` version
/// skew between hosts).
pub fn splitmix64(state: u64) -> u64 {
    let mut z = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn mesh_basis_sign(block_idx: usize, dim_idx: usize) -> f64 {
    let h = splitmix64(
        MESH_EXPANSION_SEED ^ ((block_idx as u64) << 40) ^ ((dim_idx as u64) << 8),
    );
    if h & 1 == 0 {
        -1.0
    } else {
        1.0
    }
}

/// Deterministic representative of the 464D vector compatible with the 15
/// published block L2 norms (`mesh_cycles.blocks_json`).
///
/// Each block is filled with a fixed ±1 basis scaled to the published norm, so
/// **the L2 norm of every block and of the whole vector is preserved exactly**
/// (`‖block‖ = norm_b`, `‖v‖ = √Σnorm_b²`), which the caller verifies against
/// `norm_s`/`clinical_norm`/`regulatory_norm`. It is a representative of the
/// published measurements — *not* the mesh's internal `z_464`, and it is
/// labelled as such in every sink (`is_mesh_internal_z=false`).
pub fn mesh_expand_block_norms(blocks: &BTreeMap<String, f64>) -> Result<Vec<f64>, String> {
    let missing: Vec<&str> = MESH_BLOCKS
        .iter()
        .filter(|s| !blocks.contains_key(s.name))
        .map(|s| s.name)
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "blocks_json sem {} de {} blocos: faltam {}",
            missing.len(),
            MESH_BLOCKS.len(),
            missing.join(", ")
        ));
    }
    let mut v = vec![0.0f64; MESH_VECTOR_DIM];
    for (bi, spec) in MESH_BLOCKS.iter().enumerate() {
        let norm = blocks[spec.name];
        if !norm.is_finite() || norm < 0.0 {
            return Err(format!(
                "norma do bloco {} inválida: {norm}",
                spec.name
            ));
        }
        let amp = norm / (spec.dim as f64).sqrt();
        for i in 0..spec.dim {
            v[spec.offset + i] = amp * mesh_basis_sign(bi, i);
        }
    }
    Ok(v)
}

/// Per-block L2 norms of a 464D vector (same order as [`MESH_BLOCKS`]).
pub fn mesh_block_norms(v: &[f64]) -> BTreeMap<&'static str, f64> {
    let mut out = BTreeMap::new();
    for spec in MESH_BLOCKS.iter() {
        if spec.offset + spec.dim > v.len() {
            continue;
        }
        let seg = &v[spec.offset..spec.offset + spec.dim];
        out.insert(spec.name, seg.iter().map(|x| x * x).sum::<f64>().sqrt());
    }
    out
}

/// A 464D vector plus exactly where it came from.
#[derive(Debug, Clone)]
pub struct MeshVector464 {
    pub values: Vec<f64>,
    /// `mesh_published_z_464` | `mesh_cycles_block_norm_expansion`.
    pub source: String,
    /// `true` only when the artefact is the mesh's own composed `z_t`.
    pub is_internal_z: bool,
    pub artifact: Option<PathBuf>,
    pub artifact_cycle: Option<u64>,
    /// Honest caveat when the vector had to be derived.
    pub note: Option<String>,
}

/// Read a published 464D vector artefact. Accepted shapes:
/// `{"cycle": N, "vector": [464 f64]}` (or `z`/`values` instead of `vector`),
/// or a bare `[464 f64]` array.
pub fn mesh_read_published_vector(path: &Path) -> Result<(Vec<f64>, Option<u64>), String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("artefato z_464 ilegível ({}): {e}", path.display()))?;
    let root: Value =
        serde_json::from_str(&raw).map_err(|e| format!("artefato z_464 inválido: {e}"))?;
    let (arr, cycle) = match &root {
        Value::Array(a) => (a.clone(), None),
        Value::Object(o) => {
            let cycle = o.get("cycle").and_then(|v| v.as_u64());
            let arr = o
                .get("vector")
                .or_else(|| o.get("z"))
                .or_else(|| o.get("values"))
                .and_then(|v| v.as_array())
                .cloned()
                .ok_or_else(|| {
                    "artefato z_464 sem 'vector'/'z'/'values' (array de 464)".to_string()
                })?;
            (arr, cycle)
        }
        _ => return Err("artefato z_464 não é objeto nem array".to_string()),
    };
    let mut values = Vec::with_capacity(arr.len());
    for (i, v) in arr.iter().enumerate() {
        let x = v
            .as_f64()
            .ok_or_else(|| format!("artefato z_464: índice {i} não é número"))?;
        if !x.is_finite() {
            return Err(format!("artefato z_464: índice {i} não é finito"));
        }
        values.push(x);
    }
    if values.len() != MESH_VECTOR_DIM {
        return Err(format!(
            "artefato z_464 com {} dimensões (esperado {MESH_VECTOR_DIM})",
            values.len()
        ));
    }
    Ok((values, cycle))
}

/// Deterministic orthonormal-row projector `R^in → R^out`.
///
/// Rows are a Gaussian matrix from a fixed seed, orthonormalised by two
/// Gram–Schmidt passes. Same seed + same dimensions ⇒ bit-identical matrix on
/// every host and run (`matrix_sha256` is published so it can be audited).
#[derive(Debug, Clone)]
pub struct MeshProjector {
    pub in_dim: usize,
    pub out_dim: usize,
    pub seed: u64,
    pub method: &'static str,
    rows: Vec<Vec<f64>>,
    pub orthogonality_error: f64,
}

impl MeshProjector {
    /// Build the projector for `out_dim` output dimensions.
    pub fn new(in_dim: usize, out_dim: usize, seed: u64) -> Result<Self, String> {
        if in_dim == 0 || out_dim == 0 || out_dim > in_dim {
            return Err(format!(
                "projeção inválida: {in_dim} → {out_dim} (exige 0 < out ≤ in)"
            ));
        }
        let mut state = seed ^ ((in_dim as u64) << 32) ^ (out_dim as u64);
        let gaussian = |state: &mut u64| -> f64 {
            *state = splitmix64(*state);
            let u1 = (((*state) >> 11) as f64 / ((1u64 << 53) as f64)).max(1e-12);
            *state = splitmix64(*state);
            let u2 = ((*state) >> 11) as f64 / ((1u64 << 53) as f64);
            (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
        };
        let mut rows: Vec<Vec<f64>> = Vec::with_capacity(out_dim);
        for _ in 0..out_dim {
            let mut v: Vec<f64> = (0..in_dim).map(|_| gaussian(&mut state)).collect();
            for _pass in 0..2 {
                for prev in rows.iter() {
                    let dot: f64 = v.iter().zip(prev.iter()).map(|(a, b)| a * b).sum();
                    for (vi, pi) in v.iter_mut().zip(prev.iter()) {
                        *vi -= dot * pi;
                    }
                }
            }
            let norm = v.iter().map(|x| x * x).sum::<f64>().sqrt();
            if !(norm.is_finite() && norm > 1e-9) {
                return Err(format!("linha {out_dim} degenerada na projeção ({norm})"));
            }
            for x in v.iter_mut() {
                *x /= norm;
            }
            rows.push(v);
        }
        // Orthogonality audit: worst |<r_i,r_j>| off-diagonal and |‖r_i‖−1|.
        let mut err: f64 = 0.0;
        for i in 0..out_dim {
            let n = rows[i].iter().map(|x| x * x).sum::<f64>().sqrt();
            err = err.max((n - 1.0).abs());
            for j in 0..i {
                let dot: f64 = rows[i].iter().zip(rows[j].iter()).map(|(a, b)| a * b).sum();
                err = err.max(dot.abs());
            }
        }
        Ok(Self {
            in_dim,
            out_dim,
            seed,
            method: "deterministic_gaussian_gram_schmidt_v1",
            rows,
            orthogonality_error: err,
        })
    }

    /// `y = R·x` (row i of `R` dotted with `x`).
    pub fn project(&self, v: &[f64]) -> Result<Vec<f64>, String> {
        if v.len() != self.in_dim {
            return Err(format!(
                "projeção: vetor com {} dimensões (esperado {})",
                v.len(),
                self.in_dim
            ));
        }
        let mut out = Vec::with_capacity(self.out_dim);
        for row in self.rows.iter() {
            out.push(row.iter().zip(v.iter()).map(|(a, b)| a * b).sum::<f64>());
        }
        Ok(out)
    }

    /// SHA-256 of the projection matrix (determinism proof in the metadata).
    pub fn matrix_sha256(&self) -> String {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        h.update(b"omnimind-mesh-projection/v1\0");
        h.update((self.in_dim as u64).to_le_bytes());
        h.update((self.out_dim as u64).to_le_bytes());
        h.update(self.seed.to_le_bytes());
        for row in self.rows.iter() {
            for x in row.iter() {
                h.update(x.to_le_bytes());
            }
        }
        h.finalize().iter().map(|b| format!("{b:02x}")).collect()
    }
}

/// Process-wide cache keyed by output dimension (the matrix costs ~60M flops;
/// building it once keeps the 1 Hz tick cheap).
pub fn mesh_projector(out_dim: usize) -> Result<MeshProjector, String> {
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<BTreeMap<usize, MeshProjector>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(BTreeMap::new()));
    let mut guard = cache
        .lock()
        .map_err(|_| "cache do projetor 464D envenenado".to_string())?;
    if let Some(p) = guard.get(&out_dim) {
        return Ok(p.clone());
    }
    let p = MeshProjector::new(MESH_VECTOR_DIM, out_dim, MESH_PROJECTION_SEED)?;
    guard.insert(out_dim, p.clone());
    Ok(p)
}

/// One-shot helper (tests/diagnostics): project `v` to `out_dim`.
pub fn mesh_project_vector(v: &[f64], out_dim: usize) -> Result<Vec<f64>, String> {
    mesh_projector(out_dim)?.project(v)
}

/// SHA-256 of the full 464D vector: `"omnimind-mesh-464d/vector/v1\0"` + f64 LE
/// bytes. Identifies the vector independently of the cycle.
pub fn mesh_vector_sha256(v: &[f64]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(b"omnimind-mesh-464d/vector/v1\0");
    for x in v {
        h.update(x.to_le_bytes());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// SHA-256 binding cycle + full vector:
/// `"omnimind-mesh-464d/payload/v1\0"` + cycle (u64 LE) + f64 LE bytes.
pub fn mesh_payload_sha256(cycle: u64, v: &[f64]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(b"omnimind-mesh-464d/payload/v1\0");
    h.update(cycle.to_le_bytes());
    for x in v {
        h.update(x.to_le_bytes());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// SHA-256 of the projected embedding as stored (f32 LE) — the byte identity of
/// the module vector that reaches `OMNIHOT1`.
pub fn mesh_embedding_sha256(projected: &[f32]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(b"omnimind-mesh-464d/embedding/v1\0");
    for x in projected {
        h.update(x.to_le_bytes());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

// ---------------------------------------------------------------------------
// Tick outcome
// ---------------------------------------------------------------------------

/// Result of one service tick (one workspace cycle).
#[derive(Debug, Clone, Default)]
pub struct TickOutcome {
    pub cycle: u64,
    pub duration_s: f64,
    pub ok: bool,
    pub error: Option<String>,
    pub status: String,
    pub modules: usize,
    pub module_names: Vec<String>,
    pub history_size: usize,
    pub phi_nats: Option<f64>,
    pub phi_normalized: Option<f64>,
    pub phi_status: String,
    pub phi_reason: Option<String>,
    /// `saturated` (15-nat envelope) — set when the estimator reached
    /// `ceiling_nats - epsilon`; distinct from the anti-overflow `ceiling_hit`.
    pub phi_saturated: Option<bool>,
    /// `ceiling_hit` derived from `phi_nats` vs the 15-nat scale (never false
    /// when the value is at the ceiling).
    pub phi_ceiling_hit: Option<bool>,
    /// Stable machine identity published in this cycle's snapshot.
    pub machine_id: Option<String>,
    pub machine_id_source: String,
    pub psi: f64,
    pub sigma: f64,
    pub frame_bytes: usize,
    pub frame_sha256: Option<String>,
    pub frame_cycle: Option<u64>,
    pub frame_modules: Option<usize>,
    pub frame_verified: bool,
    pub sources: Value,
    pub degraded_reasons: Vec<String>,
    pub cross: Value,
    pub modules_json: Value,
    /// `domain.dodecatiad` — cycle/houses_count/origin/Φ/Ψ/σ of the ingested
    /// federation snapshot (degraded with reason when the source is absent).
    pub dodecatiad: Value,
    /// `domain.mesh_464d` — cycle/dim/sha256/projection of the ingested mesh
    /// 464D state (degraded with reason when the mesh state is absent).
    pub mesh_464d: Value,
}

// ---------------------------------------------------------------------------
// DB schema
// ---------------------------------------------------------------------------

fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS service_runs (
            run_id     TEXT PRIMARY KEY,
            started_at REAL NOT NULL,
            ended_at   REAL,
            status     TEXT NOT NULL,
            build      TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS service_metrics (
            ts         REAL NOT NULL,
            cycle      INTEGER NOT NULL,
            key        TEXT NOT NULL,
            value      REAL,
            text_value TEXT,
            dodecatiad_cycle  INTEGER,
            dodecatiad_houses INTEGER,
            dodecatiad_status TEXT,
            mesh_cycle     INTEGER,
            mesh_dim       INTEGER,
            mesh_sha256    TEXT,
            mesh_status    TEXT
        );
        CREATE INDEX IF NOT EXISTS idx_service_metrics_ts ON service_metrics(ts);
        CREATE INDEX IF NOT EXISTS idx_service_metrics_cycle ON service_metrics(cycle);
        CREATE TABLE IF NOT EXISTS workspace_snapshots (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            run_id        TEXT NOT NULL,
            cycle         INTEGER NOT NULL,
            ts            REAL NOT NULL,
            duration_s    REAL NOT NULL,
            status        TEXT NOT NULL,
            ok            INTEGER NOT NULL,
            modules       INTEGER NOT NULL,
            history_size  INTEGER NOT NULL,
            phi_nats      REAL,
            phi_normalized REAL,
            phi_status    TEXT,
            psi           REAL,
            sigma         REAL,
            frame_bytes   INTEGER,
            frame_sha256  TEXT,
            frame_cycle   INTEGER,
            frame_modules INTEGER,
            frame_verified INTEGER NOT NULL,
            frame_path    TEXT NOT NULL,
            modules_json  TEXT NOT NULL,
            sources_json  TEXT NOT NULL,
            cross_json    TEXT NOT NULL,
            degraded_json TEXT NOT NULL,
            dodecatiad_json TEXT,
            mesh_json     TEXT,
            mesh_sha256   TEXT,
            machine_id    TEXT,
            UNIQUE(run_id, cycle)
        );
        CREATE INDEX IF NOT EXISTS idx_workspace_snapshots_ts ON workspace_snapshots(ts);
        "#,
    )?;
    // Forward migrations for DBs created by earlier builds (the columns above
    // only exist in fresh schemas).
    ensure_column(conn, "service_metrics", "dodecatiad_cycle", "INTEGER")?;
    ensure_column(conn, "service_metrics", "dodecatiad_houses", "INTEGER")?;
    ensure_column(conn, "service_metrics", "dodecatiad_status", "TEXT")?;
    ensure_column(conn, "workspace_snapshots", "dodecatiad_json", "TEXT")?;
    ensure_column(conn, "workspace_snapshots", "machine_id", "TEXT")?;
    ensure_column(conn, "service_metrics", "mesh_cycle", "INTEGER")?;
    ensure_column(conn, "service_metrics", "mesh_dim", "INTEGER")?;
    ensure_column(conn, "service_metrics", "mesh_sha256", "TEXT")?;
    ensure_column(conn, "service_metrics", "mesh_status", "TEXT")?;
    ensure_column(conn, "workspace_snapshots", "mesh_json", "TEXT")?;
    ensure_column(conn, "workspace_snapshots", "mesh_sha256", "TEXT")?;
    Ok(())
}

/// `PRAGMA table_info` existence probe; `ALTER TABLE ... ADD COLUMN` when the
/// column is missing (idempotent migration).
fn column_exists(conn: &Connection, table: &str, column: &str) -> rusqlite::Result<bool> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let name: String = row.get(1)?;
        if name == column {
            return Ok(true);
        }
    }
    Ok(false)
}

fn ensure_column(conn: &Connection, table: &str, column: &str, decl: &str) -> rusqlite::Result<()> {
    if !column_exists(conn, table, column)? {
        conn.execute(&format!("ALTER TABLE {table} ADD COLUMN {column} {decl}"), [])?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Service
// ---------------------------------------------------------------------------

/// The workspace runtime service.
pub struct WorkspaceService {
    pub cfg: ServiceConfig,
    pub ws: SharedWorkspace,
    pub run_id: String,
    pub started_at: f64,
    pub build: String,
    pub ticks_total: u64,
    pub ticks_ok: u64,
    pub ticks_failed: u64,
    pub last_error: Option<String>,
    pub last: Option<TickOutcome>,
    pub status: String,
    /// Stable identity of the machine this run serves (DMI-based, never the
    /// container hostname).
    pub machine: MachineIdentity,
    conn: Connection,
    sampler: HostSampler,
    /// Cached 464→`embedding_dim` projector (built once, deterministic).
    mesh_proj: Option<MeshProjector>,
}

impl WorkspaceService {
    /// Create dirs, open `state.sqlite` (WAL), build the real
    /// [`SharedWorkspace`], register the run row and persist `service.json`.
    pub fn start(cfg: ServiceConfig) -> ServiceResult<Self> {
        fs::create_dir_all(&cfg.state_dir)?;
        fs::create_dir_all(cfg.workspace_dir())?;
        let db_path = cfg.db_path();
        let conn = Connection::open(&db_path)?;
        init_schema(&conn)?;

        let build = build_id();
        let started_at = now_epoch();
        let run_id = uuid::Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO service_runs (run_id, started_at, ended_at, status, build)
             VALUES (?1, ?2, NULL, 'running', ?3)",
            params![run_id, started_at, build],
        )?;

        let mut wc = WorkspaceConfig::default();
        wc.embedding_dim = cfg.embedding_dim;
        wc.workspace_dir = cfg.workspace_dir();
        wc.producer_id = cfg.producer_id.clone();
        // Re-anchor every workspace_dir-derived path (the default struct
        // computed them against `data/consciousness/workspace`).
        wc.phi_cache_file = wc.workspace_dir.join("phi_cache.json");
        wc.phi_cache_sqlite = wc.workspace_dir.join("phi_cache_runtime.sqlite");
        wc.phi_cache_audit = wc.workspace_dir.join("phi_cache_audit.jsonl");
        wc.experiments_dir = cfg.state_dir.join("experiments");
        // OMNIHOT1 mailbox: exactly the contract path/offset/region.
        wc.hot_memory_channel_path = cfg.shm_path.clone();
        wc.hot_memory_offset = cfg.shm_offset;
        wc.hot_memory_max_bytes = cfg.shm_max_bytes;
        wc.hot_memory_mirror_enabled = true;
        wc.proc_organs_root = cfg.proc_organs_root.clone();
        wc.hf_data_root = cfg.hf_data_root.clone();
        wc.set_monitor_dir(cfg.monitor_dir.clone());
        wc.set_runtime_config_dir(cfg.runtime_config_dir.clone());

        let ws = SharedWorkspace::new(wc);

        let machine = local_machine_identity();
        let svc = Self {
            cfg,
            ws,
            run_id,
            started_at,
            build,
            ticks_total: 0,
            ticks_ok: 0,
            ticks_failed: 0,
            last_error: None,
            last: None,
            status: "degraded".to_string(),
            machine,
            conn,
            sampler: HostSampler::default(),
            mesh_proj: None,
        };

        // Persist the run configuration (read back by `--status`).
        let svc_json = json!({
            "service": SERVICE_NAME,
            "run_id": svc.run_id,
            "build": svc.build,
            "state_dir": svc.cfg.state_dir.display().to_string(),
            "db_path": svc.cfg.db_path().display().to_string(),
            "workspace_dir": svc.cfg.workspace_dir().display().to_string(),
            "shm_path": svc.cfg.shm_path.display().to_string(),
            "shm_offset": svc.cfg.shm_offset,
            "shm_max_bytes": svc.cfg.shm_max_bytes,
            "embedding_dim": svc.cfg.embedding_dim,
            "producer_id": svc.cfg.producer_id,
            "dodecatiad_live_path": svc.cfg.dodecatiad_live_path.display().to_string(),
            "mesh_state_path": svc.cfg.mesh_state_path.display().to_string(),
            "machine_id": svc.machine.id,
            "machine_id_source": svc.machine.source,
            "machine_id_basis": svc.machine.basis,
            "container_hostname": svc.machine.container_hostname,
        });
        atomic_write(
            &svc.cfg.service_json_path(),
            serde_json::to_string_pretty(&svc_json)?.as_bytes(),
        )?;

        // Initial metrics so a supervisor can read readiness before tick 1.
        let initial = svc.metrics_json();
        svc.write_metrics_value(&initial)?;
        Ok(svc)
    }

    /// Execute one full tick. Never panics: failures are reported in the
    /// returned [`TickOutcome`] and persisted as `ok=0` rows.
    pub fn tick(&mut self) -> TickOutcome {
        let t0 = Instant::now();
        let mut out = TickOutcome {
            status: "degraded".to_string(),
            phi_status: "absent".to_string(),
            ..Default::default()
        };
        let mut reasons: Vec<String> = Vec::new();

        let inner = self.tick_inner(&mut out, &mut reasons);
        out.duration_s = t0.elapsed().as_secs_f64();
        out.degraded_reasons = reasons.clone();
        match inner {
            Ok(()) => {
                out.ok = true;
                self.ticks_ok += 1;
            }
            Err(e) => {
                out.ok = false;
                out.error = Some(e.to_string());
                self.last_error = Some(e.to_string());
                self.ticks_failed += 1;
                reasons.push(format!("tick_failed: {e}"));
                out.degraded_reasons = reasons.clone();
            }
        }
        out.status = if out.ok && reasons.is_empty() {
            "operational".to_string()
        } else {
            "degraded".to_string()
        };
        self.ticks_total += 1;
        self.status = out.status.clone();

        if let Err(e) = self.persist(&out) {
            // The cycle computation succeeded but its persistence did not:
            // count it as a failure so `cycles_ok + cycles_failed == cycles_total`
            // stays true and the supervisor sees the degraded state.
            self.last_error = Some(format!("persist: {e}"));
            if out.ok {
                self.ticks_ok = self.ticks_ok.saturating_sub(1);
                self.ticks_failed += 1;
            }
            out.ok = false;
            out.error = Some(format!("persist: {e}"));
            out.status = "degraded".to_string();
        }
        self.last = Some(out.clone());

        let metrics = self.metrics_json();
        if let Err(e) = self.write_metrics_value(&metrics) {
            self.last_error = Some(format!("metrics: {e}"));
        }
        out
    }

    fn tick_inner(&mut self, out: &mut TickOutcome, reasons: &mut Vec<String>) -> ServiceResult<()> {
        // 1) Advance the workspace cycle (also republishes the mirror).
        self.ws.advance_cycle();
        let cycle = self.ws.cycle_count.load(Ordering::Relaxed);

        // 2) Real upstream sources. Each one is probed for real; absence is
        //    recorded with its reason and forces `degraded`.
        let mut sources = Map::new();

        let organs = self
            .ws
            .ingest_kernel_proc_organs(Some(&self.cfg.proc_organs_root), true, None);
        let organs_available = organs.get("available").and_then(|v| v.as_bool()).unwrap_or(false);
        let organs_written = organs
            .get("modules_written")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0);
        let vm_proc_ok = std::path::Path::new("/proc").is_dir();
        let process_count = if vm_proc_ok {
            std::fs::read_dir("/proc")
                .map(|rd| {
                    rd.filter_map(|e| e.ok())
                        .filter(|e| {
                            e.file_name()
                                .to_string_lossy()
                                .chars()
                                .all(|c| c.is_ascii_digit())
                        })
                        .count()
                })
                .unwrap_or(0)
        } else {
            0
        };
        if !organs_available && !vm_proc_ok {
            reasons.push(format!(
                "sem /proc nativo e sem kernel_proc_organs em {}",
                self.cfg.proc_organs_root.display()
            ));
        }
        sources.insert(
            "kernel_proc_organs".into(),
            json!({
                "available": organs_available,
                "modules_written": organs_written,
                "root": self.cfg.proc_organs_root.display().to_string(),
                "mode": if organs_available { "kernel_proc" } else { "vm_native_proc" },
                "vm_proc_root": "/proc",
                "vm_proc_available": vm_proc_ok,
                "process_count": process_count,
                "function": "process_visibility",
            }),
        );

        let cosmic = self.ws.ingest_cosmic_runtime_signal(true, 3_600.0, 0.0);
        let cosmic_written = cosmic.get("written").and_then(|v| v.as_bool()).unwrap_or(false);
        // Fonte opcional: ausência não degrada o runtime da VM.
        sources.insert(
            "cosmic_runtime_signal".into(),
            json!({
                "written": cosmic_written,
                "status": cosmic.get("status").cloned().unwrap_or(Value::Null),
                "dir": self.cfg.runtime_config_dir.display().to_string(),
            }),
        );

        let lateral = self.ws.ingest_lateral_organs_feedback(true, 0.0);
        let lateral_modules = lateral
            .get("modules_written")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let organs_status = lateral
            .get("organs_status")
            .cloned()
            .unwrap_or(json!({}));
        // Fonte opcional: ausência não degrada o runtime da VM.
        sources.insert(
            "lateral_organs".into(),
            json!({
                "modules_written": lateral_modules.len(),
                "organs_status": organs_status,
                "monitor_dir": self.cfg.monitor_dir.display().to_string(),
            }),
        );

        let sinks = lateral
            .get("critical_sinks_digest")
            .cloned()
            .unwrap_or(json!({}));
        let sink_modules = sinks
            .get("latent_modules")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0);
        // Fonte opcional: ausência não degrada o runtime da VM.
        sources.insert(
            "critical_sinks".into(),
            json!({
                "modules_written": sink_modules,
                "schema": sinks.get("schema").cloned().unwrap_or(Value::Null),
                "classifications": sinks.get("classifications").cloned().unwrap_or(json!({})),
            }),
        );

        let hf_files = self.ws.hf_feeder.discovered_files().len();
        // Fonte opcional: ausência não degrada o runtime da VM.
        sources.insert(
            "hf_parquet".into(),
            json!({
                "available": hf_files > 0,
                "files": hf_files,
                "root": self.cfg.hf_data_root.display().to_string(),
                "status": if hf_files > 0 { "real" } else { "absent" },
            }),
        );

        // 3) Host telemetry — a real, always-present signal of the environment
        //    the workspace serves. Labelled with its /proc provenance.
        let sample = self.sampler.sample();
        let (host_features, host_meta) = HostSampler::features(&sample);
        self.ws.write_module_state(
            "host_signal",
            &host_features,
            Some(host_meta),
            Some("host_telemetry"),
            None,
            None,
        );
        sources.insert(
            "host_telemetry".into(),
            json!({
                "status": "real",
                "source": ["/proc/stat", "/proc/loadavg", "/proc/meminfo", "/proc/uptime"],
                "cpu_util": fin_opt(sample.cpu_util),
                "unavailable": serde_json::to_value(&sample.unavailable).unwrap_or(json!({})),
            }),
        );

        // 3b) Dodecatíade federation snapshot: publish each of the 12 houses as
        //     a live module `dodeca.<house>` with machine/cycle/writer/
        //     provenance metadata + Φ/Ψ/σ when present. Absence is `degraded`
        //     with the explicit reason; no house is ever invented.
        let dodecatiad = self.ingest_dodecatiad_live(&mut sources, reasons);
        out.machine_id = dodecatiad["origin"]["machine_id"]
            .as_str()
            .map(|s| s.to_string());
        out.machine_id_source = dodecatiad["origin"]["machine_id_source"]
            .as_str()
            .unwrap_or("unavailable")
            .to_string();
        // The 13th axis (Sinthoma) rides along into the mesh module metadata.
        let sinthoma = dodecatiad["sinthoma"].clone();
        out.dodecatiad = dodecatiad;

        // 3c) Malha 464D (omnimind-mesh): publish the live `mesh.464d` module
        //     with the deterministic 464→embedding_dim projection + sha256 of
        //     the full vector and the cycle. Absent mesh ⇒ degraded + reason,
        //     never an invented vector.
        out.mesh_464d = self.ingest_mesh_464(&mut sources, reasons, &sinthoma);
        self.ingest_kernel_freud10d(&mut sources);

        // 4) Workspace triad (Φ/Ψ/σ) from the real integration state.
        let step_id = format!("workspace-cycle-{cycle}");
        let triad = self.ws.calculate_consciousness_triad(
            &step_id,
            None,
            None,
            None,
            None,
            Some(&step_id),
            None,
            None,
            Some(cycle),
        );
        let phi_measurement = self.ws.calculate_phi_measurement();
        let phi_json = serde_json::to_value(&phi_measurement).unwrap_or(Value::Null);
        let phi_norm = self.ws.compute_phi_from_integrations().normalized;

        // 5) `workspace_state` module: the workspace's own computed triad,
        //    written as a first-class module so cross-prediction and the
        //    OMNIHOT1 frame carry it.
        let modules_n = self.ws.embeddings.lock().len() as f64;
        let history_n = self.ws.history.lock().len() as f64;
        let hot_stats = self.ws.hot_memory.stats();
        let frame_ref = hot_stats.last_publish_ts;
        let mut ws_meta: HashMap<String, Value> = HashMap::new();
        ws_meta.insert("source".into(), json!("workspace.triad"));
        ws_meta.insert("phi_status".into(), phi_json["status"].clone());
        ws_meta.insert("phi_reason".into(), phi_json["status_reason"].clone());
        ws_meta.insert("phi_window".into(), json!("estado até a escrita anterior"));
        ws_meta.insert("frame_publish_ts".into(), fin(frame_ref));
        ws_meta.insert("status".into(), json!("real"));
        let ws_features = vec![
            feat(phi_norm),
            feat(triad.psi),
            feat(triad.sigma),
            feat((modules_n / 16.0).min(1.0)),
            feat((history_n / 1000.0).min(1.0)),
        ];
        self.ws.write_module_state(
            "workspace_state",
            &ws_features,
            Some(ws_meta),
            Some(SERVICE_NAME),
            None,
            None,
        );

        // 6) Cross-prediction over the two real series (zero-filled until the
        //    window has enough states — `compute_cross_prediction` refuses
        //    silently below that, so nothing is fabricated).
        let cross = self.ws.compute_cross_prediction("host_signal", "workspace_state", 128);
        let cross_json = cross.to_dict();

        // 7) Re-measure Φ now that the causal edge exists.
        let final_phi = self.ws.calculate_phi_measurement();
        let final_phi_json = serde_json::to_value(&final_phi).unwrap_or(Value::Null);
        out.phi_nats = sql_opt(Some(final_phi.value));
        out.phi_normalized = sql_opt(final_phi.value.is_finite().then(|| {
            // Same normalisation the workspace applies to native nats.
            crate::types::PhiValue::from_nats(final_phi.value, "workspace_service").normalized
        }));
        out.phi_status = final_phi_json["status"]
            .as_str()
            .unwrap_or("absent")
            .to_string();
        out.phi_ceiling_hit = if out.phi_status == "measured" {
            // `ceiling_hit` (anti-overflow) and `saturated` (15-nat envelope)
            // are distinct: 14.999+ is saturated, not a clamp hit.
            Some(final_phi.is_saturated())
        } else {
            None
        };
        out.phi_reason = final_phi_json["status_reason"]
            .as_str()
            .map(|s| s.to_string());
        out.phi_saturated = Some(final_phi.is_saturated());
        out.psi = triad.psi;
        out.sigma = triad.sigma;

        // 8) Forced OMNIHOT1 publish + independent verification through
        //    `omnimind_shm::read_omnihot1_file` (the same reader the VM uses).
        let published = self.ws.publish_hot_memory_mirror(true);
        if published {
            let read = omnimind_shm::read_omnihot1_file(
                &self.cfg.shm_path,
                self.cfg.shm_offset as usize,
                self.cfg.shm_max_bytes,
            );
            match read {
                Ok(snap) => {
                    out.frame_verified = true;
                    out.frame_sha256 = Some(snap.payload_sha256.clone());
                    out.frame_cycle = snap.header.cycle;
                    out.frame_modules = snap.header.module_count;
                    let expected = self.ws.embeddings.lock().len();
                    if snap.header.cycle != Some(cycle) {
                        return Err(format!(
                            "frame cycle {:?} != ciclo {cycle}",
                            snap.header.cycle
                        )
                        .into());
                    }
                    if snap.header.module_count.unwrap_or(0) != expected {
                        return Err(format!(
                            "frame module_count {:?} != {expected} módulos do workspace",
                            snap.header.module_count
                        )
                        .into());
                    }
                    if snap.payload_json["cycle"].as_u64() != Some(cycle) {
                        return Err("payload OMNIHOT1 sem o ciclo corrente".into());
                    }
                }
                Err(e) => {
                    out.frame_verified = false;
                    return Err(format!("OMNIHOT1 ilegível por read_omnihot1_file: {e}").into());
                }
            }
            out.frame_bytes = frame_len_from_file(&self.cfg.shm_path, self.cfg.shm_offset)
                .unwrap_or(0);
        } else {
            out.frame_verified = false;
            return Err("publish_hot_memory_mirror retornou false".into());
        }

        // Snapshot of what this cycle really contains.
        out.cycle = cycle;
        out.modules = self.ws.embeddings.lock().len();
        out.module_names = self.ws.get_all_modules();
        out.history_size = self.ws.history.lock().len();
        let mut modules_json = Map::new();
        {
            let emb = self.ws.embeddings.lock();
            let meta = self.ws.metadata.lock();
            for (name, vec) in emb.iter() {
                let norm = vec.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>().sqrt();
                modules_json.insert(
                    name.clone(),
                    json!({
                        "dim": vec.len(),
                        "l2_norm": fin(norm),
                        "producer": meta
                            .get(name)
                            .and_then(|m| m.get("producer").cloned())
                            .unwrap_or(Value::Null),
                    }),
                );
            }
        }
        out.modules_json = Value::Object(modules_json);
        out.cross = cross_json;
        out.sources = Value::Object(sources);
        if out.frame_verified && reasons.is_empty() {
            out.status = "operational".to_string();
        }
        Ok(())
    }

    /// Read the federation snapshot and publish each canonical house as a real
    /// workspace module. Returns the `domain.dodecatiad` document.
    ///
    /// Honesty: a missing/unreadable source yields `status="degraded"` with the
    /// exact reason, `houses_count=0`, zero modules written — never a synthetic
    /// house.
    fn ingest_dodecatiad_live(
        &mut self,
        sources: &mut Map<String, Value>,
        reasons: &mut Vec<String>,
    ) -> Value {
        let path = self.cfg.dodecatiad_live_path.clone();
        let env_var = std::env::var(OMNI_DODECATIAD_LIVE_ENV)
            .ok()
            .filter(|v| !v.trim().is_empty());
        let read_at = now_epoch();

        let live = match read_dodecatiad_live(&path, env_var.clone()) {
            Ok(l) => l,
            Err(reason) => {
                reasons.push(format!("dodecatiad_live ausente/ilegível: {reason}"));
                let summary = json!({
                    "status": "degraded",
                    "reason": reason,
                    "cycle": Value::Null,
                    "houses_count": 0,
                    "expected_houses": DODECATIAD_HOUSES.len(),
                    "houses": {},
                    "missing_houses": DODECATIAD_HOUSES.to_vec(),
                    "modules": [],
                    "modules_written": 0,
                    "phi": phi_honesty(
                        None,
                        None,
                        PHI_NATS_SCALE,
                        PHI_FEDERATED_METRIC_ID,
                        PHI_FEDERATED_METRIC_ID,
                        true,
                        "absent",
                        Some("fonte dodecatiad_live indisponível"),
                        "federated_dodecatiad_phi_iit (ausente)",
                    ),
                    "psi": {"value": Value::Null, "status": "absent", "reason": "fonte indisponível"},
                    "sigma": {"value": Value::Null, "status": "absent", "reason": "fonte indisponível"},
                    "omega": Value::Null,
                    "epsilon": Value::Null,
                    "sinthoma": {"house": DODECATIAD_SINTHOMA_HOUSE, "value": Value::Null,
                                 "published": false, "reason": "fonte indisponível"},
                    "federation": Value::Null,
                    "origin": {
                        "path": path.display().to_string(),
                        "format": Value::Null,
                        "sha256": Value::Null,
                        "bytes": Value::Null,
                        "read_ok": false,
                        "read_at": fin(read_at),
                        "env_var": OMNI_DODECATIAD_LIVE_ENV,
                        "env_value": env_var,
                        "machine": Value::Null,
                        "machine_source": "absent_in_document",
                        "machine_id": self.machine.id,
                        "machine_id_source": self.machine.source,
                        "container_hostname": self.machine.container_hostname,
                    },
                });
                sources.insert(
                    "dodecatiad_live".into(),
                    json!({
                        "available": false,
                        "modules_written": 0,
                        "houses_count": 0,
                        "status": "degraded",
                        "reason": summary["reason"],
                        "path": path.display().to_string(),
                        "machine_id": self.machine.id,
                        "machine_id_source": self.machine.source,
                        "phi_metric_id": PHI_FEDERATED_METRIC_ID,
                    }),
                );
                return summary;
            }
        };

        let origin = &live.origin;
        // Machine identity: the federated document's `machine_id` wins; the
        // fallback is a stable hardware identity. The container hostname is
        // never used as the machine id.
        let (machine_id, machine_id_source) = match origin.machine_id.clone() {
            Some(id) => (Some(id), "federated_document".to_string()),
            None => (
                self.machine.id.clone(),
                self.machine.source.clone(),
            ),
        };
        let machine_id_source = machine_id_source.as_str();
        let machine_source = if origin.machine.is_some() {
            "document"
        } else {
            "absent_in_document"
        };
        // Φ of the federation: the producer's own ceiling flag is propagated;
        // a value at/above the ceiling also forces `true` (never a false
        // ceiling on a saturated value).
        let fed_ceiling = live
            .phi_ceiling_nats
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(PHI_NATS_SCALE);
        let fed_derived = live.phi_nats.map(|n| n >= fed_ceiling);
        let fed_saturated = match (fed_derived, live.phi_saturated) {
            (Some(true), _) | (_, Some(true)) => Some(true),
            (Some(false), _) => Some(false),
            _ => None,
        };
        let fed_phi_status = if live.phi_nats.is_some() { "real" } else { "absent" };
        let mut fed_phi = phi_honesty(
            live.phi_nats,
            live.phi_normalized,
            fed_ceiling,
            PHI_FEDERATED_METRIC_ID,
            PHI_FEDERATED_METRIC_ID,
            true,
            fed_phi_status,
            None,
            "federated_dodecatiad_phi_iit (houses.phi_iit_nats)",
        );
        if let Some(obj) = fed_phi.as_object_mut() {
            obj.insert("producer_declared_saturated".into(), json!(live.phi_saturated));
            obj.insert("producer_source".into(), json!(live.phi_source));
            obj.insert(
                "ceiling_consistent".into(),
                json!(match (fed_derived, live.phi_saturated) {
                    (Some(true), Some(false)) => Some(false),
                    (_, None) => None,
                    _ => Some(true),
                }),
            );
        }
        let provenance = json!({
            "path": origin.path.display().to_string(),
            "format": origin.format,
            "sha256": origin.sha256,
            "bytes": origin.bytes,
            "timestamp_utc": origin.timestamp_utc,
            "canonical_source": origin.canonical_source,
            "machine": origin.machine,
            "machine_source": machine_source,
            "machine_id": machine_id,
            "machine_id_source": machine_id_source,
            "container_hostname": self.machine.container_hostname,
            "writer_id": origin.writer_id,
            "writers": origin.writers,
            "cycle": live.cycle,
            "env_var": OMNI_DODECATIAD_LIVE_ENV,
            "env_value": origin.env_var,
            "read_at": fin(read_at),
            "reader": "omnimind-workspace-service::ingest_dodecatiad_live",
        });

        let mut published: Vec<String> = Vec::new();
        let mut house_values = Map::new();
        let mut missing: Vec<String> = Vec::new();

        for (idx, house) in DODECATIAD_HOUSES.iter().enumerate() {
            let raw = live.houses.get(*house);
            let value = raw.and_then(|v| v.as_f64());
            let value = match value {
                Some(v) if v.is_finite() => v,
                Some(_) => {
                    missing.push(format!("{house} (valor não finito)"));
                    continue;
                }
                None => {
                    missing.push(format!("{house} (ausente no arquivo)"));
                    continue;
                }
            };

            // Φ is published in nats by the loop; every other house is already
            // normalised. Scale only for the feature vector, keep the raw value
            // in metadata.
            let scale = if *house == "phi" { 15.0 } else { 1.0 };
            let norm = (value / scale).clamp(0.0, 1.0);
            let features: Vec<f32> = vec![
                norm as f32,
                ((live.cycle % 1000) as f64 / 1000.0) as f32,
                live.phi_normalized.unwrap_or(0.0) as f32,
                live.psi.unwrap_or(0.0) as f32,
                live.sigma.unwrap_or(0.0) as f32,
                live.omega.unwrap_or(0.0) as f32,
                ((idx + 1) as f64 / DODECATIAD_HOUSES.len() as f64) as f32,
                1.0,
            ];

            let mut meta: HashMap<String, Value> = HashMap::new();
            meta.insert("source".into(), json!("dodecatiad_live"));
            meta.insert("status".into(), json!("real"));
            meta.insert("house".into(), json!(house));
            meta.insert("house_index".into(), json!(idx));
            meta.insert("value".into(), fin(value));
            meta.insert(
                "value_units".into(),
                json!(if *house == "phi" { "nats" } else { "normalized" }),
            );
            meta.insert("cycle".into(), json!(live.cycle));
            meta.insert("machine".into(), json!(origin.machine));
            meta.insert("machine_source".into(), json!(machine_source));
            meta.insert("machine_id".into(), json!(machine_id));
            meta.insert("machine_id_source".into(), json!(machine_id_source));
            meta.insert("container_hostname".into(), json!(self.machine.container_hostname));
            // `write_module_state` stamps `writer_id` with the workspace
            // producer on the *historical* state; the live metadata map keeps
            // this federation writer_id (and `dodecatiad_writer_id` for a
            // collision-free key).
            meta.insert("writer_id".into(), json!(origin.writer_id));
            meta.insert("dodecatiad_writer_id".into(), json!(origin.writer_id));
            meta.insert("producer".into(), json!(SERVICE_NAME));
            meta.insert("provenance".into(), provenance.clone());
            meta.insert(
                "phi".into(),
                json!({
                    "nats": fin_opt(live.phi_nats),
                    "normalized": fin_opt(live.phi_normalized),
                    "unit": "nats",
                    "metric_id": PHI_FEDERATED_METRIC_ID,
                    "canonical": PHI_FEDERATED_METRIC_ID,
                    "ceiling_nats": fed_ceiling,
                    "ceiling_hit": fed_saturated,
                    "saturated": fed_saturated,
                    "producer_declared_saturated": live.phi_saturated,
                    "status": fed_phi_status,
                }),
            );
            meta.insert(
                "psi".into(),
                json!({
                    "value": fin_opt(live.psi),
                    "unit": "normalized[0,1]",
                    "status": if live.psi.is_some() { "real" } else { "absent" },
                }),
            );
            meta.insert(
                "sigma".into(),
                json!({
                    "value": fin_opt(live.sigma),
                    "unit": "normalized[0,1]",
                    "status": if live.sigma.is_some() { "real" } else { "absent" },
                }),
            );
            meta.insert("phi_nats".into(), fin_opt(live.phi_nats));
            meta.insert("phi_normalized".into(), fin_opt(live.phi_normalized));
            meta.insert("psi_value".into(), fin_opt(live.psi));
            meta.insert("sigma_value".into(), fin_opt(live.sigma));
            meta.insert("sinthoma_value".into(), fin_opt(live.sinthoma));
            meta.insert("feature_spec".into(), json!([
                "house_value_scaled", "federation_cycle_frac", "phi_iit_normalized",
                "psi", "sigma", "omega", "house_index_frac", "presence"
            ]));

            let module = dodecatiad_module_name(house);
            self.ws.write_module_state(
                &module,
                &features,
                Some(meta),
                Some(SERVICE_NAME),
                Some("dodecatiad_live"),
                None,
            );
            published.push(module);
            house_values.insert((*house).to_string(), fin(value));
        }

        if !missing.is_empty() {
            reasons.push(format!(
                "dodecatiad_live: {} de {} casas não publicáveis: {}",
                missing.len(),
                DODECATIAD_HOUSES.len(),
                missing.join(", ")
            ));
        }

        let status = if missing.is_empty() { "real" } else { "degraded" };
        let summary = json!({
            "status": status,
            "reason": if missing.is_empty() {
                Value::Null
            } else {
                json!(format!("casas ausentes: {}", missing.join(", ")))
            },
            "cycle": live.cycle,
            "houses_count": published.len(),
            "expected_houses": DODECATIAD_HOUSES.len(),
            "houses": house_values,
            "missing_houses": missing,
            "modules": published,
            "modules_written": published.len(),
            "machine_id": machine_id,
            "machine_id_source": machine_id_source,
            "phi": fed_phi,
            "phi_precedence": phi_precedence(None, fed_saturated),
            "psi": {
                "value": fin_opt(live.psi),
                "unit": "normalized[0,1]",
                "status": if live.psi.is_some() { "real" } else { "absent" },
            },
            "sigma": {
                "value": fin_opt(live.sigma),
                "unit": "normalized[0,1]",
                "status": if live.sigma.is_some() { "real" } else { "absent" },
            },
            "omega": fin_opt(live.omega),
            "epsilon": fin_opt(live.epsilon),
            "sinthoma": {
                "house": DODECATIAD_SINTHOMA_HOUSE,
                "value": fin_opt(live.sinthoma),
                "published": false,
                "reason": "13ª casa (Sinthoma) — informativa, não é uma das 12 casas",
            },
            "federation": live.federation,
            "origin": {
                "path": origin.path.display().to_string(),
                "format": origin.format,
                "sha256": origin.sha256,
                "bytes": origin.bytes,
                "read_ok": true,
                "read_at": fin(read_at),
                "timestamp_utc": origin.timestamp_utc,
                "canonical_source": origin.canonical_source,
                "machine": origin.machine,
                "machine_source": machine_source,
                "machine_id": machine_id,
                "machine_id_source": machine_id_source,
                "container_hostname": self.machine.container_hostname,
                "writer_id": origin.writer_id,
                "writers": origin.writers,
                "env_var": OMNI_DODECATIAD_LIVE_ENV,
                "env_value": origin.env_var,
            },
            "units": {
                "houses_count": "count",
                "cycle": "count",
                "phi.nats": "nats",
                "phi.normalized": "normalized (log)",
                "phi.ceiling_hit": "bool (nats >= phi.ceiling_nats)",
                "psi.value": "normalized[0,1]",
                "sigma.value": "normalized[0,1]",
            },
        });

        sources.insert(
            "dodecatiad_live".into(),
            json!({
                "available": true,
                "modules_written": published.len(),
                "houses_count": published.len(),
                "status": status,
                "cycle": live.cycle,
                "machine": origin.machine,
                "machine_id": machine_id,
                "machine_id_source": machine_id_source,
                "writer_id": origin.writer_id,
                "sha256": origin.sha256,
                "path": origin.path.display().to_string(),
                "format": origin.format,
                "phi_metric_id": PHI_FEDERATED_METRIC_ID,
                "phi_saturated": fed_saturated,
            }),
        );
        summary
    }

    /// Read the mesh 464D state (`OMNI_MESH_STATE`, default
    /// `$OMNIMIND_RUN_ROOT/mesh/state.sqlite`) and publish it as the live
    /// `mesh.464d` workspace module through a deterministic 464→`embedding_dim`
    /// projection. Returns the `domain.mesh_464d` document.
    ///
    /// Honesty rules:
    /// - the mesh DB/metrics absent or unreadable ⇒ `degraded` with the exact
    ///   reason, **no module**, `published=false` — no vector is invented;
    /// - `z_464` is only used when the mesh publishes it (artefact); otherwise
    ///   the vector is the documented block-norm representative
    ///   (`is_mesh_internal_z=false`, `status=degraded`, reason naming the
    ///   limitation);
    /// - every sink carries `sha256` of the full 464D vector + cycle, so the
    ///   published projection can be audited byte-for-byte.
    fn ingest_kernel_freud10d(&mut self, sources: &mut Map<String, Value>) {
        let mpath = std::env::var_os("OMNI_KERNEL_CORE_METRICS")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                self.cfg
                    .state_dir
                    .parent()
                    .map(|p| p.join("kernel-core").join("metrics.json"))
                    .unwrap_or_else(|| PathBuf::from("kernel-core/metrics.json"))
            });
        let Ok(raw) = fs::read_to_string(&mpath) else {
            return;
        };
        let Ok(doc) = serde_json::from_str::<Value>(&raw) else {
            return;
        };
        let Some(freud_m) = doc
            .pointer("/domain/engines/freud10d/metrics")
            .and_then(|v| v.as_object())
        else {
            return;
        };
        let get_val = |k: &str| -> f32 {
            freud_m
                .get(k)
                .and_then(|o| o.get("value"))
                .and_then(|v| v.as_f64())
                .filter(|v| v.is_finite())
                .unwrap_or(0.0) as f32
        };
        let mut features = vec![0.0f32; self.cfg.embedding_dim.max(16)];
        let keys = [
            "phi",
            "psi",
            "omega",
            "theta",
            "upsilon",
            "xi",
            "zeta",
            "eta",
            "kappa",
            "lambda_",
            "consciousness_omega",
            "tension",
        ];
        for (idx, k) in keys.iter().enumerate() {
            if idx < features.len() {
                features[idx] = get_val(k);
            }
        }
        let l2 = get_val("sketch_8192_l2") as f64;
        let ipr = get_val("sketch_8192_ipr") as f64;
        let abs_max = get_val("sketch_8192_abs_max") as f64;
        let active_scales = get_val("sketch_8192_active_scales") as f64;
        if features.len() >= 16 {
            features[12] = (l2 / 1e7).clamp(0.0, 1.0) as f32;
            features[13] = ipr as f32;
            features[14] = (abs_max / 1e7).clamp(0.0, 1.0) as f32;
            features[15] = (active_scales / 4.0) as f32;
        }
        let mut meta = std::collections::HashMap::new();
        meta.insert("source".to_string(), json!("kernel_core_freud10d"));
        meta.insert("consciousness_omega".to_string(), json!(get_val("consciousness_omega")));
        meta.insert("sketch_8192_dim".to_string(), json!(get_val("sketch_8192_dim")));
        meta.insert("sketch_8192_l2".to_string(), json!(l2));
        meta.insert("sketch_8192_ipr".to_string(), json!(ipr));
        meta.insert("sketch_8192_abs_max".to_string(), json!(abs_max));
        meta.insert("sketch_8192_active_scales".to_string(), json!(active_scales));
        let _ = self.ws.write_module_state(
            "kernel.freud10d",
            &features,
            Some(meta),
            Some(SERVICE_NAME),
            Some("kernel_core"),
            None,
        );
        sources.insert(
            "kernel_freud10d".to_string(),
            json!({
                "status": "real",
                "path": mpath.display().to_string(),
                "sketch_8192_l2": l2,
                "sketch_8192_ipr": ipr,
                "sketch_8192_active_scales": active_scales,
            }),
        );
    }

    fn ingest_mesh_464(
        &mut self,
        sources: &mut Map<String, Value>,
        reasons: &mut Vec<String>,
        sinthoma: &Value,
    ) -> Value {
        let state_path = self.cfg.mesh_state_path.clone();
        let read_at = now_epoch();
        let out_dim = self.cfg.embedding_dim.max(1);
        let env_value = std::env::var(OMNI_MESH_STATE_ENV)
            .ok()
            .filter(|v| !v.trim().is_empty());
        let vector_env = std::env::var(OMNI_MESH_VECTOR_ENV)
            .ok()
            .filter(|v| !v.trim().is_empty());
        let db_path = mesh_db_path(&state_path);
        let metrics_path = mesh_metrics_path(&state_path);
        // Locals (not `self`) so the `absent_doc` closure never holds a borrow
        // of `self` while the projector cache is mutated later in this method.
        let machine_id = self.machine.id.clone();
        let machine_id_source = self.machine.source.clone();
        let container_hostname = self.machine.container_hostname.clone();

        let absent_doc = |reason: &str| -> Value {
            json!({
                "module": MESH_MODULE_NAME,
                "status": "degraded",
                "reason": reason,
                "published": false,
                "cycle": Value::Null,
                "dim": MESH_VECTOR_DIM,
                "embedding_dim": out_dim,
                "vector_source": Value::Null,
                "is_mesh_internal_z": false,
                "sha256": {"vector": Value::Null, "payload": Value::Null, "embedding": Value::Null},
                "projection": {
                    "method": "deterministic_gaussian_gram_schmidt_v1",
                    "seed": format!("0x{:016x}", MESH_PROJECTION_SEED),
                    "in_dim": MESH_VECTOR_DIM,
                    "out_dim": out_dim,
                    "matrix_sha256": Value::Null,
                    "reason": "sem vetor para projetar",
                },
                "norms": Value::Null,
                "contracts": Value::Null,
                "blocks": {},
                "map10d": [],
                "mesh": Value::Null,
                "machine_id": machine_id,
                "machine_id_source": machine_id_source,
                "sinthoma": sinthoma.clone(),
                "origin": {
                    "path": state_path.display().to_string(),
                    "db_path": db_path.display().to_string(),
                    "metrics_path": metrics_path.display().to_string(),
                    "env_var": OMNI_MESH_STATE_ENV,
                    "env_value": env_value,
                    "vector_env_var": OMNI_MESH_VECTOR_ENV,
                    "vector_env_value": vector_env,
                    "read_ok": false,
                    "read_at": fin(read_at),
                    "source": Value::Null,
                    "table": Value::Null,
                },
                "units": mesh_units_map(),
            })
        };

        let state = match read_mesh_state(&state_path) {
            Ok(s) => s,
            Err(reason) => {
                reasons.push(format!("mesh_state ausente/ilegível: {reason}"));
                let doc = absent_doc(&reason);
                sources.insert(
                    "mesh_464d".into(),
                    json!({
                        "available": false,
                        "published": false,
                        "status": "degraded",
                        "reason": reason,
                        "path": state_path.display().to_string(),
                        "module": MESH_MODULE_NAME,
                        "env_var": OMNI_MESH_STATE_ENV,
                    }),
                );
                return doc;
            }
        };

        if state.dim != MESH_VECTOR_DIM {
            let reason = format!(
                "mesh_cycles.dim = {} (esperado {MESH_VECTOR_DIM}) — dimensão incompatível com a malha 464D",
                state.dim
            );
            reasons.push(reason.clone());
            let mut doc = absent_doc(&reason);
            doc["origin"]["read_ok"] = json!(true);
            doc["origin"]["source"] = json!(state.source);
            doc["origin"]["table"] = json!(state.table);
            doc["cycle"] = json!(state.cycle);
            doc["mesh"] = mesh_state_summary(&state);
            sources.insert(
                "mesh_464d".into(),
                json!({
                    "available": true, "published": false, "status": "degraded",
                    "reason": reason, "cycle": state.cycle, "path": state.db_path.display().to_string(),
                }),
            );
            return doc;
        }

        // --- vector: published z_464 artefact, else documented representative.
        let mut notes: Vec<String> = Vec::new();
        let artifact = mesh_vector_artifact_path(&state_path);
        let mut vector: Option<MeshVector464> = None;
        if let Some(path) = artifact.clone() {
            match mesh_read_published_vector(&path) {
                Ok((values, artifact_cycle)) => {
                    let stale = matches!(
                        (artifact_cycle, state.cycle),
                        (Some(c), s) if c != s && s != 0
                    );
                    if stale {
                        notes.push(format!(
                            "artefato z_464 com ciclo {} ≠ ciclo {} da malha — ignorado (stale)",
                            artifact_cycle.unwrap_or_default(),
                            state.cycle
                        ));
                    } else {
                        vector = Some(MeshVector464 {
                            values,
                            source: "mesh_published_z_464".to_string(),
                            is_internal_z: true,
                            artifact: Some(path),
                            artifact_cycle,
                            note: None,
                        });
                    }
                }
                Err(e) => notes.push(e),
            }
        }

        if vector.is_none() {
            match mesh_expand_block_norms(&state.blocks) {
                Ok(values) => {
                    vector = Some(MeshVector464 {
                        values,
                        source: "mesh_cycles_block_norm_expansion".to_string(),
                        is_internal_z: false,
                        artifact: None,
                        artifact_cycle: None,
                        note: Some(
                            "omnimind-mesh não publica z_464 (persiste só agregados em \
                             mesh_cycles/metrics.json); vetor é o representante determinístico \
                             compatível com as normas L2 dos 15 blocos — NÃO é o z interno"
                                .to_string(),
                        ),
                    });
                }
                Err(e) => {
                    let reason = format!("sem vetor 464D publicável: {e}");
                    reasons.push(reason.clone());
                    let mut doc = absent_doc(&reason);
                    doc["origin"]["read_ok"] = json!(true);
                    doc["origin"]["source"] = json!(state.source);
                    doc["origin"]["table"] = json!(state.table);
                    doc["cycle"] = json!(state.cycle);
                    doc["mesh"] = mesh_state_summary(&state);
                    doc["notes"] = json!(notes);
                    sources.insert(
                        "mesh_464d".into(),
                        json!({
                            "available": true, "published": false, "status": "degraded",
                            "reason": reason, "cycle": state.cycle,
                            "path": state.db_path.display().to_string(),
                        }),
                    );
                    return doc;
                }
            }
        }
        let vector = vector.expect("vetor garantido acima");

        // --- deterministic 464 → embedding_dim projection.
        if self.mesh_proj.is_none() {
            match mesh_projector(out_dim) {
                Ok(p) => self.mesh_proj = Some(p),
                Err(e) => {
                    let reason = format!("projetor 464→{out_dim} indisponível: {e}");
                    reasons.push(reason.clone());
                    let mut doc = absent_doc(&reason);
                    doc["origin"]["read_ok"] = json!(true);
                    doc["cycle"] = json!(state.cycle);
                    doc["mesh"] = mesh_state_summary(&state);
                    sources.insert(
                        "mesh_464d".into(),
                        json!({"available": true, "published": false, "status": "degraded",
                               "reason": reason, "cycle": state.cycle}),
                    );
                    return doc;
                }
            }
        }
        let proj = self.mesh_proj.as_ref().expect("projetor construído acima");
        let projected_f64 = match proj.project(&vector.values) {
            Ok(p) => p,
            Err(e) => {
                let reason = format!("projeção 464→{out_dim} falhou: {e}");
                reasons.push(reason.clone());
                let mut doc = absent_doc(&reason);
                doc["origin"]["read_ok"] = json!(true);
                doc["cycle"] = json!(state.cycle);
                sources.insert(
                    "mesh_464d".into(),
                    json!({"available": true, "published": false, "status": "degraded",
                           "reason": reason, "cycle": state.cycle}),
                );
                return doc;
            }
        };
        let projected_f32: Vec<f32> = projected_f64.iter().map(|&x| x as f32).collect();
        let projected_l2 = projected_f64
            .iter()
            .map(|x| x * x)
            .sum::<f64>()
            .sqrt();

        // --- audits: sha256 + norm/contract consistency.
        let vector_sha = mesh_vector_sha256(&vector.values);
        let payload_sha = mesh_payload_sha256(state.cycle, &vector.values);
        let embedding_sha = mesh_embedding_sha256(&projected_f32);
        let reconstructed_l2 = vector
            .values
            .iter()
            .map(|x| x * x)
            .sum::<f64>()
            .sqrt();
        let reconstructed_blocks = mesh_block_norms(&vector.values);
        let block_residual_max = MESH_BLOCKS
            .iter()
            .filter_map(|spec| {
                let published = state.blocks.get(spec.name)?;
                let observed = reconstructed_blocks.get(spec.name)?;
                Some((observed - published).abs())
            })
            .fold(0.0f64, f64::max);
        let reconstructed_clinical = MESH_BLOCKS
            .iter()
            .filter(|s| s.clinical)
            .filter_map(|s| reconstructed_blocks.get(s.name))
            .map(|n| n * n)
            .sum::<f64>()
            .sqrt();
        let reconstructed_regulatory = MESH_BLOCKS
            .iter()
            .filter(|s| !s.clinical)
            .filter_map(|s| reconstructed_blocks.get(s.name))
            .map(|n| n * n)
            .sum::<f64>()
            .sqrt();
        let norm_delta = state
            .norm_s
            .map(|n| (reconstructed_l2 - n).abs())
            .unwrap_or(f64::NAN);

        // --- status: `real` only when the mesh itself published z_464.
        let mut status = if vector.is_internal_z { "real" } else { "degraded" };
        let mut reason: Option<String> = None;
        let mut mesh_status_notes: Vec<String> = Vec::new();
        if !vector.is_internal_z {
            reason = Some(
                "omnimind-mesh não publica z_464 (apenas mesh_cycles/metrics.json): \
                 módulo publicado com vetor derivado das normas por bloco \
                 (is_mesh_internal_z=false)"
                    .to_string(),
            );
        }
        if state.status != "operational" {
            mesh_status_notes.push(format!(
                "ciclo da malha reportado como '{}': {}",
                state.status,
                state.reason.clone().unwrap_or_else(|| "sem motivo declarado".into())
            ));
            status = "degraded";
        }
        if state.contracts_ok == Some(false) {
            mesh_status_notes.push("malha reporta contrato algébrico violado (contracts_ok=false)".into());
            status = "degraded";
        }
        if reason.is_none() && !mesh_status_notes.is_empty() {
            reason = Some(mesh_status_notes.join("; "));
        }

        let provenance = json!({
            "path": state_path.display().to_string(),
            "db_path": state.db_path.display().to_string(),
            "metrics_path": state.metrics_path.display().to_string(),
            "source": state.source,
            "table": state.table,
            "run_id": state.run_id,
            "cycle": state.cycle,
            "ts": fin_opt(state.ts),
            "mesh_status": state.status,
            "mesh_reason": state.reason,
            "anchor_source": state.anchor_source,
            "state_source": state.state_source,
            "parquet_path": state.parquet_path,
            "operator": state.operator,
            "env_var": OMNI_MESH_STATE_ENV,
            "env_value": env_value,
            "vector_env_var": OMNI_MESH_VECTOR_ENV,
            "vector_env_value": vector_env,
            "artifact_path": vector.artifact.as_ref().map(|p| p.display().to_string()),
            "artifact_cycle": vector.artifact_cycle,
            "read_at": fin(read_at),
            "read_ok": true,
            "reader": "omnimind-workspace-service::ingest_mesh_464",
        });

        let projection_doc = json!({
            "method": proj.method,
            "seed": format!("0x{:016x}", proj.seed),
            "in_dim": proj.in_dim,
            "out_dim": proj.out_dim,
            "matrix_sha256": proj.matrix_sha256(),
            "orthogonality_error": fin(proj.orthogonality_error),
            "output_sha256": embedding_sha,
            "output_l2_norm": fin(projected_l2),
            "deterministic": true,
            "note": "linhas ortonormais por Gram–Schmidt a partir de semente fixa (MESH_PROJECTION_SEED); mesmo vetor ⇒ mesmos bytes em qualquer host",
        });

        let norms_doc = json!({
            "published": {
                "norm_s": fin_opt(state.norm_s),
                "norm_R": fin_opt(state.norm_r),
                "norm_C": fin_opt(state.norm_c),
                "norm_proj64": fin_opt(state.norm_proj64),
                "norm_lift": fin_opt(state.norm_lift),
                "projection_residual": fin_opt(state.projection_residual),
                "norm_ratio": fin_opt(state.norm_ratio),
                "clinical_norm": fin_opt(state.clinical_norm),
                "regulatory_norm": fin_opt(state.regulatory_norm),
            },
            "reconstructed": {
                "vector_l2_norm": fin(reconstructed_l2),
                "clinical_norm": fin(reconstructed_clinical),
                "regulatory_norm": fin(reconstructed_regulatory),
                "block_norms_max_abs_residual": fin(block_residual_max),
                "norm_s_abs_delta": if norm_delta.is_finite() { fin(norm_delta) } else { Value::Null },
            },
            "method": if vector.is_internal_z {
                "vector lido do artefato z_464 publicado pela malha"
            } else {
                "representante determinístico compatível com as normas L2 por bloco"
            },
        });

        let contracts_doc = json!({
            "ok": state.contracts_ok,
            "res_N2": fin_opt(state.res_n2),
            "res_RC": fin_opt(state.res_rc),
            "w_orth": fin_opt(state.w_orth),
            "n2_dev": fin_opt(state.n2_dev),
            "r2_dev": fin_opt(state.r2_dev),
            "c_fixed_point": fin_opt(state.c_fixed_point),
            "c_lipschitz": fin_opt(state.c_lipschitz),
            "source": "omnimind-mesh-service (mesh_cycles)",
        });

        // --- publish the live module.
        let mut meta: HashMap<String, Value> = HashMap::new();
        meta.insert("source".into(), json!("mesh_state"));
        meta.insert("status".into(), json!(status));
        meta.insert("module".into(), json!(MESH_MODULE_NAME));
        meta.insert("cycle".into(), json!(state.cycle));
        meta.insert("mesh_cycle".into(), json!(state.cycle));
        meta.insert("mesh_status".into(), json!(state.status));
        meta.insert("dim".into(), json!(MESH_VECTOR_DIM));
        meta.insert("embedding_dim".into(), json!(out_dim));
        meta.insert("vector_source".into(), json!(vector.source));
        meta.insert("is_mesh_internal_z".into(), json!(vector.is_internal_z));
        meta.insert("vector_semantics".into(), json!(
            vector.note.clone().unwrap_or_else(|| "z_464 composto publicado pela malha".into())
        ));
        meta.insert(
            "sha256".into(),
            json!({"vector": vector_sha, "payload": payload_sha, "embedding": embedding_sha}),
        );
        meta.insert("vector_sha256".into(), json!(vector_sha));
        meta.insert("payload_sha256".into(), json!(payload_sha));
        meta.insert("projection".into(), projection_doc.clone());
        meta.insert("norms".into(), norms_doc.clone());
        meta.insert("contracts".into(), contracts_doc.clone());
        meta.insert("blocks".into(), json!(state.blocks));
        meta.insert("block_norms_reconstructed".into(), json!(reconstructed_blocks));
        meta.insert("map10d".into(), json!(state.map10d));
        meta.insert("operator".into(), json!(state.operator));
        meta.insert("machine_id".into(), json!(machine_id));
        meta.insert("machine_id_source".into(), json!(machine_id_source));
        meta.insert("container_hostname".into(), json!(container_hostname));
        meta.insert("sinthoma".into(), sinthoma.clone());
        meta.insert("producer".into(), json!(SERVICE_NAME));
        meta.insert("run_id".into(), json!(state.run_id));
        meta.insert("provenance".into(), provenance.clone());
        meta.insert("reason".into(), json!(reason));
        meta.insert("feature_spec".into(), json!([
            "projection_464_to_embedding_dim",
            "orthonormal_rows_gram_schmidt",
            "deterministic_fixed_seed",
            "mesh_vector_sha256_preserved",
        ]));

        self.ws.write_module_state(
            MESH_MODULE_NAME,
            &projected_f32,
            Some(meta),
            Some(SERVICE_NAME),
            Some("mesh_state"),
            None,
        );

        sources.insert(
            "mesh_464d".into(),
            json!({
                "available": true,
                "published": true,
                "module": MESH_MODULE_NAME,
                "status": status,
                "cycle": state.cycle,
                "dim": MESH_VECTOR_DIM,
                "embedding_dim": out_dim,
                "vector_source": vector.source,
                "is_mesh_internal_z": vector.is_internal_z,
                "sha256": payload_sha,
                "vector_sha256": vector_sha,
                "path": state_path.display().to_string(),
                "read_source": state.source,
                "run_id": state.run_id,
                "mesh_status": state.status,
                "artifact": vector.artifact.as_ref().map(|p| p.display().to_string()),
            }),
        );

        json!({
            "module": MESH_MODULE_NAME,
            "status": status,
            "reason": reason,
            "published": true,
            "cycle": state.cycle,
            "dim": MESH_VECTOR_DIM,
            "embedding_dim": out_dim,
            "vector_source": vector.source,
            "is_mesh_internal_z": vector.is_internal_z,
            "vector_semantics": vector.note,
            "sha256": {"vector": vector_sha, "payload": payload_sha, "embedding": embedding_sha},
            "projection": projection_doc,
            "norms": norms_doc,
            "contracts": contracts_doc,
            "blocks": state.blocks,
            "map10d": state.map10d,
            "operator": state.operator,
            "mesh": mesh_state_summary(&state),
            "machine_id": machine_id,
            "machine_id_source": machine_id_source,
            "sinthoma": sinthoma.clone(),
            "origin": provenance,
            "notes": notes,
            "units": mesh_units_map(),
        })
    }

    /// Insert the cycle row (`service_metrics`) and the domain row
    /// (`workspace_snapshots`). One row each per tick — the smoke check counts
    /// ticks against rows.
    fn persist(&mut self, out: &TickOutcome) -> ServiceResult<()> {
        let ts = now_epoch();
        self.conn.execute(
            "INSERT INTO service_metrics
             (ts, cycle, key, value, text_value,
              dodecatiad_cycle, dodecatiad_houses, dodecatiad_status,
              mesh_cycle, mesh_dim, mesh_sha256, mesh_status)
             VALUES (?1, ?2, 'workspace.cycle', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                ts,
                out.cycle as i64,
                sql_opt(out.phi_normalized),
                serde_json::to_string(&json!({
                    "ok": out.ok,
                    "status": out.status,
                    "duration_s": out.duration_s,
                    "modules": out.modules,
                    "history_size": out.history_size,
                    "phi_nats": fin_opt(out.phi_nats),
                    "phi_status": out.phi_status,
                    "phi_reason": out.phi_reason,
                    "phi_metric_id": PHI_WORKSPACE_METRIC_ID,
                    "phi_ceiling_hit": out.phi_ceiling_hit,
                    "phi_saturated": out.phi_saturated,
                    "machine_id": out.machine_id,
                    "machine_id_source": out.machine_id_source,
                    "psi": fin(out.psi),
                    "sigma": fin(out.sigma),
                    "frame_bytes": out.frame_bytes,
                    "frame_sha256": out.frame_sha256,
                    "frame_cycle": out.frame_cycle,
                    "frame_modules": out.frame_modules,
                    "frame_verified": out.frame_verified,
                    "error": out.error,
                    "degraded_reasons": out.degraded_reasons,
                    "dodecatiad": out.dodecatiad,
                    "mesh_464d": out.mesh_464d,
                }))?,
                out.dodecatiad["cycle"].as_u64().map(|c| c as i64),
                out.dodecatiad["houses_count"].as_u64().map(|h| h as i64),
                out.dodecatiad["status"].as_str(),
                out.mesh_464d["cycle"].as_u64().map(|c| c as i64),
                out.mesh_464d["dim"].as_u64().map(|d| d as i64),
                out.mesh_464d["sha256"]["payload"].as_str(),
                out.mesh_464d["status"].as_str(),
            ],
        )?;

        self.conn.execute(
            "INSERT OR REPLACE INTO workspace_snapshots
             (run_id, cycle, ts, duration_s, status, ok, modules, history_size,
              phi_nats, phi_normalized, phi_status, psi, sigma, frame_bytes,
              frame_sha256, frame_cycle, frame_modules, frame_verified,
              frame_path, modules_json, sources_json, cross_json, degraded_json,
              dodecatiad_json, mesh_json, mesh_sha256, machine_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                     ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27)",
            params![
                self.run_id,
                out.cycle as i64,
                ts,
                out.duration_s,
                out.status,
                if out.ok { 1 } else { 0 },
                out.modules as i64,
                out.history_size as i64,
                sql_opt(out.phi_nats),
                sql_opt(out.phi_normalized),
                out.phi_status,
                out.psi,
                out.sigma,
                out.frame_bytes as i64,
                out.frame_sha256,
                out.frame_cycle.map(|c| c as i64),
                out.frame_modules.map(|m| m as i64),
                if out.frame_verified { 1 } else { 0 },
                self.cfg.shm_path.display().to_string(),
                serde_json::to_string(&out.modules_json)?,
                serde_json::to_string(&out.sources)?,
                serde_json::to_string(&out.cross)?,
                serde_json::to_string(&out.degraded_reasons)?,
                serde_json::to_string(&out.dodecatiad)?,
                serde_json::to_string(&out.mesh_464d)?,
                out.mesh_464d["sha256"]["payload"].as_str(),
                out.machine_id,
            ],
        )?;
        Ok(())
    }

    /// Contract metrics document.
    pub fn metrics_json(&self) -> Value {
        let domain = match &self.last {
            Some(t) => self.domain_json(t),
            None => json!({
                "modules": 0,
                "module_names": [],
                "history_size": 0,
                "phi": phi_honesty(
                    None, None, PHI_NATS_SCALE,
                    PHI_WORKSPACE_METRIC_ID, PHI_FEDERATED_METRIC_ID, false,
                    "absent", Some("no_cycle_yet"),
                    "workspace.calculate_phi_measurement (causal integration over the module series)",
                ),
                "phi_precedence": phi_precedence(None, None),
                "psi": null,
                "sigma": null,
                "run": {
                    "run_id": self.run_id,
                    "build": self.build,
                    "started_at": fin(self.started_at),
                    "machine_id": self.machine.id,
                    "machine_id_source": self.machine.source,
                    "container_hostname": self.machine.container_hostname,
                },
                "frame": {"path": self.cfg.shm_path.display().to_string(),
                          "verified": false, "reason": "no_cycle_yet"},
                "dodecatiad": {"status": "absent", "reason": "no_cycle_yet",
                               "cycle": null, "houses_count": 0,
                               "machine_id": self.machine.id,
                               "machine_id_source": self.machine.source,
                               "origin": {"path": self.cfg.dodecatiad_live_path.display().to_string(),
                                          "env_var": OMNI_DODECATIAD_LIVE_ENV}},
                "mesh_464d": {"module": MESH_MODULE_NAME, "status": "absent",
                              "reason": "no_cycle_yet", "published": false,
                              "cycle": null, "dim": MESH_VECTOR_DIM,
                              "embedding_dim": self.cfg.embedding_dim,
                              "is_mesh_internal_z": false,
                              "origin": {"path": self.cfg.mesh_state_path.display().to_string(),
                                         "db_path": mesh_db_path(&self.cfg.mesh_state_path).display().to_string(),
                                         "env_var": OMNI_MESH_STATE_ENV}},
                "sources": {},
                "degraded_reasons": ["nenhum ciclo executado ainda"],
                "units": units_map(),
                "origin": origin_map(),
            }),
        };
        json!({
            "service": SERVICE_NAME,
            "status": self.status,
            "pid": std::process::id(),
            "started_at": fin(self.started_at),
            "updated_at": fin(now_epoch()),
            "build": self.build,
            "machine_id": domain["run"]["machine_id"],
            "machine_id_source": domain["run"]["machine_id_source"],
            "container_hostname": self.machine.container_hostname,
            "state_dir": self.cfg.state_dir.display().to_string(),
            "db_path": self.cfg.db_path().display().to_string(),
            "cycles_total": self.ticks_total,
            "cycles_ok": self.ticks_ok,
            "cycles_failed": self.ticks_failed,
            "last_cycle": self.last.as_ref().map(|t| t.cycle).unwrap_or(0),
            "last_success": self.last.as_ref().map(|t| t.ok && t.frame_verified).unwrap_or(false),
            "last_error": self.last_error,
            "domain": domain,
        })
    }

    fn domain_json(&self, t: &TickOutcome) -> Value {
        let fed_saturated = t.dodecatiad["phi"]["saturated"].as_bool();
        let mut phi = phi_honesty(
            t.phi_nats,
            t.phi_normalized,
            PHI_NATS_SCALE,
            PHI_WORKSPACE_METRIC_ID,
            PHI_FEDERATED_METRIC_ID,
            false,
            &t.phi_status,
            t.phi_reason.as_deref(),
            "workspace.calculate_phi_measurement (causal integration over the module series)",
        );
        if let Some(obj) = phi.as_object_mut() {
            obj.insert(
                "origin".into(),
                json!("workspace.calculate_phi_measurement (integração causal real)"),
            );
            obj.insert("declared_source".into(), json!("workspace.calculate_phi_measurement"));
            obj.insert(
                "precedence".into(),
                json!({
                    "role": "local_measurement",
                    "canonical_metric_id": PHI_FEDERATED_METRIC_ID,
                    "mixing_allowed": false,
                    "reason": "workspace Φ and the federated Dodecatíade Φ are different estimators over different state; equal metric_id is required before any comparison",
                }),
            );
        }
        json!({
            "modules": t.modules,
            "module_names": t.module_names,
            "history_size": t.history_size,
            "phi": phi,
            "phi_precedence": phi_precedence(t.phi_ceiling_hit, fed_saturated),
            "psi": {"value": fin(t.psi), "unit": "normalized[0,1]", "origin": "workspace.calculate_psi_from_creativity"},
            "sigma": {"value": fin(t.sigma), "unit": "normalized[0,1]", "origin": "workspace.calculate_sigma_sinthome"},
            "run": {
                "run_id": self.run_id,
                "build": self.build,
                "started_at": fin(self.started_at),
                "machine_id": t.machine_id,
                "machine_id_source": t.machine_id_source,
                "container_hostname": self.machine.container_hostname,
            },
            "cycle_status": t.status,
            "cycle_duration_s": fin(t.duration_s),
            "cross_prediction": t.cross,
            "dodecatiad": t.dodecatiad,
            "mesh_464d": t.mesh_464d,
            "frame": {
                "path": self.cfg.shm_path.display().to_string(),
                "offset": self.cfg.shm_offset,
                "region_bytes": self.cfg.shm_max_bytes,
                "frame_bytes": t.frame_bytes,
                "sha256": t.frame_sha256,
                "cycle": t.frame_cycle,
                "module_count": t.frame_modules,
                "verified": t.frame_verified,
                "reader": "omnimind_shm::read_omnihot1_file",
                "format": "OMNIHOT1/gzip+json/SHA-256",
            },
            "hot_memory": self.ws.get_hot_memory_status(),
            "sources": t.sources,
            "degraded_reasons": t.degraded_reasons,
            "modules_detail": t.modules_json,
            "units": units_map(),
            "origin": origin_map(),
        })
    }

    fn write_metrics_value(&self, value: &Value) -> ServiceResult<()> {
        let body = serde_json::to_string_pretty(value)?;
        atomic_write(&self.cfg.metrics_path(), body.as_bytes())?;
        Ok(())
    }

    /// Close the run: final `metrics.json` + `service_runs.status/ended_at`,
    /// then checkpoint the WAL so `--status` can read the DB without creating
    /// SQLite sidecars.
    pub fn finish(&mut self, status: &str) -> ServiceResult<()> {
        self.status = if status == "completed" || status == "terminated" {
            self.status.clone()
        } else {
            "degraded".to_string()
        };
        let final_metrics = self.metrics_json();
        self.write_metrics_value(&final_metrics)?;
        self.conn.execute(
            "UPDATE service_runs SET ended_at = ?1, status = ?2 WHERE run_id = ?3",
            params![now_epoch(), status, self.run_id],
        )?;
        // Fold the WAL back into state.sqlite; a later read-only open then
        // needs neither `-wal` nor `-shm`.
        let _ = self
            .conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
        Ok(())
    }

    /// Number of rows in `service_metrics` for this run's cycles (all runs are
    /// kept; the smoke check reads the whole table).
    pub fn service_metric_rows(&self) -> rusqlite::Result<i64> {
        self.conn
            .query_row("SELECT COUNT(*) FROM service_metrics", [], |r| r.get(0))
    }

    /// Number of `workspace_snapshots` rows.
    pub fn snapshot_rows(&self) -> rusqlite::Result<i64> {
        self.conn
            .query_row("SELECT COUNT(*) FROM workspace_snapshots", [], |r| r.get(0))
    }
}

/// Compact, read-only summary of the mesh cycle a `mesh.464d` module came from.
fn mesh_state_summary(state: &MeshCycleState) -> Value {
    json!({
        "run_id": state.run_id,
        "cycle": state.cycle,
        "ts": fin_opt(state.ts),
        "status": state.status,
        "dim": state.dim,
        "proj_dim": state.proj_dim,
        "operator": state.operator,
        "anchor_source": state.anchor_source,
        "state_source": state.state_source,
        "contracts_ok": state.contracts_ok,
        "parquet_path": state.parquet_path,
        "reason": state.reason,
        "source": state.source,
        "table": state.table,
        "blocks_count": state.blocks.len(),
        "map10d_len": state.map10d.len(),
    })
}

fn mesh_units_map() -> Value {
    json!({
        "mesh.464d.cycle": "count (mesh_cycles.cycle)",
        "mesh.464d.dim": "dimensions (464)",
        "mesh.464d.embedding_dim": "dimensions (projeção 464→N)",
        "mesh.464d.sha256.vector": "sha256 do vetor 464 completo (f64 LE, prefixo omnimind-mesh-464d/vector/v1)",
        "mesh.464d.sha256.payload": "sha256(cycle + vetor 464 completo)",
        "mesh.464d.sha256.embedding": "sha256 da projeção armazenada (f32 LE)",
        "mesh.464d.projection.matrix_sha256": "sha256 da matriz 464→N (semente fixa)",
        "mesh.464d.projection.orthogonality_error": "max |<r_i,r_j> - delta_ij| das linhas ortonormais",
        "mesh.464d.blocks.*": "l2_norm por bloco (368 clínicos + 96 regulatórios)",
        "mesh.464d.contracts.*": "contratos do omnimind-mesh (res_N2, res_RC, w_orth, N², R², C fixo, Lip(C))",
        "mesh.464d.sinthoma": "13ª casa (malkuth) quando o dodecatiad_live a publica",
    })
}

fn units_map() -> Value {
    json!({
        "phi_nats": "nats",
        "phi_normalized": "normalized (log)",
        "phi.ceiling_hit": "bool (nats >= phi.ceiling_nats)",
        "phi.metric_id": "phi.workspace_causal_nats",
        "phi.canonical_metric_id": "phi.dodecatiad_federated_nats",
        "psi": "normalized [0,1]",
        "sigma": "normalized [0,1]",
        "frame_bytes": "bytes",
        "cycle_duration_s": "seconds",
        "modules": "count",
        "history_size": "module states",
        "dodecatiad.houses_count": "count (casas publicadas)",
        "dodecatiad.cycle": "count (ciclo da federação)",
        "machine_id": "sha256(hardware) ou machine_id declarado pelo documento federado",
    })
}

fn origin_map() -> Value {
    json!({
        "workspace": "crates/omnimind-workspace-core (SharedWorkspace)",
        "shm_writer": "crates/omnimind-workspace-core (hot_memory::HotMemory)",
        "shm_reader": "crates/omnimind-shm (read_omnihot1_file)",
        "host_telemetry": "/proc/stat, /proc/loadavg, /proc/meminfo, /proc/uptime, cgroup v2",
        "dodecatiad_live": "omnimind-integration-loop-service → federation/dodecatiad_live.json (env OMNI_DODECATIAD_LIVE)",
        "mesh_464d": format!("omnimind-mesh-service → {} (env OMNI_MESH_STATE; tabela mesh_cycles, fallback metrics.json); z_464 quando publicado (env OMNI_MESH_VECTOR ou mesh_z_464.json)", default_mesh_state_path().display()),
        "phi": "phi.workspace_causal_nats = workspace.calculate_phi_measurement; phi.dodecatiad_federated_nats = houses.phi_iit_nats (canonical; never merged)",
        "machine_id": "machine_id do documento federado quando declarado; senão sha256(DMI+CPU+kernel+RAM) — hostname do container nunca identifica a máquina",
        "frame_format": "OMNIHOT1: [8B magic][4B header_len BE][4B payload_len BE][header_json][gzip payload]",
    })
}

/// Total `OMNIHOT1` frame length at `offset` inside `path` (16 + header + payload).
pub fn frame_len_from_file(path: &Path, offset: u64) -> Option<usize> {
    let mut f = File::open(path).ok()?;
    use std::io::{Seek, SeekFrom};
    f.seek(SeekFrom::Start(offset)).ok()?;
    let mut head = [0u8; 16];
    f.read_exact(&mut head).ok()?;
    if &head[0..8] != crate::hot_memory::OMNIHOT1_MAGIC {
        return None;
    }
    let header_len = u32::from_be_bytes([head[8], head[9], head[10], head[11]]) as usize;
    let payload_len = u32::from_be_bytes([head[12], head[13], head[14], head[15]]) as usize;
    Some(16 + header_len + payload_len)
}

// ---------------------------------------------------------------------------
// Read-only status
// ---------------------------------------------------------------------------

fn table_count(conn: &Connection, table: &str) -> rusqlite::Result<Option<i64>> {
    let exists: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
        params![table],
        |r| r.get(0),
    )?;
    if exists == 0 {
        return Ok(None);
    }
    let n: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?;
    Ok(Some(n))
}

/// Open `path` strictly read-only. When the WAL is empty (clean shutdown) the
/// connection uses `immutable=1`, which makes SQLite skip `-wal`/`-shm`
/// entirely — `--status` then creates no file whatsoever. A live service (WAL
/// with data) falls back to a plain read-only open.
fn open_readonly_for_status(path: &Path) -> rusqlite::Result<(Connection, &'static str)> {
    let wal = PathBuf::from(format!("{}-wal", path.display()));
    let wal_has_data = fs::metadata(&wal).map(|m| m.len() > 0).unwrap_or(false);
    if !wal_has_data {
        let uri = format!("file:{}?immutable=1", path.display());
        if let Ok(conn) = Connection::open_with_flags(
            &uri,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
        ) {
            return Ok((conn, "immutable"));
        }
    }
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map(|c| (c, "wal_read_only"))
}

/// Read the persisted run configuration (`service.json`) if present.
fn read_service_json(state_dir: &Path) -> Option<Value> {
    let raw = fs::read_to_string(state_dir.join("service.json")).ok()?;
    serde_json::from_str(&raw).ok()
}

/// Strictly read-only status report. Opens the DB `SQLITE_OPEN_READ_ONLY`,
/// never creates/renames anything and never publishes the frame.
pub fn status_report(cfg: &ServiceConfig) -> Value {
    let svc_json = read_service_json(&cfg.state_dir);
    let (shm_path, shm_offset, shm_max_bytes) = match &svc_json {
        Some(v) => (
            v.get("shm_path")
                .and_then(|x| x.as_str())
                .map(PathBuf::from)
                .unwrap_or_else(|| cfg.shm_path.clone()),
            v.get("shm_offset").and_then(|x| x.as_u64()).unwrap_or(cfg.shm_offset),
            v.get("shm_max_bytes")
                .and_then(|x| x.as_u64())
                .map(|x| x as usize)
                .unwrap_or(cfg.shm_max_bytes),
        ),
        None => (cfg.shm_path.clone(), cfg.shm_offset, cfg.shm_max_bytes),
    };

    let metrics: Option<Value> = fs::read_to_string(cfg.metrics_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok());

    let frame = match omnimind_shm::read_omnihot1_file(&shm_path, shm_offset as usize, shm_max_bytes)
    {
        Ok(snap) => json!({
            "path": shm_path.display().to_string(),
            "offset": shm_offset,
            "region_bytes": shm_max_bytes,
            "frame_bytes": frame_len_from_file(&shm_path, shm_offset).unwrap_or(0),
            "verified": true,
            "cycle": snap.header.cycle,
            "module_count": snap.header.module_count,
            "payload_size": snap.header.payload_size,
            "sha256": snap.payload_sha256,
            "producer": snap.payload_json.get("producer").cloned().unwrap_or(Value::Null),
            "reader": "omnimind_shm::read_omnihot1_file",
        }),
        Err(e) => json!({
            "path": shm_path.display().to_string(),
            "offset": shm_offset,
            "region_bytes": shm_max_bytes,
            "verified": false,
            "reason": e.to_string(),
        }),
    };

    let db_path = cfg.db_path();
    let (
        db_readable,
        db_open_mode,
        runs,
        counts,
        last_snapshot,
        dodecatiad_snapshot,
        mesh_snapshot,
        db_error,
    ) = if db_path.is_file() {
        match open_readonly_for_status(&db_path) {
            Ok((conn, mode)) => {
                let runs = conn
                    .query_row(
                        "SELECT run_id, started_at, ended_at, status, build
                         FROM service_runs ORDER BY started_at DESC LIMIT 1",
                        [],
                        |r| {
                            Ok(json!({
                                "run_id": r.get::<_, String>(0)?,
                                "started_at": r.get::<_, f64>(1)?,
                                "ended_at": r.get::<_, Option<f64>>(2)?,
                                "status": r.get::<_, String>(3)?,
                                "build": r.get::<_, String>(4)?,
                            }))
                        },
                    )
                    .ok();
                let counts = json!({
                    "service_runs": table_count(&conn, "service_runs").ok().flatten(),
                    "service_metrics": table_count(&conn, "service_metrics").ok().flatten(),
                    "workspace_snapshots": table_count(&conn, "workspace_snapshots").ok().flatten(),
                });
                let has_machine_id = column_exists(&conn, "workspace_snapshots", "machine_id")
                    .unwrap_or(false);
                let snapshot_sql = format!(
                    "SELECT cycle, ts, status, ok, modules, history_size,
                            phi_nats, phi_normalized, phi_status, frame_bytes,
                            frame_sha256, frame_cycle, frame_modules, frame_verified,
                            {}
                     FROM workspace_snapshots ORDER BY ts DESC, cycle DESC LIMIT 1",
                    if has_machine_id { "machine_id" } else { "NULL AS machine_id" }
                );
                let last_snapshot = conn
                    .query_row(&snapshot_sql, [], |r| {
                            Ok(json!({
                                "cycle": r.get::<_, i64>(0)?,
                                "ts": r.get::<_, f64>(1)?,
                                "status": r.get::<_, String>(2)?,
                                "ok": r.get::<_, i64>(3)? != 0,
                                "modules": r.get::<_, i64>(4)?,
                                "history_size": r.get::<_, i64>(5)?,
                                "phi_nats": r.get::<_, Option<f64>>(6)?,
                                "phi_normalized": r.get::<_, Option<f64>>(7)?,
                                "phi_status": r.get::<_, Option<String>>(8)?,
                                "frame_bytes": r.get::<_, Option<i64>>(9)?,
                                "frame_sha256": r.get::<_, Option<String>>(10)?,
                                "frame_cycle": r.get::<_, Option<i64>>(11)?,
                                "frame_modules": r.get::<_, Option<i64>>(12)?,
                                "frame_verified": r.get::<_, i64>(13)? != 0,
                                "machine_id": r.get::<_, Option<String>>(14)?,
                            }))
                        },
                    )
                    .ok();
                let dodecatiad_snapshot = if column_exists(&conn, "workspace_snapshots", "dodecatiad_json")
                    .unwrap_or(false)
                {
                    conn.query_row(
                        "SELECT dodecatiad_json FROM workspace_snapshots
                         WHERE dodecatiad_json IS NOT NULL
                         ORDER BY ts DESC, cycle DESC LIMIT 1",
                        [],
                        |r| r.get::<_, String>(0),
                    )
                    .ok()
                    .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                } else {
                    None
                };
                let mesh_snapshot = if column_exists(&conn, "workspace_snapshots", "mesh_json")
                    .unwrap_or(false)
                {
                    conn.query_row(
                        "SELECT mesh_json FROM workspace_snapshots
                         WHERE mesh_json IS NOT NULL
                         ORDER BY ts DESC, cycle DESC LIMIT 1",
                        [],
                        |r| r.get::<_, String>(0),
                    )
                    .ok()
                    .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                } else {
                    None
                };
                (
                    true,
                    Some(mode),
                    runs,
                    counts,
                    last_snapshot,
                    dodecatiad_snapshot,
                    mesh_snapshot,
                    Value::Null,
                )
            }
            Err(e) => (
                false,
                None,
                None,
                json!({}),
                None,
                None,
                None,
                json!(format!("sqlite read-only open falhou: {e}")),
            ),
        }
    } else {
        (
            false,
            None,
            None,
            json!({}),
            None,
            None,
            None,
            json!("state.sqlite ainda não existe"),
        )
    };

    let pid = metrics.as_ref().and_then(|m| m.get("pid")).and_then(|p| p.as_u64());
    let pid_alive = pid.map(|p| Path::new(&format!("/proc/{p}")).is_dir());

    let status = metrics
        .as_ref()
        .and_then(|m| m.get("status"))
        .and_then(|s| s.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            if db_readable {
                "unknown".to_string()
            } else {
                "absent".to_string()
            }
        });

    let machine_id = metrics
        .as_ref()
        .and_then(|m| m.get("machine_id").cloned())
        .filter(|v| !v.is_null())
        .or_else(|| svc_json.as_ref().and_then(|v| v.get("machine_id").cloned()))
        .unwrap_or(Value::Null);
    let machine_id_source = metrics
        .as_ref()
        .and_then(|m| m.get("machine_id_source").cloned())
        .or_else(|| svc_json.as_ref().and_then(|v| v.get("machine_id_source").cloned()))
        .unwrap_or(Value::Null);

    json!({
        "service": SERVICE_NAME,
        "status": status,
        "initialized": metrics.is_some() || db_readable,
        "read_only": true,
        "state_dir": cfg.state_dir.display().to_string(),
        "db_path": db_path.display().to_string(),
        "metrics_path": cfg.metrics_path().display().to_string(),
        "machine_id": machine_id,
        "machine_id_source": machine_id_source,
        "container_hostname": svc_json.as_ref().and_then(|v| v.get("container_hostname").cloned()).unwrap_or(Value::Null),
        "build": metrics
            .as_ref()
            .and_then(|m| m.get("build").cloned())
            .or_else(|| svc_json.as_ref().and_then(|v| v.get("build").cloned()))
            .unwrap_or(Value::Null),
    "run": runs,
    "counts": counts,
    "last_snapshot": last_snapshot,
    "dodecatiad": dodecatiad_snapshot,
    "mesh_464d": mesh_snapshot,
        "frame": frame,
        "db_readable": db_readable,
        "db_open_mode": db_open_mode,
        "db_error": db_error,
        "pid": pid,
        "pid_alive": pid_alive,
        "metrics": metrics,
    })
}

// ---------------------------------------------------------------------------
// Convenience used by tests: build a workspace config identical to the
// service's, without opening a DB.
// ---------------------------------------------------------------------------

/// Workspace config the service would use for `cfg` (handy for tests/status).
pub fn workspace_config_for(cfg: &ServiceConfig) -> WorkspaceConfig {
    let mut wc = WorkspaceConfig::default();
    wc.embedding_dim = cfg.embedding_dim;
    wc.workspace_dir = cfg.workspace_dir();
    wc.producer_id = cfg.producer_id.clone();
    wc.phi_cache_file = wc.workspace_dir.join("phi_cache.json");
    wc.phi_cache_sqlite = wc.workspace_dir.join("phi_cache_runtime.sqlite");
    wc.phi_cache_audit = wc.workspace_dir.join("phi_cache_audit.jsonl");
    wc.experiments_dir = cfg.state_dir.join("experiments");
    wc.hot_memory_channel_path = cfg.shm_path.clone();
    wc.hot_memory_offset = cfg.shm_offset;
    wc.hot_memory_max_bytes = cfg.shm_max_bytes;
    wc.hot_memory_mirror_enabled = true;
    wc.proc_organs_root = cfg.proc_organs_root.clone();
    wc.hf_data_root = cfg.hf_data_root.clone();
    wc.set_monitor_dir(cfg.monitor_dir.clone());
    wc.set_runtime_config_dir(cfg.runtime_config_dir.clone());
    wc
}

/// Re-exported so tests can inspect the last state without a `ModuleState`
/// import dance.
pub fn history_of(ws: &SharedWorkspace, module: &str, last_n: usize) -> Vec<ModuleState> {
    ws.get_module_history(module, last_n)
}
