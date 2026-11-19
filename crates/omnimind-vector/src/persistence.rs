// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Local and federated persistence layers:
//! - `SqliteMetaStore`: embedded SQLite (`rusqlite`) metadata, vector manifests, phi/metric cache, and search telemetry.
//! - `JsonlAppendLog`: atomic-style append-only JSONL event log + atomic JSON snapshot reader/writer.
//! - `PostgresBridgeConfig`: DSN parser/validator (`DATABASE_URL` / `OMNIMIND_PG_DSN`) and canonical
//!   PostgreSQL + `pgvector` DDL and parameterized SQL generator.

use std::collections::VecDeque;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::VectorStoreError;

/// Collection-level metadata row stored in SQLite.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CollectionMeta {
    pub name: String,
    pub storage_mode: String,
    pub vector_dim: usize,
    pub record_count: usize,
    pub parquet_path: Option<String>,
    pub updated_at: String,
    pub extra: Value,
}

/// Per-vector manifest row tracked in SQLite.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VectorManifestEntry {
    pub id: String,
    pub collection: String,
    pub domain: String,
    pub dim: usize,
    pub parquet_path: Option<String>,
    pub payload: Value,
    pub synced_qdrant: bool,
    pub updated_at: String,
}

/// Cached scalar metric (e.g. IIT Phi, surprise, latency) row in SQLite.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MetricCacheRow {
    pub metric_key: String,
    pub namespace: String,
    pub value_f64: f64,
    pub meta: Value,
    pub updated_at: String,
}

/// Telemetry record logged on each search operation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SearchTelemetry {
    pub collection: String,
    pub query_dim: usize,
    pub top_k: usize,
    pub hit_count: usize,
    pub provenance: String,
    pub latency_us: u64,
    pub domain_filter: Option<String>,
    pub created_at: String,
}

/// Embedded SQLite metadata, manifest, metric cache, and telemetry store.
pub struct SqliteMetaStore {
    conn: Connection,
    path: Option<PathBuf>,
}

impl fmt::Debug for SqliteMetaStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SqliteMetaStore")
            .field("path", &self.path)
            .finish()
    }
}

impl SqliteMetaStore {
    /// Opens or creates a file-backed SQLite metadata store with WAL enabled.
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self, VectorStoreError> {
        let path_buf = path.as_ref().to_path_buf();
        if let Some(parent) = path_buf.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(&path_buf)?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;")?;
        let store = Self {
            conn,
            path: Some(path_buf),
        };
        store.init_schema()?;
        Ok(store)
    }

    /// Opens an ephemeral in-memory SQLite store (ideal for tests or scratch sessions).
    pub fn open_in_memory() -> Result<Self, VectorStoreError> {
        let conn = Connection::open_in_memory()?;
        let store = Self { conn, path: None };
        store.init_schema()?;
        Ok(store)
    }

    /// Returns the filesystem path if file-backed.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    fn init_schema(&self) -> Result<(), VectorStoreError> {
        self.conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS collections (
                name TEXT PRIMARY KEY,
                storage_mode TEXT NOT NULL,
                vector_dim INTEGER NOT NULL,
                record_count INTEGER NOT NULL,
                parquet_path TEXT,
                updated_at TEXT NOT NULL,
                extra_json TEXT NOT NULL DEFAULT '{}'
            );

            CREATE TABLE IF NOT EXISTS vector_manifests (
                collection TEXT NOT NULL,
                id TEXT NOT NULL,
                domain TEXT NOT NULL,
                dim INTEGER NOT NULL,
                parquet_path TEXT,
                payload_json TEXT NOT NULL DEFAULT '{}',
                synced_qdrant INTEGER NOT NULL DEFAULT 0,
                updated_at TEXT NOT NULL,
                PRIMARY KEY (collection, id)
            );
            CREATE INDEX IF NOT EXISTS idx_manifests_domain
                ON vector_manifests (collection, domain);

            CREATE TABLE IF NOT EXISTS metric_cache (
                metric_key TEXT PRIMARY KEY,
                namespace TEXT NOT NULL,
                value_f64 REAL NOT NULL,
                meta_json TEXT NOT NULL DEFAULT '{}',
                updated_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_metric_cache_ns
                ON metric_cache (namespace);

            CREATE TABLE IF NOT EXISTS search_telemetry (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                collection TEXT NOT NULL,
                query_dim INTEGER NOT NULL,
                top_k INTEGER NOT NULL,
                hit_count INTEGER NOT NULL,
                provenance TEXT NOT NULL,
                latency_us INTEGER NOT NULL,
                domain_filter TEXT,
                created_at TEXT NOT NULL
            );
            ",
        )?;
        Ok(())
    }

    /// Upserts collection metadata.
    pub fn upsert_collection(&self, meta: &CollectionMeta) -> Result<(), VectorStoreError> {
        let extra_json = serde_json::to_string(&meta.extra)?;
        let updated_at = if meta.updated_at.is_empty() {
            Utc::now().to_rfc3339()
        } else {
            meta.updated_at.clone()
        };
        self.conn.execute(
            "
            INSERT INTO collections
                (name, storage_mode, vector_dim, record_count, parquet_path, updated_at, extra_json)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            ON CONFLICT(name) DO UPDATE SET
                storage_mode = excluded.storage_mode,
                vector_dim = excluded.vector_dim,
                record_count = excluded.record_count,
                parquet_path = excluded.parquet_path,
                updated_at = excluded.updated_at,
                extra_json = excluded.extra_json
            ",
            params![
                meta.name,
                meta.storage_mode,
                meta.vector_dim as i64,
                meta.record_count as i64,
                meta.parquet_path,
                updated_at,
                extra_json,
            ],
        )?;
        Ok(())
    }

    /// Fetches collection metadata by collection name.
    pub fn get_collection(&self, name: &str) -> Result<Option<CollectionMeta>, VectorStoreError> {
        let row = self
            .conn
            .query_row(
                "SELECT name, storage_mode, vector_dim, record_count, parquet_path, updated_at, extra_json
                 FROM collections WHERE name = ?1",
                params![name],
                |r| {
                    let extra_raw: String = r.get(6)?;
                    let extra = serde_json::from_str(&extra_raw).unwrap_or_else(|_| json!({}));
                    Ok(CollectionMeta {
                        name: r.get(0)?,
                        storage_mode: r.get(1)?,
                        vector_dim: r.get::<_, i64>(2)?.max(0) as usize,
                        record_count: r.get::<_, i64>(3)?.max(0) as usize,
                        parquet_path: r.get(4)?,
                        updated_at: r.get(5)?,
                        extra,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    /// Lists all tracked collections ordered by name.
    pub fn list_collections(&self) -> Result<Vec<CollectionMeta>, VectorStoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT name, storage_mode, vector_dim, record_count, parquet_path, updated_at, extra_json
             FROM collections ORDER BY name ASC",
        )?;
        let iter = stmt.query_map([], |r| {
            let extra_raw: String = r.get(6)?;
            let extra = serde_json::from_str(&extra_raw).unwrap_or_else(|_| json!({}));
            Ok(CollectionMeta {
                name: r.get(0)?,
                storage_mode: r.get(1)?,
                vector_dim: r.get::<_, i64>(2)?.max(0) as usize,
                record_count: r.get::<_, i64>(3)?.max(0) as usize,
                parquet_path: r.get(4)?,
                updated_at: r.get(5)?,
                extra,
            })
        })?;
        let mut out = Vec::new();
        for item in iter {
            out.push(item?);
        }
        Ok(out)
    }

    /// Upserts a single vector manifest entry.
    pub fn upsert_manifest(&self, entry: &VectorManifestEntry) -> Result<(), VectorStoreError> {
        let payload_json = serde_json::to_string(&entry.payload)?;
        let updated_at = if entry.updated_at.is_empty() {
            Utc::now().to_rfc3339()
        } else {
            entry.updated_at.clone()
        };
        self.conn.execute(
            "
            INSERT INTO vector_manifests
                (collection, id, domain, dim, parquet_path, payload_json, synced_qdrant, updated_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            ON CONFLICT(collection, id) DO UPDATE SET
                domain = excluded.domain,
                dim = excluded.dim,
                parquet_path = excluded.parquet_path,
                payload_json = excluded.payload_json,
                synced_qdrant = excluded.synced_qdrant,
                updated_at = excluded.updated_at
            ",
            params![
                entry.collection,
                entry.id,
                entry.domain,
                entry.dim as i64,
                entry.parquet_path,
                payload_json,
                if entry.synced_qdrant { 1i64 } else { 0i64 },
                updated_at,
            ],
        )?;
        Ok(())
    }

    /// Upserts a batch of vector manifest entries inside a single SQLite transaction.
    pub fn upsert_manifests_batch(
        &mut self,
        entries: &[VectorManifestEntry],
    ) -> Result<usize, VectorStoreError> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "
                INSERT INTO vector_manifests
                    (collection, id, domain, dim, parquet_path, payload_json, synced_qdrant, updated_at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                ON CONFLICT(collection, id) DO UPDATE SET
                    domain = excluded.domain,
                    dim = excluded.dim,
                    parquet_path = excluded.parquet_path,
                    payload_json = excluded.payload_json,
                    synced_qdrant = excluded.synced_qdrant,
                    updated_at = excluded.updated_at
                ",
            )?;
            for entry in entries {
                let payload_json = serde_json::to_string(&entry.payload)?;
                let updated_at = if entry.updated_at.is_empty() {
                    Utc::now().to_rfc3339()
                } else {
                    entry.updated_at.clone()
                };
                stmt.execute(params![
                    entry.collection,
                    entry.id,
                    entry.domain,
                    entry.dim as i64,
                    entry.parquet_path,
                    payload_json,
                    if entry.synced_qdrant { 1i64 } else { 0i64 },
                    updated_at,
                ])?;
            }
        }
        tx.commit()?;
        Ok(entries.len())
    }

    /// Counts indexed vector manifests for a collection.
    pub fn count_manifests(&self, collection: &str) -> Result<usize, VectorStoreError> {
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM vector_manifests WHERE collection = ?1",
            params![collection],
            |r| r.get(0),
        )?;
        Ok(count.max(0) as usize)
    }

    /// Lists manifests for `collection` still flagged `synced_qdrant = false`
    /// (pending Qdrant mirror), ordered deterministically by id. `limit = None`
    /// returns all pending manifests.
    pub fn list_unsynced_manifests(
        &self,
        collection: &str,
        limit: Option<usize>,
    ) -> Result<Vec<VectorManifestEntry>, VectorStoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT collection, id, domain, dim, parquet_path, payload_json, synced_qdrant, updated_at
             FROM vector_manifests
             WHERE collection = ?1 AND synced_qdrant = 0
             ORDER BY id ASC
             LIMIT ?2",
        )?;
        let iter = stmt.query_map(
            params![collection, limit.map(|l| l as i64).unwrap_or(-1)],
            |r| {
                let payload_raw: String = r.get(5)?;
                let payload = serde_json::from_str(&payload_raw).unwrap_or_else(|_| json!({}));
                Ok(VectorManifestEntry {
                    collection: r.get(0)?,
                    id: r.get(1)?,
                    domain: r.get(2)?,
                    dim: r.get::<_, i64>(3)?.max(0) as usize,
                    parquet_path: r.get(4)?,
                    payload,
                    synced_qdrant: r.get::<_, i64>(6)? != 0,
                    updated_at: r.get(7)?,
                })
            },
        )?;
        let mut out = Vec::new();
        for item in iter {
            out.push(item?);
        }
        Ok(out)
    }

    /// Flags the given manifest ids as mirrored to Qdrant (`synced_qdrant = 1`) inside a
    /// single transaction. Returns the number of manifest rows actually updated.
    pub fn mark_manifests_synced_qdrant(
        &mut self,
        collection: &str,
        ids: &[String],
    ) -> Result<usize, VectorStoreError> {
        if ids.is_empty() {
            return Ok(0);
        }
        let now = Utc::now().to_rfc3339();
        let tx = self.conn.transaction()?;
        let mut updated = 0usize;
        {
            let mut stmt = tx.prepare(
                "UPDATE vector_manifests
                 SET synced_qdrant = 1, updated_at = ?1
                 WHERE collection = ?2 AND id = ?3",
            )?;
            for id in ids {
                updated += stmt.execute(params![now, collection, id])?;
            }
        }
        tx.commit()?;
        Ok(updated)
    }

    /// Inserts or updates a phi/metric cache row.
    pub fn put_metric(
        &self,
        metric_key: &str,
        namespace: &str,
        value_f64: f64,
        meta: &Value,
    ) -> Result<(), VectorStoreError> {
        let meta_json = serde_json::to_string(meta)?;
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "
            INSERT INTO metric_cache (metric_key, namespace, value_f64, meta_json, updated_at)
            VALUES (?1, ?2, ?3, ?4, ?5)
            ON CONFLICT(metric_key) DO UPDATE SET
                namespace = excluded.namespace,
                value_f64 = excluded.value_f64,
                meta_json = excluded.meta_json,
                updated_at = excluded.updated_at
            ",
            params![metric_key, namespace, value_f64, meta_json, now],
        )?;
        Ok(())
    }

    /// Retrieves a cached metric row by `metric_key`.
    pub fn get_metric(&self, metric_key: &str) -> Result<Option<MetricCacheRow>, VectorStoreError> {
        let row = self
            .conn
            .query_row(
                "SELECT metric_key, namespace, value_f64, meta_json, updated_at
                 FROM metric_cache WHERE metric_key = ?1",
                params![metric_key],
                |r| {
                    let meta_raw: String = r.get(3)?;
                    let meta = serde_json::from_str(&meta_raw).unwrap_or_else(|_| json!({}));
                    Ok(MetricCacheRow {
                        metric_key: r.get(0)?,
                        namespace: r.get(1)?,
                        value_f64: r.get(2)?,
                        meta,
                        updated_at: r.get(4)?,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    /// Records a search telemetry row and returns the inserted row ID.
    pub fn record_search_telemetry(
        &self,
        entry: &SearchTelemetry,
    ) -> Result<i64, VectorStoreError> {
        let created_at = if entry.created_at.is_empty() {
            Utc::now().to_rfc3339()
        } else {
            entry.created_at.clone()
        };
        self.conn.execute(
            "
            INSERT INTO search_telemetry
                (collection, query_dim, top_k, hit_count, provenance, latency_us, domain_filter, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            ",
            params![
                entry.collection,
                entry.query_dim as i64,
                entry.top_k as i64,
                entry.hit_count as i64,
                entry.provenance,
                entry.latency_us as i64,
                entry.domain_filter,
                created_at,
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Returns up to `limit` most recent search telemetry rows (newest first).
    pub fn recent_search_telemetry(
        &self,
        limit: usize,
    ) -> Result<Vec<SearchTelemetry>, VectorStoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT collection, query_dim, top_k, hit_count, provenance, latency_us, domain_filter, created_at
             FROM search_telemetry ORDER BY id DESC LIMIT ?1",
        )?;
        let iter = stmt.query_map(params![limit as i64], |r| {
            Ok(SearchTelemetry {
                collection: r.get(0)?,
                query_dim: r.get::<_, i64>(1)?.max(0) as usize,
                top_k: r.get::<_, i64>(2)?.max(0) as usize,
                hit_count: r.get::<_, i64>(3)?.max(0) as usize,
                provenance: r.get(4)?,
                latency_us: r.get::<_, i64>(5)?.max(0) as u64,
                domain_filter: r.get(6)?,
                created_at: r.get(7)?,
            })
        })?;
        let mut out = Vec::new();
        for item in iter {
            out.push(item?);
        }
        Ok(out)
    }
}

/// Envelope written per line in a JSONL append log.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct JsonlEnvelope {
    pub ts: String,
    pub event_type: String,
    pub payload: Value,
}

/// Append-only JSONL event log and atomic JSON snapshot helper.
#[derive(Debug, Clone)]
pub struct JsonlAppendLog {
    path: PathBuf,
}

impl JsonlAppendLog {
    /// Creates a handle targeting `path` (created lazily on first append).
    pub fn new<P: AsRef<Path>>(path: P) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
        }
    }

    /// Returns the log file path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Appends a single JSONL event line and flushes/syncs data to disk.
    pub fn append_event<T: Serialize>(
        &self,
        event_type: &str,
        payload: &T,
    ) -> Result<JsonlEnvelope, VectorStoreError> {
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let envelope = JsonlEnvelope {
            ts: Utc::now().to_rfc3339(),
            event_type: event_type.to_string(),
            payload: serde_json::to_value(payload)?,
        };
        let mut line = serde_json::to_string(&envelope)?;
        line.push('\n');

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        file.write_all(line.as_bytes())?;
        file.sync_data()?;
        Ok(envelope)
    }

    /// Reads the last `limit` JSONL events in chronological order.
    pub fn read_tail(&self, limit: usize) -> Result<Vec<JsonlEnvelope>, VectorStoreError> {
        if limit == 0 || !self.path.exists() {
            return Ok(Vec::new());
        }
        let file = File::open(&self.path)?;
        let reader = BufReader::new(file);
        let mut ring = VecDeque::with_capacity(limit);

        for line_res in reader.lines() {
            let line = line_res?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let env: JsonlEnvelope = serde_json::from_str(trimmed)?;
            if ring.len() == limit {
                ring.pop_front();
            }
            ring.push_back(env);
        }

        Ok(ring.into_iter().collect())
    }

    /// Reads all JSONL events in chronological order.
    pub fn read_all(&self) -> Result<Vec<JsonlEnvelope>, VectorStoreError> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }
        let file = File::open(&self.path)?;
        let reader = BufReader::new(file);
        let mut out = Vec::new();
        for line_res in reader.lines() {
            let line = line_res?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            out.push(serde_json::from_str(trimmed)?);
        }
        Ok(out)
    }

    /// Writes a JSON snapshot atomically via temp file + sync + rename.
    pub fn write_json_snapshot<P: AsRef<Path>, T: Serialize>(
        path: P,
        value: &T,
    ) -> Result<(), VectorStoreError> {
        let path_ref = path.as_ref();
        if let Some(parent) = path_ref.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let bytes = serde_json::to_vec_pretty(value)?;
        // `Utc::now()` is monotonic/infallible — no silent epoch-0 fallback on clock errors.
        let nanos = Utc::now()
            .timestamp_nanos_opt()
            .map(|n| n.max(0) as u128)
            .unwrap_or(0);
        let tmp_name = format!(
            ".{}.tmp.{}.{}",
            path_ref
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("snapshot.json"),
            std::process::id(),
            nanos
        );
        let tmp_path = path_ref.with_file_name(tmp_name);
        {
            let mut file = File::create(&tmp_path)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
        }
        fs::rename(&tmp_path, path_ref)?;
        Ok(())
    }

    /// Reads and deserializes a JSON snapshot from `path`.
    pub fn read_json_snapshot<P: AsRef<Path>, T: DeserializeOwned>(
        path: P,
    ) -> Result<T, VectorStoreError> {
        let bytes = fs::read(path)?;
        Ok(serde_json::from_slice(&bytes)?)
    }
}

/// PostgreSQL + `pgvector` bridge configuration, DSN validator, and DDL/SQL generator.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PostgresBridgeConfig {
    dsn: String,
    pub host: String,
    pub port: u16,
    pub database: String,
    pub user: Option<String>,
    pub ssl_mode: Option<String>,
    pub schema: String,
    pub table_prefix: String,
    pub vector_dim: usize,
}

impl fmt::Debug for PostgresBridgeConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PostgresBridgeConfig")
            .field("dsn", &self.redacted_dsn())
            .field("host", &self.host)
            .field("port", &self.port)
            .field("database", &self.database)
            .field("user", &self.user)
            .field("ssl_mode", &self.ssl_mode)
            .field("schema", &self.schema)
            .field("table_prefix", &self.table_prefix)
            .field("vector_dim", &self.vector_dim)
            .finish()
    }
}

impl PostgresBridgeConfig {
    /// Loads configuration from `OMNIMIND_PG_DSN` or `DATABASE_URL` environment variables.
    /// Returns `Ok(None)` when neither variable is set or both are empty.
    pub fn from_env() -> Result<Option<Self>, VectorStoreError> {
        let raw = std::env::var("OMNIMIND_PG_DSN")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                std::env::var("DATABASE_URL")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
            });
        match raw {
            Some(dsn) => Ok(Some(Self::parse_dsn(&dsn)?)),
            None => Ok(None),
        }
    }

    /// Parses and validates a PostgreSQL DSN (`postgres://...` or `postgresql://...`).
    pub fn parse_dsn(dsn: &str) -> Result<Self, VectorStoreError> {
        let trimmed = dsn.trim();
        let rest = trimmed
            .strip_prefix("postgres://")
            .or_else(|| trimmed.strip_prefix("postgresql://"))
            .ok_or_else(|| {
                VectorStoreError::Config(
                    "PostgreSQL DSN must start with 'postgres://' or 'postgresql://'".into(),
                )
            })?;

        let (before_query, query_opt) = match rest.split_once('?') {
            Some((left, right)) => (left, Some(right)),
            None => (rest, None),
        };

        let (authority, db_part) = before_query.split_once('/').ok_or_else(|| {
            VectorStoreError::Config("PostgreSQL DSN missing '/<database>' path".into())
        })?;
        let database = db_part.trim();
        if database.is_empty() {
            return Err(VectorStoreError::Config(
                "PostgreSQL DSN database name cannot be empty".into(),
            ));
        }

        let (user_info, host_port) = match authority.rsplit_once('@') {
            Some((u, hp)) => (Some(u), hp),
            None => (None, authority),
        };
        let user = user_info.and_then(|ui| {
            let u = ui.split(':').next().unwrap_or("").trim();
            if u.is_empty() {
                None
            } else {
                Some(u.to_string())
            }
        });

        let (host, port) = parse_host_port(host_port)?;
        if host.is_empty() {
            return Err(VectorStoreError::Config(
                "PostgreSQL DSN host cannot be empty".into(),
            ));
        }

        let mut ssl_mode = None;
        if let Some(query) = query_opt {
            for pair in query.split('&') {
                if let Some((k, v)) = pair.split_once('=') {
                    if k.eq_ignore_ascii_case("sslmode") && !v.is_empty() {
                        ssl_mode = Some(v.to_string());
                    }
                }
            }
        }

        Ok(Self {
            dsn: trimmed.to_string(),
            host,
            port,
            database: database.to_string(),
            user,
            ssl_mode,
            schema: "omnimind".to_string(),
            table_prefix: "omnimind".to_string(),
            vector_dim: 384,
        })
    }

    /// Sets the PostgreSQL schema identifier (validated as safe SQL identifier).
    pub fn with_schema(mut self, schema: impl Into<String>) -> Result<Self, VectorStoreError> {
        let s = schema.into();
        validate_sql_ident(&s, "schema")?;
        self.schema = s;
        Ok(self)
    }

    /// Sets the table prefix (validated as safe SQL identifier).
    pub fn with_table_prefix(
        mut self,
        prefix: impl Into<String>,
    ) -> Result<Self, VectorStoreError> {
        let p = prefix.into();
        validate_sql_ident(&p, "table_prefix")?;
        self.table_prefix = p;
        Ok(self)
    }

    /// Sets the target pgvector column dimension (must be > 0).
    pub fn with_vector_dim(mut self, dim: usize) -> Result<Self, VectorStoreError> {
        if dim == 0 {
            return Err(VectorStoreError::Config(
                "vector_dim must be greater than 0".into(),
            ));
        }
        self.vector_dim = dim;
        Ok(self)
    }

    /// Returns the raw configured DSN.
    pub fn dsn(&self) -> &str {
        &self.dsn
    }

    /// Returns the DSN with any password redacted as `***`.
    pub fn redacted_dsn(&self) -> String {
        let scheme_end = self.dsn.find("://").map(|i| i + 3).unwrap_or(0);
        let after_scheme = &self.dsn[scheme_end..];
        if let Some(at_pos) = after_scheme.find('@') {
            let user_info = &after_scheme[..at_pos];
            if let Some(colon_pos) = user_info.find(':') {
                let mut out = String::with_capacity(self.dsn.len());
                out.push_str(&self.dsn[..scheme_end]);
                out.push_str(&user_info[..colon_pos]);
                out.push_str(":***");
                out.push_str(&after_scheme[at_pos..]);
                return out;
            }
        }
        self.dsn.clone()
    }

    /// Generates canonical PostgreSQL + `pgvector` DDL for OmniMind vector storage and metadata.
    pub fn generate_ddl(&self) -> String {
        let schema = &self.schema;
        let prefix = &self.table_prefix;
        let dim = self.vector_dim;
        format!(
            "CREATE EXTENSION IF NOT EXISTS vector;\n\
             CREATE SCHEMA IF NOT EXISTS {schema};\n\
             \n\
             CREATE TABLE IF NOT EXISTS {schema}.{prefix}_collections (\n\
                 name TEXT PRIMARY KEY,\n\
                 storage_mode TEXT NOT NULL DEFAULT 'parquet_preferred_dual_qdrant',\n\
                 vector_dim INTEGER NOT NULL,\n\
                 record_count BIGINT NOT NULL DEFAULT 0,\n\
                 parquet_path TEXT,\n\
                 extra JSONB NOT NULL DEFAULT '{{}}'::jsonb,\n\
                 updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()\n\
             );\n\
             \n\
             CREATE TABLE IF NOT EXISTS {schema}.{prefix}_vectors (\n\
                 collection TEXT NOT NULL,\n\
                 id TEXT NOT NULL,\n\
                 domain TEXT NOT NULL,\n\
                 embedding vector({dim}) NOT NULL,\n\
                 payload JSONB NOT NULL DEFAULT '{{}}'::jsonb,\n\
                 text_content TEXT,\n\
                 parquet_source TEXT,\n\
                 updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),\n\
                 PRIMARY KEY (collection, id)\n\
             );\n\
             \n\
             CREATE INDEX IF NOT EXISTS idx_{prefix}_vectors_domain\n\
                 ON {schema}.{prefix}_vectors (collection, domain);\n\
             CREATE INDEX IF NOT EXISTS idx_{prefix}_vectors_hnsw_cosine\n\
                 ON {schema}.{prefix}_vectors USING hnsw (embedding vector_cosine_ops);\n\
             \n\
             CREATE TABLE IF NOT EXISTS {schema}.{prefix}_metrics (\n\
                 metric_key TEXT PRIMARY KEY,\n\
                 namespace TEXT NOT NULL,\n\
                 value_f64 DOUBLE PRECISION NOT NULL,\n\
                 meta JSONB NOT NULL DEFAULT '{{}}'::jsonb,\n\
                 updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()\n\
             );\n"
        )
    }

    /// Generates parameterized SQL (`$1..$7`) for upserting a vector record into PostgreSQL.
    pub fn upsert_vector_sql(&self) -> String {
        let schema = &self.schema;
        let prefix = &self.table_prefix;
        format!(
            "INSERT INTO {schema}.{prefix}_vectors \
                (collection, id, domain, embedding, payload, text_content, parquet_source, updated_at) \
             VALUES ($1, $2, $3, $4::vector, $5::jsonb, $6, $7, NOW()) \
             ON CONFLICT (collection, id) DO UPDATE SET \
                domain = EXCLUDED.domain, \
                embedding = EXCLUDED.embedding, \
                payload = EXCLUDED.payload, \
                text_content = EXCLUDED.text_content, \
                parquet_source = EXCLUDED.parquet_source, \
                updated_at = NOW();"
        )
    }

    /// Generates parameterized SQL (`$1..$4`) for upserting a metric cache row into PostgreSQL.
    pub fn upsert_metric_sql(&self) -> String {
        let schema = &self.schema;
        let prefix = &self.table_prefix;
        format!(
            "INSERT INTO {schema}.{prefix}_metrics (metric_key, namespace, value_f64, meta, updated_at) \
             VALUES ($1, $2, $3, $4::jsonb, NOW()) \
             ON CONFLICT (metric_key) DO UPDATE SET \
                namespace = EXCLUDED.namespace, \
                value_f64 = EXCLUDED.value_f64, \
                meta = EXCLUDED.meta, \
                updated_at = NOW();"
        )
    }

    /// Generates parameterized pgvector cosine similarity search SQL (`$1`: vector, `$2`: collection, `$3`: domain or NULL, `$4`: limit).
    pub fn search_cosine_sql(&self) -> String {
        let schema = &self.schema;
        let prefix = &self.table_prefix;
        format!(
            "SELECT id, collection, domain, payload, text_content, \
                    1.0 - (embedding <=> $1::vector) AS score \
             FROM {schema}.{prefix}_vectors \
             WHERE collection = $2 \
               AND ($3::text IS NULL OR LOWER(domain) = LOWER($3::text)) \
             ORDER BY embedding <=> $1::vector ASC \
             LIMIT $4;"
        )
    }
}

fn parse_host_port(host_port: &str) -> Result<(String, u16), VectorStoreError> {
    if host_port.starts_with('[') {
        // IPv6 literal: [::1]:5432 or [::1]
        let end = host_port
            .find(']')
            .ok_or_else(|| VectorStoreError::Config("unclosed IPv6 bracket in DSN host".into()))?;
        let host = host_port[1..end].to_string();
        let rem = &host_port[end + 1..];
        let port = if let Some(p_str) = rem.strip_prefix(':') {
            p_str
                .parse::<u16>()
                .map_err(|_| VectorStoreError::Config(format!("invalid port: {p_str}")))?
        } else {
            5432
        };
        Ok((host, port))
    } else if let Some((h, p_str)) = host_port.rsplit_once(':') {
        let port = p_str
            .parse::<u16>()
            .map_err(|_| VectorStoreError::Config(format!("invalid port: {p_str}")))?;
        Ok((h.trim().to_string(), port))
    } else {
        Ok((host_port.trim().to_string(), 5432))
    }
}

fn validate_sql_ident(ident: &str, field: &str) -> Result<(), VectorStoreError> {
    let valid = !ident.is_empty()
        && ident
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
        && ident
            .chars()
            .next()
            .map(|c| c.is_ascii_alphabetic() || c == '_')
            .unwrap_or(false);
    if !valid {
        return Err(VectorStoreError::Config(format!(
            "invalid SQL identifier for {field}: '{ident}'"
        )));
    }
    Ok(())
}
