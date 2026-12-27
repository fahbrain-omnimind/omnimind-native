// SPDX-License-Identifier: Apache-2.0
//! Storage backends for the workspace:
//!   - `PhiCacheStore`: `phi_cache_runtime.sqlite` priority + `phi_cache.json`
//!     fallback + `phi_cache_audit.jsonl` append-only audit, enforcing
//!     producer/source-generation identity checks (anti self-loop).
//!   - `QuantumSignalReader`: Parquet-first quantum signal loading with
//!     optional Dual-Qdrant (offline-tolerant) via `omnimind_vector`.
//!   - `LateralOrganSqliteReader`: read-only SQLite readers for
//!     `poincare_markov_blanket.sqlite` and `dream_weaver_memory.sqlite`.
//!   - `HfMemoryFeeder`: real Parquet ingestion of `/content/hf_data` slices
//!     through `omnimind_vector::ParquetVectorStore`.

use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use omnimind_vector::{ParquetVectorStore, QdrantConfig, QdrantHttpClient};
use parking_lot::Mutex;
use rusqlite::{params, Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::types::{
    now_epoch, validate_external_phi_source, SynthesizedSystemDigest, WorkspaceConfig,
    WorkspaceError, WsResult,
};

/// Latent module entry returned by `WorkspaceStore::build_system_digest`.
type LatentModule = (&'static str, Vec<f64>, HashMap<String, Value>, &'static str);

// ---------------------------------------------------------------------------
// Phi cache store
// ---------------------------------------------------------------------------

/// One accepted cache row (from SQLite or JSON fallback).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhiCacheRow {
    pub phi: f64,
    pub normalized_phi: f64,
    pub producer: String,
    pub source_generation: Option<String>,
    pub ts: f64,
    pub source_path: String,
}

/// The runtime phi cache: SQLite priority, JSON fallback, JSONL audit.
/// Mirrors the Python `_read_phi_cache` policy:
///   1. `phi_cache_runtime.sqlite` — newest valid row from a real producer
///      (excludes `heuristic`/`external` sources, validates anti-self-loop).
///   2. `phi_cache.json` — fallback when SQLite is missing/invalid.
///   3. JSONL audit appended on every *successful* read.
pub struct PhiCacheStore {
    pub cfg: WorkspaceConfig,
    last_seen_generation: Mutex<Option<String>>,
    /// Last accepted source (for observability).
    last_source: Mutex<Option<String>>,
}

impl PhiCacheStore {
    pub fn new(cfg: WorkspaceConfig) -> Self {
        Self {
            cfg,
            last_seen_generation: Mutex::new(None),
            last_source: Mutex::new(None),
        }
    }

    /// Open the runtime SQLite, creating the schema if missing.
    fn open_sqlite(&self) -> WsResult<Connection> {
        let conn = Connection::open(&self.cfg.phi_cache_sqlite)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS phi_cache_runtime_snapshots (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                phi REAL NOT NULL,
                normalized_phi REAL,
                producer TEXT,
                source TEXT,
                source_generation TEXT,
                ts REAL NOT NULL,
                payload TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_phi_cache_ts
                ON phi_cache_runtime_snapshots(ts DESC);",
        )?;
        Ok(conn)
    }

    /// Read the newest *valid* phi row from SQLite with producer/generation
    /// checks. `None` if no valid row exists.
    fn read_sqlite(&self) -> Option<PhiCacheRow> {
        let conn = self.open_sqlite().ok()?;
        let mut stmt = conn
            .prepare(
                "SELECT phi, normalized_phi, producer, source, source_generation, ts
                 FROM phi_cache_runtime_snapshots
                 ORDER BY ts DESC, id DESC
                 LIMIT 64",
            )
            .ok()?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, f64>(0)?,
                    r.get::<_, Option<f64>>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, f64>(5)?,
                ))
            })
            .ok()?;

        let consumer_id = self.cfg.producer_id.clone();
        let last_seen = self.last_seen_generation.lock().clone();
        for row in rows.flatten() {
            let (phi, normalized_phi, producer, source, source_generation, ts) = row;
            // Exclude heuristic/external sources (Python parity).
            let src_lower = source.clone().unwrap_or_default().to_lowercase();
            let prod_lower = producer.clone().unwrap_or_default().to_lowercase();
            if src_lower.contains("heuristic")
                || src_lower.contains("external")
                || prod_lower.contains("heuristic")
                || prod_lower.contains("external")
            {
                continue;
            }
            let producer_ref = producer.as_deref();
            let generation_ref = source_generation.as_deref();
            let (accepted, _reason) = validate_external_phi_source(
                producer_ref,
                generation_ref,
                &consumer_id,
                last_seen.as_deref(),
            );
            if !accepted {
                continue;
            }
            if !phi.is_finite() {
                continue;
            }
            return Some(PhiCacheRow {
                phi,
                normalized_phi: normalized_phi.unwrap_or_else(|| omnimind_kernel_core::constants::normalize_phi(phi)),
                producer: producer.unwrap_or_else(|| "unknown".into()),
                source_generation,
                ts,
                source_path: self.cfg.phi_cache_sqlite.display().to_string(),
            });
        }
        None
    }

    /// Read the JSON fallback `phi_cache.json` (single snapshot object or
    /// `{"phi": v, "normalized_phi": v, "producer": ..., "source_generation": ...}`).
    fn read_json(&self) -> Option<PhiCacheRow> {
        let bytes = fs::read(&self.cfg.phi_cache_file).ok()?;
        let v: Value = serde_json::from_slice(&bytes).ok()?;
        // Accept either a bare number or an object.
        let (phi, normalized, producer, gen, ts) = if let Some(p) = v.as_f64() {
            (p, omnimind_kernel_core::constants::normalize_phi(p), "json_fallback".to_string(), None, now_epoch())
        } else {
            let phi = v.get("phi")?.as_f64()?;
            let normalized = v
                .get("normalized_phi")
                .and_then(|x| x.as_f64())
                .unwrap_or_else(|| omnimind_kernel_core::constants::normalize_phi(phi));
            let producer = v
                .get("producer")
                .and_then(|x| x.as_str())
                .unwrap_or("json_fallback")
                .to_string();
            let gen = v
                .get("source_generation")
                .and_then(|x| x.as_str())
                .map(|s| s.to_string());
            let ts = v.get("ts").and_then(|x| x.as_f64()).unwrap_or_else(now_epoch);
            (phi, normalized, producer, gen, ts)
        };
        if !phi.is_finite() {
            return None;
        }
        Some(PhiCacheRow {
            phi,
            normalized_phi: normalized,
            producer,
            source_generation: gen,
            ts,
            source_path: self.cfg.phi_cache_file.display().to_string(),
        })
    }

    /// Append an audit record to `phi_cache_audit.jsonl`.
    fn audit(&self, row: &PhiCacheRow, source_kind: &str) {
        let line = json!({
            "ts": now_epoch(),
            "read_ts": row.ts,
            "phi": row.phi,
            "normalized_phi": row.normalized_phi,
            "producer": row.producer,
            "source_generation": row.source_generation,
            "source_kind": source_kind,
            "source_path": row.source_path,
        });
        if let Some(parent) = self.cfg.phi_cache_audit.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(mut f) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.cfg.phi_cache_audit)
        {
            let _ = writeln!(f, "{line}");
        }
    }

    /// Read the phi cache with producer/generation priority.
    ///
    /// Returns `(phi_nats, PhiCacheRow)` on success — the newest row whose
    /// producer/generation passes anti-self-loop validation, preferring
    /// SQLite over JSON.
    pub fn read(&self) -> Option<(f64, PhiCacheRow)> {
        // 1. SQLite priority.
        if let Some(row) = self.read_sqlite() {
            *self.last_seen_generation.lock() = row.source_generation.clone();
            *self.last_source.lock() = Some("sqlite".into());
            self.audit(&row, "sqlite");
            return Some((row.phi, row));
        }
        // 2. JSON fallback.
        if let Some(row) = self.read_json() {
            *self.last_source.lock() = Some("json".into());
            self.audit(&row, "json");
            return Some((row.phi, row));
        }
        None
    }

    /// Write a new phi snapshot (SQLite + JSON fallback + audit). Used by the
    /// workspace producer path when it *itself* computes phi.
    pub fn write(&self, phi: f64, normalized_phi: f64, source_generation: &str) -> WsResult<()> {
        let ts = now_epoch();
        // SQLite write (best-effort: create schema if needed).
        match self.open_sqlite() {
            Ok(conn) => {
                let payload = json!({
                    "phi": phi,
                    "normalized_phi": normalized_phi,
                    "producer": self.cfg.producer_id,
                    "source": "shared_workspace",
                    "source_generation": source_generation,
                    "ts": ts,
                });
                conn.execute(
                    "INSERT INTO phi_cache_runtime_snapshots
                     (phi, normalized_phi, producer, source, source_generation, ts, payload)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        phi,
                        normalized_phi,
                        self.cfg.producer_id,
                        "shared_workspace",
                        source_generation,
                        ts,
                        payload.to_string(),
                    ],
                )?;
            }
            Err(e) => {
                tracing::warn!("phi sqlite write failed: {e}");
            }
        }
        // JSON fallback write.
        if let Some(parent) = self.cfg.phi_cache_file.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let json_obj = json!({
            "phi": phi,
            "normalized_phi": normalized_phi,
            "producer": self.cfg.producer_id,
            "source_generation": source_generation,
            "ts": ts,
        });
        fs::write(&self.cfg.phi_cache_file, serde_json::to_vec_pretty(&json_obj)?)?;
        // Audit.
        let row = PhiCacheRow {
            phi,
            normalized_phi,
            producer: self.cfg.producer_id.clone(),
            source_generation: Some(source_generation.to_string()),
            ts,
            source_path: self.cfg.phi_cache_file.display().to_string(),
        };
        self.audit(&row, "write");
        Ok(())
    }

    /// Last successful read source ("sqlite" | "json" | None).
    pub fn last_source(&self) -> Option<String> {
        self.last_source.lock().clone()
    }
}

// ---------------------------------------------------------------------------
// Quantum signal reader — Parquet-first, optional Dual Qdrant
// ---------------------------------------------------------------------------

/// One quantum signal row (from Parquet or Qdrant).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuantumSignal {
    pub id: String,
    pub phi: f64,
    pub coherence: f64,
    pub entropy: f64,
    pub timestamp: f64,
    #[serde(default)]
    pub metadata: HashMap<String, Value>,
}

/// Reader that prefers the local Parquet store (`quantum_signals_parquet`)
/// and falls back to a Qdrant HTTP client when configured — never fails when
/// Qdrant is offline (returns the Parquet results or empty).
pub struct QuantumSignalReader {
    pub parquet_path: Option<PathBuf>,
    pub qdrant_url: Option<String>,
}

impl QuantumSignalReader {
    pub fn new(cfg: &WorkspaceConfig) -> Self {
        Self {
            parquet_path: cfg.quantum_signals_parquet.clone(),
            qdrant_url: cfg.qdrant_url.clone(),
        }
    }

    /// Load quantum signals: Parquet-first, Qdrant-fallback.
    /// Returns `(signals, source_tag)` where source_tag is
    /// "parquet" | "qdrant" | "none".
    pub fn read(&self, limit: usize) -> (Vec<QuantumSignal>, &'static str) {
        // 1. Parquet-first.
        if let Some(path) = &self.parquet_path {
            match self.read_parquet(path, limit) {
                Ok(v) if !v.is_empty() => return (v, "parquet"),
                Ok(_) => {}
                Err(e) => {
                    tracing::warn!("quantum parquet read failed: {e}");
                }
            }
        }
        // 2. Optional Qdrant.
        if let Some(url) = &self.qdrant_url {
            match self.read_qdrant(url, limit) {
                Ok(v) if !v.is_empty() => return (v, "qdrant"),
                Ok(_) => {}
                Err(e) => {
                    tracing::warn!("quantum qdrant read failed (offline-tolerant): {e}");
                }
            }
        }
        (Vec::new(), "none")
    }

    fn read_parquet(&self, path: &Path, limit: usize) -> WsResult<Vec<QuantumSignal>> {
        let mut store = ParquetVectorStore::new();
        if path.is_dir() {
            store
                .load_directory(path, None, Some(limit))
                .map_err(|e| WorkspaceError::Vector(e.to_string()))?;
        } else {
            store
                .load_parquet(path, Some(limit))
                .map_err(|e| WorkspaceError::Vector(e.to_string()))?;
        }
        let mut out = Vec::new();
        for rec in store.records().iter().take(limit) {
            let meta_map: HashMap<String, Value> = rec
                .payload
                .as_object()
                .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                .unwrap_or_default();
            let meta = &meta_map;
            let phi = meta
                .get("phi")
                .or_else(|| meta.get("phi_value"))
                .or_else(|| meta.get("quantum_phi"))
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let coherence = meta
                .get("coherence")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let entropy = meta
                .get("entropy")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let ts = meta
                .get("timestamp")
                .or_else(|| meta.get("ts"))
                .and_then(|v| v.as_f64())
                .unwrap_or_else(now_epoch);
            out.push(QuantumSignal {
                id: rec.id.clone(),
                phi,
                coherence,
                entropy,
                timestamp: ts,
                metadata: meta_map,
            });
        }
        Ok(out)
    }

    fn read_qdrant(&self, url: &str, limit: usize) -> WsResult<Vec<QuantumSignal>> {
        // QdrantHttpClient — existing public API. Use scroll (no query vector
        // needed) against collection "quantum_signals". Offline → error
        // (tolerated by caller, which falls back to empty).
        let config = QdrantConfig::new(url, "quantum_signals").with_timeout_ms(500);
        let client = QdrantHttpClient::new(config);
        let (records, _next) = client
            .scroll_points(limit, None)
            .map_err(|e| WorkspaceError::Vector(e.to_string()))?;
        let mut out = Vec::new();
        for rec in records {
            let meta_map: HashMap<String, Value> = rec
                .payload
                .as_object()
                .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                .unwrap_or_default();
            let phi = meta_map.get("phi").and_then(|v| v.as_f64()).unwrap_or(0.0);
            out.push(QuantumSignal {
                id: rec.id.clone(),
                phi,
                coherence: meta_map.get("coherence").and_then(|v| v.as_f64()).unwrap_or(0.0),
                entropy: meta_map.get("entropy").and_then(|v| v.as_f64()).unwrap_or(0.0),
                timestamp: meta_map
                    .get("timestamp")
                    .and_then(|v| v.as_f64())
                    .unwrap_or_else(now_epoch),
                metadata: meta_map,
            });
        }
        Ok(out)
    }
}

// ---------------------------------------------------------------------------
// Lateral organ SQLite readers — read-only
// ---------------------------------------------------------------------------

/// Read-only SQLite reader for the lateral-organ databases:
/// `poincare_markov_blanket.sqlite` and `dream_weaver_memory.sqlite`.
pub struct LateralOrganSqliteReader {
    pub markov_db: PathBuf,
    pub dream_db: PathBuf,
}

/// One lateral-organ feedback record (blanket update or dream memory).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LateralFeedback {
    pub organ: String,
    pub cycle: Option<u64>,
    pub ts: f64,
    pub payload: Value,
}

impl LateralOrganSqliteReader {
    pub fn new(cfg: &WorkspaceConfig) -> Self {
        Self {
            markov_db: cfg.markov_blanket_db.clone(),
            dream_db: cfg.dream_weaver_db.clone(),
        }
    }

    /// Strictly read-only opener shared with [`CriticalSinkReader`]: no WAL
    /// side-effects possible, URI filenames enabled, short busy timeout so a
    /// live writer never blocks the feedback pass for long.
    pub(crate) fn open_readonly(path: &Path) -> WsResult<Connection> {
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
        )?;
        let _ = conn.busy_timeout(std::time::Duration::from_millis(1500));
        Ok(conn)
    }

    /// List tables in a SQLite file (helper for schema discovery).
    fn list_tables(conn: &Connection) -> Vec<String> {
        let mut stmt = match conn.prepare(
            "SELECT name FROM sqlite_master WHERE type='table' ORDER BY name",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        stmt.query_map([], |r| r.get::<_, String>(0))
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    /// Read the most recent markov-blanket snapshots (last `limit` rows across
    /// all tables in `poincare_markov_blanket.sqlite`).
    pub fn read_markov_blanket(&self, limit: usize) -> Vec<LateralFeedback> {
        let mut out = Vec::new();
        if !self.markov_db.exists() {
            return out;
        }
        let conn = match Self::open_readonly(&self.markov_db) {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!("markov db open failed: {e}");
                return out;
            }
        };
        let tables = Self::list_tables(&conn);
        let ordered_tables: Vec<String> = if tables.iter().any(|t| t == "erika_missions") {
            let mut v = vec!["erika_missions".to_string()];
            v.extend(tables.into_iter().filter(|t| t != "erika_missions"));
            v
        } else {
            tables
        };
        for table in ordered_tables {
            if out.len() >= limit {
                break;
            }
            // Generic read of newest rows by timestamp-like column.
            let ts_col = match Self::pick_ts_column(&conn, &table) {
                Some(c) => c,
                None => continue,
            };
            let sql = format!(
                "SELECT * FROM \"{table}\" ORDER BY \"{ts_col}\" DESC LIMIT {}",
                limit - out.len()
            );
            let mut stmt = match conn.prepare(&sql) {
                Ok(s) => s,
                Err(_) => continue,
            };

            let col_names: Vec<String> =
                stmt.column_names().iter().map(|s| s.to_string()).collect();
            let rows = stmt
                .query_map([], |r| {
                    let mut m = serde_json::Map::new();
                    for (i, name) in col_names.iter().enumerate() {
                        let v = match r.get::<_, rusqlite::types::Value>(i) {
                            Ok(rusqlite::types::Value::Null) | Err(_) => Value::Null,
                            Ok(rusqlite::types::Value::Integer(x)) => json!(x),
                            Ok(rusqlite::types::Value::Real(x)) => json!(x),
                            Ok(rusqlite::types::Value::Text(x)) => json!(x),
                            Ok(rusqlite::types::Value::Blob(x)) => json!(x),
                        };
                        m.insert(name.clone(), v);
                    }
                    Ok(m)
                })
                .map(|rows| rows.flatten().collect::<Vec<_>>())
                .unwrap_or_default();
            for m in rows {
                let ts = m
                    .get(&ts_col)
                    .and_then(|v| v.as_f64())
                    .unwrap_or_else(now_epoch);
                out.push(LateralFeedback {
                    organ: format!("markov_blanket:{table}"),
                    cycle: m
                        .get("cycle")
                        .and_then(|v| v.as_u64())
                        .or_else(|| m.get("cycle_id").and_then(|v| v.as_u64())),
                    ts,
                    payload: Value::Object(m),
                });
            }
        }
        out
    }

    /// Read the most recent dream-weaver memories.
    pub fn read_dream_weaver(&self, limit: usize) -> Vec<LateralFeedback> {
        let mut out = Vec::new();
        if !self.dream_db.exists() {
            return out;
        }
        let conn = match Self::open_readonly(&self.dream_db) {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!("dream db open failed: {e}");
                return out;
            }
        };
        let tables = Self::list_tables(&conn);
        let ordered_tables: Vec<String> = if tables.iter().any(|t| t == "erika_missions") {
            let mut v = vec!["erika_missions".to_string()];
            v.extend(tables.into_iter().filter(|t| t != "erika_missions"));
            v
        } else {
            tables
        };
        for table in ordered_tables {
            if out.len() >= limit {
                break;
            }
            let ts_col = match Self::pick_ts_column(&conn, &table) {
                Some(c) => c,
                None => continue,
            };
            let sql = format!(
                "SELECT * FROM \"{table}\" ORDER BY \"{ts_col}\" DESC LIMIT {}",
                limit - out.len()
            );
            let mut stmt = match conn.prepare(&sql) {
                Ok(s) => s,
                Err(_) => continue,
            };

            let col_names: Vec<String> =
                stmt.column_names().iter().map(|s| s.to_string()).collect();
            let rows = stmt
                .query_map([], |r| {
                    let mut m = serde_json::Map::new();
                    for (i, name) in col_names.iter().enumerate() {
                        let v = match r.get::<_, rusqlite::types::Value>(i) {
                            Ok(rusqlite::types::Value::Null) | Err(_) => Value::Null,
                            Ok(rusqlite::types::Value::Integer(x)) => json!(x),
                            Ok(rusqlite::types::Value::Real(x)) => json!(x),
                            Ok(rusqlite::types::Value::Text(x)) => json!(x),
                            Ok(rusqlite::types::Value::Blob(x)) => json!(x),
                        };
                        m.insert(name.clone(), v);
                    }
                    Ok(m)
                })
                .map(|rows| rows.flatten().collect::<Vec<_>>())
                .unwrap_or_default();
            for m in rows {
                let ts = m
                    .get(&ts_col)
                    .and_then(|v| v.as_f64())
                    .unwrap_or_else(now_epoch);
                out.push(LateralFeedback {
                    organ: format!("dream_weaver:{table}"),
                    cycle: m
                        .get("cycle")
                        .and_then(|v| v.as_u64())
                        .or_else(|| m.get("cycle_id").and_then(|v| v.as_u64())),
                    ts,
                    payload: Value::Object(m),
                });
            }
        }
        out
    }

    /// Pick the most timestamp-like column from a table's schema.
    fn pick_ts_column(conn: &Connection, table: &str) -> Option<String> {
        let mut stmt = conn
            .prepare(&format!("PRAGMA table_info(\"{table}\")"))
            .ok()?;
        let cols: Vec<String> = stmt
            .query_map([], |r| r.get::<_, String>(1))
            .ok()?
            .flatten()
            .collect();
        // Preference order — includes the `_utc` conventions used by the
        // monitor bodies (`recorded_at_utc`, `created_at_utc`, `ts_utc`,
        // `timestamp_utc`, `sampled_at_utc`, `created_utc`).
        for pref in [
            "ts",
            "timestamp",
            "created_at",
            "recorded_at_utc",
            "timestamp_utc",
            "created_at_utc",
            "ts_utc",
            "sampled_at_utc",
            "created_utc",
            "time",
            "updated_at",
            "cycle_ts",
            "date",
        ] {
            if cols.iter().any(|c| c == pref) {
                return Some(pref.to_string());
            }
        }
        for c in &cols {
            let l = c.to_lowercase();
            if l.ends_with("_utc") || l.contains("ts") || l.contains("time") || l.contains("date") {
                return Some(c.clone());
            }
        }
        None
    }
}

// ---------------------------------------------------------------------------
// Critical sinks (bueiros) — read-only aggregated digest
// ---------------------------------------------------------------------------

/// One per-sink synthesis: aggregated `GROUP BY` classifications + a normalized
/// finite feature vector + scalar metrics consumed by the deterministic
/// recommendation rules. Raw payload columns (`lexeme`, `payload_*`,
/// `payload_json`, `detail_json`, `context_json`) are never propagated — only
/// counts, means, truncated labels and parsed scalars.
#[derive(Debug, Clone)]
pub struct SinkSynthesis {
    /// Short sink key inside the digest.
    pub sink: &'static str,
    /// Latent module name written into the workspace.
    pub module: &'static str,
    /// Producer tag stamped on module writes.
    pub producer: &'static str,
    /// `"ok"` when at least one source produced rows, `"absent"` otherwise.
    pub status: String,
    /// Why the sink is absent (`db_missing` / `table_missing` / `empty_window`).
    pub absent_reason: Option<String>,
    /// Normalized finite feature vector (empty when absent).
    pub features: Vec<f64>,
    /// `GROUP BY` buckets per source table.
    pub classifications: Map<String, Value>,
    /// One-line structured summary (numbers + short labels only).
    pub summary: Map<String, Value>,
    /// Normalization denominators, windows, freshness ages, feature names.
    pub detailed: Map<String, Value>,
    /// Scalar metrics consumed by the recommendation rules.
    pub metrics: HashMap<String, f64>,
    /// Short labels for recommendation text.
    pub labels: HashMap<String, String>,
}

impl SinkSynthesis {
    fn new(sink: &'static str, module: &'static str, producer: &'static str) -> Self {
        Self {
            sink,
            module,
            producer,
            status: "absent".into(),
            absent_reason: None,
            features: Vec::new(),
            classifications: Map::new(),
            summary: Map::new(),
            detailed: Map::new(),
            metrics: HashMap::new(),
            labels: HashMap::new(),
        }
    }

    fn absent(mut self, reason: &str) -> Self {
        self.status = "absent".into();
        self.absent_reason = Some(reason.to_string());
        self
    }

    /// Module metadata handed to `SharedWorkspace::write_module_state`.
    pub fn meta(&self) -> HashMap<String, Value> {
        let mut m = HashMap::new();
        m.insert("sink".into(), json!(self.sink));
        m.insert("sink_status".into(), json!(self.status));
        m.insert("producer".into(), json!(self.producer));
        for (k, v) in &self.summary {
            m.insert(k.clone(), v.clone());
        }
        m
    }
}

/// Read-only aggregator over the nine critical-sink SQLite bodies plus the
/// Erika degradation JSON. Every query is a `GROUP BY` aggregate over a recent
/// row window — never a bulk `SELECT *`. Missing files/tables degrade to
/// `status = "absent"`, never panic.
pub struct CriticalSinkReader {
    pub clinical_db: PathBuf,
    pub lexeme_db: PathBuf,
    pub anchoring_db: PathBuf,
    pub somatic_db: PathBuf,
    pub mesh_tpm_db: PathBuf,
    pub mesh_phi_omni_db: PathBuf,
    pub erika_bus_db: PathBuf,
    pub erika_space_db: PathBuf,
    pub dream_weaver_db: PathBuf,
    pub degradation_json: PathBuf,
}

fn sink_open(path: &Path) -> Option<Connection> {
    if !path.is_file() {
        return None;
    }
    match LateralOrganSqliteReader::open_readonly(path) {
        Ok(c) => Some(c),
        Err(e) => {
            tracing::warn!("critical sink open failed {}: {e}", path.display());
            None
        }
    }
}

fn sink_table_exists(conn: &Connection, table: &str) -> bool {
    conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
        params![table],
        |r| r.get::<_, i64>(0),
    )
    .unwrap_or(0)
        > 0
}

fn sink_table_count(conn: &Connection, table: &str) -> f64 {
    if !sink_table_exists(conn, table) {
        return 0.0;
    }
    conn.query_row(&format!("SELECT COUNT(*) FROM \"{table}\""), [], |r| {
        r.get::<_, i64>(0)
    })
    .unwrap_or(0) as f64
}

/// `"id"` when the table has an integer id column, else `"rowid"` (e.g.
/// `erika_episodes` whose PK is a TEXT `episode_id`).
fn sink_row_key(conn: &Connection, table: &str) -> &'static str {
    let mut stmt = match conn.prepare(&format!("PRAGMA table_info(\"{table}\")")) {
        Ok(s) => s,
        Err(_) => return "rowid",
    };
    let cols: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(1))
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default();
    if cols.iter().any(|c| c == "id") {
        "id"
    } else {
        "rowid"
    }
}

/// Run a fixed aggregate query and return each row as a JSON object.
/// Blob columns degrade to their byte length — raw blobs never propagate.
fn sink_query_maps(conn: &Connection, sql: &str) -> Vec<Map<String, Value>> {
    let mut stmt = match conn.prepare(sql) {
        Ok(s) => s,
        Err(e) => {
            tracing::debug!("sink query prepare failed: {e}");
            return Vec::new();
        }
    };

    let names: Vec<String> = stmt
        .column_names()
        .iter()
        .map(|s| s.to_string())
        .collect();
    stmt.query_map([], |r| {
        let mut m = Map::new();
        for (i, name) in names.iter().enumerate() {
            let v = match r.get::<_, rusqlite::types::Value>(i) {
                Ok(rusqlite::types::Value::Null) | Err(_) => Value::Null,
                Ok(rusqlite::types::Value::Integer(x)) => json!(x),
                Ok(rusqlite::types::Value::Real(x)) => json!(x),
                Ok(rusqlite::types::Value::Text(x)) => json!(x),
                Ok(rusqlite::types::Value::Blob(x)) => json!(x.len()),
            };
            m.insert(name.clone(), v);
        }
        Ok(m)
    })
    .map(|rows| rows.flatten().collect())
    .unwrap_or_default()
}

fn sink_f(m: &Map<String, Value>, k: &str) -> f64 {
    m.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0)
}

fn sink_s(m: &Map<String, Value>, k: &str) -> String {
    m.get(k)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

fn sink_n(m: &Map<String, Value>) -> f64 {
    sink_f(m, "n")
}

/// n-weighted mean of aggregate column `k` over group-by rows.
fn sink_wmean(rows: &[Map<String, Value>], k: &str) -> f64 {
    let (mut acc, mut n) = (0.0, 0.0);
    for r in rows {
        let rn = sink_n(r);
        acc += sink_f(r, k) * rn;
        n += rn;
    }
    if n > 0.0 {
        acc / n
    } else {
        0.0
    }
}

fn sink_max(rows: &[Map<String, Value>], k: &str) -> f64 {
    rows.iter().map(|r| sink_f(r, k)).fold(0.0, f64::max)
}

/// Finite-and-[0,1]-clamped feature value — never NaN/Inf.
fn fin01(x: f64) -> f64 {
    if x.is_finite() {
        x.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Finite feature value preserving magnitude (used only where the
/// denominator keeps it inside [0,1] anyway).
fn fin(x: f64) -> f64 {
    if x.is_finite() {
        x
    } else {
        0.0
    }
}

/// Insert a `share` key into each group-by row (`n / total_n`).
fn add_shares(rows: &mut [Map<String, Value>]) {
    let total: f64 = rows.iter().map(sink_n).sum();
    for r in rows.iter_mut() {
        let n = sink_n(r);
        r.insert(
            "share".to_string(),
            json!(if total > 0.0 { n / total } else { 0.0 }),
        );
    }
}

fn distinct_count(rows: &[Map<String, Value>], k: &str) -> usize {
    rows.iter()
        .map(|r| sink_s(r, k))
        .collect::<HashSet<_>>()
        .len()
}

/// ISO-8601 / epoch-seconds parser for the TEXT `*_utc` columns written by
/// the Python producers (`recorded_at_utc`, `timestamp_utc`, `created_at_utc`,
/// `ts_utc`, `sampled_at_utc`, `created_utc`).
fn parse_iso_epoch(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    if let Ok(v) = t.parse::<f64>() {
        return if v.is_finite() && v > 0.0 { Some(v) } else { None };
    }
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(t) {
        return Some(dt.timestamp() as f64 + f64::from(dt.timestamp_subsec_nanos()) / 1e9);
    }
    for fmt in [
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%d %H:%M:%S",
    ] {
        if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(t, fmt) {
            let u = dt.and_utc();
            return Some(u.timestamp() as f64 + f64::from(u.timestamp_subsec_nanos()) / 1e9);
        }
    }
    if let Ok(d) = chrono::NaiveDate::parse_from_str(t, "%Y-%m-%d") {
        return d
            .and_hms_opt(0, 0, 0)
            .map(|h| h.and_utc().timestamp() as f64);
    }
    None
}

/// Seconds since an ISO/`_utc` timestamp; `None` when unparseable.
fn ts_age_s(s: &str) -> Option<f64> {
    parse_iso_epoch(s).map(|e| (now_epoch() - e).max(0.0))
}

fn truncate_label(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max).collect()
    }
}

/// Parse `notes_json` and detect pain signals carried inside it (the
/// `somatic_daemon_rust_shadow` writer stores pain there instead of the
/// numeric columns). Never propagates the raw JSON.
fn notes_pain_flag(notes_json: &str) -> f64 {
    fn truthy(v: &Value) -> bool {
        match v {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Number(n) => n.as_f64().map(|x| x != 0.0).unwrap_or(false),
            Value::String(s) => !s.is_empty() && s != "0",
            Value::Array(a) => !a.is_empty(),
            Value::Object(o) => !o.is_empty(),
        }
    }
    fn scan(v: &Value, depth: u8) -> bool {
        if depth > 4 {
            return false;
        }
        match v {
            Value::Object(m) => m.iter().any(|(k, val)| {
                (k.to_lowercase().contains("pain") && truthy(val)) || scan(val, depth + 1)
            }),
            _ => false,
        }
    }
    match serde_json::from_str::<Value>(notes_json) {
        Ok(v) if scan(&v, 0) => 1.0,
        _ => 0.0,
    }
}

fn rec(target: &str, priority: &str, code: &str, text: String) -> Value {
    json!({
        "target": target,
        "priority": priority,
        "code": code,
        "text": text,
    })
}

impl CriticalSinkReader {
    /// Build a reader from the workspace config paths.
    pub fn new(cfg: &WorkspaceConfig) -> Self {
        Self {
            clinical_db: cfg.clinical_neural_crossings_db.clone(),
            lexeme_db: cfg.neuroaffective_lexeme_db.clone(),
            anchoring_db: cfg.neural_anchoring_db.clone(),
            somatic_db: cfg.somatic_mesh_db.clone(),
            mesh_tpm_db: cfg.mesh_tpm_db.clone(),
            mesh_phi_omni_db: cfg.mesh_phi_omni_db.clone(),
            erika_bus_db: cfg.erika_bus_db.clone(),
            erika_space_db: cfg.erika_space_telemetry_db.clone(),
            dream_weaver_db: cfg.dream_weaver_db.clone(),
            degradation_json: cfg.erika_llm_degradation_json.clone(),
        }
    }

    /// (a) `clinical_neuro_synthesis` — 5000-row window of
    /// `clinical_neural_associations` grouped by
    /// (`clinical_state`, `lacanian_structure`, `status_epistemic`) + last
    /// `clinical_neural_crossing_runs` row.
    pub fn synthesize_clinical_neuro(&self) -> SinkSynthesis {
        const WINDOW: i64 = 5000;
        let mut s = SinkSynthesis::new(
            "clinical_neuro",
            "clinical_neuro_synthesis",
            "clinical_qdrant_neural_crossing",
        );
        s.detailed.insert("window".into(), json!(WINDOW));
        s.detailed.insert(
            "feature_names".into(),
            json!([
                "score_mean", "score_max", "top_state_share", "rsi_mean",
                "jouissance_mean", "phi_mean", "psi_mean_half", "sigma_mean",
                "epsilon_mean", "n_states_norm", "hits_per_collection_norm",
                "last_run_duration_norm",
            ]),
        );
        s.detailed.insert(
            "denominators".into(),
            json!({"psi": 2.0, "n_states": 16.0, "hits_per_collection": 8.0, "run_duration_s": 30.0}),
        );
        s.detailed.insert(
            "db".into(),
            json!(self.clinical_db.display().to_string()),
        );
        let conn = match sink_open(&self.clinical_db) {
            Some(c) => c,
            None => return s.absent("db_missing"),
        };
        if !sink_table_exists(&conn, "clinical_neural_associations") {
            return s.absent("table_missing");
        }
        let mut buckets = sink_query_maps(
            &conn,
            "SELECT clinical_state, lacanian_structure, status_epistemic,
                    COUNT(*) AS n, AVG(score) AS score_mean, MAX(score) AS score_max,
                    AVG(jouissance) AS jouissance_mean, AVG(phi) AS phi_mean,
                    AVG(psi) AS psi_mean, AVG(sigma) AS sigma_mean,
                    AVG(epsilon) AS epsilon_mean, AVG(rsi_consistency) AS rsi_mean
             FROM clinical_neural_associations
             WHERE id > (SELECT COALESCE(MAX(id),0) - 5000 FROM clinical_neural_associations)
             GROUP BY clinical_state, lacanian_structure, status_epistemic
             ORDER BY n DESC",
        );
        if buckets.is_empty() {
            return s.absent("empty_window");
        }
        let n_rows: f64 = buckets.iter().map(sink_n).sum();
        add_shares(&mut buckets);
        let top = buckets[0].clone();
        let top_state = sink_s(&top, "clinical_state");
        let top_share = sink_f(&top, "share");
        let score_mean = sink_wmean(&buckets, "score_mean");
        let score_max = sink_max(&buckets, "score_max");
        let n_states = distinct_count(&buckets, "clinical_state") as f64;
        let n_groups = buckets.len() as f64;

        let last_run = sink_query_maps(
            &conn,
            "SELECT clinical_state, total_collections_searched, total_hits,
                    top_collection, top_score, duration_seconds, recorded_at_utc
             FROM clinical_neural_crossing_runs ORDER BY id DESC LIMIT 1",
        )
        .into_iter()
        .next();
        let (hits_per_coll, run_dur, run_age, top_coll) = match &last_run {
            Some(r) => {
                let hits = sink_f(r, "total_hits");
                let colls = sink_f(r, "total_collections_searched").max(1.0);
                (
                    hits / colls,
                    sink_f(r, "duration_seconds"),
                    ts_age_s(&sink_s(r, "recorded_at_utc")),
                    sink_s(r, "top_collection"),
                )
            }
            None => (0.0, 0.0, None, String::new()),
        };

        s.features = vec![
            fin01(score_mean),
            fin01(score_max),
            fin01(top_share),
            fin01(sink_wmean(&buckets, "rsi_mean")),
            fin01(sink_wmean(&buckets, "jouissance_mean")),
            fin01(sink_wmean(&buckets, "phi_mean")),
            fin01(sink_wmean(&buckets, "psi_mean") / 2.0),
            fin01(sink_wmean(&buckets, "sigma_mean")),
            fin01(sink_wmean(&buckets, "epsilon_mean")),
            fin01(n_states / 16.0),
            fin01(hits_per_coll / 8.0),
            fin01(run_dur / 30.0),
        ];
        s.classifications
            .insert("buckets".into(), json!(buckets));
        s.classifications.insert(
            "last_run".into(),
            last_run.map(Value::Object).unwrap_or(Value::Null),
        );
        s.summary.insert("n_rows".into(), json!(n_rows));
        s.summary.insert("n_states".into(), json!(n_states));
        s.summary.insert("n_groups".into(), json!(n_groups));
        s.summary
            .insert("top_clinical_state".into(), json!(top_state));
        s.summary.insert("top_state_share".into(), json!(top_share));
        s.summary.insert("score_mean".into(), json!(score_mean));
        s.summary
            .insert("hits_per_collection".into(), json!(hits_per_coll));
        s.summary
            .insert("last_run_duration_s".into(), json!(run_dur));
        s.summary.insert("last_run_age_s".into(), json!(run_age));
        s.summary.insert("top_collection".into(), json!(top_coll));
        s.detailed.insert("n_rows".into(), json!(n_rows));
        s.metrics.insert("top_state_share".into(), top_share);
        s.metrics.insert("score_mean".into(), score_mean);
        s.metrics.insert("n_rows".into(), n_rows);
        s.labels.insert("top_state".into(), top_state);
        s.labels.insert("top_collection".into(), top_coll);
        s.status = "ok".into();
        s
    }

    /// (b) `lexeme_anchoring_synthesis` — 10000-row window of
    /// `lexeme_associations` grouped by
    /// (`affect_class`, `affect_family`, `sector`, `status_epistemic`) +
    /// last `lexeme_cross_runs` row + `neural_anchoring_literature` groups.
    /// Raw `lexeme` strings are NEVER propagated — only `LENGTH(lexeme)`
    /// aggregates (prompt-leak detection).
    pub fn synthesize_lexeme_anchoring(&self) -> SinkSynthesis {
        const WINDOW: i64 = 10000;
        let mut s = SinkSynthesis::new(
            "lexeme_anchoring",
            "lexeme_anchoring_synthesis",
            "neuroaffective_lexeme_cross_search",
        );
        s.detailed.insert("window".into(), json!(WINDOW));
        s.detailed.insert(
            "feature_names".into(),
            json!([
                "score_mean", "n_window_norm", "n_lexemes_run_norm",
                "top_lexeme_share", "n_sectors_norm", "n_families_norm",
                "anchor_score_mean", "n_anchor_cat_norm", "prompt_leak_ratio",
                "severity_mean", "run_gap_norm", "unknown_lexeme_share",
            ]),
        );
        s.detailed.insert(
            "denominators".into(),
            json!({"n_window": 10000.0, "n_lexemes_run": 32.0, "n_sectors": 15.0,
                   "n_families": 16.0, "n_anchor_cat": 16.0, "run_gap_s": 86400.0}),
        );

        let mut buckets = Vec::new();
        let mut last_run = None;
        let mut lexeme_reason = "db_missing";
        if let Some(conn) = sink_open(&self.lexeme_db) {
            if sink_table_exists(&conn, "lexeme_associations") {
                lexeme_reason = "empty_window";
                buckets = sink_query_maps(
                    &conn,
                    "SELECT affect_class, affect_family, sector, status_epistemic,
                            COUNT(*) AS n, AVG(score) AS score_mean,
                            AVG(severity) AS severity_mean,
                            AVG(LENGTH(lexeme)) AS lexeme_len_mean,
                            SUM(CASE WHEN LENGTH(lexeme)>64 THEN 1 ELSE 0 END)*1.0/COUNT(*) AS prompt_leak_ratio,
                            SUM(CASE WHEN lexeme='LEXEME_UNKNOWN' THEN 1 ELSE 0 END)*1.0/COUNT(*) AS unknown_share
                     FROM lexeme_associations
                     WHERE id > (SELECT COALESCE(MAX(id),0) - 10000 FROM lexeme_associations)
                     GROUP BY affect_class, affect_family, sector, status_epistemic
                     ORDER BY n DESC",
                );
                last_run = sink_query_maps(
                    &conn,
                    "SELECT n_lexemes, n_associations, top_lexeme, top_lexeme_count,
                            recorded_at_utc
                     FROM lexeme_cross_runs ORDER BY id DESC LIMIT 1",
                )
                .into_iter()
                .next();
            }
        }
        let mut anchors = Vec::new();
        let mut anchor_reason = "db_missing";
        if let Some(conn) = sink_open(&self.anchoring_db) {
            if sink_table_exists(&conn, "neural_anchoring_literature") {
                anchor_reason = "empty_window";
                anchors = sink_query_maps(
                    &conn,
                    "SELECT category, service, status_epistemic,
                            COUNT(*) AS n, AVG(score) AS score_mean,
                            MAX(recorded_at_utc) AS last_recorded_utc
                     FROM neural_anchoring_literature
                     GROUP BY category, service, status_epistemic
                     ORDER BY n DESC",
                );
            }
        }
        if buckets.is_empty() && anchors.is_empty() {
            return s.absent(if lexeme_reason == "db_missing" && anchor_reason == "db_missing" {
                "db_missing"
            } else {
                "empty_window"
            });
        }
        let n_rows: f64 = buckets.iter().map(sink_n).sum();
        add_shares(&mut buckets);
        let n_anchor_rows: f64 = anchors.iter().map(sink_n).sum();
        add_shares(&mut anchors);

        let score_mean = sink_wmean(&buckets, "score_mean");
        let severity_mean = sink_wmean(&buckets, "severity_mean");
        let prompt_leak = sink_wmean(&buckets, "prompt_leak_ratio");
        let unknown_share = sink_wmean(&buckets, "unknown_share");
        let n_sectors = distinct_count(&buckets, "sector") as f64;
        let n_families = distinct_count(&buckets, "affect_family") as f64;
        let anchor_score_mean = sink_wmean(&anchors, "score_mean");
        let n_anchor_cat = distinct_count(&anchors, "category") as f64;

        let (n_lexemes_run, top_lexeme_share, run_age, top_lexeme_label) = match &last_run {
            Some(r) => {
                let n_assoc = sink_f(r, "n_associations").max(1.0);
                let raw = sink_s(r, "top_lexeme");
                // Never propagate a leaked prompt as a label: only short,
                // space-free lexemes pass through.
                let label = if raw.chars().count() <= 64 && !raw.contains(' ') {
                    raw
                } else {
                    "REDACTED_PROMPT_LEAK".to_string()
                };
                (
                    sink_f(r, "n_lexemes"),
                    sink_f(r, "top_lexeme_count") / n_assoc,
                    ts_age_s(&sink_s(r, "recorded_at_utc")),
                    label,
                )
            }
            None => (0.0, 0.0, None, String::new()),
        };
        let run_gap_norm = run_age.map(|a| (a / 86400.0).min(1.0)).unwrap_or(1.0);

        s.features = vec![
            fin01(score_mean),
            fin01(n_rows / 10000.0),
            fin01(n_lexemes_run / 32.0),
            fin01(top_lexeme_share),
            fin01(n_sectors / 15.0),
            fin01(n_families / 16.0),
            fin01(anchor_score_mean),
            fin01(n_anchor_cat / 16.0),
            fin01(prompt_leak),
            fin01(severity_mean),
            fin01(run_gap_norm),
            fin01(unknown_share),
        ];
        s.classifications.insert("buckets".into(), json!(buckets));
        s.classifications.insert(
            "last_run".into(),
            last_run.map(Value::Object).unwrap_or(Value::Null),
        );
        s.classifications
            .insert("anchor_buckets".into(), json!(anchors));
        s.summary.insert("n_rows".into(), json!(n_rows));
        s.summary.insert("n_sectors".into(), json!(n_sectors));
        s.summary.insert("n_families".into(), json!(n_families));
        s.summary.insert("n_anchor_rows".into(), json!(n_anchor_rows));
        s.summary.insert("score_mean".into(), json!(score_mean));
        s.summary
            .insert("prompt_leak_ratio".into(), json!(prompt_leak));
        s.summary
            .insert("unknown_lexeme_share".into(), json!(unknown_share));
        s.summary.insert("top_lexeme".into(), json!(top_lexeme_label));
        s.summary
            .insert("top_lexeme_share".into(), json!(top_lexeme_share));
        s.summary.insert("run_age_s".into(), json!(run_age));
        s.detailed.insert("n_rows".into(), json!(n_rows));
        s.detailed
            .insert("lexeme_db".into(), json!(self.lexeme_db.display().to_string()));
        s.detailed.insert(
            "anchoring_db".into(),
            json!(self.anchoring_db.display().to_string()),
        );
        s.metrics.insert("prompt_leak_ratio".into(), prompt_leak);
        s.metrics.insert("unknown_lexeme_share".into(), unknown_share);
        s.metrics.insert("score_mean".into(), score_mean);
        s.metrics.insert("n_rows".into(), n_rows);
        s.labels.insert("top_lexeme".into(), top_lexeme_label);
        s.status = "ok".into();
        s
    }

    /// (c) `somatic_mesh_feedback` — last `somatic_snapshots` row + 1440-row
    /// window grouped by (`source`, `oracle_overall_level`) + 2000-row window
    /// of `vagus_events` grouped by (`event_kind`, `severity`,
    /// `reflex_action`).
    pub fn synthesize_somatic_mesh(&self) -> SinkSynthesis {
        const SNAP_WINDOW: i64 = 1440;
        const VAGUS_WINDOW: i64 = 2000;
        let mut s = SinkSynthesis::new(
            "somatic_mesh",
            "somatic_mesh_feedback",
            "somatic_mesh_runtime",
        );
        s.detailed.insert("snapshot_window".into(), json!(SNAP_WINDOW));
        s.detailed.insert("vagus_window".into(), json!(VAGUS_WINDOW));
        s.detailed.insert(
            "feature_names".into(),
            json!([
                "phi_estimate", "body_temp_norm", "energy_pct_norm", "resonance",
                "pain_n_norm", "pleasure_n_norm", "swap_used_ratio",
                "root_used_pct_norm", "var_used_pct_norm", "oracle_healthy",
                "vagus_critical_rate", "observe_only_share", "n_sources_norm",
                "freshness", "rust_shadow_present", "notes_pain_flag",
            ]),
        );
        s.detailed.insert(
            "denominators".into(),
            json!({"body_temp_c": 110.0, "energy_pct": 100.0, "signals": 8.0,
                   "disk_pct": 100.0, "sources": 8.0, "freshness_s": 300.0}),
        );
        s.detailed.insert(
            "db".into(),
            json!(self.somatic_db.display().to_string()),
        );
        let conn = match sink_open(&self.somatic_db) {
            Some(c) => c,
            None => return s.absent("db_missing"),
        };
        if !sink_table_exists(&conn, "somatic_snapshots") {
            return s.absent("table_missing");
        }
        let last = sink_query_maps(
            &conn,
            "SELECT id, timestamp_utc, source, cycle, phi_estimate,
                    body_temperature_c, energy_pct, resonance,
                    pain_signals_n, pleasure_signals_n, fragment_count,
                    mem_available_gb, swap_used_ratio, root_used_pct,
                    home_used_pct, var_used_pct, oracle_overall_level,
                    oracle_status, notes_json
             FROM somatic_snapshots ORDER BY id DESC LIMIT 1",
        )
        .into_iter()
        .next();
        let mut groups = sink_query_maps(
            &conn,
            "SELECT source, oracle_overall_level, COUNT(*) AS n,
                    AVG(body_temperature_c) AS temp_mean,
                    AVG(swap_used_ratio) AS swap_mean,
                    AVG(phi_estimate) AS phi_mean
             FROM somatic_snapshots
             WHERE id > (SELECT COALESCE(MAX(id),0) - 1440 FROM somatic_snapshots)
             GROUP BY source, oracle_overall_level
             ORDER BY n DESC",
        );
        let mut vagus = if sink_table_exists(&conn, "vagus_events") {
            sink_query_maps(
                &conn,
                "SELECT event_kind, severity, reflex_action, COUNT(*) AS n
                 FROM vagus_events
                 WHERE id > (SELECT COALESCE(MAX(id),0) - 2000 FROM vagus_events)
                 GROUP BY event_kind, severity, reflex_action
                 ORDER BY n DESC",
            )
        } else {
            Vec::new()
        };
        let last_crit = if sink_table_exists(&conn, "vagus_events") {
            sink_query_maps(
                &conn,
                "SELECT reason, timestamp_utc, watched_unit
                 FROM vagus_events WHERE severity='critical'
                 ORDER BY id DESC LIMIT 1",
            )
            .into_iter()
            .next()
        } else {
            None
        };
        if last.is_none() && groups.is_empty() {
            return s.absent("empty_window");
        }
        let n_snap: f64 = groups.iter().map(sink_n).sum();
        add_shares(&mut groups);
        let n_vagus: f64 = vagus.iter().map(sink_n).sum();
        add_shares(&mut vagus);
        let crit_n: f64 = vagus
            .iter()
            .filter(|r| sink_s(r, "severity") == "critical")
            .map(sink_n)
            .sum();
        let observe_n: f64 = vagus
            .iter()
            .filter(|r| sink_s(r, "reflex_action") == "observe_only")
            .map(sink_n)
            .sum();
        let n_sources = distinct_count(&groups, "source") as f64;
        let rust_shadow = groups
            .iter()
            .any(|r| sink_s(r, "source") == "somatic_daemon_rust_shadow");

        let (phi, temp, energy, resonance, pain, pleasure, swap, root_pct, var_pct) =
            match &last {
                Some(r) => (
                    sink_f(r, "phi_estimate"),
                    sink_f(r, "body_temperature_c"),
                    sink_f(r, "energy_pct"),
                    sink_f(r, "resonance"),
                    sink_f(r, "pain_signals_n"),
                    sink_f(r, "pleasure_signals_n"),
                    sink_f(r, "swap_used_ratio"),
                    sink_f(r, "root_used_pct"),
                    sink_f(r, "var_used_pct"),
                ),
                None => (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
            };
        let oracle_level = last
            .as_ref()
            .map(|r| sink_s(r, "oracle_overall_level"))
            .unwrap_or_default();
        let oracle_healthy = if oracle_level == "healthy" { 1.0 } else { 0.0 };
        let snap_age = last
            .as_ref()
            .and_then(|r| ts_age_s(&sink_s(r, "timestamp_utc")));
        let freshness = snap_age.map(|a| 1.0 - (a / 300.0).min(1.0)).unwrap_or(0.0);
        let pain_flag = last
            .as_ref()
            .map(|r| notes_pain_flag(&sink_s(r, "notes_json")))
            .unwrap_or(0.0);
        let last_source = last
            .as_ref()
            .map(|r| sink_s(r, "source"))
            .unwrap_or_default();
        let crit_reason = last_crit
            .as_ref()
            .map(|r| truncate_label(&sink_s(r, "reason"), 160))
            .unwrap_or_default();

        s.features = vec![
            fin01(phi),
            fin01(temp / 110.0),
            fin01(energy / 100.0),
            fin01(resonance),
            fin01(pain / 8.0),
            fin01(pleasure / 8.0),
            fin01(swap),
            fin01(root_pct / 100.0),
            fin01(var_pct / 100.0),
            fin01(oracle_healthy),
            fin01(if n_vagus > 0.0 { crit_n / n_vagus } else { 0.0 }),
            fin01(if n_vagus > 0.0 {
                observe_n / n_vagus
            } else {
                0.0
            }),
            fin01(n_sources / 8.0),
            fin01(freshness),
            if rust_shadow { 1.0 } else { 0.0 },
            fin01(pain_flag),
        ];
        s.classifications
            .insert("source_level_buckets".into(), json!(groups));
        s.classifications
            .insert("vagus_buckets".into(), json!(vagus));
        s.summary.insert("n_snapshots".into(), json!(n_snap));
        s.summary.insert("n_vagus".into(), json!(n_vagus));
        s.summary
            .insert("oracle_overall_level".into(), json!(oracle_level));
        s.summary.insert("last_source".into(), json!(last_source));
        s.summary.insert("phi_estimate".into(), json!(phi));
        s.summary
            .insert("body_temperature_c".into(), json!(temp));
        s.summary.insert("vagus_critical_n".into(), json!(crit_n));
        s.summary
            .insert("last_critical_reason".into(), json!(crit_reason));
        s.summary.insert("snapshot_age_s".into(), json!(snap_age));
        s.detailed.insert("n_rows".into(), json!(n_snap));
        s.metrics.insert("oracle_healthy".into(), oracle_healthy);
        s.metrics.insert("vagus_critical_n".into(), crit_n);
        s.metrics.insert(
            "vagus_critical_rate".into(),
            if n_vagus > 0.0 { crit_n / n_vagus } else { 0.0 },
        );
        s.labels.insert("oracle_overall_level".into(), oracle_level);
        s.labels.insert("last_source".into(), last_source);
        s.labels
            .insert("last_critical_reason".into(), crit_reason);
        s.status = "ok".into();
        s
    }

    /// (d) `mesh_tpm_phi_feedback` — last `mesh_superdaemon_samples` row
    /// (extracting only `detail_json.frac.sd00..sd09`) + last 2
    /// `mesh_phi_omni_snapshots` rows with delta trend.
    pub fn synthesize_mesh_tpm_phi(&self) -> SinkSynthesis {
        let mut s = SinkSynthesis::new(
            "mesh_tpm_phi",
            "mesh_tpm_phi_feedback",
            "mesh_superdaemon_phi_omni",
        );
        s.detailed.insert(
            "feature_names".into(),
            json!([
                "frac_sd00", "frac_sd01", "frac_sd02", "frac_sd03", "frac_sd04",
                "frac_sd05", "frac_sd06", "frac_sd07", "frac_sd08", "frac_sd09",
                "phi_omni_half", "phi_causal", "xi_soma_half", "omega_sinthome",
                "phi_star", "phi_mps", "exec_ms_norm", "phi_delta_norm",
            ]),
        );
        s.detailed.insert(
            "denominators".into(),
            json!({"phi_omni": 2.0, "xi_soma": 2.0, "exec_ms": 3000.0}),
        );

        let mut fracs = [0.0f64; 10];
        let mut sample_status = "absent";
        let mut sample_age: Option<f64> = None;
        let mut n_elements = 0.0f64;
        let mut tpm_rows = 0.0f64;
        if let Some(conn) = sink_open(&self.mesh_tpm_db) {
            tpm_rows = sink_table_count(&conn, "mesh_superdaemon_tpm");
            if sink_table_exists(&conn, "mesh_superdaemon_samples") {
                if let Some(row) = sink_query_maps(
                    &conn,
                    "SELECT id, timestamp_utc, sampled_at_utc, n_elements, detail_json
                     FROM mesh_superdaemon_samples ORDER BY id DESC LIMIT 1",
                )
                .into_iter()
                .next()
                {
                    sample_status = "ok";
                    n_elements = sink_f(&row, "n_elements");
                    sample_age = ts_age_s(&sink_s(&row, "sampled_at_utc"))
                        .or_else(|| ts_age_s(&sink_s(&row, "timestamp_utc")));
                    let dj = sink_s(&row, "detail_json");
                    if let Ok(d) = serde_json::from_str::<Value>(&dj) {
                        if let Some(f) = d.get("frac").and_then(|v| v.as_object()) {
                            for (i, slot) in fracs.iter_mut().enumerate() {
                                let key = format!("sd{i:02}");
                                *slot = fin(f.get(&key).and_then(|v| v.as_f64()).unwrap_or(0.0));
                            }
                        }
                    }
                }
            }
        }

        let mut phi_status = "absent";
        let mut phi_age: Option<f64> = None;
        let (mut phi_omni, mut phi_causal, mut xi_soma, mut omega, mut phi_star) =
            (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
        let (mut phi_mps, mut exec_ms, mut phi_delta) = (0.0f64, 0.0f64, 0.0f64);
        let mut phi_first = None;
        if let Some(conn) = sink_open(&self.mesh_phi_omni_db) {
            if sink_table_exists(&conn, "mesh_phi_omni_snapshots") {
                let rows = sink_query_maps(
                    &conn,
                    "SELECT phi_omni, phi_causal, xi_soma, omega_sinthome, phi_star,
                            phi_mps, phi_pyphi_ref, execution_time_ms, timestamp_utc
                     FROM mesh_phi_omni_snapshots ORDER BY id DESC LIMIT 2",
                );
                if let Some(r0) = rows.first() {
                    phi_status = "ok";
                    phi_first = Some(r0.clone());
                    phi_omni = fin(sink_f(r0, "phi_omni"));
                    phi_causal = fin(sink_f(r0, "phi_causal"));
                    xi_soma = fin(sink_f(r0, "xi_soma"));
                    omega = fin(sink_f(r0, "omega_sinthome"));
                    phi_star = fin(sink_f(r0, "phi_star"));
                    phi_mps = fin(sink_f(r0, "phi_mps"));
                    exec_ms = fin(sink_f(r0, "execution_time_ms"));
                    phi_age = ts_age_s(&sink_s(r0, "timestamp_utc"));
                    if let Some(r1) = rows.get(1) {
                        phi_delta = phi_omni - fin(sink_f(r1, "phi_omni"));
                    }
                }
            }
        }
        if sample_status == "absent" && phi_status == "absent" {
            return s.absent("db_missing");
        }

        let mut feats: Vec<f64> = fracs.iter().map(|v| fin01(*v)).collect();
        feats.extend([
            fin01(phi_omni / 2.0),
            fin01(phi_causal),
            fin01(xi_soma / 2.0),
            fin01(omega),
            fin01(phi_star),
            fin01(phi_mps),
            fin01(exec_ms / 3000.0),
            fin01(0.5 + phi_delta / 2.0),
        ]);
        s.features = feats;
        s.classifications.insert(
            "sources".into(),
            json!({
                "superdaemon_samples": sample_status,
                "phi_omni_snapshots": phi_status,
                "tpm_table_rows": tpm_rows,
            }),
        );
        s.classifications.insert(
            "last_phi_omni".into(),
            phi_first.map(Value::Object).unwrap_or(Value::Null),
        );
        s.summary.insert("phi_omni".into(), json!(phi_omni));
        s.summary.insert("phi_delta".into(), json!(phi_delta));
        s.summary.insert("xi_soma".into(), json!(xi_soma));
        s.summary.insert("exec_ms".into(), json!(exec_ms));
        s.summary.insert("n_elements".into(), json!(n_elements));
        s.summary.insert("tpm_rows".into(), json!(tpm_rows));
        s.summary.insert("sample_age_s".into(), json!(sample_age));
        s.summary.insert("phi_age_s".into(), json!(phi_age));
        s.detailed.insert(
            "tpm_db".into(),
            json!(self.mesh_tpm_db.display().to_string()),
        );
        s.detailed.insert(
            "phi_omni_db".into(),
            json!(self.mesh_phi_omni_db.display().to_string()),
        );
        s.metrics.insert("phi_omni".into(), phi_omni);
        s.metrics.insert("phi_delta".into(), phi_delta);
        s.metrics.insert("exec_ms".into(), exec_ms);
        s.status = "ok".into();
        s
    }

    /// (e) `erika_cognitive_feedback` — 2000-row window of `bus_messages`
    /// grouped by (`origin`, `msg_type`) + 500-row window of `space_calls`
    /// grouped by (`space_id`, `space_type`, `service_tag`) + 500-row window
    /// of `erika_episodes` grouped by (`source`, `role`) +
    /// `erika_llm_degradation_latest.json`.
    pub fn synthesize_erika_cognitive(&self) -> SinkSynthesis {
        const BUS_WINDOW: i64 = 2000;
        const SPACE_WINDOW: i64 = 500;
        const EP_WINDOW: i64 = 500;
        let mut s = SinkSynthesis::new(
            "erika_cognitive",
            "erika_cognitive_feedback",
            "erika_cognitive_mesh",
        );
        s.detailed.insert("bus_window".into(), json!(BUS_WINDOW));
        s.detailed.insert("space_window".into(), json!(SPACE_WINDOW));
        s.detailed.insert("episodes_window".into(), json!(EP_WINDOW));
        s.detailed.insert(
            "feature_names".into(),
            json!([
                "unconsumed_ratio", "msg_rate", "testimony_share", "success_rate",
                "latency_mean_norm", "latency_max_norm", "fallback_share",
                "episode_rate", "episode_recency", "degradation_active",
                "kaggle_available", "response_len_norm",
            ]),
        );
        s.detailed.insert(
            "denominators".into(),
            json!({"bus_window": 2000.0, "space_window": 500.0, "episodes_window": 500.0,
                   "latency_mean_s": 300.0, "latency_max_s": 800.0,
                   "episode_recency_s": 86400.0, "response_len": 1024.0}),
        );

        let mut bus = Vec::new();
        if let Some(conn) = sink_open(&self.erika_bus_db) {
            if sink_table_exists(&conn, "bus_messages") {
                bus = sink_query_maps(
                    &conn,
                    "SELECT origin, msg_type, COUNT(*) AS n,
                            SUM(CASE WHEN consumed_by IS NULL THEN 1 ELSE 0 END) AS unconsumed,
                            MAX(created_at_utc) AS last_ts
                     FROM bus_messages
                     WHERE id > (SELECT COALESCE(MAX(id),0) - 2000 FROM bus_messages)
                     GROUP BY origin, msg_type
                     ORDER BY n DESC",
                );
            }
        }
        let mut space = Vec::new();
        if let Some(conn) = sink_open(&self.erika_space_db) {
            if sink_table_exists(&conn, "space_calls") {
                space = sink_query_maps(
                    &conn,
                    "SELECT space_id, space_type, service_tag, COUNT(*) AS n,
                            AVG(latency_s) AS latency_mean, MAX(latency_s) AS latency_max,
                            SUM(CASE WHEN COALESCE(success,0)=0 THEN 1 ELSE 0 END) AS fails,
                            AVG(response_len) AS response_len_mean,
                            SUM(CASE WHEN service_tag LIKE '%fallback%' THEN 1 ELSE 0 END) AS fallback_n,
                            MAX(ts_utc) AS last_ts
                     FROM space_calls
                     WHERE id > (SELECT COALESCE(MAX(id),0) - 500 FROM space_calls)
                     GROUP BY space_id, space_type, service_tag
                     ORDER BY n DESC",
                );
            }
        }
        let mut episodes = Vec::new();
        if let Some(conn) = sink_open(&self.dream_weaver_db) {
            if sink_table_exists(&conn, "erika_episodes") {
                let key = sink_row_key(&conn, "erika_episodes");
                episodes = sink_query_maps(
                    &conn,
                    &format!(
                        "SELECT source, role, COUNT(*) AS n, MAX(created_at_utc) AS last_ts
                         FROM erika_episodes
                         WHERE {key} > (SELECT COALESCE(MAX({key}),0) - 500 FROM erika_episodes)
                         GROUP BY source, role
                         ORDER BY n DESC"
                    ),
                );
            }
        }

        // Degradation / CLI carrier state JSON (runtime_config/erika_llm_degradation_latest.json).
        // When Kaggle/Colab is offline (`kaggle_available == false`), Erika routes to local
        // CLI federation carriers (`devin/swe-2-max`, `devin/swe-2-flash-medium`, `hermes`, `agy`).
        // `degradation_active` is ONLY 1.0 when BOTH remote GPU/Spaces AND local CLI carriers fail.
        let cli_bin_present = std::env::var_os("HOME")
            .map(PathBuf::from)
            .is_some_and(|home| {
                let bin_dir = home.join(".local").join("bin");
                ["devin", "hermes", "agy"]
                    .iter()
                    .any(|bin| bin_dir.join(bin).is_file())
            });
        let mut degradation_active = 0.0f64;
        let mut kaggle_available = 0.0f64;
        let mut cli_carrier_available = if cli_bin_present { 1.0f64 } else { 0.0f64 };
        let mut active_carrier = if cli_bin_present {
            "devin/swe-2-max".to_string()
        } else {
            "none".to_string()
        };
        let mut degradation_reason = String::new();
        let mut degradation_age: Option<f64> = None;
        let mut degradation_present = false;
        if let Ok(raw) = fs::read_to_string(&self.degradation_json) {
            if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                degradation_present = true;
                kaggle_available = v
                    .get("kaggle_available")
                    .and_then(|x| x.as_bool())
                    .map(|b| if b { 1.0 } else { 0.0 })
                    .unwrap_or(0.0);
                if let Some(cli_b) = v.get("cli_carrier_available").and_then(|x| x.as_bool()) {
                    cli_carrier_available = if cli_b { 1.0 } else { 0.0 };
                }
                if let Some(ac) = v.get("active_carrier").and_then(|x| x.as_str()) {
                    if !ac.is_empty() {
                        active_carrier = truncate_label(ac, 64);
                    }
                }
                degradation_active = if let Some(explicit_deg) =
                    v.get("degradation_active").and_then(|x| x.as_bool())
                {
                    if explicit_deg && cli_carrier_available < 0.5 && kaggle_available < 0.5 {
                        1.0
                    } else {
                        0.0
                    }
                } else if kaggle_available > 0.5 || cli_carrier_available > 0.5 {
                    0.0
                } else {
                    1.0
                };
                degradation_reason = truncate_label(
                    v.get("reason").and_then(|x| x.as_str()).unwrap_or(""),
                    160,
                );
                degradation_age = v
                    .get("recorded_at_utc")
                    .and_then(|x| x.as_str())
                    .and_then(ts_age_s);
            }
        }

        if bus.is_empty() && space.is_empty() && episodes.is_empty() && !degradation_present {
            return s.absent("db_missing");
        }

        let n_bus: f64 = bus.iter().map(sink_n).sum();
        add_shares(&mut bus);
        let n_space: f64 = space.iter().map(sink_n).sum();
        add_shares(&mut space);
        let n_ep: f64 = episodes.iter().map(sink_n).sum();
        add_shares(&mut episodes);

        let unconsumed: f64 = bus.iter().map(|r| sink_f(r, "unconsumed")).sum();
        let unconsumed_ratio = if n_bus > 0.0 {
            unconsumed / n_bus
        } else {
            0.0
        };
        let testimony_n: f64 = bus
            .iter()
            .filter(|r| sink_s(r, "msg_type") == "testimony")
            .map(sink_n)
            .sum();
        let testimony_share = if n_bus > 0.0 {
            testimony_n / n_bus
        } else {
            0.0
        };
        let fails: f64 = space.iter().map(|r| sink_f(r, "fails")).sum();
        let success_rate = if n_space > 0.0 {
            1.0 - fails / n_space
        } else {
            0.0
        };
        let latency_mean = sink_wmean(&space, "latency_mean");
        let latency_max = sink_max(&space, "latency_max");
        let fallback_n: f64 = space.iter().map(|r| sink_f(r, "fallback_n")).sum();
        let fallback_share = if n_space > 0.0 {
            fallback_n / n_space
        } else {
            0.0
        };
        let response_len_mean = sink_wmean(&space, "response_len_mean");
        let ep_age = episodes
            .iter()
            .map(|r| sink_s(r, "last_ts"))
            .filter_map(|t| parse_iso_epoch(&t))
            .fold(None, |acc: Option<f64>, e| {
                Some(acc.map(|a| a.max(e)).unwrap_or(e))
            })
            .map(|e| (now_epoch() - e).max(0.0));
        let episode_recency = ep_age
            .map(|a| 1.0 - (a / 86400.0).min(1.0))
            .unwrap_or(0.0);

        s.features = vec![
            fin01(unconsumed_ratio),
            fin01(n_bus / 2000.0),
            fin01(testimony_share),
            fin01(success_rate),
            fin01(latency_mean / 300.0),
            fin01(latency_max / 800.0),
            fin01(fallback_share),
            fin01(n_ep / 500.0),
            fin01(episode_recency),
            fin01(degradation_active),
            fin01(kaggle_available),
            fin01(response_len_mean / 1024.0),
        ];
        s.classifications.insert("bus_buckets".into(), json!(bus));
        s.classifications
            .insert("space_buckets".into(), json!(space));
        s.classifications
            .insert("episode_buckets".into(), json!(episodes));
        s.classifications.insert(
            "degradation".into(),
            json!({
                "present": degradation_present,
                "active": degradation_active > 0.5,
                "kaggle_available": kaggle_available > 0.5,
                "cli_carrier_available": cli_carrier_available > 0.5,
                "active_carrier": active_carrier,
                "reason": degradation_reason,
                "age_s": degradation_age,
            }),
        );
        s.summary.insert("n_bus".into(), json!(n_bus));
        s.summary.insert("n_space".into(), json!(n_space));
        s.summary.insert("n_episodes".into(), json!(n_ep));
        s.summary
            .insert("unconsumed_ratio".into(), json!(unconsumed_ratio));
        s.summary.insert("success_rate".into(), json!(success_rate));
        s.summary
            .insert("latency_mean_s".into(), json!(latency_mean));
        s.summary
            .insert("latency_max_s".into(), json!(latency_max));
        s.summary
            .insert("fallback_share".into(), json!(fallback_share));
        s.summary
            .insert("degradation_active".into(), json!(degradation_active > 0.5));
        s.summary
            .insert("kaggle_available".into(), json!(kaggle_available > 0.5));
        s.summary.insert(
            "cli_carrier_available".into(),
            json!(cli_carrier_available > 0.5),
        );
        s.summary
            .insert("active_carrier".into(), json!(active_carrier));
        s.summary
            .insert("degradation_reason".into(), json!(degradation_reason));
        s.detailed.insert("n_rows".into(), json!(n_bus + n_space + n_ep));
        s.detailed.insert(
            "bus_db".into(),
            json!(self.erika_bus_db.display().to_string()),
        );
        s.detailed.insert(
            "space_db".into(),
            json!(self.erika_space_db.display().to_string()),
        );
        s.detailed.insert(
            "episodes_db".into(),
            json!(self.dream_weaver_db.display().to_string()),
        );
        s.detailed.insert(
            "degradation_json".into(),
            json!(self.degradation_json.display().to_string()),
        );
        s.metrics
            .insert("unconsumed_ratio".into(), unconsumed_ratio);
        s.metrics.insert("bus_rows".into(), n_bus);
        s.metrics.insert("latency_mean".into(), latency_mean);
        s.metrics.insert("latency_max".into(), latency_max);
        s.metrics.insert("fallback_share".into(), fallback_share);
        s.metrics
            .insert("degradation_active".into(), degradation_active);
        s.metrics
            .insert("kaggle_available".into(), kaggle_available);
        s.labels
            .insert("degradation_reason".into(), degradation_reason);
        s.status = "ok".into();
        s
    }

    /// Consolidate the five sink syntheses into a [`SynthesizedSystemDigest`]
    /// plus the list of latent modules (`name`, `features`, `meta`, `producer`)
    /// the caller may write into the workspace.
    pub fn build_system_digest(
        &self,
    ) -> (
        SynthesizedSystemDigest,
        Vec<LatentModule>,
    ) {
        let sinks = vec![
            self.synthesize_clinical_neuro(),
            self.synthesize_lexeme_anchoring(),
            self.synthesize_somatic_mesh(),
            self.synthesize_mesh_tpm_phi(),
            self.synthesize_erika_cognitive(),
        ];
        let mut digest = SynthesizedSystemDigest::new();
        let mut modules: Vec<LatentModule> = Vec::new();
        for s in &sinks {
            let mut cls = Map::new();
            cls.insert("status".into(), json!(s.status));
            if let Some(r) = &s.absent_reason {
                cls.insert("absent_reason".into(), json!(r));
            }
            for (k, v) in &s.classifications {
                cls.insert(k.clone(), v.clone());
            }
            digest
                .classifications
                .insert(s.sink.to_string(), Value::Object(cls));
            digest
                .synthetic_summary
                .insert(s.sink.to_string(), Value::Object(s.summary.clone()));
            let mut det = s.detailed.clone();
            det.insert("status".into(), json!(s.status));
            det.insert("module".into(), json!(s.module));
            digest
                .detailed_metrics
                .insert(s.sink.to_string(), Value::Object(det));
            if !s.features.is_empty() {
                digest.latent_modules.push(s.module.to_string());
                modules.push((s.module, s.features.clone(), s.meta(), s.producer));
            }
        }
        digest.llm_recommendations = Self::recommendations(&sinks);
        (digest, modules)
    }

    /// Deterministic actionable recommendations derived from the per-sink
    /// scalar metrics — not LLM-generated.
    fn recommendations(sinks: &[SinkSynthesis]) -> Vec<Value> {
        let mut out = Vec::new();
        let get = |key: &str| sinks.iter().find(|s| s.sink == key);
        let m = |s: &SinkSynthesis, k: &str| s.metrics.get(k).copied().unwrap_or(0.0);

        if let Some(e) = get("erika_cognitive") {
            if e.status == "ok" {
                if m(e, "degradation_active") > 0.5 {
                    out.push(rec(
                        "kernel_v5",
                        "high",
                        "ERIKA_LLM_DEGRADED",
                        format!(
                            "Erika LLM degradation active (kaggle_available={}, reason={}) — keep local fallback routing and notify operator",
                            m(e, "kaggle_available") as i64,
                            e.labels.get("degradation_reason").cloned().unwrap_or_default(),
                        ),
                    ));
                }
                if m(e, "latency_mean") > 120.0 {
                    out.push(rec(
                        "erika_space_client",
                        "high",
                        "SPACE_LATENCY_CRITICAL",
                        format!(
                            "HF space latency mean={:.0}s max={:.0}s (fallback_share={:.0}%) — reroute via local async lane",
                            m(e, "latency_mean"),
                            m(e, "latency_max"),
                            m(e, "fallback_share") * 100.0,
                        ),
                    ));
                }
                if m(e, "unconsumed_ratio") > 0.5 && m(e, "bus_rows") > 0.0 {
                    out.push(rec(
                        "shared_kernel_bus",
                        "medium",
                        "ERIKA_BUS_BACKLOG",
                        format!(
                            "{:.0}% of recent bus_messages unconsumed — schedule consumer drain",
                            m(e, "unconsumed_ratio") * 100.0,
                        ),
                    ));
                }
            }
        }
        if let Some(l) = get("lexeme_anchoring") {
            if l.status == "ok" && m(l, "prompt_leak_ratio") > 0.5 {
                out.push(rec(
                    "neuroaffective_lexeme_cross_search",
                    "high",
                    "LEXEME_PROMPT_LEAK",
                    format!(
                        "{:.0}% of lexeme window rows carry raw LLM prompt text (len>64) — sanitize the lexeme producer",
                        m(l, "prompt_leak_ratio") * 100.0,
                    ),
                ));
            }
        }
        if let Some(sm) = get("somatic_mesh") {
            if sm.status == "ok" {
                if m(sm, "oracle_healthy") < 0.5 {
                    out.push(rec(
                        "somatic_mesh",
                        "high",
                        "SOMATIC_PRESSURE_HIGH",
                        format!(
                            "oracle_overall_level={} — soma under pressure; inspect vagus/service lanes",
                            sm.labels
                                .get("oracle_overall_level")
                                .cloned()
                                .unwrap_or_else(|| "non-healthy".into()),
                        ),
                    ));
                }
                if m(sm, "vagus_critical_n") > 0.5 {
                    out.push(rec(
                        "vagus_nerve",
                        "medium",
                        "VAGUS_CRITICAL_EVENTS",
                        format!(
                            "{:.0} critical vagus events in window — last: {}",
                            m(sm, "vagus_critical_n"),
                            sm.labels
                                .get("last_critical_reason")
                                .cloned()
                                .unwrap_or_default(),
                        ),
                    ));
                }
            }
        }
        if let Some(c) = get("clinical_neuro") {
            if c.status == "ok" && m(c, "top_state_share") > 0.5 {
                out.push(rec(
                    "clinical_neural_crossing",
                    "info",
                    "CLINICAL_CROSSING_DOMINANT",
                    format!(
                        "clinical_state '{}' dominates {:.0}% of the last 5000 crossings",
                        c.labels.get("top_state").cloned().unwrap_or_default(),
                        m(c, "top_state_share") * 100.0,
                    ),
                ));
            }
        }
        if let Some(mp) = get("mesh_tpm_phi") {
            if mp.status == "ok" && m(mp, "phi_omni") > 0.0 {
                out.push(rec(
                    "mesh_phi_omni",
                    "info",
                    "PHI_OMNI_ACTIVE",
                    format!(
                        "phi_omni={:.3} delta={:+.3} exec={:.0}ms — IIT mesh lane live",
                        m(mp, "phi_omni"),
                        m(mp, "phi_delta"),
                        m(mp, "exec_ms"),
                    ),
                ));
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------
// HF memory feeder — real Parquet ingestion of /content/hf_data
// ---------------------------------------------------------------------------

/// One memory record ingested from the HF Parquet store.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HfMemoryRecord {
    pub id: String,
    pub embedding: Vec<f32>,
    #[serde(default)]
    pub metadata: HashMap<String, Value>,
    /// Ingestion timestamp.
    pub ingested_at: f64,
}

/// Feeds workspace modules from `/content/hf_data` Parquet slices via
/// `omnimind_vector::ParquetVectorStore`. Invalid vector rows are skipped
/// (never silently zeroed — the store's own loader handles that).
pub struct HfMemoryFeeder {
    pub root: PathBuf,
    /// The loaded store (lazy).
    store: Mutex<Option<ParquetVectorStore>>,
    /// Cursor for deterministic slicing.
    cursor: Mutex<usize>,
    /// Files discovered (sorted deterministically).
    files: Vec<PathBuf>,
    /// Cap on discovered files actually loaded (default 4096 — effectively
    /// "all"; loading early-stops once 256 records are available).
    pub max_files: usize,
}

impl HfMemoryFeeder {
    /// Create a feeder rooted at `root` (`/content/hf_data` by default).
    /// Discovers `.parquet` files recursively in sorted order.
    pub fn new(root: &Path) -> Self {
        let mut files: Vec<PathBuf> = Vec::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            if let Ok(rd) = fs::read_dir(&dir) {
                for ent in rd.flatten() {
                    let p = ent.path();
                    if p.is_dir() {
                        stack.push(p);
                    } else if p
                        .extension()
                        .map(|e| e.eq_ignore_ascii_case("parquet"))
                        .unwrap_or(false)
                    {
                        files.push(p);
                    }
                }
            }
        }
        files.sort();
        Self {
            root: root.to_path_buf(),
            store: Mutex::new(None),
            cursor: Mutex::new(0),
            files,
            max_files: 4096,
        }
    }

    /// Discovered parquet files (sorted, recursive).
    pub fn discovered_files(&self) -> &[PathBuf] {
        &self.files
    }

    /// Load the store: discovered files first (per-file, schema-tolerant),
    /// then the flat directory path for root-level files. Files whose
    /// schema is unrecognized are skipped — never fabricated.
    fn ensure_store(&self) -> WsResult<()> {
        let mut guard = self.store.lock();
        if guard.is_some() {
            return Ok(());
        }
        let mut store = ParquetVectorStore::new();
        // Per-file load: `load_parquet` detects the schema per file; files
        // without a recognized vector schema error out — we skip them so
        // ingestion is best-effort over the whole tree.
        // Early-stop once we have a usable pool of records (256) — keeps
        // ingestion fast while still drawing from real parquet rows.
        let target_records = 256usize;
        let mut loaded_any = false;
        for path in self.files.iter().take(self.max_files) {
            if store.len() >= target_records {
                break;
            }
            match store.load_parquet(path, None) {
                Ok(n) => {
                    if n > 0 {
                        loaded_any = true;
                    }
                }
                Err(e) => {
                    tracing::debug!(file = %path.display(), "hf feeder: skipping parquet ({e})");
                }
            }
        }
        // Also load root-level files (non-recursive load_directory covers
        // top-level `.parquet` in a flat layout).
        if let Ok(stats) = store.load_directory(&self.root, None, None) {
            if stats.records_loaded > 0 {
                loaded_any = true;
            }
        }
        if !loaded_any && self.files.is_empty() {
            return Err(WorkspaceError::Vector(format!(
                "no parquet files found under {}",
                self.root.display()
            )));
        }
        *guard = Some(store);
        Ok(())
    }

    /// Total records available.
    pub fn len(&self) -> usize {
        let _ = self.ensure_store();
        self.store
            .lock()
            .as_ref()
            .map(|s| s.len())
            .unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Take the next `limit` records from the deterministic cursor position
    /// (round-robin over the loaded store). Skips records with empty/NaN
    /// embeddings rather than fabricating zeros.
    pub fn next_slice(&self, limit: usize) -> Vec<HfMemoryRecord> {
        if let Err(e) = self.ensure_store() {
            tracing::warn!("hf feeder store load failed: {e}");
            return Vec::new();
        }
        let guard = self.store.lock();
        let store = match guard.as_ref() {
            Some(s) => s,
            None => return Vec::new(),
        };
        let total = store.len();
        if total == 0 {
            return Vec::new();
        }
        let mut cursor = self.cursor.lock();
        let mut out = Vec::with_capacity(limit.min(total));
        let start = *cursor;
        for k in 0..limit.min(total) {
            let idx = (start + k) % total;
            let rec = &store.records()[idx];
            // Skip invalid rows — do not zero-fill.
            if rec.vector.is_empty() || rec.vector.iter().any(|v| !v.is_finite()) {
                continue;
            }
            // Faithful metadata copy: object payloads are flattened;
            // scalar payloads are kept under "payload"; null stays empty.
            let metadata: HashMap<String, Value> = match &rec.payload {
                Value::Object(m) => m.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
                Value::Null => HashMap::new(),
                other => {
                    let mut m = HashMap::new();
                    m.insert("payload".to_string(), other.clone());
                    m
                }
            };
            out.push(HfMemoryRecord {
                id: rec.id.clone(),
                embedding: rec.vector.clone(),
                metadata,
                ingested_at: now_epoch(),
            });
        }
        *cursor = (start + limit.min(total)) % total;
        out
    }

    /// Reset the deterministic cursor to the start.
    pub fn reset_cursor(&self) {
        *self.cursor.lock() = 0;
    }
}

// ---------------------------------------------------------------------------
// Tests-only helpers (exposed for workspace tests)
// ---------------------------------------------------------------------------

/// Insert a row into `phi_cache_runtime_snapshots` using the production
/// schema (`recorded_at, nats, normalized, source, payload_json`).
/// Producer/generation provenance travels inside `payload_json`.
#[cfg(test)]
pub fn insert_phi_row(
    path: &Path,
    nats: f64,
    normalized: f64,
    source: &str,
    recorded_at: f64,
    producer: &str,
    source_generation: &str,
) {
    let conn = Connection::open(path).unwrap();
    conn.execute_batch(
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
    )
    .unwrap();
    let payload = serde_json::json!({
        "nats": nats,
        "normalized": normalized,
        "source": source,
        "producer": producer,
        "source_generation": source_generation,
        "timestamp": recorded_at,
    });
    conn.execute(
        "INSERT INTO phi_cache_runtime_snapshots
         (recorded_at, nats, normalized, source, payload_json)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![recorded_at, nats, normalized, source, payload.to_string()],
    )
    .unwrap();
}

/// A measured `PhiMeasurement` helper for tests.
#[cfg(test)]
pub fn measured(
    phi: f64,
    producer: &str,
    gen: &str,
) -> crate::types::PhiMeasurement {
    crate::types::PhiMeasurement {
        metric_id: "phi.test".into(),
        value: phi,
        unit: crate::types::MetricUnit::Nats,
        producer: producer.into(),
        source_generation: Some(gen.into()),
        cycle: None,
        status: crate::types::MeasurementStatus::Measured,
        status_reason: None,
        metadata: Value::Null,
        timestamp: now_epoch(),
    }
}

#[cfg(test)]
mod sqlite_hygiene_tests {
    use super::*;

    #[test]
    fn phi_cache_open_sqlite_enables_wal_and_busy_timeout() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = WorkspaceConfig::default();
        cfg.phi_cache_sqlite = dir.path().join("phi_cache_runtime.sqlite");
        let store = PhiCacheStore::new(cfg);
        let conn = store.open_sqlite().unwrap();
        let mode: String = conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        let busy: i64 = conn
            .query_row("PRAGMA busy_timeout", [], |r| r.get(0))
            .unwrap();
        assert_eq!(mode.to_lowercase(), "wal");
        assert_eq!(busy, 5000);
    }
}
