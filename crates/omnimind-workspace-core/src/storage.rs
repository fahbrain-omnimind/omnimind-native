// SPDX-License-Identifier: CC-BY-NC-ND-4.0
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

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use omnimind_vector::{ParquetVectorStore, QdrantConfig, QdrantHttpClient};
use parking_lot::Mutex;
use rusqlite::{params, Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::types::{
    now_epoch, validate_external_phi_source, WorkspaceConfig, WorkspaceError, WsResult,
};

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

    fn open_readonly(path: &Path) -> WsResult<Connection> {
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
        )?;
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
        for table in Self::list_tables(&conn) {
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
            let col_count = stmt.column_count();
            let col_names: Vec<String> =
                stmt.column_names().iter().map(|s| s.to_string()).collect();
            let rows = stmt
                .query_map([], |r| {
                    let mut m = serde_json::Map::new();
                    for i in 0..col_count {
                        let v = match r.get::<_, rusqlite::types::Value>(i) {
                            Ok(rusqlite::types::Value::Null) | Err(_) => Value::Null,
                            Ok(rusqlite::types::Value::Integer(x)) => json!(x),
                            Ok(rusqlite::types::Value::Real(x)) => json!(x),
                            Ok(rusqlite::types::Value::Text(x)) => json!(x),
                            Ok(rusqlite::types::Value::Blob(x)) => json!(x),
                        };
                        m.insert(col_names[i].clone(), v);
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
        for table in Self::list_tables(&conn) {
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
            let col_count = stmt.column_count();
            let col_names: Vec<String> =
                stmt.column_names().iter().map(|s| s.to_string()).collect();
            let rows = stmt
                .query_map([], |r| {
                    let mut m = serde_json::Map::new();
                    for i in 0..col_count {
                        let v = match r.get::<_, rusqlite::types::Value>(i) {
                            Ok(rusqlite::types::Value::Null) | Err(_) => Value::Null,
                            Ok(rusqlite::types::Value::Integer(x)) => json!(x),
                            Ok(rusqlite::types::Value::Real(x)) => json!(x),
                            Ok(rusqlite::types::Value::Text(x)) => json!(x),
                            Ok(rusqlite::types::Value::Blob(x)) => json!(x),
                        };
                        m.insert(col_names[i].clone(), v);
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
        // Preference order.
        for pref in ["ts", "timestamp", "created_at", "time", "updated_at", "cycle_ts", "date"] {
            if cols.iter().any(|c| c == pref) {
                return Some(pref.to_string());
            }
        }
        for c in &cols {
            let l = c.to_lowercase();
            if l.contains("ts") || l.contains("time") || l.contains("date") {
                return Some(c.clone());
            }
        }
        None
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
