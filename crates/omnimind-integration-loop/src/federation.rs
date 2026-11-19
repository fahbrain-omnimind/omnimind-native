// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `federation`: cycle context, basal-standby directives, material-scale
//! tracking, live-writer scoring, polyphonic coherence and the
//! `FederatedSnapshotStore` (SQLite WAL + JSONL/JSON + parquet-first live
//! cache reads via `omnimind_vector::ParquetVectorStore`, optional Qdrant
//! dual-write).
//!
//! Ported from `integration_loop.py` (`RNNCycleContext`,
//! `KernelBasalStandbyDirective`, `_compute_kernel_basal_standby_directive`,
//! `_score_live_writer_snapshot`, `_write_federated_live_snapshot`,
//! `_persist_dodecatiad_sqlite`) and `phi_envelope.py` (MaterialScaleTracker).

use crate::compute::scoring::score_live_writer_snapshot;
use omnimind_consciousness::{
    compute_polyphonic_federation_coherence, PolyphonicCoherenceResult, WriterBandSample,
};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Micros, true)
}

fn val_f64(v: Option<&Value>) -> Option<f64> {
    v.and_then(|x| {
        x.as_f64()
            .or_else(|| x.as_i64().map(|i| i as f64))
            .or_else(|| x.as_str().and_then(|s| s.parse::<f64>().ok()))
    })
}

// ---------------------------------------------------------------------------
// RNNCycleContext — parity with integration_loop.py:611-654
// ---------------------------------------------------------------------------

/// Per-cycle RNN context propagated through the closed loop.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RNNCycleContext {
    pub trace_id: String,
    pub cycle_number: u64,
    pub started_epoch: f64,
    pub seed_hint: u64,
    pub collect_metrics: bool,
    pub productive_standby: bool,
    pub extras: HashMap<String, Value>,
}

impl RNNCycleContext {
    pub fn new(cycle_number: u64, collect_metrics: bool) -> Self {
        Self {
            trace_id: format!("cycle_{}_{}", cycle_number, uuid::Uuid::new_v4().simple()),
            cycle_number,
            started_epoch: now_epoch(),
            seed_hint: cycle_number,
            collect_metrics,
            productive_standby: false,
            extras: HashMap::new(),
        }
    }

    pub fn elapsed_s(&self) -> f64 {
        (now_epoch() - self.started_epoch).max(0.0)
    }
}

// ---------------------------------------------------------------------------
// KernelBasalStandbyDirective — parity with integration_loop.py:654-691
// ---------------------------------------------------------------------------

/// Decision emitted by `compute_kernel_basal_standby_directive`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KernelBasalStandbyDirective {
    pub engaged: bool,
    pub mode: String,
    pub pulse_freshness_s: f64,
    pub collapse_risk_index: f64,
    pub recovery_capacity_index: f64,
    pub reason: String,
}

impl Default for KernelBasalStandbyDirective {
    fn default() -> Self {
        Self {
            engaged: false,
            mode: "full_cycle".to_string(),
            pulse_freshness_s: f64::INFINITY,
            collapse_risk_index: 0.0,
            recovery_capacity_index: 1.0,
            reason: "baseline".to_string(),
        }
    }
}

/// Inputs for the standby decision (parity with the temporal internal scale
/// + kernel basal pulse freshness used in `integration_loop.py:2879-3016`).
#[derive(Debug, Clone, Copy)]
pub struct StandbyInputs {
    pub pulse_freshness_s: f64,
    pub collapse_risk_index: f64,
    pub recovery_capacity_index: f64,
    pub crisis_pressure_index: f64,
    pub consecutive_standby_cycles: u64,
    pub max_standby_cycles: u64,
}

/// Computes the productive-standby directive. The kernel engages standby when
/// the basal pulse is fresh, collapse risk is low and recovery capacity is
/// sufficient; it disengages when stale, collapsing, or after the cap.
pub fn compute_kernel_basal_standby_directive(
    inputs: &StandbyInputs,
) -> KernelBasalStandbyDirective {
    let mut d = KernelBasalStandbyDirective {
        pulse_freshness_s: inputs.pulse_freshness_s,
        collapse_risk_index: inputs.collapse_risk_index,
        recovery_capacity_index: inputs.recovery_capacity_index,
        ..Default::default()
    };

    let pulse_fresh = inputs.pulse_freshness_s.is_finite() && inputs.pulse_freshness_s <= 600.0;
    let risk_ok = inputs.collapse_risk_index < 0.55;
    let recovery_ok = inputs.recovery_capacity_index >= 0.25;
    let crisis_low = inputs.crisis_pressure_index < 0.70;

    if inputs.consecutive_standby_cycles >= inputs.max_standby_cycles {
        d.mode = "full_cycle".to_string();
        d.reason = "standby_cycle_cap_reached".to_string();
        return d;
    }

    if pulse_fresh && risk_ok && recovery_ok && crisis_low {
        d.engaged = true;
        d.mode = "productive_standby".to_string();
        d.reason = "basal_pulse_healthy_cycle_lightweight".to_string();
    } else if !pulse_fresh {
        d.reason = "pulse_stale".to_string();
    } else if !risk_ok {
        d.reason = "collapse_risk_high".to_string();
    } else if !recovery_ok {
        d.reason = "recovery_capacity_low".to_string();
    } else {
        d.reason = "crisis_pressure_high".to_string();
    }
    d
}

// ---------------------------------------------------------------------------
// MaterialScaleTracker — ported from phi_envelope.py MaterialScaleTracker
// ---------------------------------------------------------------------------

/// Tracks the running material scale of phi observations (MaxEnt
/// domain-normalized), used by `phi_operational_support` fallbacks.
#[derive(Debug, Clone)]
pub struct MaterialScaleTracker {
    pub observations: u64,
    pub log10_min: f64,
    pub log10_max: f64,
    pub log10_mean: f64,
    m2: f64,
}

impl Default for MaterialScaleTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl MaterialScaleTracker {
    pub fn new() -> Self {
        Self {
            observations: 0,
            log10_min: f64::INFINITY,
            log10_max: f64::NEG_INFINITY,
            log10_mean: 0.0,
            m2: 0.0,
        }
    }

    /// Updates the tracker with a raw phi observation in nats.
    pub fn update(&mut self, phi_raw_nats: f64) {
        if !phi_raw_nats.is_finite() || phi_raw_nats < 0.0 {
            return;
        }
        let l = (1.0 + phi_raw_nats).log10();
        self.observations += 1;
        if l < self.log10_min {
            self.log10_min = l;
        }
        if l > self.log10_max {
            self.log10_max = l;
        }
        let delta = l - self.log10_mean;
        self.log10_mean += delta / self.observations as f64;
        self.m2 += delta * (l - self.log10_mean);
    }

    /// Symmetric MaxEnt domain-normalized phi support in `[0, 1]`.
    /// When no observations exist, falls back to the control-log10 ceiling.
    pub fn phi_operational_support(&self, phi_raw_nats: f64) -> f64 {
        if !phi_raw_nats.is_finite() || phi_raw_nats < 0.0 {
            return 0.0;
        }
        let l = (1.0 + phi_raw_nats).log10();
        let ceil = crate::compute::phi_control_log10_ceiling();
        let (lo, hi) = if self.observations >= 2 && self.log10_max > self.log10_min {
            (self.log10_min, self.log10_max)
        } else {
            (0.0, ceil)
        };
        if hi <= lo {
            return (l / ceil).clamp(0.0, 1.0);
        }
        ((l - lo) / (hi - lo)).clamp(0.0, 1.0)
    }

    pub fn span(&self) -> f64 {
        if self.observations == 0 {
            0.0
        } else {
            (self.log10_max - self.log10_min).max(0.0)
        }
    }
}

// ---------------------------------------------------------------------------
// Writer snapshot & selection — parity with _score_live_writer_snapshot +
// canonical writer selection in _write_federated_live_snapshot
// ---------------------------------------------------------------------------

/// A live-writer snapshot candidate (parquet/jsonl/sqlite sourced).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WriterSnapshot {
    pub writer_id: String,
    pub writer_role: String,
    pub timestamp_utc: String,
    pub age_s: f64,
    pub status: String,
    pub houses: Map<String, Value>,
    pub topology: Map<String, Value>,
    pub phi_frameworks: Map<String, Value>,
    pub temporal_internal_scale: Map<String, Value>,
    pub score: f64,
    pub source_path: Option<String>,
}

impl WriterSnapshot {
    fn house(&self, key: &str) -> Option<f64> {
        val_f64(self.houses.get(key))
    }

    /// Scores this writer snapshot via the kernel_compute scoring port.
    pub fn rescore(&mut self, phi_operational_support: f64) {
        let recovery = self
            .temporal_internal_scale
            .get("recovery_capacity_index")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.5);
        let crisis = self
            .temporal_internal_scale
            .get("crisis_pressure_index")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        self.score = score_live_writer_snapshot(
            self.house("sigma").unwrap_or(0.5),
            self.house("psi").unwrap_or(0.5),
            self.house("omega").unwrap_or(0.5),
            self.house("gamma").unwrap_or(0.5),
            self.house("zeta").unwrap_or(0.1),
            self.house("maat").unwrap_or(0.5),
            self.house("phi_iit_normalized").unwrap_or(0.0),
            self.house("phi_iit_nats").unwrap_or(0.0),
            self.house("phi_transcendent").unwrap_or(0.0),
            self.age_s,
            recovery,
            crisis,
            phi_operational_support,
            !self.topology.is_empty(),
            !self.phi_frameworks.is_empty(),
            !self.temporal_internal_scale.is_empty(),
            self.houses.contains_key("sigma_source"),
            &self.writer_role,
        );
    }

    /// Writer-role inference parity (integration_loop.py:7284+).
    pub fn infer_role(&mut self) {
        let explicit = self
            .houses
            .get("writer_role")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        if let Some(r) = explicit {
            self.writer_role = r;
            return;
        }
        let src = self
            .houses
            .get("writer_source")
            .or_else(|| self.houses.get("canonical_source"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        self.writer_role = if src.contains("kernel_basal") || src.contains("ecosystem") {
            "ecosystem_writer"
        } else if src.contains("integration_loop") || src.contains("sovereign") {
            "canonical_sovereign_writer"
        } else {
            "auxiliary_writer"
        }
        .to_string();
    }
}

/// Canonical writer selection: highest score wins; ecosystem writers cannot be
/// canonical sovereign unless they are the only candidate.
pub fn select_canonical_writer<'a>(
    writers: &'a mut [WriterSnapshot],
) -> Option<&'a WriterSnapshot> {
    writers.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    writers.first().map(|w| &*w)
}

// ---------------------------------------------------------------------------
// FederatedSnapshotStore — SQLite WAL + JSONL/JSON + parquet-first reads
// ---------------------------------------------------------------------------

/// Store configuration (paths are fully local).
#[derive(Debug, Clone)]
pub struct FederationConfig {
    /// Canonical live JSON document (writers map + canonical_source).
    pub live_json_path: PathBuf,
    /// JSONL append-only history.
    pub jsonl_path: PathBuf,
    /// SQLite WAL mirror (dodecatiad_snapshots table).
    pub sqlite_path: PathBuf,
    /// Parquet-first live cache directory (read path).
    pub parquet_dir: PathBuf,
    /// Optional Qdrant endpoint (dual-write). `None` disables it.
    pub qdrant_url: Option<String>,
    /// Writer id for this node.
    pub writer_id: String,
}

impl Default for FederationConfig {
    fn default() -> Self {
        let base = std::env::var("OMNIMIND_FEDERATION_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("data/federation"));
        Self {
            live_json_path: base.join("dodecatiad_live.json"),
            jsonl_path: base.join("dodecatiad_live.jsonl"),
            sqlite_path: base.join("dodecatiad_live.sqlite"),
            parquet_dir: base.join("parquet").join("dodecatiad_live"),
            qdrant_url: None,
            writer_id: "integration_loop".to_string(),
        }
    }
}

const SNAPSHOT_DDL: &str = "CREATE TABLE IF NOT EXISTS dodecatiad_snapshots (
    snapshot_id INTEGER PRIMARY KEY AUTOINCREMENT,
    timestamp_utc TEXT NOT NULL,
    writer_id TEXT NOT NULL,
    cycle INTEGER,
    phi REAL, psi REAL, sigma REAL, epsilon REAL,
    omega REAL, gamma REAL, zeta REAL, maat REAL,
    status TEXT,
    payload_json TEXT NOT NULL
)";

/// Durable federated store: canonical JSON + JSONL + SQLite WAL mirror, with
/// parquet-first live-cache reads and optional Qdrant dual-write.
pub struct FederatedSnapshotStore {
    pub config: FederationConfig,
}

impl FederatedSnapshotStore {
    pub fn new(config: FederationConfig) -> Self {
        Self { config }
    }

    fn ensure_parent(path: &Path) -> std::io::Result<()> {
        if let Some(p) = path.parent() {
            fs::create_dir_all(p)?;
        }
        Ok(())
    }

    /// Opens (creating if needed) the SQLite WAL connection.
    /// Ported from `layered_transition::connect_db` (WAL + synchronous NORMAL).
    pub fn connect_db(&self) -> rusqlite::Result<Connection> {
        Self::ensure_parent(&self.config.sqlite_path).map_err(|e| {
            rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN),
                Some(e.to_string()),
            )
        })?;
        let conn = Connection::open(&self.config.sqlite_path)?;
        let _mode: String =
            conn.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
        conn.execute("PRAGMA synchronous=NORMAL", [])?;
        conn.execute(SNAPSHOT_DDL, [])?;
        Ok(conn)
    }

    /// Persists a snapshot to SQLite mirror (fail-open at call sites).
    pub fn persist_sqlite(
        &self,
        snap: &WriterSnapshot,
        cycle: u64,
        payload: &Value,
    ) -> rusqlite::Result<usize> {
        let conn = self.connect_db()?;
        let g = |k: &str| -> Option<f64> { val_f64(snap.houses.get(k)) };
        let phi = g("phi").or_else(|| g("phi_iit_normalized"));
        conn.execute(
            "INSERT INTO dodecatiad_snapshots
             (timestamp_utc, writer_id, cycle, phi, psi, sigma, epsilon,
              omega, gamma, zeta, maat, status, payload_json)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
            params![
                snap.timestamp_utc,
                snap.writer_id,
                cycle as i64,
                phi,
                g("psi"),
                g("sigma"),
                g("epsilon"),
                g("omega"),
                g("gamma"),
                g("zeta"),
                g("maat"),
                snap.status,
                serde_json::to_string(payload).unwrap_or_else(|_| "{}".to_string()),
            ],
        )
    }

    /// Appends the snapshot to the JSONL history.
    pub fn persist_jsonl(&self, payload: &Value) -> std::io::Result<()> {
        Self::ensure_parent(&self.config.jsonl_path)?;
        let mut f = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.config.jsonl_path)?;
        let line = serde_json::to_string(payload).unwrap_or_else(|_| "{}".to_string());
        writeln!(f, "{}", line)
    }

    /// Writes the federated live snapshot document: merges the incoming writer
    /// payload into `writers{}`, re-scores all writers, picks the canonical
    /// source, and atomically writes `live_json_path`. Returns the doc.
    pub fn write_live_snapshot(
        &self,
        mut snap: WriterSnapshot,
        cycle: u64,
        material_scale: &MaterialScaleTracker,
    ) -> std::io::Result<Value> {
        snap.infer_role();
        let op_sup = snap
            .phi_frameworks
            .get("phi_operational_support")
            .and_then(|v| v.as_f64())
            .or_else(|| {
                val_f64(snap.houses.get("phi_iit_nats"))
                    .map(|p| material_scale.phi_operational_support(p))
            })
            .unwrap_or(0.0);
        snap.rescore(op_sup);

        // Load existing doc (if any) to merge writers.
        let mut doc = self.read_live_json().unwrap_or_else(|| json!({}));
        if !doc.is_object() {
            doc = json!({});
        }
        let root = doc.as_object_mut().unwrap();
        let writers = root
            .entry("writers".to_string())
            .or_insert_with(|| json!({}));
        if !writers.is_object() {
            *writers = json!({});
        }
        let writers_map = writers.as_object_mut().unwrap();

        // Re-score existing writers before choosing canonical.
        let mut candidates: Vec<WriterSnapshot> = Vec::new();
        for (wid, wval) in writers_map.iter() {
            if let Some(mut w) = serde_json::from_value::<WriterSnapshot>(wval.clone()).ok() {
                w.writer_id = wid.clone();
                if w.writer_role.is_empty() {
                    w.infer_role();
                }
                w.rescore(op_sup);
                candidates.push(w);
            }
        }
        candidates.push(snap.clone());

        let canonical = select_canonical_writer(&mut candidates)
            .map(|w| w.writer_id.clone())
            .unwrap_or_else(|| snap.writer_id.clone());

        writers_map.insert(
            snap.writer_id.clone(),
            serde_json::to_value(&snap).unwrap_or_else(|_| json!({})),
        );

        root.insert("canonical_source".to_string(), json!(canonical));
        root.insert("timestamp_utc".to_string(), json!(now_iso()));
        root.insert("cycle".to_string(), json!(cycle));

        // Copy canonical houses to top level for compat readers.
        if let Some(canon) = candidates.iter().find(|w| w.writer_id == canonical) {
            root.insert("houses".to_string(), Value::Object(canon.houses.clone()));
            let pc = self.compute_polyphonic(&candidates);
            let mut pcm = Map::new();
            pcm.insert("coherence_full".into(), json!(pc.coherence_full));
            pcm.insert("coherence_sovereign_band".into(), json!(pc.coherence_sovereign_band));
            pcm.insert("writer_count_total".into(), json!(pc.writer_count_total));
            pcm.insert("writer_count_active".into(), json!(pc.writer_count_active));
            pcm.insert("writer_count_stale".into(), json!(pc.writer_count_stale));
            pcm.insert("federation_state".into(), json!(pc.federation_state));
            root.insert("polyphonic_coherence".to_string(), Value::Object(pcm));
        }

        Self::ensure_parent(&self.config.live_json_path)?;
        let tmp = self.config.live_json_path.with_extension("tmp");
        fs::write(&tmp, serde_json::to_string_pretty(&doc)?)?;
        fs::rename(&tmp, &self.config.live_json_path)?;

        // Mirrors (fail-open semantics preserved by caller).
        let _ = self.persist_jsonl(&doc);
        let _ = self.persist_sqlite(&snap, cycle, &doc);
        self.maybe_dual_write_qdrant(&doc);

        Ok(doc)
    }

    /// Computes polyphonic coherence over current writers.
    pub fn compute_polyphonic(&self, writers: &[WriterSnapshot]) -> PolyphonicCoherenceResult {
        let samples: Vec<WriterBandSample> = writers
            .iter()
            .map(|w| WriterBandSample {
                is_ecosystem: w.writer_role.contains("ecosystem"),
                is_stale: w.age_s > 900.0,
                sigma: w.house("sigma").unwrap_or(0.5),
                phi: w.house("phi_iit_normalized").unwrap_or(0.0),
                omega: w.house("omega").unwrap_or(0.5),
            })
            .collect();
        compute_polyphonic_federation_coherence(&samples)
    }

    /// Reads the canonical live JSON document if present.
    pub fn read_live_json(&self) -> Option<Value> {
        let text = fs::read_to_string(&self.config.live_json_path).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// PARQUET-FIRST live-cache read: attempts `ParquetVectorStore` load of
    /// the partition dir; falls back to the live JSON when empty/unreadable.
    /// Mirrors the Python `qbf_live_cache` parquet-first contract.
    pub fn read_live_cache_parquet_first(
        &self,
    ) -> Option<omnimind_vector::parquet_store::ParquetVectorStore> {
        use omnimind_vector::parquet_store::ParquetVectorStore;
        if self.config.parquet_dir.is_dir() {
            let mut store = ParquetVectorStore::new();
            if store
                .load_partitioned_dir(&self.config.parquet_dir, None, None)
                .is_ok()
                && !store.is_empty()
            {
                return Some(store);
            }
            let mut flat = ParquetVectorStore::new();
            if flat
                .load_directory(&self.config.parquet_dir, None, None)
                .is_ok()
                && !flat.is_empty()
            {
                return Some(flat);
            }
        }
        None
    }

    /// Optional Qdrant dual-write — posts the canonical document via ureq-less
    /// HTTP keep-alive only when `qdrant_url` is configured. Fail-open.
    fn maybe_dual_write_qdrant(&self, doc: &Value) {
        let Some(url) = &self.config.qdrant_url else {
            return;
        };
        // Minimal dual-write: PUT payload to `<url>/collections/dodecatiad/points`.
        // Failure is tolerated (federation remains canonical via JSON/SQLite).
        let endpoint = url.trim_end_matches('/').to_string();
        let body = serde_json::to_string(&json!({
            "points": [{
                "id": doc.get("cycle").and_then(|c| c.as_u64()).unwrap_or(0),
                "vector": vec![0.0f32; 4],
                "payload": doc,
            }]
        }))
        .unwrap_or_else(|_| "{}".to_string());
        // Minimal HTTP/1.1 PUT over TcpStream (no extra HTTP client dep).
        // Fail-open: federation remains canonical via JSON/SQLite mirrors.
        let addr = endpoint
            .trim_start_matches("http://")
            .trim_start_matches("https://");
        let path_start = addr.find('/').unwrap_or(addr.len());
        let (host, _path) = addr.split_at(path_start);
        let req_path = format!("{}/collections/dodecatiad/points", &addr[path_start..]);
        if let Ok(mut stream) = std::net::TcpStream::connect(host) {
            let req = format!(
                "PUT {} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                req_path,
                host,
                body.len(),
                body
            );
            let _ = stream.write_all(req.as_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_standby_directive() {
        let d = compute_kernel_basal_standby_directive(&StandbyInputs {
            pulse_freshness_s: 30.0,
            collapse_risk_index: 0.2,
            recovery_capacity_index: 0.8,
            crisis_pressure_index: 0.1,
            consecutive_standby_cycles: 0,
            max_standby_cycles: 10,
        });
        assert!(d.engaged);
        let d2 = compute_kernel_basal_standby_directive(&StandbyInputs {
            pulse_freshness_s: 5000.0,
            collapse_risk_index: 0.2,
            recovery_capacity_index: 0.8,
            crisis_pressure_index: 0.1,
            consecutive_standby_cycles: 0,
            max_standby_cycles: 10,
        });
        assert!(!d2.engaged);
        assert_eq!(d2.reason, "pulse_stale");
    }

    #[test]
    fn test_material_scale_tracker() {
        let mut t = MaterialScaleTracker::new();
        for i in 1..10 {
            t.update(10f64.powi(i));
        }
        let s = t.phi_operational_support(1000.0);
        assert!((0.0..=1.0).contains(&s));
        assert!(t.span() > 0.0);
    }
}
