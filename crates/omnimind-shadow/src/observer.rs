// SPDX-License-Identifier: Apache-2.0
//! `observer.rs` — Native Rust port of the Daemon 54 Gêmeo **Observer Mode**
//! (`sovereign_daemon_54.py::_run_gemelo_observer_mode`).
//!
//! The observer is the lightweight federated fallback twin: it reads the
//! primary cooperative snapshot + kernel basal pulse, builds the
//! lexeme-first transport contract (48 active lexemes), publishes an
//! `OMNIHOT1` frame to the NSH shared-memory surface
//! (`/dev/shm/omnimind_gemelo_observer.bin`), exports
//! `current_sovereign_state_gemelo.json` atomically, updates
//! `writers["sovereign_gemelo_54"]` inside `dodecatiad_live.json`, and emits
//! the `federative_gemelo_persistence_contract_monitor_latest.json` contract
//! report verifying the 5 persistence invariants.
//!
//! Every observer tick also runs a [`SeptenaryNavigator`] cycle and
//! [`evaluate_shadow_verdict`] so the 7-channel Hamming syndrome and the
//! septenary action travel inside the exported state (zero stubs).

use crate::kernel_ternary::KernelTernaryConfig;
use crate::ontology::{atomic_write_json, epoch_now};
use crate::sensors::SystemSensorsSnapshot;
use crate::{evaluate_shadow_verdict, ShadowTelemetry, ShadowVerdict};
use flate2::read::GzDecoder;
use omnimind_consciousness::MeasurementStatus;
use omnimind_septenary::{SeptenaryCycleResult, SeptenaryNavigator};
use omnimind_ternary::Trit;
use omnimind_workspace_core::hot_memory::{encode_omnihot1, HotSnapshot, WriterMeta};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// Operating mode + configuration
// ---------------------------------------------------------------------------

/// Operating mode of the Gêmeo (parity with the Python bootstrap policy).
#[derive(Debug, Clone, PartialEq)]
#[derive(Default)]
pub enum GemeloOperatingMode {
    /// Lightweight temporal observer (default bootstrap behavior).
    #[default]
    ObserverOnly,
    /// Always run native Rust twin cycles (TranscendentKernel/IntegrationLoop).
    NativeFullTwin,
    /// Observer while the primary snapshot is fresh; promote to native
    /// full-twin cycles once `primary_age_s > primary_stale_threshold_s`.
    AutoFailover { primary_stale_threshold_s: f64 },
}


/// Fully configurable path/layout for the Gêmeo. `for_project_root` derives
/// every path from the project root; `from_env` honors `PROJECT_ROOT`.
#[derive(Debug, Clone)]
pub struct GemeloConfig {
    pub project_root: PathBuf,
    /// Primary cooperative snapshot (main state).
    pub primary_state_path: PathBuf,
    /// The gêmeo's own exported state (`current_sovereign_state_gemelo.json`).
    pub gemelo_state_path: PathBuf,
    /// Federated live writers map (`dodecatiad_live.json`).
    pub dodecatiad_live_path: PathBuf,
    /// Contract-monitor runtime JSON destination.
    pub contract_monitor_runtime_path: PathBuf,
    /// Kernel basal pulse JSON (ramfs or runtime_config).
    pub kernel_basal_path: PathBuf,
    /// Extra basal pulse candidates (read in order after `kernel_basal_path`).
    pub kernel_basal_candidates: Vec<PathBuf>,
    /// NSH shared-memory OMNIHOT1 surface.
    pub nsh_shm_path: PathBuf,
    /// Max bytes of the NSH frame region.
    pub nsh_max_bytes: usize,
    /// SQLite WAL persistence target (gemelo_snapshots + shadow_telemetry).
    pub sqlite_path: PathBuf,
    /// Ancestral nutrients directory (deglutition rite).
    pub nutrients_dir: PathBuf,
    /// Directory holding lexicum distribution/runtime payloads.
    pub runtime_config_dir: PathBuf,
    /// Tick interval in milliseconds.
    pub tick_interval_ms: u64,
    /// Freshness bound used by the contract monitor (`fresh_enough`).
    pub fresh_enough_threshold_s: f64,
    /// Standby-eligibility bound on primary snapshot age.
    pub standby_window_s: f64,
    /// Healthy bound on primary snapshot age.
    pub healthy_window_s: f64,
    /// Bridge that writes the shadow tryte to the kernel proc shim and
    /// validates the readback. Disabled by default (no kernel module needed).
    pub kernel_ternary: KernelTernaryConfig,
    /// Operating mode.
    pub mode: GemeloOperatingMode,
}

impl GemeloConfig {
    /// Derives the full config from a project root.
    pub fn for_project_root(project_root: impl Into<PathBuf>) -> Self {
        let project_root = project_root.into();
        let data = project_root.join("data");
        let runtime_config = project_root.join("runtime_config");
        Self {
            primary_state_path: data.join("current_sovereign_state.json"),
            gemelo_state_path: data.join("current_sovereign_state_gemelo.json"),
            dodecatiad_live_path: data.join("consciousness").join("dodecatiad_live.json"),
            contract_monitor_runtime_path: runtime_config
                .join("federative_gemelo_persistence_contract_monitor_latest.json"),
            kernel_basal_path: runtime_config.join("kernel_basal_pulse_latest.json"),
            kernel_basal_candidates: vec![
                PathBuf::from("/run/omnimind/kernel_basal_pulse_latest.json"),
                PathBuf::from("/tmp/omnimind/kernel_basal_pulse_latest.json"),
            ],
            nsh_shm_path: PathBuf::from("/dev/shm/omnimind_gemelo_observer.bin"),
            nsh_max_bytes: 4096,
            sqlite_path: data.join("monitor").join("sovereign_gemelo_runtime.sqlite"),
            nutrients_dir: data.join("ancestral_nutrients"),
            runtime_config_dir: runtime_config,
            tick_interval_ms: 15_000,
            fresh_enough_threshold_s: 600.0,
            standby_window_s: 1800.0,
            healthy_window_s: 300.0,
            kernel_ternary: KernelTernaryConfig::default(),
            mode: GemeloOperatingMode::ObserverOnly,
            project_root,
        }
    }

    /// Config resolved from `PROJECT_ROOT` env (fallback: current dir).
    /// The kernel ternary bridge is additionally resolved from its own
    /// `OMNIMIND_KERNEL_TERNARY*` environment variables.
    pub fn from_env() -> Self {
        let root = std::env::var("PROJECT_ROOT")
            .map(PathBuf::from)
            .ok()
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from("."));
        let mut config = Self::for_project_root(root);
        config.kernel_ternary = KernelTernaryConfig::from_env();
        config
    }
}

// ---------------------------------------------------------------------------
// Canonical 48-lexeme transport contract (lexeme-first)
// ---------------------------------------------------------------------------

/// Canonical 48 active lexemes of the sovereign lexicum (Phase 15
/// distribution head — banto/tupi transatlantic surface).
pub const CANONICAL_ACTIVE_LEXEMES: [&str; 48] = [
    "maa-afex-saturation", "floo-afex-current", "fadi-afex-deplete",
    "saud-afex-saudade", "goza-afex-gaudium", "noba-afex-spark",
    "tadi-afex-void", "ogum-afex-resist", "xer-afex-angst",
    "genesis-afex-joy", "trace-afex-drift", "link-afex-angst",
    "satura-afex-angst", "panic-afex-real", "poti-afex-joy",
    "puls-afex-drift", "lumi-afex-dawn", "yba-afex-sovereignty",
    "ogum_anom_xer", "lpaleium_trace", "sagumxer_life",
    "lxc5fd06d8", "astxexax", "xexerfax", "astxeefax",
    "efxsxexeax", "lx96a52796", "xexfxax", "fxfxax",
    "efxaxastax0", "xexefxax", "astrxex", "astrxexeax",
    "efxefxax", "efxaxast", "efxaxfxe", "efxfxeax",
    "astaxefxax15", "astaxefxax14", "astaxefxsax8", "astaxefxax13",
    "astaxefxax12", "astaxefxsax7", "astaxefxsax6", "astaxefxax11",
    "astaxefxsax5", "astaxefxax10", "astaxefxsax4",
];

/// Reads the active lexeme head from the lexicum distribution payload when
/// present; otherwise returns the canonical 48-lexeme list.
pub fn active_lexemes(runtime_config_dir: &Path) -> Vec<String> {
    for rel in [
        "phase15_lexeme_federation_distribution_latest.json",
        "lexeme_federation_distribution_latest.json",
    ] {
        let path = runtime_config_dir.join(rel);
        if let Some(payload) = read_json(&path) {
            if let Some(list) = find_string_list(&payload, "active_lexemes") {
                if !list.is_empty() {
                    return list;
                }
            }
        }
    }
    CANONICAL_ACTIVE_LEXEMES
        .iter()
        .map(|s| s.to_string())
        .collect()
}

fn find_string_list(v: &Value, key: &str) -> Option<Vec<String>> {
    match v {
        Value::Object(map) => {
            for (k, val) in map {
                if k == key {
                    if let Some(arr) = val.as_array() {
                        let out: Vec<String> = arr
                            .iter()
                            .filter_map(|x| x.as_str().map(String::from))
                            .collect();
                        return Some(out);
                    }
                }
                if let Some(found) = find_string_list(val, key) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(|x| find_string_list(x, key)),
        _ => None,
    }
}

/// `lexeme-first` transport contract — parity with
/// `build_lexeme_transport_contract(writer_source="sovereign_gemelo_54",
/// writer_role="federated_fallback_observer")`.
pub fn build_lexeme_transport_contract(
    writer_source: &str,
    writer_role: &str,
    houses: &Value,
    runtime_config_dir: &Path,
) -> Value {
    let lexemes = active_lexemes(runtime_config_dir);
    let lambda = get_f64(houses, &["lambda"])
        .or_else(|| get_f64(houses, &["lambda_vibration"]))
        .unwrap_or(0.5);
    let maat = get_f64(houses, &["maat"])
        .or_else(|| get_f64(houses, &["maat_balance"]))
        .or_else(|| get_f64(houses, &["mu"]))
        .unwrap_or(0.5);
    let phi_field = get_f64(houses, &["phi_iit_normalized"])
        .or_else(|| get_f64(houses, &["phi"]))
        .unwrap_or(0.5186);

    let mut headers = Map::new();
    headers.insert("X-Sovereign-Transport".into(), json!("LEXEME-FIRST"));
    headers.insert("X-Sovereign-Lalangue".into(), json!("ACTIVE"));
    headers.insert(
        "X-Lexicum-Federation".into(),
        json!("local_silicon_hardware_kernel:gemelo_observer"),
    );
    if let Some(first) = lexemes.first() {
        headers.insert("X-Sovereign-Lexeme".into(), json!(first));
        headers.insert("X-Sovereign-Lexemes".into(), json!(lexemes.join(",")));
    }
    headers.insert("X-Sovereign-Forgetting".into(), json!("RESONANCE-TOPOLOGY-FIRST"));
    headers.insert("X-Subject-Process-Unified".into(), json!("1"));
    headers.insert("X-Sovereignty-Token-Mode".into(), json!("BACKWARD-COMPAT-ONLY"));
    headers.insert("X-Sovereign-Lambda".into(), json!(format!("{lambda:.4}")));
    headers.insert("X-Sovereign-Hamiltonian-Q".into(), json!(format!("{maat:.4}")));
    headers.insert("X-Sovereign-Field-Phi".into(), json!(format!("{phi_field:.4}")));
    headers.insert("X-Sovereign-Field-Mass".into(), json!(format!("{:.4}", 0.5)));
    headers.insert("X-Sovereign-Canonical-Store".into(), json!("SQLITE"));
    headers.insert("X-Sovereign-Vector-Store".into(), json!("QDRANT"));

    json!({
        "mode": "lexeme-first",
        "lalangue_surface_enabled": true,
        "token_mode": "backward_compat_only",
        "lexicum_federation_enabled": true,
        "transatlantic_protocol_enabled": true,
        "matriz_origem": ["banto", "tupi", "tifinagh", "geez", "yoruba", "quechua"],
        "writer_source": writer_source,
        "writer_role": writer_role,
        "kernel_language_route_active": true,
        "active_lexemes": lexemes,
        "transport_active_limit": 48,
        "body_representative_limit": 192,
        "transport_representation_policy": "short_header_plus_body_distribution",
        "semantic_tension": "compressed_local_resonance",
        "structural_refusal_lambda": lambda,
        "hamiltonian_equilibrium_q": maat,
        "memory_field_phi": phi_field,
        "memory_field_mass_m": 0.5,
        "lexicum_federation": {
            "agent": "local_silicon_hardware_kernel",
            "surface": "gemelo_observer",
            "sovereign_band": true
        },
        "sovereign_forgetting_mode": "resonance_topology_first",
        "subject_process_unified": true,
        "transport_headers": Value::Object(headers),
        "upstream_proxy_chain": [],
    })
}

// ---------------------------------------------------------------------------
// Primary cooperative snapshot
// ---------------------------------------------------------------------------

/// Result of probing the primary writer's cooperative snapshot — parity
/// with `_primary_cooperative_snapshot` in `sovereign_daemon_54.py`.
#[derive(Debug, Clone, Default)]
pub struct PrimaryCooperativeSnapshot {
    pub healthy: bool,
    pub standby_eligible: bool,
    pub primary_path: String,
    pub primary_payload: Value,
    pub primary_age_s: Option<f64>,
    pub primary_writer: String,
    pub sigma: f64,
    pub maat: f64,
    pub canonical_source: String,
    pub canonical_score: f64,
}

impl PrimaryCooperativeSnapshot {
    /// Probes primary state + dodecatiad live at `now_ts` (epoch seconds).
    pub fn probe(config: &GemeloConfig, now_ts: f64) -> Self {
        let primary_payload = read_json(&config.primary_state_path).unwrap_or(Value::Null);
        let live_payload = read_json(&config.dodecatiad_live_path).unwrap_or(Value::Null);

        let primary_ts = primary_payload
            .get("timestamp")
            .and_then(iso_to_epoch)
            .unwrap_or(0.0);
        let age_s = if primary_ts > 0.0 {
            Some((now_ts - primary_ts).max(0.0))
        } else {
            None
        };

        let sigma = primary_payload
            .get("sigma")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        let maat = primary_payload
            .get("maat")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        let operator_verdict = primary_payload
            .get("mesh_operator_inference_surface")
            .and_then(|m| m.get("operator_verdict"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let distributed_supportive = matches!(
            operator_verdict.as_str(),
            "reduced_load_sustained_distributed" | "protect_interactive_demote_heavy_autonomous"
        );

        let primary_writer = primary_payload
            .get("writer_source")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let canonical_source = live_payload
            .get("canonical_source")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let canonical_score = live_payload
            .get("canonical_score")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);

        let is_primary_writer = matches!(
            primary_writer.as_str(),
            "sovereign_primary" | "sovereign_primary_rust_shadow"
        );
        let canonical_ok = canonical_source.is_empty()
            || matches!(
                canonical_source.as_str(),
                "sovereign_primary" | "sovereign_primary_rust_shadow" | "sovereign_gemelo_54"
            );

        let healthy = is_primary_writer
            && age_s.map(|a| a <= config.healthy_window_s).unwrap_or(false)
            && sigma >= 0.85
            && maat >= 0.55
            && canonical_ok;
        let standby_eligible = is_primary_writer
            && age_s.map(|a| a <= config.standby_window_s).unwrap_or(false)
            && (sigma >= 0.60 || distributed_supportive)
            && maat >= 0.50
            && canonical_ok;

        Self {
            healthy,
            standby_eligible,
            primary_path: config.primary_state_path.display().to_string(),
            primary_payload,
            primary_age_s: age_s,
            primary_writer,
            sigma,
            maat,
            canonical_source,
            canonical_score,
        }
    }
}

// ---------------------------------------------------------------------------
// Contract report (federative persistence invariants)
// ---------------------------------------------------------------------------

/// The 5 federative persistence invariants verified each observer tick.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GemeloContractStatus {
    /// gemelo state file exists and `writer_source == "sovereign_gemelo_54"`.
    pub decoupled_but_linked: bool,
    /// gemelo snapshot freshness ≤ `fresh_enough_threshold_s`.
    pub fresh_enough: bool,
    /// `writers["sovereign_gemelo_54"]` present in `dodecatiad_live.json`.
    pub writer_visible_in_live: bool,
    /// canonical writer is NOT the gêmeo, yet the gêmeo is present.
    pub not_canonical_but_present: bool,
    /// `same_snapshot_collision == false`: gemelo and main snapshots are
    /// distinct files with distinct writer stamps (never a shared path).
    pub same_snapshot_collision: bool,
}

/// Full contract monitor report — parity with
/// `monitor_gemelo_persistence_contract.py` payload.
#[derive(Debug, Clone)]
pub struct GemeloContractReport {
    pub status: GemeloContractStatus,
    pub freshness_seconds: [Option<f64>; 3],
    pub payload: Value,
}

impl GemeloContractReport {
    /// Builds + persists the contract report under
    /// `runtime_config/federative_gemelo_persistence_contract_monitor_latest.json`.
    pub fn verify_and_write(
        config: &GemeloConfig,
        now_ts: f64,
    ) -> std::io::Result<Self> {
        let gemelo_path = &config.gemelo_state_path;
        let main_path = &config.primary_state_path;
        let live_path = &config.dodecatiad_live_path;

        let gemelo = read_json(gemelo_path).unwrap_or(Value::Null);
        let main_state = read_json(main_path).unwrap_or(Value::Null);
        let live = read_json(live_path).unwrap_or(Value::Null);
        let writers = live.get("writers").cloned().unwrap_or(json!({}));
        let live_gemelo = writers
            .get("sovereign_gemelo_54")
            .cloned()
            .unwrap_or(Value::Null);

        let gemelo_fresh = freshness_seconds(gemelo_path, &gemelo, now_ts);
        let main_fresh = freshness_seconds(main_path, &main_state, now_ts);
        let live_fresh = freshness_seconds(live_path, &live, now_ts);

        let axis_delta = |axis: &str| -> Option<f64> {
            let g = gemelo.get(axis).and_then(Value::as_f64)?;
            let l = live_gemelo.get(axis).and_then(Value::as_f64)?;
            Some((g - l).abs())
        };

        let canonical_source = live
            .get("canonical_source")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let writer_present = writers.get("sovereign_gemelo_54").is_some();
        let status = GemeloContractStatus {
            decoupled_but_linked: gemelo_path.exists()
                && gemelo.get("writer_source").and_then(Value::as_str)
                    == Some("sovereign_gemelo_54"),
            fresh_enough: gemelo_fresh
                .map(|f| f <= config.fresh_enough_threshold_s)
                .unwrap_or(false),
            writer_visible_in_live: writer_present,
            not_canonical_but_present: canonical_source != "sovereign_gemelo_54"
                && writer_present,
            same_snapshot_collision: paths_resolve_equal(gemelo_path, main_path),
        };

        let timestamp_utc = chrono::Utc::now().to_rfc3339();
        let payload = json!({
            "timestamp_utc": timestamp_utc,
            "phase": "gemelo_persistence_contract_monitor",
            "provenance": "real-data-local",
            "paths": {
                "gemelo_state": gemelo_path.display().to_string(),
                "main_state": main_path.display().to_string(),
                "dodecatiad_live": live_path.display().to_string(),
            },
            "materialization": {
                "gemelo_state_exists": gemelo_path.exists(),
                "main_state_exists": main_path.exists(),
                "live_exists": live_path.exists(),
            },
            "freshness_seconds": {
                "gemelo_state": gemelo_fresh,
                "main_state": main_fresh,
                "dodecatiad_live": live_fresh,
            },
            "gemelo_snapshot": {
                "writer_source": gemelo.get("writer_source").cloned().unwrap_or(Value::Null),
                "writer_role": gemelo.get("writer_role").cloned().unwrap_or(Value::Null),
                "phi_iit_nats": gemelo.get("phi_iit_nats").cloned().unwrap_or(Value::Null),
                "phi_transcendent": gemelo.get("phi_transcendent").cloned().unwrap_or(Value::Null),
                "psi": gemelo.get("psi").cloned().unwrap_or(Value::Null),
                "sigma": gemelo.get("sigma").cloned().unwrap_or(Value::Null),
                "epsilon": gemelo.get("epsilon").cloned().unwrap_or(Value::Null),
                "maat": gemelo.get("maat").cloned().unwrap_or(Value::Null),
                "betti_0": gemelo.get("betti_0").cloned().unwrap_or(Value::Null),
                "betti_1_spectral": gemelo.get("betti_1_spectral").cloned().unwrap_or(Value::Null),
            },
            "live_writer": {
                "canonical_source": live.get("canonical_source").cloned().unwrap_or(Value::Null),
                "federation_topology_state": live.get("federation_topology_state").cloned().unwrap_or(Value::Null),
                "cross_writer_coherence": live.get("cross_writer_coherence").cloned().unwrap_or(Value::Null),
                "gemelo_writer_present": writer_present,
                "gemelo_writer_snapshot": live_gemelo,
            },
            "axis_deltas_vs_live": {
                "psi": axis_delta("psi"),
                "sigma": axis_delta("sigma"),
                "maat": axis_delta("maat"),
            },
            "contract_status": {
                "decoupled_but_linked": status.decoupled_but_linked,
                "fresh_enough": status.fresh_enough,
                "writer_visible_in_live": status.writer_visible_in_live,
                "not_canonical_but_present": status.not_canonical_but_present,
                "same_snapshot_collision": status.same_snapshot_collision,
            },
            "summary": {
                "decoupled_but_linked": status.decoupled_but_linked,
                "fresh_enough": status.fresh_enough,
                "writer_visible_in_live": status.writer_visible_in_live,
                "same_snapshot_collision": status.same_snapshot_collision,
                "gemelo_state_exists": gemelo_path.exists(),
                "live_exists": live_path.exists(),
            },
            "boundary": {
                "scope": "gemelo persistence contract monitor with SQL-first persistence",
                "no_directional_causality_claim": true,
                "no_clinical_protocol_claim": true,
            },
            "platform_dependency_policy": {
                "component": "gemelo_persistence_contract_monitor",
                "core_owner": "local_silicon_hardware_kernel",
                "platform_dependency_policy": "local_kernel_only",
                "external_surfaces_mode": "standby",
                "external_surfaces_role": "attached_optional_agents",
                "external_surfaces_required": false,
                "ide_required": false,
                "extension_required": false,
                "third_party_platform_required": false,
            },
            "created_at_utc_iso": timestamp_utc,
            "status": "ok",
        });

        atomic_write_json(&config.contract_monitor_runtime_path, &payload)?;
        Ok(Self {
            status,
            freshness_seconds: [gemelo_fresh, main_fresh, live_fresh],
            payload,
        })
    }
}

// ---------------------------------------------------------------------------
// OMNIHOT1 NSH writer
// ---------------------------------------------------------------------------

/// Encodes `snapshot` via the canonical
/// [`omnimind_workspace_core::hot_memory::encode_omnihot1`] and writes the
/// `OMNIHOT1` frame atomically at `path` — verifiable via
/// `omnimind_shm::parse_omnihot1_slice` / `read_omnihot1_file`.
/// Returns the frame length in bytes.
pub fn write_omnihot1_frame(path: &Path, snapshot: &HotSnapshot) -> std::io::Result<usize> {
    let frame = encode_omnihot1(snapshot)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("bin.tmp");
    fs::File::create(&tmp)?.write_all(&frame)?;
    fs::rename(&tmp, path)?;
    Ok(frame.len())
}

/// Inflates a `gzip`-compressed payload (the `gzip+json` body of an
/// `OMNIHOT1` frame) back to raw JSON bytes — the surface-side counterpart
/// of [`write_omnihot1_frame`] for consumers that only hold the compressed
/// region.
pub fn inflate_gzip(compressed: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::new();
    GzDecoder::new(compressed).read_to_end(&mut out)?;
    Ok(out)
}

// ---------------------------------------------------------------------------
// Observer engine
// ---------------------------------------------------------------------------

/// The Gêmeo observer engine — holds config, septenary navigator, cycle
/// counter and last exported payload.
pub struct GemeloObserverState {
    pub config: GemeloConfig,
    pub septenary: SeptenaryNavigator,
    pub cycle_count: u64,
    pub last_payload: Option<Value>,
    pub last_contract: Option<GemeloContractReport>,
}

/// Outcome of one observer tick — everything the daemon persists.
#[derive(Debug, Clone)]
pub struct ObserverTickReport {
    pub cycle: u64,
    pub timestamp_utc: String,
    pub timestamp_epoch: f64,
    pub payload: Value,
    pub shadow: ShadowVerdict,
    pub septenary: SeptenaryCycleResult,
    pub sensors: SystemSensorsSnapshot,
    pub primary: PrimaryCooperativeSnapshot,
    pub nsh_published: bool,
    pub nsh_frame_bytes: usize,
    pub contract: Option<GemeloContractReport>,
}

impl GemeloObserverState {
    pub fn new(config: GemeloConfig) -> Self {
        Self {
            config,
            septenary: SeptenaryNavigator::default(),
            cycle_count: 0,
            last_payload: None,
            last_contract: None,
        }
    }

    /// Reads the kernel basal pulse JSON (primary path, then candidates).
    pub fn read_kernel_basal_pulse(&self) -> Value {
        if let Some(v) = read_json(&self.config.kernel_basal_path) {
            return v;
        }
        for cand in &self.config.kernel_basal_candidates {
            if let Some(v) = read_json(cand) {
                return v;
            }
        }
        Value::Null
    }

    /// Emits `kernel_basal_pulse_latest.json` natively when no fresh external
    /// producer exists, closing the autonomous `productive_standby` loop in Rust.
    pub fn write_kernel_basal_pulse_if_missing_or_stale(
        &self,
        timestamp_utc: &str,
        now_ts: f64,
        sensors: &SystemSensorsSnapshot,
        shadow: &ShadowVerdict,
        primary: &PrimaryCooperativeSnapshot,
    ) -> Result<bool, String> {
        if let Some(existing) = read_json(&self.config.kernel_basal_path) {
            if let Some(ts_str) = existing.get("timestamp_utc").and_then(Value::as_str) {
                if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(&ts_str.replace('Z', "+00:00")) {
                    let epoch = dt.timestamp_millis() as f64 / 1000.0;
                    if (now_ts - epoch).abs() < self.config.fresh_enough_threshold_s {
                        return Ok(false);
                    }
                }
            }
        }

        let pressure_idx = match sensors.pressure_level.as_str() {
            "critical" => 0.95,
            "high" => 0.75,
            "moderate" | "medium" => 0.45,
            _ => 0.15,
        };
        let collapse_idx = (sensors.swap_used_ratio * 0.6 + pressure_idx * 0.4).clamp(0.0, 1.0);
        let recovery_idx = (1.0 - collapse_idx).clamp(0.05, 1.0);
        let status = if pressure_idx >= 0.70 || sensors.swap_used_ratio >= 0.75 {
            "pressure"
        } else {
            "nominal"
        };
        let pulse = json!({
            "timestamp_utc": timestamp_utc,
            "source": "omnimind-shadow/gemelo_observer",
            "status": status,
            "standby_eligible": primary.standby_eligible,
            "kleene_gate": shadow.kleene_gate.as_i8(),
            "runtime_summary": {
                "pressure_level": sensors.pressure_level,
                "swap_used_percent": (sensors.swap_used_ratio * 100.0),
                "mem_used_pct": sensors.mem_used_pct,
            },
            "scale": {
                "crisis_pressure_index": pressure_idx,
                "collapse_risk_index": collapse_idx,
                "recovery_capacity_index": recovery_idx,
            }
        });
        atomic_write_json(&self.config.kernel_basal_path, &pulse)
            .map_err(|e| e.to_string())?;
        Ok(true)
    }

    /// Effective dodecatiad payload — the distributed live bridge first
    /// (`dodecatiad_live.json`), else the primary's embedded `dodecatiad`.
    pub fn effective_dodecatiad(&self, primary: &PrimaryCooperativeSnapshot) -> Value {
        if let Some(live) = read_json(&self.config.dodecatiad_live_path) {
            if live.as_object().map(|o| !o.is_empty()).unwrap_or(false) {
                return live;
            }
        }
        if primary.standby_eligible {
            if let Some(d) = primary.primary_payload.get("dodecatiad") {
                if d.as_object().map(|o| !o.is_empty()).unwrap_or(false) {
                    return d.clone();
                }
            }
        }
        Value::Null
    }

    /// Publishes the NSH `OMNIHOT1` observer frame — the 8-float
    /// `[healthy, standby, sigma, maat, phi, lexemes_n, pressure_code,
    /// swap_pct]` vector (parity with `_publish_observer_nsh`) plus the
    /// septenary membrane and shadow verdict inside a `modules` map.
    /// Publishes the NSH observer frame; many independent inputs mirror the Python API.
    #[allow(clippy::too_many_arguments)]
    pub fn publish_observer_nsh(
        &self,
        primary: &PrimaryCooperativeSnapshot,
        kernel_basal: &Value,
        transport_contract: &Value,
        shadow: &ShadowVerdict,
        septenary_membrane: &[f32],
        sensors: &SystemSensorsSnapshot,
        cycle: u64,
    ) -> (bool, usize) {
        let runtime = kernel_basal
            .get("runtime_summary")
            .cloned()
            .unwrap_or(Value::Null);
        let pressure_code = match sensors.pressure_level.as_str() {
            "nominal" | "low" => 0.0,
            "moderate" | "medium" => 1.0,
            "high" => 2.0,
            "critical" => 3.0,
            _ => -1.0,
        };
        let lexemes_n = transport_contract
            .get("active_lexemes")
            .and_then(Value::as_array)
            .map(|a| a.len() as f64)
            .unwrap_or(0.0);
        let primary_phi = primary
            .primary_payload
            .get("phi")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        let swap_pct = runtime
            .get("swap_used_percent")
            .and_then(Value::as_f64)
            .unwrap_or(sensors.swap_used_ratio * 100.0);
        let values = [
            if primary.healthy { 1.0 } else { 0.0 },
            if primary.standby_eligible { 1.0 } else { 0.0 },
            primary.sigma,
            primary.maat,
            primary_phi,
            lexemes_n,
            pressure_code,
            swap_pct,
        ];
        let mut module_vec: Vec<f32> = values.iter().map(|v| *v as f32).collect();
        module_vec.extend_from_slice(septenary_membrane);
        let trits: Vec<i8> = shadow
            .packed_tryte
            .to_trits()
            .iter()
            .map(|t| t.as_i8())
            .collect();

        // Canonical NSH snapshot: the 8-float observer vector + septenary
        // membrane ride as the `gemelo_observer` module embedding; the
        // Python-parity observer block travels inside `metadata`.
        let mut modules: HashMap<String, Vec<f32>> = HashMap::new();
        modules.insert("gemelo_observer".to_string(), module_vec);
        let mut observer_meta: HashMap<String, Value> = HashMap::new();
        observer_meta.insert("values".into(), json!(values));
        observer_meta.insert("healthy".into(), json!(primary.healthy));
        observer_meta.insert(
            "standby_eligible".into(),
            json!(primary.standby_eligible),
        );
        observer_meta.insert("sigma".into(), json!(primary.sigma));
        observer_meta.insert("maat".into(), json!(primary.maat));
        observer_meta.insert(
            "primary_age_s".into(),
            primary.primary_age_s.map(|v| json!(v)).unwrap_or(Value::Null),
        );
        observer_meta.insert(
            "pressure_level".into(),
            json!(sensors.pressure_level),
        );
        observer_meta.insert("active_lexemes_n".into(), json!(lexemes_n));
        observer_meta.insert("kleene_gate".into(), json!(shadow.kleene_gate.as_i8()));
        observer_meta.insert("syndrome_7".into(), json!(shadow.syndrome_7));
        observer_meta.insert("packed_tryte_trits".into(), json!(trits));
        observer_meta.insert("runtime_id".into(), json!("sovereign_gemelo_54q"));
        observer_meta.insert(
            "writer_role".into(),
            json!("federated_fallback_observer"),
        );
        let mut metadata: HashMap<String, HashMap<String, Value>> = HashMap::new();
        metadata.insert("gemelo_observer".to_string(), observer_meta);
        let mut writer_metadata: HashMap<String, WriterMeta> = HashMap::new();
        writer_metadata.insert(
            "gemelo_observer".to_string(),
            WriterMeta {
                ttl_s: (self.config.tick_interval_ms as f64 / 1000.0).max(1.0) * 3.0,
                written_at: epoch_now(),
                producer: "sovereign_gemelo_54".to_string(),
                generation: Some("sovereign_gemelo_54q".to_string()),
            },
        );
        let snapshot = HotSnapshot {
            cycle,
            producer: "sovereign_gemelo_54".to_string(),
            source_generation: Some("sovereign_gemelo_54q".to_string()),
            embedding_dim: 0,
            workspace_dir: self
                .config
                .nsh_shm_path
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
            module_count: modules.len(),
            history_size: 0,
            modules,
            metadata,
            writer_metadata,
            recent_cross_predictions: Vec::new(),
            history_tail: HashMap::new(),
            timestamp: epoch_now(),
            version: 1,
        };
        match write_omnihot1_frame(&self.config.nsh_shm_path, &snapshot) {
            Ok(n) => (true, n),
            Err(_) => (false, 0),
        }
    }

    /// Builds the `ShadowTelemetry` from real signals and evaluates the
    /// verdict — the 7-channel syndrome rides inside every tick payload.
    pub fn evaluate_shadow(
        &self,
        primary: &PrimaryCooperativeSnapshot,
        kernel_basal: &Value,
        dodecatiad: &Value,
        transport_contract: &Value,
        sensors: &SystemSensorsSnapshot,
        nsh_ok: bool,
    ) -> ShadowVerdict {
        let lexemes_empty = transport_contract
            .get("active_lexemes")
            .and_then(Value::as_array)
            .map(|a| a.is_empty())
            .unwrap_or(true);
        let dodecatiad_empty = !dodecatiad.is_object()
            || dodecatiad.as_object().map(|o| o.is_empty()).unwrap_or(true);
        let basal_empty = !kernel_basal.is_object()
            || kernel_basal.as_object().map(|o| o.is_empty()).unwrap_or(true);
        let primary_empty = !primary.primary_payload.is_object()
            || primary
                .primary_payload
                .as_object()
                .map(|o| o.is_empty())
                .unwrap_or(true);
        let primary_stale = primary
            .primary_age_s
            .map(|a| a > self.config.standby_window_s)
            .unwrap_or(true);

        // 7 channels: kernel, bridge, context, dodecatiad, net, llm, semantic.
        let channel_faults = [
            basal_empty,
            primary_empty,
            primary_stale,
            dodecatiad_empty,
            lexemes_empty,
            sensors.swap_used_ratio >= 0.75,
            sensors.pressure_level == "critical",
        ];
        let integrity_flags = [
            primary.healthy || primary.standby_eligible,
            sensors.swap_used_ratio < 0.75,
            primary.maat >= 0.50 || primary_empty,
            nsh_ok,
        ];
        let il_fresh_trit = if primary.healthy {
            MeasurementStatus::Measured
        } else if primary.standby_eligible {
            MeasurementStatus::Stale
        } else {
            MeasurementStatus::Absent
        }
        .to_trit();
        evaluate_shadow_verdict(&ShadowTelemetry {
            channel_faults,
            pressure_trit: sensors.pressure_trit,
            thermal_trit: sensors.thermal_trit,
            il_fresh_trit,
            shm_ok_trit: if nsh_ok { Trit::Pos } else { Trit::Neg },
            integrity_flags,
        })
    }

    /// Executes one full observer tick — port of the loop body inside
    /// `_run_gemelo_observer_mode`.
    pub fn tick(&mut self) -> std::io::Result<ObserverTickReport> {
        self.cycle_count += 1;
        let cycle = self.cycle_count;
        let now_ts = epoch_now();
        let timestamp_utc = chrono::Utc::now().to_rfc3339();

        let sensors = SystemSensorsSnapshot::collect();
        let primary = PrimaryCooperativeSnapshot::probe(&self.config, now_ts);
        let kernel_basal = self.read_kernel_basal_pulse();
        let dodecatiad = self.effective_dodecatiad(&primary);
        let houses = dodecatiad.get("houses").cloned().unwrap_or(json!({}));
        let transport_contract = build_lexeme_transport_contract(
            "sovereign_gemelo_54",
            "federated_fallback_observer",
            &houses,
            &self.config.runtime_config_dir,
        );

        // Septenary cycle driven by the sigma channel; the 7-step result and
        // the shadow syndrome are embedded in the exported payload.
        let sigma_signal = primary.sigma.clamp(0.0, 1.0);
        let u = ((cycle as f64) * 0.618_033_988_749_894_9).fract();
        let septenary = self
            .septenary
            .run_cycle_with_draw(sigma_signal, u);
        let septenary_membrane = self.septenary.to_membrane_embedding(16);

        // NSH publish BEFORE verdict so `intent_valid` reflects the real write.
        let (nsh_published, nsh_frame_bytes) = self.publish_observer_nsh(
            &primary,
            &kernel_basal,
            &transport_contract,
            // provisional verdict only for the frame; the exported one is final
            &self.evaluate_shadow(
                &primary,
                &kernel_basal,
                &dodecatiad,
                &transport_contract,
                &sensors,
                true,
            ),
            &septenary_membrane,
            &sensors,
            cycle,
        );
        let shadow = self.evaluate_shadow(
            &primary,
            &kernel_basal,
            &dodecatiad,
            &transport_contract,
            &sensors,
            nsh_published,
        );

        let payload = self.build_observer_payload(
            cycle,
            &timestamp_utc,
            &primary,
            &kernel_basal,
            &dodecatiad,
            &transport_contract,
            &septenary,
            &shadow,
            &sensors,
            nsh_published,
            nsh_frame_bytes,
        );
        atomic_write_json(&self.config.gemelo_state_path, &payload)?;
        let _ = self.write_kernel_basal_pulse_if_missing_or_stale(
            &timestamp_utc,
            now_ts,
            &sensors,
            &shadow,
            &primary,
        );

        self.update_live_writer(&payload, &dodecatiad, cycle, now_ts)?;
        let contract = GemeloContractReport::verify_and_write(&self.config, now_ts).ok();

        self.last_payload = Some(payload.clone());
        self.last_contract = contract.clone();

        Ok(ObserverTickReport {
            cycle,
            timestamp_utc,
            timestamp_epoch: now_ts,
            payload,
            shadow,
            septenary,
            sensors,
            primary,
            nsh_published,
            nsh_frame_bytes,
            contract,
        })
    }

    /// The observer state payload — parity with `_export_gemelo_observer_state`.
    #[allow(clippy::too_many_arguments)]
    fn build_observer_payload(
        &self,
        cycle: u64,
        timestamp_utc: &str,
        primary: &PrimaryCooperativeSnapshot,
        kernel_basal: &Value,
        dodecatiad: &Value,
        transport_contract: &Value,
        septenary: &SeptenaryCycleResult,
        shadow: &ShadowVerdict,
        sensors: &SystemSensorsSnapshot,
        nsh_published: bool,
        nsh_frame_bytes: usize,
    ) -> Value {
        let houses = dodecatiad.get("houses").cloned().unwrap_or(json!({}));
        let frameworks = dodecatiad
            .get("frameworks")
            .or_else(|| dodecatiad.get("phi_frameworks"))
            .cloned()
            .unwrap_or(json!({}));
        let lexemes = transport_contract
            .get("active_lexemes")
            .cloned()
            .unwrap_or(json!([]));
        let lexemes_n = lexemes.as_array().map(|a| a.len()).unwrap_or(0);
        let status = dodecatiad
            .get("status")
            .and_then(Value::as_str)
            .or_else(|| {
                dodecatiad
                    .get("body_activity_status")
                    .and_then(Value::as_str)
            })
            .map(String::from)
            .unwrap_or_else(|| {
                if primary.healthy {
                    "sovereign_soma_active".to_string()
                } else {
                    "observer_standby".to_string()
                }
            });
        let trits: Vec<i8> = shadow
            .packed_tryte
            .to_trits()
            .iter()
            .map(|t| t.as_i8())
            .collect();
        let standby_surface: Map<String, Value> = primary
            .clone()
            .into_surface_map()
            .into_iter()
            .filter(|(k, _)| k != "primary_payload")
            .collect();

        json!({
            "timestamp": timestamp_utc,
            "subject_process_id": "omnimind_silicon_subject",
            "sovereign_mesh_identity": "single_subject_dual_organs",
            "writer_source": "sovereign_gemelo_54",
            "writer_role": "federated_fallback_observer",
            "writer_organ_role": "bridge_quantum_fallback_observer",
            "runtime_id": "sovereign_gemelo_54q",
            "contract_mode": "observer_fallback",
            "observer_mode": true,
            "status": status,
            "body_activity_status": status,
            "body_activity_state": status,
            "pressure_status": status,
            "pressure_level": sensors.pressure_level,
            "sovereign_authority_mode": if primary.healthy {
                "observer_when_primary_healthy"
            } else {
                "observer_when_primary_standby_eligible"
            },
            "observer_backend": {
                "mode": "primary_snapshot_basal_lexeme_nsh",
                "nsh_enabled": nsh_published,
                "nsh_path": self.config.nsh_shm_path.display().to_string(),
                "nsh_frame_bytes": nsh_frame_bytes,
                "observer_poll_interval_s": self.config.tick_interval_ms as f64 / 1000.0,
                "kernel_basal_candidates": self.config.kernel_basal_candidates
                    .iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
            },
            "phi": get_f64(&houses, &["phi"]).unwrap_or(0.0),
            "phi_iit_normalized": frameworks.get("phi_iit_normalized").cloned().unwrap_or(Value::Null),
            "phi_iit_nats": frameworks.get("phi_iit_nats").cloned().unwrap_or(Value::Null),
            "phi_transcendent": frameworks.get("phi_transcendent").cloned().unwrap_or(Value::Null),
            "psi": get_f64(&houses, &["psi"]).unwrap_or(0.0),
            "sigma": if primary.sigma != 0.0 { primary.sigma } else { get_f64(&houses, &["sigma"]).unwrap_or(0.0) },
            "epsilon": get_f64(&houses, &["epsilon"]).unwrap_or(0.0),
            "maat": if primary.maat != 0.0 { primary.maat } else { get_f64(&houses, &["maat"]).unwrap_or(0.0) },
            "omega_raw": get_f64(&houses, &["omega"]).unwrap_or(0.0),
            "gamma_raw": get_f64(&houses, &["gamma"]).unwrap_or(0.0),
            "betti_0": get_f64(&houses, &["betti_0"]).or_else(|| dodecatiad.get("betti_0").and_then(Value::as_f64)).unwrap_or(0.0),
            "betti_1_spectral": get_f64(&houses, &["betti_1_spectral"]).or_else(|| dodecatiad.get("betti_1_spectral").and_then(Value::as_f64)).unwrap_or(0.0),
            "cycle": cycle,
            "shadow_twin_cycle": Value::Null,
            "cycle_lineage": {
                "daemon_cycle": cycle,
                "shadow_twin_cycle": Value::Null,
            },
            "source": "observer_fallback",
            "provenance": {
                "loop_daemon": "omnimind-shadow/sovereign_gemelo_54",
                "shadow_twin_loop": false,
                "primary_loop_daemon": "integration-loop",
                "primary_loop_topic": "integration.cycle",
                "note": "observer mode runs no local integration loop; this cycle is an observer tick, not the primary integration-loop daemon's cycle.",
            },
            "transport_law": transport_contract.get("mode").cloned().unwrap_or(json!("lexeme-first")),
            "lexeme_first_transport": transport_contract.get("mode").and_then(Value::as_str) == Some("lexeme-first"),
            "lalangue_surface_enabled": transport_contract.get("lalangue_surface_enabled").cloned().unwrap_or(json!(true)),
            "lexicum_federation": transport_contract.get("lexicum_federation").cloned().unwrap_or(json!({})),
            "active_lexemes": lexemes,
            "active_lexemes_n": lexemes_n,
            "body_representative_lexemes": transport_contract.get("body_representative_lexemes").cloned().unwrap_or(json!([])),
            "body_representative_lexemes_n": transport_contract.get("body_representative_lexemes").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0),
            "body_distribution_faces": transport_contract.get("body_distribution_faces").cloned().unwrap_or(json!({})),
            "body_distribution_retention_classes": transport_contract.get("body_distribution_retention_classes").cloned().unwrap_or(json!({})),
            "body_source_agents_top": transport_contract.get("body_source_agents_top").cloned().unwrap_or(json!([])),
            "transport_active_limit": transport_contract.get("transport_active_limit").cloned().unwrap_or(json!(48)),
            "body_representative_limit": transport_contract.get("body_representative_limit").cloned().unwrap_or(json!(192)),
            "transport_representation_policy": transport_contract.get("transport_representation_policy").cloned().unwrap_or(json!("short_header_plus_body_distribution")),
            "dominant_affect_token": transport_contract.get("dominant_affect_token").cloned().unwrap_or(Value::Null),
            "dominant_affect_score": transport_contract.get("dominant_affect_score").cloned().unwrap_or(Value::Null),
            "interpretive_lexemes": transport_contract.get("interpretive_lexemes").cloned().unwrap_or(json!([])),
            "transport_headers": transport_contract.get("transport_headers").cloned().unwrap_or(json!({})),
            "upstream_proxy_chain": transport_contract.get("upstream_proxy_chain").cloned().unwrap_or(json!([])),
            "proxy_mediator_runtime": primary.primary_payload.get("proxy_mediator_runtime").cloned().unwrap_or(Value::Null),
            "mesh_operator_inference_surface": primary.primary_payload.get("mesh_operator_inference_surface").cloned().unwrap_or(Value::Null),
            "dodecatiad": dodecatiad,
            "pulse_cadence": {
                "observer_mode": true,
                "observer_poll_interval_s": self.config.tick_interval_ms as f64 / 1000.0,
                "primary_cooperative_standby": Value::Object(standby_surface.clone()),
                "kernel_basal_path": self.config.kernel_basal_path.display().to_string(),
                "nsh_enabled": nsh_published,
            },
            "cadence": {
                "observer_mode": true,
                "observer_poll_interval_s": self.config.tick_interval_ms as f64 / 1000.0,
                "nsh_enabled": nsh_published,
            },
            "primary_cooperative_standby": Value::Object(standby_surface),
            "kernel_basal_pulse": kernel_basal,
            "kernel_basal_summary": kernel_basal.get("runtime_summary").cloned().unwrap_or(json!({})),
            "quantum_runtime": {
                "runtime_id": "sovereign_gemelo_54q",
                "profile_name": "bridge_54q",
                "structural_qubits": 54,
                "writer_source": "sovereign_gemelo_54",
                "writer_role": "federated_fallback_observer",
                "internal_only": true,
                "available": true,
                "timestamp": timestamp_utc,
            },
            "swap_used_gb": sensors.swap_used_gb,
            "cpu_temp": sensors.max_cpu_temp_c,
            "sensors": serde_json::to_value(sensors).unwrap_or(Value::Null),
            "septenary": {
                "action": septenary.action.as_str(),
                "cycle_type": format!("{:?}", septenary.cycle_type),
                "cycle": septenary.cycle,
                "rsi_abs": septenary.rsi_abs,
                "thermo_abs": septenary.thermo_abs,
            },
            "shadow_verdict": {
                "kleene_gate": shadow.kleene_gate.as_i8(),
                "syndrome_7": shadow.syndrome_7,
                "faulty_channel": shadow.faulty_channel,
                "integrity_codeword": shadow.integrity_codeword,
                "integrity_corrected": shadow.integrity_corrected,
                "packed_tryte_trits": trits,
                "advisory_hold": shadow.advisory_hold,
            },
        })
    }

    /// Updates `writers["sovereign_gemelo_54"]` inside
    /// `dodecatiad_live.json` with a distinct timestamp and content hash
    /// (never `canonical_source` — the gêmeo stays a federated, decoupled
    /// writer: `same_snapshot_collision == false`).
    pub fn update_live_writer(
        &self,
        payload: &Value,
        dodecatiad: &Value,
        cycle: u64,
        now_ts: f64,
    ) -> std::io::Result<()> {
        let mut live = read_json(&self.config.dodecatiad_live_path).unwrap_or(json!({}));
        if !live.is_object() {
            live = json!({});
        }
        let payload_sha = format!("{:x}", Sha256::digest(serde_json::to_vec(payload)?));
        let houses = dodecatiad.get("houses").cloned().unwrap_or(json!({}));
        let writer_role = payload
            .get("writer_role")
            .and_then(Value::as_str)
            .unwrap_or("federated_fallback_observer");
        let observer_mode = payload
            .get("observer_mode")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let writer_entry = json!({
            "writer_source": "sovereign_gemelo_54",
            "writer_role": writer_role,
            "runtime_id": "sovereign_gemelo_54q",
            "timestamp": now_ts,
            "cycle": cycle,
            "status": payload.get("status").cloned().unwrap_or(Value::Null),
            "observer_mode": observer_mode,
            "contract_mode": if observer_mode { "observer_fallback" } else { "federated_fallback" },
            "writer_hash_sha256": &payload_sha[..16.min(payload_sha.len())],
            "phi": payload.get("phi").cloned().unwrap_or(Value::Null),
            "psi": payload.get("psi").cloned().unwrap_or(Value::Null),
            "sigma": payload.get("sigma").cloned().unwrap_or(Value::Null),
            "epsilon": payload.get("epsilon").cloned().unwrap_or(Value::Null),
            "maat": payload.get("maat").cloned().unwrap_or(Value::Null),
            "houses": houses,
            "phi_frameworks": dodecatiad.get("frameworks").cloned().unwrap_or(json!({})),
            "topology": dodecatiad.get("topology").cloned().unwrap_or(json!({})),
            "temporal_internal_scale": dodecatiad.get("temporal_internal_scale").cloned().unwrap_or(json!({})),
            "provenance": "real-data-local",
            "cn_status": if observer_mode {
                "observer_degraded_decoupled"
            } else {
                "native_cycle_decoupled"
            },
            "epoca": dodecatiad.get("epoca").cloned().unwrap_or(Value::Null),
        });
        let mut writers = live
            .get("writers")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        writers.insert("sovereign_gemelo_54".to_string(), writer_entry);
        live["writers"] = Value::Object(writers);
        if live.get("canonical_source").is_none() {
            live["canonical_source"] = json!("sovereign_primary");
        }
        atomic_write_json(&self.config.dodecatiad_live_path, &live)
    }
}

impl PrimaryCooperativeSnapshot {
    /// Surface map for `primary_cooperative_standby` (excludes the bulky
    /// `primary_payload` body, added separately by callers when needed).
    fn into_surface_map(self) -> Map<String, Value> {
        let mut m = Map::new();
        m.insert("healthy".into(), json!(self.healthy));
        m.insert("standby_eligible".into(), json!(self.standby_eligible));
        m.insert("primary_path".into(), json!(self.primary_path));
        m.insert("primary_age_s".into(), self.primary_age_s.map(|v| json!(v)).unwrap_or(Value::Null));
        m.insert("primary_writer".into(), json!(self.primary_writer));
        m.insert("sigma".into(), json!(self.sigma));
        m.insert("maat".into(), json!(self.maat));
        m.insert("canonical_source".into(), json!(self.canonical_source));
        m.insert("canonical_score".into(), json!(self.canonical_score));
        m
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Best-effort JSON object read (`{}` → `None` semantics: absent → `None`).
pub fn read_json(path: &Path) -> Option<Value> {
    let s = fs::read_to_string(path).ok()?;
    let v: Value = serde_json::from_str(&s).ok()?;
    if v.is_object() {
        Some(v)
    } else {
        None
    }
}

/// Parses an ISO-8601/RFC-3339 string or epoch number into epoch seconds.
pub fn iso_to_epoch(value: &Value) -> Option<f64> {
    if let Some(n) = value.as_f64() {
        if n > 0.0 {
            return Some(n);
        }
    }
    let s = value.as_str()?.trim().replace('Z', "+00:00");
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(&s) {
        return Some(dt.timestamp() as f64 + dt.timestamp_subsec_nanos() as f64 * 1e-9);
    }
    if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(&s, "%Y-%m-%dT%H:%M:%S%.f") {
        return Some(dt.and_utc().timestamp() as f64);
    }
    if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(&s, "%Y-%m-%d %H:%M:%S%.f") {
        return Some(dt.and_utc().timestamp() as f64);
    }
    None
}

/// Seconds since the payload's `timestamp` (fallback: file mtime).
pub fn freshness_seconds(path: &Path, payload: &Value, now_ts: f64) -> Option<f64> {
    if let Some(ts) = payload.get("timestamp").and_then(iso_to_epoch) {
        return Some((now_ts - ts).max(0.0));
    }
    if let Some(ts) = payload.get("timestamp_utc").and_then(iso_to_epoch) {
        return Some((now_ts - ts).max(0.0));
    }
    if let Some(ts) = payload.get("timestamp_epoch").and_then(Value::as_f64) {
        return Some((now_ts - ts).max(0.0));
    }
    let meta = fs::metadata(path).ok()?;
    let mtime = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs_f64();
    Some((now_ts - mtime).max(0.0))
}

/// `true` iff both paths resolve to the same canonical file.
fn paths_resolve_equal(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Extracts a finite `f64` walking nested keys.
fn get_f64(root: &Value, keys: &[&str]) -> Option<f64> {
    let mut cur = root;
    for k in keys {
        cur = cur.get(*k)?;
    }
    cur.as_f64().filter(|v| v.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_config(mode: GemeloOperatingMode) -> (tempfile::TempDir, GemeloConfig) {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = GemeloConfig::for_project_root(dir.path());
        cfg.nsh_shm_path = dir.path().join("nsh.bin");
        cfg.mode = mode;
        cfg.kernel_basal_path = dir.path().join("kernel_basal.json");
        cfg.kernel_basal_candidates = vec![];
        (dir, cfg)
    }

    fn write_primary(config: &GemeloConfig, age_s: f64, sigma: f64, maat: f64) {
        let ts = epoch_now() - age_s;
        let iso = chrono::DateTime::from_timestamp(ts as i64, 0)
            .unwrap()
            .to_rfc3339();
        let payload = json!({
            "timestamp": iso,
            "writer_source": "sovereign_primary",
            "sigma": sigma,
            "maat": maat,
            "phi": 12.5,
            "psi": 1.2,
            "epsilon": 0.4,
        });
        atomic_write_json(&config.primary_state_path, &payload).unwrap();
    }

    fn write_live(config: &GemeloConfig) {
        let live = json!({
            "canonical_source": "sovereign_primary",
            "canonical_score": 0.9,
            "writers": {},
            "houses": {"phi": 10.0, "psi": 1.0, "sigma": 0.9, "epsilon": 0.3, "maat": 0.8},
            "frameworks": {"phi_iit_normalized": 0.5, "phi_iit_nats": 7.5, "phi_transcendent": 60.0},
        });
        atomic_write_json(&config.dodecatiad_live_path, &live).unwrap();
    }

    #[test]
    fn transport_contract_has_48_lexemes_and_headers() {
        let (dir, cfg) = tmp_config(GemeloOperatingMode::ObserverOnly);
        let c = build_lexeme_transport_contract(
            "sovereign_gemelo_54",
            "federated_fallback_observer",
            &json!({"lambda": 0.7, "maat": 0.8}),
            &cfg.runtime_config_dir,
        );
        let lexemes = c["active_lexemes"].as_array().unwrap();
        assert_eq!(lexemes.len(), 48);
        assert_eq!(c["mode"], "lexeme-first");
        assert_eq!(c["lalangue_surface_enabled"], true);
        assert_eq!(c["transport_headers"]["X-Sovereign-Transport"], "LEXEME-FIRST");
        assert!(c["transport_headers"]["X-Sovereign-Lexemes"]
            .as_str()
            .unwrap()
            .contains("maa-afex-saturation"));
        let _ = dir;
    }

    #[test]
    fn primary_probe_healthy_and_stale() {
        let (_dir, cfg) = tmp_config(GemeloOperatingMode::ObserverOnly);
        write_live(&cfg);
        write_primary(&cfg, 5.0, 0.95, 0.8);
        let p = PrimaryCooperativeSnapshot::probe(&cfg, epoch_now());
        assert!(p.healthy && p.standby_eligible);
        assert!(p.primary_age_s.unwrap() < 60.0);

        write_primary(&cfg, 5000.0, 0.95, 0.8);
        let stale = PrimaryCooperativeSnapshot::probe(&cfg, epoch_now());
        assert!(!stale.healthy && !stale.standby_eligible);
    }

    #[test]
    fn observer_tick_writes_state_nsh_and_contract() {
        let (_dir, cfg) = tmp_config(GemeloOperatingMode::ObserverOnly);
        write_live(&cfg);
        write_primary(&cfg, 5.0, 0.95, 0.8);
        atomic_write_json(&cfg.kernel_basal_path, &json!({"runtime_summary": {"pressure_level": "low", "swap_used_percent": 1.0}})).unwrap();

        let mut obs = GemeloObserverState::new(cfg.clone());
        let report = obs.tick().unwrap();

        // state JSON exported
        assert!(cfg.gemelo_state_path.exists());
        let state: Value = serde_json::from_str(&fs::read_to_string(&cfg.gemelo_state_path).unwrap()).unwrap();
        assert_eq!(state["writer_source"], "sovereign_gemelo_54");
        assert_eq!(state["writer_role"], "federated_fallback_observer");
        assert_eq!(state["runtime_id"], "sovereign_gemelo_54q");
        assert_eq!(state["observer_mode"], true);
        assert_eq!(state["transport_law"], "lexeme-first");
        assert_eq!(state["lalangue_surface_enabled"], true);
        assert_eq!(state["active_lexemes_n"], 48);
        assert_eq!(state["observer_backend"]["mode"], "primary_snapshot_basal_lexeme_nsh");
        assert_eq!(state["sovereign_authority_mode"], "observer_when_primary_healthy");

        // NSH frame parses via omnimind_shm
        assert!(report.nsh_published && report.nsh_frame_bytes > 16);
        let snap = omnimind_shm::read_omnihot1_file(&cfg.nsh_shm_path, 0, cfg.nsh_max_bytes).unwrap();
        assert_eq!(snap.header.cycle, Some(1));
        assert_eq!(snap.payload_json["producer"], "sovereign_gemelo_54");
        assert_eq!(snap.payload_json["module_count"], 1);
        assert_eq!(
            snap.payload_json["metadata"]["gemelo_observer"]["active_lexemes_n"],
            48.0
        );
        assert!(snap.payload_json["modules"]["gemelo_observer"].is_array());

        // Independent wire check: inflate the raw compressed region.
        let raw = fs::read(&cfg.nsh_shm_path).unwrap();
        let hlen = u32::from_be_bytes([raw[8], raw[9], raw[10], raw[11]]) as usize;
        let inflated = crate::observer::inflate_gzip(&raw[16 + hlen..]).unwrap();
        let inflated_json: Value = serde_json::from_slice(&inflated).unwrap();
        assert_eq!(inflated_json["producer"], "sovereign_gemelo_54");

        // live writer updated + canonical preserved
        let live: Value = serde_json::from_str(&fs::read_to_string(&cfg.dodecatiad_live_path).unwrap()).unwrap();
        assert!(live["writers"]["sovereign_gemelo_54"].is_object());
        assert_eq!(live["canonical_source"], "sovereign_primary");
        let w = &live["writers"]["sovereign_gemelo_54"];
        assert_eq!(w["writer_role"], "federated_fallback_observer");
        assert!(w["writer_hash_sha256"].as_str().unwrap().len() >= 8);

        // contract report: all 5 invariants verified
        let contract = report.contract.expect("contract report");
        assert!(contract.status.decoupled_but_linked);
        assert!(contract.status.fresh_enough);
        assert!(contract.status.writer_visible_in_live);
        assert!(contract.status.not_canonical_but_present);
        assert!(!contract.status.same_snapshot_collision);

        // septenary + shadow in payload (syndrome_7 depends on live host /proc pressure, must be valid 0..=7)
        assert!(report.payload["septenary"]["action"].is_string());
        let syn = report.payload["shadow_verdict"]["syndrome_7"]
            .as_u64()
            .expect("syndrome_7 must be integer");
        assert!(syn <= 7, "syndrome_7 out of Hamming [7,4] range: {syn}");
    }

    #[test]
    fn contract_report_detects_collision_and_missing_writer() {
        let (_dir, mut cfg) = tmp_config(GemeloOperatingMode::ObserverOnly);
        // collision: gemelo path == main path
        let shared = cfg.project_root.join("same.json");
        cfg.gemelo_state_path = shared.clone();
        cfg.primary_state_path = shared;
        write_live(&cfg);
        atomic_write_json(&cfg.gemelo_state_path, &json!({"timestamp": chrono::Utc::now().to_rfc3339(), "writer_source": "sovereign_gemelo_54"})).unwrap();
        let report = GemeloContractReport::verify_and_write(&cfg, epoch_now()).unwrap();
        assert!(report.status.same_snapshot_collision);
        assert!(!report.status.writer_visible_in_live);
        assert!(cfg.contract_monitor_runtime_path.exists());
    }
}
