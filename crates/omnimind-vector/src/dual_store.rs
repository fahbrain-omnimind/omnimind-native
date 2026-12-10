// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Dual Qdrant + Preferential Legitimate Parquet storage orchestration.
//!
//! By default (`DualMode::ParquetPreferredDualQdrant`), legitimate Apache Arrow Parquet is the
//! first-class operational store, accompanied by SQLite metadata/telemetry, JSONL append logs,
//! optional PostgreSQL configuration, and non-blocking best-effort Qdrant REST mirroring/fallback.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::parquet_store::{ParquetVectorStore, SearchHit, VectorRecord};
use crate::persistence::{
    CollectionMeta, JsonlAppendLog, PostgresBridgeConfig, SearchTelemetry, SqliteMetaStore,
    VectorManifestEntry,
};
use crate::VectorStoreError;

/// Operational storage routing mode for `DualVectorStore`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DualMode {
    /// Parquet is the primary local operational store; Qdrant is mirrored/merged when online,
    /// and offline Qdrant never causes read or write failures.
    #[default]
    ParquetPreferredDualQdrant,
    /// Strict local Parquet + SQLite + JSONL operation without any Qdrant network calls.
    ParquetOnly,
    /// Query Qdrant first when online; automatically fall back to Parquet if Qdrant is offline
    /// or returns no hits. Writes always persist locally to Parquet + SQLite + JSONL first.
    QdrantPreferredParquetFallback,
}

impl DualMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            DualMode::ParquetPreferredDualQdrant => "parquet_preferred_dual_qdrant",
            DualMode::ParquetOnly => "parquet_only",
            DualMode::QdrantPreferredParquetFallback => "qdrant_preferred_parquet_fallback",
        }
    }
}

/// Source provenance of hits returned by `DualVectorStore::search`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchProvenance {
    Parquet,
    Qdrant,
    Merged,
}

impl SearchProvenance {
    pub fn as_str(&self) -> &'static str {
        match self {
            SearchProvenance::Parquet => "parquet",
            SearchProvenance::Qdrant => "qdrant",
            SearchProvenance::Merged => "merged",
        }
    }
}

/// Configuration for the optional Qdrant REST client.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QdrantConfig {
    pub base_url: String,
    pub collection: String,
    pub api_key: Option<String>,
    pub timeout_ms: u64,
}

impl QdrantConfig {
    /// Creates a Qdrant REST config with a short default timeout (`500 ms`) for fast degradation.
    pub fn new(base_url: impl Into<String>, collection: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            collection: collection.into(),
            api_key: None,
            timeout_ms: 500,
        }
    }

    pub fn with_api_key(mut self, api_key: impl Into<String>) -> Self {
        self.api_key = Some(api_key.into());
        self
    }

    pub fn with_timeout_ms(mut self, timeout_ms: u64) -> Self {
        self.timeout_ms = timeout_ms.max(50);
        self
    }
}

/// Minimal real HTTP/JSON client for Qdrant REST API endpoints.
#[derive(Debug, Clone)]
pub struct QdrantHttpClient {
    config: QdrantConfig,
    agent: ureq::Agent,
}

impl QdrantHttpClient {
    /// Builds a `QdrantHttpClient` with short connect/read/write timeouts.
    pub fn new(config: QdrantConfig) -> Self {
        let timeout = Duration::from_millis(config.timeout_ms.max(50));
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(timeout)
            .timeout_read(timeout)
            .timeout_write(timeout)
            .build();
        Self { config, agent }
    }

    pub fn config(&self) -> &QdrantConfig {
        &self.config
    }

    fn apply_headers(&self, req: ureq::Request) -> ureq::Request {
        let req = req.set("Content-Type", "application/json");
        if let Some(ref key) = self.config.api_key {
            req.set("api-key", key)
        } else {
            req
        }
    }

    fn collection_url(&self, suffix: &str) -> String {
        let base = self.config.base_url.trim_end_matches('/');
        format!("{base}/collections/{}{suffix}", self.config.collection)
    }

    /// Checks whether the configured Qdrant collection endpoint responds cleanly.
    pub fn health_check(&self) -> bool {
        self.get_collection().is_ok()
    }

    /// `GET /collections/{name}`
    pub fn get_collection(&self) -> Result<Value, VectorStoreError> {
        let url = self.collection_url("");
        let resp = self
            .apply_headers(self.agent.get(&url))
            .call()
            .map_err(|e| VectorStoreError::Http(format!("Qdrant GET {url} failed: {e}")))?;
        resp.into_json::<Value>()
            .map_err(|e| VectorStoreError::Http(format!("Qdrant JSON decode failed: {e}")))
    }

    /// `PUT /collections/{name}` (creates collection if missing).
    pub fn ensure_collection(&self, dim: usize) -> Result<bool, VectorStoreError> {
        if self.get_collection().is_ok() {
            return Ok(false);
        }
        let url = self.collection_url("");
        let body = json!({
            "vectors": {
                "size": dim,
                "distance": "Cosine"
            }
        });
        let resp = self
            .apply_headers(self.agent.put(&url))
            .send_json(body)
            .map_err(|e| VectorStoreError::Http(format!("Qdrant PUT {url} failed: {e}")))?;
        Ok(resp.status() >= 200 && resp.status() < 300)
    }

    /// `PUT /collections/{name}/points?wait=true`
    pub fn upsert_points(&self, records: &[VectorRecord]) -> Result<usize, VectorStoreError> {
        if records.is_empty() {
            return Ok(0);
        }
        let url = self.collection_url("/points?wait=true");
        let points: Vec<Value> = records.iter().map(record_to_qdrant_point).collect();
        let body = json!({ "points": points });
        let _resp = self
            .apply_headers(self.agent.put(&url))
            .send_json(body)
            .map_err(|e| VectorStoreError::Http(format!("Qdrant PUT {url} failed: {e}")))?;
        Ok(records.len())
    }

    /// `POST /collections/{name}/points/search`
    pub fn search_points(
        &self,
        query: &[f32],
        limit: usize,
        domain_filter: Option<&str>,
    ) -> Result<Vec<SearchHit>, VectorStoreError> {
        if query.is_empty() || limit == 0 {
            return Ok(Vec::new());
        }
        let url = self.collection_url("/points/search");
        let mut body = json!({
            "vector": query,
            "limit": limit,
            "with_payload": true
        });
        if let Some(domain) = domain_filter {
            body["filter"] = json!({
                "must": [
                    {
                        "key": "domain",
                        "match": { "value": domain }
                    }
                ]
            });
        }
        let resp = self
            .apply_headers(self.agent.post(&url))
            .send_json(body)
            .map_err(|e| VectorStoreError::Http(format!("Qdrant POST {url} failed: {e}")))?;
        let parsed: Value = resp.into_json().map_err(|e| {
            VectorStoreError::Http(format!("Qdrant search JSON decode failed: {e}"))
        })?;

        let mut hits = Vec::new();
        if let Some(arr) = parsed.get("result").and_then(|v| v.as_array()) {
            for item in arr {
                let payload = item.get("payload").cloned().unwrap_or_else(|| json!({}));
                let id = extract_qdrant_record_id(item, &payload);
                let score = item.get("score").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                let domain = payload
                    .get("domain")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown")
                    .to_string();
                let collection = payload
                    .get("collection")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&self.config.collection)
                    .to_string();
                let text = payload
                    .get("text")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());

                hits.push(SearchHit {
                    id,
                    score,
                    domain,
                    collection,
                    payload,
                    text,
                });
            }
        }
        Ok(hits)
    }

    /// `POST /collections/{name}/points/scroll`
    pub fn scroll_points(
        &self,
        limit: usize,
        offset: Option<Value>,
    ) -> Result<(Vec<VectorRecord>, Option<Value>), VectorStoreError> {
        let url = self.collection_url("/points/scroll");
        let mut body = json!({
            "limit": limit,
            "with_payload": true,
            "with_vector": true
        });
        if let Some(off) = offset {
            body["offset"] = off;
        }
        let resp = self
            .apply_headers(self.agent.post(&url))
            .send_json(body)
            .map_err(|e| VectorStoreError::Http(format!("Qdrant POST {url} failed: {e}")))?;
        let parsed: Value = resp.into_json().map_err(|e| {
            VectorStoreError::Http(format!("Qdrant scroll JSON decode failed: {e}"))
        })?;

        let result = parsed.get("result").cloned().unwrap_or_else(|| json!({}));
        let next_offset = result
            .get("next_page_offset")
            .filter(|v| !v.is_null())
            .cloned();

        let mut records = Vec::new();
        if let Some(points) = result.get("points").and_then(|v| v.as_array()) {
            for pt in points {
                let payload = pt.get("payload").cloned().unwrap_or_else(|| json!({}));
                let id = extract_qdrant_record_id(pt, &payload);
                let vector: Vec<f32> = pt
                    .get("vector")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|x| x.as_f64().map(|f| f as f32))
                            .collect()
                    })
                    .unwrap_or_default();
                let domain = payload
                    .get("domain")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown")
                    .to_string();
                let collection = payload
                    .get("collection")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&self.config.collection)
                    .to_string();
                let text = payload
                    .get("text")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());

                records.push(VectorRecord {
                    id,
                    vector,
                    payload,
                    domain,
                    collection,
                    text,
                });
            }
        }
        Ok((records, next_offset))
    }
}

/// Summary of a dual-layer write operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DualWriteReport {
    pub records_written: usize,
    pub parquet_written: bool,
    pub parquet_path: PathBuf,
    pub jsonl_appended: usize,
    pub sqlite_indexed: usize,
    pub qdrant_mirrored: usize,
    pub qdrant_error: Option<String>,
    /// Records withheld from the Qdrant mirror batch because their vector dimension
    /// did not match the collection's configured dimension.
    #[serde(default)]
    pub skipped_dim_mismatch: usize,
    /// IDs of the dimension-mismatched records (kept local-only, still committed to
    /// Parquet/JSONL/SQLite).
    #[serde(default)]
    pub skipped_dim_mismatch_ids: Vec<String>,
    /// Non-fatal warning captured while committing (e.g. telemetry/sync-flag write).
    #[serde(default)]
    pub telemetry_warning: Option<String>,
}

/// Result of `DualVectorStore::reconcile_unsynced_to_qdrant`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QdrantReconcileReport {
    /// Manifest rows that were pending (`synced_qdrant = false`) when reconcile started.
    pub unsynced_found: usize,
    /// Manifests successfully mirrored to Qdrant and flagged `synced_qdrant = true`.
    pub synced: usize,
    /// Manifests still pending after the reconcile attempt.
    pub remaining_unsynced: usize,
    /// Pending manifests whose records were not present in the in-memory Parquet index.
    pub skipped_missing: usize,
    /// Pending manifests skipped because their dimension mismatches the collection dim.
    pub skipped_dim_mismatch: usize,
    pub qdrant_error: Option<String>,
}

/// Result of a dual-layer search operation with provenance and diagnostics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DualSearchResult {
    pub hits: Vec<SearchHit>,
    pub provenance: SearchProvenance,
    pub parquet_hit_count: usize,
    pub qdrant_hit_count: usize,
    pub qdrant_error: Option<String>,
    /// Non-fatal telemetry-write warning (SQLite telemetry insert failures are surfaced
    /// here instead of being silently dropped).
    #[serde(default)]
    pub telemetry_warning: Option<String>,
    pub latency_us: u64,
}

/// Configuration for `DualVectorStore`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DualStoreConfig {
    pub collection: String,
    pub mode: DualMode,
    pub parquet_path: PathBuf,
    pub sqlite_path: PathBuf,
    pub jsonl_path: PathBuf,
    pub qdrant: Option<QdrantConfig>,
    pub postgres: Option<PostgresBridgeConfig>,
    /// Optional append-only partitioned Parquet root. When `Some`, `upsert` commits a new
    /// immutable `<dir>/<collection>/dt=YYYY-MM-DD/part-*.parquet` part per batch instead
    /// of rewriting the `parquet_path` snapshot. `None` preserves classic snapshot mode.
    #[serde(default)]
    pub partitioned_append_dir: Option<PathBuf>,
}

impl DualStoreConfig {
    /// Creates a Parquet-first dual config rooted in `base_dir` for `collection`.
    pub fn in_directory<P: AsRef<Path>>(base_dir: P, collection: impl Into<String>) -> Self {
        let dir = base_dir.as_ref();
        let coll = collection.into();
        Self {
            parquet_path: dir.join(format!("{coll}.parquet")),
            sqlite_path: dir.join(format!("{coll}.meta.sqlite")),
            jsonl_path: dir.join(format!("{coll}.events.jsonl")),
            collection: coll,
            mode: DualMode::ParquetPreferredDualQdrant,
            qdrant: None,
            postgres: None,
            partitioned_append_dir: None,
        }
    }

    pub fn with_mode(mut self, mode: DualMode) -> Self {
        self.mode = mode;
        self
    }

    pub fn with_qdrant(mut self, qdrant: QdrantConfig) -> Self {
        self.qdrant = Some(qdrant);
        self
    }

    pub fn with_postgres(mut self, pg: PostgresBridgeConfig) -> Self {
        self.postgres = Some(pg);
        self
    }

    /// Enables append-only date-partitioned Parquet commits rooted at `dir`
    /// (`<dir>/<collection>/dt=YYYY-MM-DD/part-*.parquet`) instead of `parquet_path`
    /// snapshot rewrites.
    pub fn with_partitioned_append_dir<P: AsRef<Path>>(mut self, dir: P) -> Self {
        self.partitioned_append_dir = Some(dir.as_ref().to_path_buf());
        self
    }
}

/// Unified Parquet-first + Dual Qdrant + SQLite + JSONL vector storage engine.
pub struct DualVectorStore {
    config: DualStoreConfig,
    parquet_store: ParquetVectorStore,
    sqlite: SqliteMetaStore,
    jsonl: JsonlAppendLog,
    qdrant: Option<QdrantHttpClient>,
}

impl DualVectorStore {
    /// Opens (or initializes) a `DualVectorStore`.
    ///
    /// If `config.parquet_path` already exists on disk, it is loaded automatically into
    /// memory so subsequent searches are immediately operational without Qdrant.
    pub fn open(config: DualStoreConfig) -> Result<Self, VectorStoreError> {
        let sqlite = SqliteMetaStore::open(&config.sqlite_path)?;
        let jsonl = JsonlAppendLog::new(&config.jsonl_path);
        let qdrant = if config.mode == DualMode::ParquetOnly {
            None
        } else {
            config.qdrant.clone().map(QdrantHttpClient::new)
        };

        let mut parquet_store = ParquetVectorStore::new();
        if config.parquet_path.exists() {
            parquet_store.load_parquet(&config.parquet_path, None)?;
        }
        // Append-only partitioned parts (when configured) overlay the legacy snapshot;
        // later parts win on ID conflicts because `load_partitioned_dir` is ordered.
        if let Some(ref dir) = config.partitioned_append_dir {
            parquet_store.load_partitioned_dir(dir, Some(&config.collection), None)?;
        }

        Ok(Self {
            config,
            parquet_store,
            sqlite,
            jsonl,
            qdrant,
        })
    }

    pub fn config(&self) -> &DualStoreConfig {
        &self.config
    }

    pub fn parquet_store(&self) -> &ParquetVectorStore {
        &self.parquet_store
    }

    pub fn parquet_store_mut(&mut self) -> &mut ParquetVectorStore {
        &mut self.parquet_store
    }

    pub fn sqlite(&self) -> &SqliteMetaStore {
        &self.sqlite
    }

    pub fn sqlite_mut(&mut self) -> &mut SqliteMetaStore {
        &mut self.sqlite
    }

    pub fn jsonl(&self) -> &JsonlAppendLog {
        &self.jsonl
    }

    /// Loads records from an external Parquet file (e.g., `/content/hf_data/...`) into memory
    /// and updates SQLite collection metadata.
    pub fn load_parquet_source<P: AsRef<Path>>(
        &mut self,
        path: P,
        max_rows: Option<usize>,
    ) -> Result<usize, VectorStoreError> {
        let path_ref = path.as_ref();
        let loaded = self.parquet_store.load_parquet(path_ref, max_rows)?;
        let dim = self
            .parquet_store
            .records()
            .first()
            .map(|r| r.vector.len())
            .unwrap_or(0);
        self.sqlite.upsert_collection(&CollectionMeta {
            name: self.config.collection.clone(),
            storage_mode: self.config.mode.as_str().to_string(),
            vector_dim: dim,
            record_count: self.parquet_store.len(),
            parquet_path: Some(path_ref.display().to_string()),
            updated_at: Utc::now().to_rfc3339(),
            extra: json!({
                "source_loaded": path_ref.display().to_string(),
                "rows_loaded": loaded,
            }),
        })?;
        Ok(loaded)
    }

    /// Upserts `records` with strict local-durable-first commit ordering:
    ///
    /// 1. **JSONL WAL** — every intent is appended to the local write-ahead log first.
    /// 2. **Durable Parquet commit** — an append-only `dt=YYYY-MM-DD/part-*.parquet` part when
    ///    `partitioned_append_dir` is configured, otherwise an atomic temp+rename rewrite of
    ///    `parquet_path` staged on a cloned index so a failed write never leaks uncommitted
    ///    records into memory (commit-before-expose).
    /// 3. **SQLite commits** — manifests (`synced_qdrant = false`) plus collection metadata.
    /// 4. **In-memory index** — `parquet_store` is mutated only after all durable commits succeed.
    /// 5. **Best-effort Qdrant mirror** — only records whose dimension matches the collection's
    ///    configured dim are sent (mismatches are reported, never fatal); successfully mirrored
    ///    IDs are then flagged `synced_qdrant = true` in SQLite. Qdrant can therefore never be
    ///    ahead of local Parquet/JSONL/SQLite on local write failure. Pending manifests can be
    ///    retried later via `reconcile_unsynced_to_qdrant`.
    ///
    /// In `ParquetPreferredDualQdrant` (and fallback mode), Qdrant connectivity errors never fail
    /// the write; instead they are captured in `DualWriteReport::qdrant_error`.
    pub fn upsert(
        &mut self,
        records: &[VectorRecord],
    ) -> Result<DualWriteReport, VectorStoreError> {
        let now = Utc::now().to_rfc3339();

        // (1) Local WAL: JSONL intent is durable before any other mutation.
        let mut jsonl_appended = 0usize;
        for rec in records {
            self.jsonl.append_event(
                "vector_upsert",
                &json!({
                    "id": rec.id,
                    "collection": rec.collection,
                    "domain": rec.domain,
                    "dim": rec.vector.len(),
                    "synced_qdrant": false,
                }),
            )?;
            jsonl_appended += 1;
        }

        // (2) Durable Parquet commit. In snapshot mode the write is staged on a cloned
        // index so the live in-memory store is untouched until disk commit succeeds.
        let (parquet_written, parquet_path) =
            if let Some(ref dir) = self.config.partitioned_append_dir {
                if records.is_empty() {
                    (false, dir.join(&self.config.collection))
                } else {
                    let part = ParquetVectorStore::write_partitioned_part(
                        dir,
                        &self.config.collection,
                        records,
                    )?;
                    (true, part)
                }
            } else {
                let mut staged = self.parquet_store.clone();
                staged.upsert_records(records);
                staged.save_parquet(&self.config.parquet_path)?;
                (true, self.config.parquet_path.clone())
            };

        // (3) SQLite manifest + collection commits (Qdrant not mirrored yet →
        // synced_qdrant stays false; remote state can never be ahead of local).
        let parquet_path_str = parquet_path.display().to_string();
        let manifests: Vec<VectorManifestEntry> = records
            .iter()
            .map(|r| VectorManifestEntry {
                id: r.id.clone(),
                collection: self.config.collection.clone(),
                domain: r.domain.clone(),
                dim: r.vector.len(),
                parquet_path: Some(parquet_path_str.clone()),
                payload: r.payload.clone(),
                synced_qdrant: false,
                updated_at: now.clone(),
            })
            .collect();
        let sqlite_indexed = self.sqlite.upsert_manifests_batch(&manifests)?;

        let mut merged_len = self.parquet_store.len();
        let mut fresh_ids: HashSet<&str> = HashSet::new();
        for rec in records {
            if self.parquet_store.get(&rec.id).is_none() && fresh_ids.insert(rec.id.as_str()) {
                merged_len += 1;
            }
        }
        let expected_dim = self
            .expected_collection_dim()
            .or_else(|| records.first().map(|r| r.vector.len()));
        self.sqlite.upsert_collection(&CollectionMeta {
            name: self.config.collection.clone(),
            storage_mode: self.config.mode.as_str().to_string(),
            vector_dim: expected_dim.unwrap_or(0),
            record_count: merged_len,
            parquet_path: Some(parquet_path_str),
            updated_at: now,
            extra: json!({
                "qdrant_configured": self.qdrant.is_some(),
                "partitioned_append": self.config.partitioned_append_dir.is_some(),
                "postgres_configured": self.config.postgres.is_some(),
            }),
        })?;

        // (4) Durable local commits succeeded — safe to expose records to in-memory search.
        self.parquet_store.upsert_records(records);

        // (5) Best-effort Qdrant mirror with per-record dimension validation so a single
        // mismatched record cannot fail the whole mirror batch.
        let (mirrorable, dim_mismatch): (Vec<&VectorRecord>, Vec<&VectorRecord>) = records
            .iter()
            .partition(|r| expected_dim.map(|d| r.vector.len() == d).unwrap_or(true));
        let skipped_dim_mismatch_ids: Vec<String> =
            dim_mismatch.iter().map(|r| r.id.clone()).collect();

        let mut telemetry_warning = None;
        let (qdrant_mirrored, qdrant_error) = match &self.qdrant {
            Some(client) if self.config.mode != DualMode::ParquetOnly && !mirrorable.is_empty() => {
                let batch: Vec<VectorRecord> = mirrorable.iter().map(|r| (*r).clone()).collect();
                match client.upsert_points(&batch) {
                    Ok(n) => {
                        let ids: Vec<String> = batch.iter().map(|r| r.id.clone()).collect();
                        if let Err(err) = self
                            .sqlite
                            .mark_manifests_synced_qdrant(&self.config.collection, &ids)
                        {
                            telemetry_warning = Some(format!(
                                "qdrant mirrored but synced_qdrant flag update failed: {err}"
                            ));
                        }
                        (n, None)
                    }
                    Err(err) => (0, Some(err.to_string())),
                }
            }
            _ => (0, None),
        };

        Ok(DualWriteReport {
            records_written: records.len(),
            parquet_written,
            parquet_path,
            jsonl_appended,
            sqlite_indexed,
            qdrant_mirrored,
            qdrant_error,
            skipped_dim_mismatch: dim_mismatch.len(),
            skipped_dim_mismatch_ids,
            telemetry_warning,
        })
    }

    /// The collection's configured vector dimension: the persisted `collections.vector_dim`
    /// when present, otherwise the dimension of the first record in the in-memory index.
    fn expected_collection_dim(&self) -> Option<usize> {
        if let Ok(Some(meta)) = self.sqlite.get_collection(&self.config.collection) {
            if meta.vector_dim > 0 {
                return Some(meta.vector_dim);
            }
        }
        self.parquet_store
            .records()
            .first()
            .map(|r| r.vector.len())
            .filter(|&d| d > 0)
    }

    /// Replays every locally-committed manifest still flagged `synced_qdrant = false` to
    /// Qdrant (when mirroring is enabled) and flags successfully-mirrored manifests
    /// `synced_qdrant = true`. Records missing from the in-memory index or whose
    /// dimension mismatches the collection dim are skipped and reported, never fatal.
    pub fn reconcile_unsynced_to_qdrant(
        &mut self,
    ) -> Result<QdrantReconcileReport, VectorStoreError> {
        let collection = self.config.collection.clone();
        let unsynced = self.sqlite.list_unsynced_manifests(&collection, None)?;
        let mut report = QdrantReconcileReport {
            unsynced_found: unsynced.len(),
            synced: 0,
            remaining_unsynced: unsynced.len(),
            skipped_missing: 0,
            skipped_dim_mismatch: 0,
            qdrant_error: None,
        };
        if unsynced.is_empty() {
            return Ok(report);
        }

        let client = match (&self.qdrant, self.config.mode) {
            (Some(client), mode) if mode != DualMode::ParquetOnly => client,
            _ => {
                report.qdrant_error = Some("qdrant mirroring disabled or unconfigured".to_string());
                return Ok(report);
            }
        };

        let expected_dim = self.expected_collection_dim();
        let mut batch = Vec::new();
        let mut batch_ids = Vec::new();
        for entry in &unsynced {
            if expected_dim.map(|d| entry.dim != d).unwrap_or(false) {
                report.skipped_dim_mismatch += 1;
                continue;
            }
            match self.parquet_store.get(&entry.id) {
                Some(rec) => {
                    batch.push(rec.clone());
                    batch_ids.push(entry.id.clone());
                }
                None => report.skipped_missing += 1,
            }
        }

        if !batch.is_empty() {
            match client.upsert_points(&batch) {
                Ok(_) => {
                    report.synced = self
                        .sqlite
                        .mark_manifests_synced_qdrant(&collection, &batch_ids)?;
                }
                Err(err) => {
                    report.qdrant_error = Some(err.to_string());
                }
            }
        }
        report.remaining_unsynced = report.unsynced_found.saturating_sub(report.synced);
        Ok(report)
    }

    /// Executes cosine similarity search according to `DualMode`, degrading gracefully to Parquet
    /// whenever Qdrant is offline or unconfigured.
    pub fn search(&self, query: &[f32], k: usize, domain_filter: Option<&str>) -> DualSearchResult {
        let start = Instant::now();
        let (hits, provenance, parquet_hit_count, qdrant_hit_count, qdrant_error) =
            match self.config.mode {
                DualMode::ParquetOnly => {
                    let pq_hits = self.parquet_store.search_cosine(query, k, domain_filter);
                    let n = pq_hits.len();
                    (pq_hits, SearchProvenance::Parquet, n, 0, None)
                }
                DualMode::ParquetPreferredDualQdrant => {
                    let pq_hits = self.parquet_store.search_cosine(query, k, domain_filter);
                    let pq_count = pq_hits.len();
                    if let Some(ref client) = self.qdrant {
                        match client.search_points(query, k, domain_filter) {
                            Ok(q_hits) if !q_hits.is_empty() => {
                                let q_count = q_hits.len();
                                let merged = merge_hits(pq_hits, q_hits, k);
                                let prov = if pq_count == 0 {
                                    SearchProvenance::Qdrant
                                } else {
                                    SearchProvenance::Merged
                                };
                                (merged, prov, pq_count, q_count, None)
                            }
                            Ok(_) => (pq_hits, SearchProvenance::Parquet, pq_count, 0, None),
                            Err(err) => (
                                pq_hits,
                                SearchProvenance::Parquet,
                                pq_count,
                                0,
                                Some(err.to_string()),
                            ),
                        }
                    } else {
                        (pq_hits, SearchProvenance::Parquet, pq_count, 0, None)
                    }
                }
                DualMode::QdrantPreferredParquetFallback => {
                    let mut q_err = None;
                    if let Some(ref client) = self.qdrant {
                        match client.search_points(query, k, domain_filter) {
                            Ok(q_hits) if !q_hits.is_empty() => {
                                let q_count = q_hits.len();
                                let latency_us = start.elapsed().as_micros() as u64;
                                let telemetry_warning = self.log_telemetry(
                                    query.len(),
                                    k,
                                    q_count,
                                    SearchProvenance::Qdrant,
                                    latency_us,
                                    domain_filter,
                                );
                                return DualSearchResult {
                                    hits: q_hits,
                                    provenance: SearchProvenance::Qdrant,
                                    parquet_hit_count: 0,
                                    qdrant_hit_count: q_count,
                                    qdrant_error: None,
                                    telemetry_warning,
                                    latency_us,
                                };
                            }
                            Ok(_) => {}
                            Err(err) => q_err = Some(err.to_string()),
                        }
                    }
                    let pq_hits = self.parquet_store.search_cosine(query, k, domain_filter);
                    let pq_count = pq_hits.len();
                    (pq_hits, SearchProvenance::Parquet, pq_count, 0, q_err)
                }
            };

        let latency_us = start.elapsed().as_micros() as u64;
        let telemetry_warning = self.log_telemetry(
            query.len(),
            k,
            hits.len(),
            provenance,
            latency_us,
            domain_filter,
        );

        DualSearchResult {
            hits,
            provenance,
            parquet_hit_count,
            qdrant_hit_count,
            qdrant_error,
            telemetry_warning,
            latency_us,
        }
    }

    /// Executes ternary-quantized search directly over the local Parquet store.
    pub fn search_ternary(
        &self,
        query: &[f32],
        k: usize,
        threshold: f32,
        domain_filter: Option<&str>,
    ) -> DualSearchResult {
        let start = Instant::now();
        let hits = self
            .parquet_store
            .search_ternary(query, k, threshold, domain_filter);
        let count = hits.len();
        let latency_us = start.elapsed().as_micros() as u64;
        let telemetry_warning = self.log_telemetry(
            query.len(),
            k,
            count,
            SearchProvenance::Parquet,
            latency_us,
            domain_filter,
        );
        DualSearchResult {
            hits,
            provenance: SearchProvenance::Parquet,
            parquet_hit_count: count,
            qdrant_hit_count: 0,
            qdrant_error: None,
            telemetry_warning,
            latency_us,
        }
    }

    /// Best-effort telemetry write. Returns `None` on success or `Some(warning)` when the
    /// SQLite insert fails — the warning is surfaced via `DualSearchResult::telemetry_warning`
    /// instead of being silently dropped.
    fn log_telemetry(
        &self,
        query_dim: usize,
        top_k: usize,
        hit_count: usize,
        provenance: SearchProvenance,
        latency_us: u64,
        domain_filter: Option<&str>,
    ) -> Option<String> {
        match self.sqlite.record_search_telemetry(&SearchTelemetry {
            collection: self.config.collection.clone(),
            query_dim,
            top_k,
            hit_count,
            provenance: provenance.as_str().to_string(),
            latency_us,
            domain_filter: domain_filter.map(|s| s.to_string()),
            created_at: Utc::now().to_rfc3339(),
        }) {
            Ok(_) => None,
            Err(err) => Some(format!("search telemetry write failed: {err}")),
        }
    }
}

fn merge_hits(
    parquet_hits: Vec<SearchHit>,
    qdrant_hits: Vec<SearchHit>,
    k: usize,
) -> Vec<SearchHit> {
    let mut by_id: HashMap<String, SearchHit> = HashMap::new();
    for hit in parquet_hits.into_iter().chain(qdrant_hits) {
        by_id
            .entry(hit.id.clone())
            .and_modify(|existing| {
                if hit.score > existing.score {
                    *existing = hit.clone();
                }
            })
            .or_insert(hit);
    }
    let mut merged: Vec<SearchHit> = by_id.into_values().collect();
    merged.sort_by(|a, b| b.score.total_cmp(&a.score));
    merged.truncate(k);
    merged
}

fn record_to_qdrant_point(rec: &VectorRecord) -> Value {
    let qdrant_id: Value = if let Ok(num) = rec.id.parse::<u64>() {
        json!(num)
    } else if is_uuid_like(&rec.id) {
        json!(rec.id)
    } else {
        json!(fnv1a_64(rec.id.as_bytes()))
    };

    let mut payload_obj = match &rec.payload {
        Value::Object(map) => map.clone(),
        other => {
            let mut m = serde_json::Map::new();
            m.insert("raw_payload".to_string(), other.clone());
            m
        }
    };
    payload_obj.insert("record_id".to_string(), json!(rec.id));
    payload_obj.insert("domain".to_string(), json!(rec.domain));
    payload_obj.insert("collection".to_string(), json!(rec.collection));
    if let Some(ref text) = rec.text {
        payload_obj.insert("text".to_string(), json!(text));
    }

    json!({
        "id": qdrant_id,
        "vector": rec.vector,
        "payload": Value::Object(payload_obj),
    })
}

fn extract_qdrant_record_id(point: &Value, payload: &Value) -> String {
    if let Some(rid) = payload.get("record_id").and_then(|v| v.as_str()) {
        return rid.to_string();
    }
    match point.get("id") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn is_uuid_like(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    for (idx, &b) in bytes.iter().enumerate() {
        if matches!(idx, 8 | 13 | 18 | 23) {
            if b != b'-' {
                return false;
            }
        } else if !b.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}
