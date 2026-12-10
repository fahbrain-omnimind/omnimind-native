// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-vector`: Parquet-first + Dual Qdrant + SQLite + JSONL + Postgres vector storage
//! and search primitives for Qdrant sync and neuro/genetic/acervo embeddings
//! (BICAN, BHA2, 384D/16D corpus), supporting both `f32` cosine similarity and ternary-quantized search.

pub mod dual_store;
pub mod parquet_store;
pub mod persistence;

use omnimind_ternary::{decode_f32_to_trits, Trit};
use thiserror::Error;

pub use dual_store::{
    DualMode, DualSearchResult, DualStoreConfig, DualVectorStore, DualWriteReport, QdrantConfig,
    QdrantHttpClient, QdrantReconcileReport, SearchProvenance,
};
pub use parquet_store::{ParquetLoadStats, ParquetVectorStore, SearchHit, VectorRecord};
pub use persistence::{
    CollectionMeta, JsonlAppendLog, JsonlEnvelope, MetricCacheRow, PostgresBridgeConfig,
    SearchTelemetry, SqliteMetaStore, VectorManifestEntry,
};

/// Unified error type for `omnimind-vector` storage and transport operations.
#[derive(Debug, Error)]
pub enum VectorStoreError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Parquet error: {0}")]
    Parquet(#[from] parquet::errors::ParquetError),
    #[error("Arrow error: {0}")]
    Arrow(#[from] arrow::error::ArrowError),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("HTTP / Qdrant error: {0}")]
    Http(String),
    #[error("Unsupported Parquet schema: {0}")]
    UnsupportedSchema(String),
    #[error("Invalid vector data: {0}")]
    InvalidVector(String),
    #[error("Invalid configuration: {0}")]
    Config(String),
}

/// Computes cosine similarity between two `f32` slices of equal length.
/// Returns `0.0` on empty slices or zero-norm vectors.
#[inline]
pub fn cosine_similarity_f32(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let mut dot = 0.0f64;
    let mut na = 0.0f64;
    let mut nb = 0.0f64;
    for (&x, &y) in a.iter().zip(b.iter()) {
        let xf = x as f64;
        let yf = y as f64;
        dot += xf * yf;
        na += xf * xf;
        nb += yf * yf;
    }
    let denom = (na * nb).sqrt();
    if denom > 0.0 {
        (dot / denom) as f32
    } else {
        0.0
    }
}

/// Computes squared Euclidean (L2) distance between two `f32` slices.
///
/// # Panics
/// Panics if `a.len() != b.len()` — a dimension mismatch would otherwise be
/// silently truncated by `zip`, yielding a wrong distance.
#[inline]
pub fn l2_sq_f32(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(
        a.len(),
        b.len(),
        "l2_sq_f32: dimension mismatch ({} vs {})",
        a.len(),
        b.len()
    );
    a.iter()
        .zip(b.iter())
        .map(|(&x, &y)| {
            let d = x - y;
            d * d
        })
        .sum()
}

/// Computes ternary dot product `sum_i (a_i * b_i)` over two `Trit` slices.
#[inline]
pub fn ternary_dot(a: &[Trit], b: &[Trit]) -> i32 {
    a.iter()
        .zip(b.iter())
        .map(|(&x, &y)| (x.as_i8() as i32) * (y.as_i8() as i32))
        .sum()
}

/// Top-K cosine search over a flat row-major `corpus` of `n` vectors of dimension `dim`.
/// Returns `(index, score)` sorted descending by cosine similarity.
pub fn topk_cosine_f32(
    query: &[f32],
    corpus_flat: &[f32],
    dim: usize,
    k: usize,
) -> Vec<(usize, f32)> {
    if dim == 0 || query.len() != dim || k == 0 || !corpus_flat.len().is_multiple_of(dim) {
        return Vec::new();
    }
    let n = corpus_flat.len() / dim;
    let mut scored: Vec<(usize, f32)> = (0..n)
        .map(|i| {
            let row = &corpus_flat[i * dim..(i + 1) * dim];
            (i, cosine_similarity_f32(query, row))
        })
        .collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    scored.truncate(k);
    scored
}

/// Ternary-quantized top-K search: quantizes `query` and `corpus_flat` using `threshold`
/// (`TRMU` deadzone) and ranks by normalized ternary cosine similarity.
pub fn topk_ternary_quantized(
    query: &[f32],
    corpus_flat: &[f32],
    dim: usize,
    k: usize,
    threshold: f32,
) -> Vec<(usize, f32)> {
    if dim == 0 || query.len() != dim || k == 0 || !corpus_flat.len().is_multiple_of(dim) {
        return Vec::new();
    }
    let q_trits = decode_f32_to_trits(query, threshold);
    let q_nnz = q_trits.iter().filter(|&&t| t != Trit::Zero).count() as f64;
    if q_nnz == 0.0 {
        return Vec::new();
    }
    let n = corpus_flat.len() / dim;
    let mut scored: Vec<(usize, f32)> = (0..n)
        .map(|i| {
            let row = &corpus_flat[i * dim..(i + 1) * dim];
            let r_trits = decode_f32_to_trits(row, threshold);
            let r_nnz = r_trits.iter().filter(|&&t| t != Trit::Zero).count() as f64;
            let score = if r_nnz > 0.0 {
                (ternary_dot(&q_trits, &r_trits) as f64 / (q_nnz * r_nnz).sqrt()) as f32
            } else {
                0.0
            };
            (i, score)
        })
        .collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    scored.truncate(k);
    scored
}

/// Pre-quantized ternary vector index for fast repeated top-K queries over `N x dim` corpora.
#[derive(Debug, Clone)]
pub struct TernaryIndex {
    dim: usize,
    threshold: f32,
    trits: Vec<Trit>,
    inv_sqrt_nnz: Vec<f32>,
}

impl TernaryIndex {
    /// Builds a `TernaryIndex` from a flat row-major `f32` corpus of `n * dim` values.
    pub fn from_f32_corpus(corpus_flat: &[f32], dim: usize, threshold: f32) -> Option<Self> {
        if dim == 0 || !corpus_flat.len().is_multiple_of(dim) {
            return None;
        }
        let n = corpus_flat.len() / dim;
        let trits = decode_f32_to_trits(corpus_flat, threshold);
        let mut inv_sqrt_nnz = Vec::with_capacity(n);
        for i in 0..n {
            let row = &trits[i * dim..(i + 1) * dim];
            let nnz = row.iter().filter(|&&t| t != Trit::Zero).count() as f64;
            inv_sqrt_nnz.push(if nnz > 0.0 {
                (1.0 / nnz.sqrt()) as f32
            } else {
                0.0
            });
        }
        Some(Self {
            dim,
            threshold,
            trits,
            inv_sqrt_nnz,
        })
    }

    pub fn len(&self) -> usize {
        self.inv_sqrt_nnz.len()
    }

    pub fn is_empty(&self) -> bool {
        self.inv_sqrt_nnz.is_empty()
    }

    pub fn dim(&self) -> usize {
        self.dim
    }

    /// Queries the pre-quantized index with an `f32` vector, returning top-K `(index, score)`.
    pub fn search(&self, query: &[f32], k: usize) -> Vec<(usize, f32)> {
        if query.len() != self.dim || k == 0 || self.is_empty() {
            return Vec::new();
        }
        let q_trits = decode_f32_to_trits(query, self.threshold);
        let q_nnz = q_trits.iter().filter(|&&t| t != Trit::Zero).count() as f32;
        if q_nnz == 0.0 {
            return Vec::new();
        }
        let q_inv = 1.0 / q_nnz.sqrt();
        let n = self.len();
        let mut scored: Vec<(usize, f32)> = (0..n)
            .map(|i| {
                let r_inv = self.inv_sqrt_nnz[i];
                if r_inv == 0.0 {
                    return (i, 0.0);
                }
                let row = &self.trits[i * self.dim..(i + 1) * self.dim];
                let dot = ternary_dot(&q_trits, row) as f32;
                (i, dot * q_inv * r_inv)
            })
            .collect();
        scored.sort_by(|a, b| b.1.total_cmp(&a.1));
        scored.truncate(k);
        scored
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::Path;
    use tempfile::tempdir;

    #[test]
    fn test_topk_cosine_and_ternary() {
        let query = [1.0f32, 0.0, 0.0, 0.0];
        let corpus = [
            0.0, 1.0, 0.0, 0.0, // idx 0: orthogonal
            0.9, 0.1, 0.0, 0.0, // idx 1: closest
            -1.0, 0.0, 0.0, 0.0, // idx 2: opposite
        ];
        let top = topk_cosine_f32(&query, &corpus, 4, 2);
        assert_eq!(top.len(), 2);
        assert_eq!(top[0].0, 1);
        assert_eq!(top[1].0, 0);

        let top_t = topk_ternary_quantized(&query, &corpus, 4, 1, 0.2);
        assert_eq!(top_t[0].0, 1);
    }

    #[test]
    fn test_real_neuro_bio_parquet_read_and_search() {
        let path = Path::new(
            "/content/hf_data/omnimind-neuro-bio-parquets/bio_adni_pet_amyloid_v43_live.parquet",
        );
        if !path.exists() {
            return;
        }
        let mut store = ParquetVectorStore::new();
        let loaded = store
            .load_parquet(path, None)
            .expect("load neuro-bio parquet");
        assert!(loaded >= 50, "expected >= 50 rows, got {loaded}");
        assert_eq!(store.len(), loaded);

        let first = &store.records()[0];
        assert_eq!(first.vector.len(), 384);
        assert_eq!(first.domain, "alzheimer");
        assert_eq!(first.collection, "bio_adni_pet_amyloid_v43_live");
        assert!(first.payload.is_object());

        let cos_hits = store.search_cosine(&first.vector, 5, Some("alzheimer"));
        assert_eq!(cos_hits.len(), 5);
        assert_eq!(cos_hits[0].id, first.id);
        assert!(cos_hits[0].score > 0.999);

        let tern_hits = store.search_ternary(&first.vector, 5, 0.02, Some("alzheimer"));
        assert_eq!(tern_hits.len(), 5);
        assert_eq!(tern_hits[0].id, first.id);
        assert!(tern_hits[0].score > 0.99);

        // Domain filter excluding non-matching domain returns empty.
        assert!(store
            .search_cosine(&first.vector, 5, Some("nonexistent_domain"))
            .is_empty());
    }

    #[test]
    fn test_real_acervo_streaming_256_rows_and_search() {
        let path = Path::new(
            "/content/hf_data/omnimind-acervo-vetorizado/acervo_embeddings_docs_part_0000.parquet",
        );
        if !path.exists() {
            return;
        }
        let mut store = ParquetVectorStore::new();
        let loaded = store
            .load_parquet(path, Some(256))
            .expect("stream first 256 rows of acervo parquet");
        assert_eq!(loaded, 256);
        assert_eq!(store.len(), 256);

        let sample = &store.records()[7];
        assert_eq!(sample.vector.len(), 384);
        assert!(sample.text.is_some());
        assert!(sample.payload.get("doc_id").is_some());
        assert!(sample.payload.get("nome_arquivo").is_some());

        let hits = store.search_cosine(&sample.vector, 3, None);
        assert_eq!(hits.len(), 3);
        assert_eq!(hits[0].id, sample.id);
        assert!(hits[0].score > 0.999);

        let tern_hits = store.search_ternary(&sample.vector, 3, 0.02, None);
        assert_eq!(tern_hits.len(), 3);
        assert_eq!(tern_hits[0].id, sample.id);
    }

    #[test]
    fn test_parquet_write_read_roundtrip() {
        let dir = tempdir().expect("tempdir");
        let pq_path = dir.path().join("roundtrip.parquet");

        let records = vec![
            VectorRecord::new(
                "rec-1",
                vec![1.0, 0.0, 0.0, 0.5],
                json!({"source": "unit_test", "score_hint": 1}),
                "neuro",
                "test_col",
            )
            .with_text("amyloid beta plaque clearance"),
            VectorRecord::new(
                "rec-2",
                vec![0.0, 1.0, 0.0, 0.25],
                json!({"source": "unit_test", "score_hint": 2}),
                "genetics",
                "test_col",
            )
            .with_text("synaptic plasticity transcriptomics"),
        ];

        let written = ParquetVectorStore::write_parquet(&pq_path, &records).expect("write parquet");
        assert_eq!(written, 2);
        assert!(pq_path.exists());

        let mut reloaded = ParquetVectorStore::new();
        let loaded = reloaded
            .load_parquet(&pq_path, None)
            .expect("reload parquet");
        assert_eq!(loaded, 2);
        assert_eq!(reloaded.records(), records.as_slice());

        let hits = reloaded.search_cosine(&[1.0, 0.0, 0.0, 0.5], 2, None);
        assert_eq!(hits[0].id, "rec-1");
        assert!(hits[0].score > 0.999);
    }

    #[test]
    fn test_sqlite_jsonl_snapshot_and_postgres_config() {
        let dir = tempdir().expect("tempdir");
        let sqlite_path = dir.path().join("meta.sqlite");
        let jsonl_path = dir.path().join("events.jsonl");
        let snap_path = dir.path().join("snapshot.json");

        // SQLite round-trip
        let mut sqlite = SqliteMetaStore::open(&sqlite_path).expect("open sqlite");
        sqlite
            .upsert_collection(&CollectionMeta {
                name: "bio_test".into(),
                storage_mode: DualMode::ParquetPreferredDualQdrant.as_str().into(),
                vector_dim: 384,
                record_count: 2,
                parquet_path: Some("/tmp/bio_test.parquet".into()),
                updated_at: String::new(),
                extra: json!({"schema": "neuro_bio"}),
            })
            .expect("upsert collection");

        let meta = sqlite
            .get_collection("bio_test")
            .expect("get collection")
            .expect("collection exists");
        assert_eq!(meta.vector_dim, 384);
        assert_eq!(meta.record_count, 2);

        let batch_n = sqlite
            .upsert_manifests_batch(&[
                VectorManifestEntry {
                    id: "v1".into(),
                    collection: "bio_test".into(),
                    domain: "alzheimer".into(),
                    dim: 384,
                    parquet_path: Some("/tmp/bio_test.parquet".into()),
                    payload: json!({"k": "v"}),
                    synced_qdrant: false,
                    updated_at: String::new(),
                },
                VectorManifestEntry {
                    id: "v2".into(),
                    collection: "bio_test".into(),
                    domain: "aging".into(),
                    dim: 384,
                    parquet_path: Some("/tmp/bio_test.parquet".into()),
                    payload: json!({"k": "v2"}),
                    synced_qdrant: true,
                    updated_at: String::new(),
                },
            ])
            .expect("batch manifests");
        assert_eq!(batch_n, 2);
        assert_eq!(sqlite.count_manifests("bio_test").expect("count"), 2);

        sqlite
            .put_metric(
                "iit_phi_global",
                "consciousness",
                0.742,
                &json!({"cycle": 42}),
            )
            .expect("put metric");
        let metric = sqlite
            .get_metric("iit_phi_global")
            .expect("get metric")
            .expect("metric exists");
        assert!((metric.value_f64 - 0.742).abs() < 1e-9);
        assert_eq!(metric.namespace, "consciousness");

        // JSONL append + read_tail + JSON snapshot round-trip
        let log = JsonlAppendLog::new(&jsonl_path);
        for i in 0..5 {
            log.append_event("tick", &json!({"step": i}))
                .expect("append jsonl");
        }
        let tail = log.read_tail(2).expect("read tail");
        assert_eq!(tail.len(), 2);
        assert_eq!(tail[0].payload["step"], 3);
        assert_eq!(tail[1].payload["step"], 4);

        JsonlAppendLog::write_json_snapshot(&snap_path, &meta).expect("write snapshot");
        let loaded_snap: CollectionMeta =
            JsonlAppendLog::read_json_snapshot(&snap_path).expect("read snapshot");
        assert_eq!(loaded_snap.name, "bio_test");
        assert_eq!(loaded_snap.vector_dim, 384);

        // PostgresBridgeConfig parsing, redaction & DDL/SQL generation.
        // Credentials come from the environment (or a non-secret runtime fallback)
        // so no password is baked into the repository.
        let pg_password = std::env::var("OMNIMIND_TEST_POSTGRES_PASSWORD")
            .unwrap_or_else(|_| format!("local-test-{}", std::process::id()));
        let dsn = format!(
            "postgresql://omnimind:{pg_password}@db.internal:5433/omnimind_prod?sslmode=require"
        );
        let pg = PostgresBridgeConfig::parse_dsn(&dsn)
            .expect("parse dsn")
            .with_schema("sovereign")
            .expect("schema")
            .with_table_prefix("omni")
            .expect("prefix")
            .with_vector_dim(384)
            .expect("dim");
        assert_eq!(pg.host, "db.internal");
        assert_eq!(pg.port, 5433);
        assert_eq!(pg.database, "omnimind_prod");
        assert_eq!(pg.ssl_mode.as_deref(), Some("require"));
        assert!(!pg.redacted_dsn().contains(&pg_password));
        assert!(pg.redacted_dsn().contains("***"));

        let ddl = pg.generate_ddl();
        assert!(ddl.contains("CREATE EXTENSION IF NOT EXISTS vector;"));
        assert!(ddl.contains("sovereign.omni_vectors"));
        assert!(ddl.contains("embedding vector(384)"));
        assert!(pg
            .upsert_vector_sql()
            .contains("ON CONFLICT (collection, id)"));
        assert!(pg.search_cosine_sql().contains("embedding <=> $1::vector"));
    }

    #[test]
    fn test_dual_vector_store_graceful_when_qdrant_offline() {
        let dir = tempdir().expect("tempdir");

        // Grab an ephemeral unused local port so connection fails immediately (ECONNREFUSED).
        let unused_port = {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
            listener.local_addr().expect("local addr").port()
        };
        let qdrant_cfg =
            QdrantConfig::new(format!("http://127.0.0.1:{unused_port}"), "offline_col")
                .with_timeout_ms(200);

        let cfg = DualStoreConfig::in_directory(dir.path(), "offline_col")
            .with_mode(DualMode::ParquetPreferredDualQdrant)
            .with_qdrant(qdrant_cfg.clone());

        let mut dual = DualVectorStore::open(cfg.clone()).expect("open dual store");
        let records = vec![
            VectorRecord::new(
                "006664fb-f6a3-da26-3388-7fce4b3318dc",
                vec![0.8, 0.2, 0.0, 0.1],
                json!({"title": "Amyloid PET"}),
                "alzheimer",
                "offline_col",
            )
            .with_text("Amyloid PET imaging biomarker"),
            VectorRecord::new(
                "doc:42:p1:c0",
                vec![0.1, 0.9, 0.2, 0.0],
                json!({"title": "Cellular Aging"}),
                "aging",
                "offline_col",
            )
            .with_text("Cellular senescence proxy"),
        ];

        // Upsert must succeed locally even though Qdrant is offline.
        let report = dual
            .upsert(&records)
            .expect("dual upsert with offline qdrant");
        assert_eq!(report.records_written, 2);
        assert!(report.parquet_written);
        assert!(report.parquet_path.exists());
        assert_eq!(report.jsonl_appended, 2);
        assert_eq!(report.sqlite_indexed, 2);
        assert_eq!(report.qdrant_mirrored, 0);
        assert!(report.qdrant_error.is_some());

        // Search must return Parquet hits gracefully with provenance = Parquet.
        let res = dual.search(&[0.8, 0.2, 0.0, 0.1], 2, None);
        assert_eq!(res.provenance, SearchProvenance::Parquet);
        assert_eq!(res.hits.len(), 2);
        assert_eq!(res.hits[0].id, "006664fb-f6a3-da26-3388-7fce4b3318dc");
        assert!(res.qdrant_error.is_some());

        // Ternary search works locally over Parquet.
        let tern = dual.search_ternary(&[0.8, 0.2, 0.0, 0.1], 1, 0.15, Some("alzheimer"));
        assert_eq!(tern.provenance, SearchProvenance::Parquet);
        assert_eq!(tern.hits.len(), 1);
        assert_eq!(tern.hits[0].id, "006664fb-f6a3-da26-3388-7fce4b3318dc");

        // Telemetry recorded in SQLite and events persisted in JSONL.
        let telemetry = dual
            .sqlite()
            .recent_search_telemetry(10)
            .expect("telemetry");
        assert_eq!(telemetry.len(), 2);
        assert_eq!(dual.jsonl().read_all().expect("jsonl").len(), 2);

        // Reopening DualVectorStore automatically reloads from the persisted Parquet file.
        let reopened = DualVectorStore::open(
            cfg.with_mode(DualMode::QdrantPreferredParquetFallback)
                .with_qdrant(qdrant_cfg),
        )
        .expect("reopen dual store");
        assert_eq!(reopened.parquet_store().len(), 2);
        let fallback_res = reopened.search(&[0.1, 0.9, 0.2, 0.0], 1, None);
        assert_eq!(fallback_res.provenance, SearchProvenance::Parquet);
        assert_eq!(fallback_res.hits[0].id, "doc:42:p1:c0");
        assert!(fallback_res.qdrant_error.is_some());
    }

    #[test]
    fn test_load_directory_real_datasets() {
        let neuro_dir = Path::new("/content/hf_data/omnimind-neuro-bio-parquets");
        if neuro_dir.exists() {
            let mut store = ParquetVectorStore::new();
            let stats = store
                .load_directory(neuro_dir, Some(4), Some(16))
                .expect("load neuro-bio directory");
            assert_eq!(stats.files_loaded, 4);
            assert_eq!(stats.files_skipped, 0);
            assert!(stats.records_loaded >= 16);
            assert!(!stats.dims_seen.is_empty());
        }
    }
}
