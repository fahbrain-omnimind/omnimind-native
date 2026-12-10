// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Legitimate Parquet-first vector storage compatible with Apache Arrow, Polars, and PyArrow.
//!
//! Automatically supports both canonical OmniMind Parquet schemas:
//! - **Neuro-Bio / Qdrant schema**: `id`, `vector` (`FixedSizeList<Float32>` or `List<Float32|Float64>`),
//!   `payload` (JSON string), `domain`, `collection`, optional `text`.
//! - **Acervo Vetorizado (CNPq) schema**: `doc_id`, `embedding` (`List<Float64|Float32>`),
//!   `texto`, `grande_area_cnpq`, `area_cnpq`, `nome_arquivo`, `pagina`, `chunk_seq`.

use std::collections::{BTreeSet, HashMap};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use arrow::array::{
    Array, ArrayRef, FixedSizeListArray, Float32Array, Float32Builder, Float64Array, Int32Array,
    Int64Array, LargeListArray, LargeStringArray, ListArray, ListBuilder, RecordBatch, StringArray,
    StringBuilder, StringViewArray, UInt64Array,
};
use arrow::datatypes::{DataType, Field, Schema};
use chrono::Utc;
use omnimind_ternary::{decode_f32_to_trits, Trit};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::arrow::ArrowWriter;
use parquet::basic::{Compression, ZstdLevel};
use parquet::file::properties::WriterProperties;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{cosine_similarity_f32, ternary_dot, VectorStoreError};

/// A canonical vector record stored in Parquet, mirrored to Qdrant, and indexed in SQLite.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VectorRecord {
    pub id: String,
    pub vector: Vec<f32>,
    pub payload: Value,
    pub domain: String,
    pub collection: String,
    pub text: Option<String>,
}

impl VectorRecord {
    /// Creates a new `VectorRecord`.
    pub fn new(
        id: impl Into<String>,
        vector: Vec<f32>,
        payload: Value,
        domain: impl Into<String>,
        collection: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            vector,
            payload,
            domain: domain.into(),
            collection: collection.into(),
            text: None,
        }
    }

    /// Attaches optional raw text to the record.
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }
}

/// Result hit returned by cosine or ternary similarity search.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SearchHit {
    pub id: String,
    pub score: f32,
    pub domain: String,
    pub collection: String,
    pub payload: Value,
    pub text: Option<String>,
}

/// Summary statistics from loading a directory of Parquet files.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ParquetLoadStats {
    pub files_loaded: usize,
    pub files_skipped: usize,
    pub records_loaded: usize,
    /// Rows dropped because their vector/embedding column was null, empty, or contained
    /// null or non-finite (NaN/Inf) elements. Such rows are never silently zeroed.
    #[serde(default)]
    pub skipped_invalid_vectors: usize,
    pub dims_seen: Vec<usize>,
}

/// Process-local monotonically increasing sequence used to keep `part-*.parquet` file
/// names unique even for multiple appends inside the same millisecond.
static PART_FILE_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DetectedSchema {
    NeuroBio,
    AcervoCnpq,
}

/// Parquet-first in-memory & on-disk vector store supporting both cosine and ternary search.
#[derive(Debug, Clone, Default)]
pub struct ParquetVectorStore {
    records: Vec<VectorRecord>,
    id_index: HashMap<String, usize>,
    skipped_invalid: usize,
}

impl ParquetVectorStore {
    /// Creates an empty `ParquetVectorStore`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a `ParquetVectorStore` initialized with `records`.
    pub fn from_records(records: Vec<VectorRecord>) -> Self {
        let mut store = Self::new();
        store.upsert_records(&records);
        store
    }

    /// Returns the number of loaded vector records.
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// Returns `true` if the store has no records.
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// Returns a slice of all loaded records.
    pub fn records(&self) -> &[VectorRecord] {
        &self.records
    }

    /// Looks up a record by ID.
    pub fn get(&self, id: &str) -> Option<&VectorRecord> {
        self.id_index.get(id).map(|&idx| &self.records[idx])
    }

    /// Cumulative number of rows skipped by [`load_parquet`](Self::load_parquet) /
    /// directory loaders because the vector column was null, empty, or contained
    /// null/non-finite elements.
    pub fn skipped_invalid_vectors(&self) -> usize {
        self.skipped_invalid
    }

    /// Clears all in-memory records.
    pub fn clear(&mut self) {
        self.records.clear();
        self.id_index.clear();
    }

    /// Upserts a slice of records into the in-memory store (replacing existing IDs in place).
    pub fn upsert_records(&mut self, incoming: &[VectorRecord]) -> usize {
        for rec in incoming {
            if let Some(&idx) = self.id_index.get(&rec.id) {
                self.records[idx] = rec.clone();
            } else {
                let idx = self.records.len();
                self.id_index.insert(rec.id.clone(), idx);
                self.records.push(rec.clone());
            }
        }
        incoming.len()
    }

    /// Loads records from a legitimate Parquet file using Arrow streaming batches.
    ///
    /// Automatically detects Neuro-Bio (`id`, `vector`, `payload`, `domain`, `collection`)
    /// and Acervo Vetorizado (`doc_id`, `embedding`, `texto`, `grande_area_cnpq`, ...) schemas.
    /// If `max_rows` is `Some(n)`, stops streaming after `n` rows.
    pub fn load_parquet<P: AsRef<Path>>(
        &mut self,
        path: P,
        max_rows: Option<usize>,
    ) -> Result<usize, VectorStoreError> {
        let path_ref = path.as_ref();
        let file = File::open(path_ref)?;
        let mut builder = ParquetRecordBatchReaderBuilder::try_new(file)?;
        let schema = builder.schema().clone();
        let detected = detect_schema(&schema, path_ref)?;

        if let Some(limit) = max_rows {
            if limit == 0 {
                return Ok(0);
            }
            builder = builder
                .with_batch_size(limit.clamp(1, 2048))
                .with_limit(limit);
        } else {
            builder = builder.with_batch_size(2048);
        }

        let default_collection = path_ref
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("parquet_collection")
            .to_string();
        let source_name = path_ref
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();

        let reader = builder.build()?;
        let mut loaded = 0usize;

        for batch_res in reader {
            let batch = batch_res?;
            let remaining = max_rows.map(|m| m.saturating_sub(loaded));
            if matches!(remaining, Some(0)) {
                break;
            }
            let (batch_records, batch_skipped) = match detected {
                DetectedSchema::NeuroBio => {
                    extract_neuro_bio_batch(&batch, &default_collection, remaining, loaded)?
                }
                DetectedSchema::AcervoCnpq => extract_acervo_batch(
                    &batch,
                    &default_collection,
                    &source_name,
                    remaining,
                    loaded,
                )?,
            };
            loaded += batch_records.len();
            self.skipped_invalid += batch_skipped;
            self.upsert_records(&batch_records);
        }

        Ok(loaded)
    }

    /// Loads `.parquet` files from `dir` in deterministic sorted order.
    ///
    /// Files without a recognized vector/embedding column (e.g., pure catalog tables) are
    /// skipped cleanly and counted in `ParquetLoadStats::files_skipped`.
    pub fn load_directory<P: AsRef<Path>>(
        &mut self,
        dir: P,
        max_files: Option<usize>,
        max_rows_per_file: Option<usize>,
    ) -> Result<ParquetLoadStats, VectorStoreError> {
        let mut paths = Vec::new();
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file()
                && path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("parquet"))
                    .unwrap_or(false)
            {
                paths.push(path);
            }
        }
        paths.sort();

        let mut stats = ParquetLoadStats::default();
        let mut dims = BTreeSet::new();

        for path in paths {
            if let Some(limit) = max_files {
                if stats.files_loaded >= limit {
                    break;
                }
            }
            let before = self.records.len();
            let skipped_before = self.skipped_invalid;
            match self.load_parquet(&path, max_rows_per_file) {
                Ok(count) => {
                    stats.files_loaded += 1;
                    stats.records_loaded += count;
                    stats.skipped_invalid_vectors += self.skipped_invalid - skipped_before;
                    for rec in &self.records[before..] {
                        dims.insert(rec.vector.len());
                    }
                }
                Err(VectorStoreError::UnsupportedSchema(_)) => {
                    stats.files_skipped += 1;
                }
                Err(err) => return Err(err),
            }
        }

        stats.dims_seen = dims.into_iter().collect();
        Ok(stats)
    }

    /// Writes `records` to a legitimate ZSTD-compressed Arrow Parquet file compatible
    /// with Polars, PyArrow, DuckDB, and Spark.
    ///
    /// Strict validation: records with empty vectors or null/non-finite (NaN/Inf)
    /// elements are rejected with [`VectorStoreError::InvalidVector`] before any bytes
    /// are staged, so corrupt vectors can never be committed to disk.
    pub fn write_parquet<P: AsRef<Path>>(
        path: P,
        records: &[VectorRecord],
    ) -> Result<usize, VectorStoreError> {
        validate_vector_records(records)?;
        let path_ref = path.as_ref();
        if let Some(parent) = path_ref.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }

        let batch = build_record_batch(records)?;
        let props = WriterProperties::builder()
            .set_compression(Compression::ZSTD(ZstdLevel::default()))
            .build();

        // Atomic-style write via sibling temp file to prevent truncated Parquet files.
        // `Utc::now()` is monotonic/infallible — no silent epoch-0 fallback.
        let nanos = utc_now_nanos();
        let tmp_name = format!(
            ".{}.tmp.{}.{}",
            path_ref
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("vectors.parquet"),
            std::process::id(),
            nanos
        );
        let tmp_path = path_ref.with_file_name(tmp_name);

        {
            let file = File::create(&tmp_path)?;
            let mut writer = ArrowWriter::try_new(file, batch.schema(), Some(props))?;
            writer.write(&batch)?;
            writer.close()?;
        }

        fs::rename(&tmp_path, path_ref)?;
        Ok(records.len())
    }

    /// Persists all currently loaded records to a Parquet file at `path`.
    pub fn save_parquet<P: AsRef<Path>>(&self, path: P) -> Result<usize, VectorStoreError> {
        Self::write_parquet(path, &self.records)
    }

    /// Atomically writes `records` as an append-only, date-partitioned Parquet part at
    ///
    /// ```text
    /// <base_dir>/<collection>/dt=YYYY-MM-DD/part-<epoch_ms>-<pid>-<seq>.parquet
    /// ```
    ///
    /// matching the Python `src/infrastructure/parquet_store.py` `ParquetTable` layout.
    /// The part is staged in a sibling temp file and renamed into place, so readers
    /// only ever observe fully-committed parts. Returns the committed part path.
    pub fn write_partitioned_part(
        base_dir: &Path,
        collection: &str,
        records: &[VectorRecord],
    ) -> Result<PathBuf, VectorStoreError> {
        if collection.is_empty() {
            return Err(VectorStoreError::Config(
                "partitioned collection name cannot be empty".into(),
            ));
        }
        let dt = Utc::now().format("%Y-%m-%d");
        let part_dir = base_dir.join(collection).join(format!("dt={dt}"));
        fs::create_dir_all(&part_dir)?;

        let epoch_ms = Utc::now().timestamp_millis();
        let seq = PART_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
        let part_path = part_dir.join(format!(
            "part-{epoch_ms}-{}-{seq:04}.parquet",
            std::process::id()
        ));
        Self::write_parquet(&part_path, records)?;
        Ok(part_path)
    }

    /// Loads every `dt=*/part-*.parquet` part under `base_dir` in deterministic,
    /// path-sorted order — optionally restricted to a single `collection` subdirectory
    /// (when `None`, every `<base_dir>/<collection>/dt=*` tree is scanned).
    ///
    /// Missing directories simply yield empty stats. Files that do not contain a
    /// recognized vector/embedding column are counted in `files_skipped`; rows with
    /// invalid vectors are counted in `skipped_invalid_vectors`. `max_rows` caps the
    /// total number of records loaded across all parts.
    pub fn load_partitioned_dir(
        &mut self,
        base_dir: &Path,
        collection: Option<&str>,
        max_rows: Option<usize>,
    ) -> Result<ParquetLoadStats, VectorStoreError> {
        let mut collection_dirs = Vec::new();
        match collection {
            Some(name) => collection_dirs.push(base_dir.join(name)),
            None => {
                if base_dir.is_dir() {
                    for entry in fs::read_dir(base_dir)? {
                        let path = entry?.path();
                        if path.is_dir() {
                            collection_dirs.push(path);
                        }
                    }
                }
            }
        }
        collection_dirs.sort();

        let mut part_paths = Vec::new();
        for coll_dir in collection_dirs {
            if !coll_dir.is_dir() {
                continue;
            }
            for entry in fs::read_dir(&coll_dir)? {
                let dt_dir = entry?.path();
                if !dt_dir.is_dir() {
                    continue;
                }
                let is_partition = dt_dir
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with("dt="))
                    .unwrap_or(false);
                if !is_partition {
                    continue;
                }
                for part_entry in fs::read_dir(&dt_dir)? {
                    let part_path = part_entry?.path();
                    if !part_path.is_file() {
                        continue;
                    }
                    let is_part = part_path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| n.starts_with("part-") && n.ends_with(".parquet"))
                        .unwrap_or(false);
                    if is_part {
                        part_paths.push(part_path);
                    }
                }
            }
        }
        part_paths.sort();

        let mut stats = ParquetLoadStats::default();
        let mut dims = BTreeSet::new();

        for path in part_paths {
            let remaining = max_rows.map(|m| m.saturating_sub(stats.records_loaded));
            if matches!(remaining, Some(0)) {
                break;
            }
            let before = self.records.len();
            let skipped_before = self.skipped_invalid;
            match self.load_parquet(&path, remaining) {
                Ok(count) => {
                    stats.files_loaded += 1;
                    stats.records_loaded += count;
                    stats.skipped_invalid_vectors += self.skipped_invalid - skipped_before;
                    for rec in &self.records[before..] {
                        dims.insert(rec.vector.len());
                    }
                }
                Err(VectorStoreError::UnsupportedSchema(_)) => {
                    stats.files_skipped += 1;
                }
                Err(err) => return Err(err),
            }
        }

        stats.dims_seen = dims.into_iter().collect();
        Ok(stats)
    }

    /// Exact `f32` cosine similarity top-K search over loaded records.
    ///
    /// Records whose dimension differs from `query.len()` are skipped cleanly so stores
    /// containing multi-dimensional neuro-bio collections remain queryable.
    pub fn search_cosine(
        &self,
        query: &[f32],
        k: usize,
        domain_filter: Option<&str>,
    ) -> Vec<SearchHit> {
        if query.is_empty() || k == 0 || self.records.is_empty() {
            return Vec::new();
        }
        let mut hits: Vec<SearchHit> = self
            .records
            .iter()
            .filter(|rec| rec.vector.len() == query.len())
            .filter(|rec| matches_domain(rec, domain_filter))
            .map(|rec| SearchHit {
                id: rec.id.clone(),
                score: cosine_similarity_f32(query, &rec.vector),
                domain: rec.domain.clone(),
                collection: rec.collection.clone(),
                payload: rec.payload.clone(),
                text: rec.text.clone(),
            })
            .collect();

        hits.sort_by(|a, b| b.score.total_cmp(&a.score));
        hits.truncate(k);
        hits
    }

    /// Ternary-quantized (`TRMU` deadzone) top-K search over loaded records.
    pub fn search_ternary(
        &self,
        query: &[f32],
        k: usize,
        threshold: f32,
        domain_filter: Option<&str>,
    ) -> Vec<SearchHit> {
        if query.is_empty() || k == 0 || self.records.is_empty() {
            return Vec::new();
        }
        let q_trits = decode_f32_to_trits(query, threshold);
        let q_nnz = q_trits.iter().filter(|&&t| t != Trit::Zero).count() as f64;
        if q_nnz == 0.0 {
            return Vec::new();
        }

        let mut hits: Vec<SearchHit> = self
            .records
            .iter()
            .filter(|rec| rec.vector.len() == query.len())
            .filter(|rec| matches_domain(rec, domain_filter))
            .map(|rec| {
                let r_trits = decode_f32_to_trits(&rec.vector, threshold);
                let r_nnz = r_trits.iter().filter(|&&t| t != Trit::Zero).count() as f64;
                let score = if r_nnz > 0.0 {
                    (ternary_dot(&q_trits, &r_trits) as f64 / (q_nnz * r_nnz).sqrt()) as f32
                } else {
                    0.0
                };
                SearchHit {
                    id: rec.id.clone(),
                    score,
                    domain: rec.domain.clone(),
                    collection: rec.collection.clone(),
                    payload: rec.payload.clone(),
                    text: rec.text.clone(),
                }
            })
            .collect();

        hits.sort_by(|a, b| b.score.total_cmp(&a.score));
        hits.truncate(k);
        hits
    }
}

fn matches_domain(rec: &VectorRecord, domain_filter: Option<&str>) -> bool {
    match domain_filter {
        None => true,
        Some(filter) => rec.domain.eq_ignore_ascii_case(filter),
    }
}

fn detect_schema(schema: &Schema, path: &Path) -> Result<DetectedSchema, VectorStoreError> {
    if schema.index_of("vector").is_ok() {
        Ok(DetectedSchema::NeuroBio)
    } else if schema.index_of("embedding").is_ok() {
        Ok(DetectedSchema::AcervoCnpq)
    } else {
        Err(VectorStoreError::UnsupportedSchema(format!(
            "parquet file {} has neither 'vector' nor 'embedding' column",
            path.display()
        )))
    }
}

fn extract_neuro_bio_batch(
    batch: &RecordBatch,
    default_collection: &str,
    limit: Option<usize>,
    base_row: usize,
) -> Result<(Vec<VectorRecord>, usize), VectorStoreError> {
    let num_rows = match limit {
        Some(max_r) => batch.num_rows().min(max_r),
        None => batch.num_rows(),
    };
    let vec_col = batch
        .column_by_name("vector")
        .ok_or_else(|| VectorStoreError::UnsupportedSchema("missing 'vector' column".into()))?;
    let id_col = batch.column_by_name("id");
    let payload_col = batch.column_by_name("payload");
    let domain_col = batch.column_by_name("domain");
    let collection_col = batch.column_by_name("collection");
    let text_col = batch.column_by_name("text");

    let mut out = Vec::with_capacity(num_rows);
    let mut skipped_invalid = 0usize;
    for row in 0..num_rows {
        let Some(vector) = extract_f32_vector(vec_col, row)? else {
            skipped_invalid += 1;
            continue;
        };
        let id = id_col
            .and_then(|c| extract_string(c, row))
            .unwrap_or_else(|| format!("{default_collection}:{}", base_row + row));
        let payload = payload_col
            .and_then(|c| extract_string(c, row))
            .map(|raw| serde_json::from_str::<Value>(&raw).unwrap_or(Value::String(raw)))
            .unwrap_or_else(|| json!({}));
        let domain = domain_col
            .and_then(|c| extract_string(c, row))
            .unwrap_or_else(|| "unknown".to_string());
        let collection = collection_col
            .and_then(|c| extract_string(c, row))
            .unwrap_or_else(|| default_collection.to_string());
        let text = text_col
            .and_then(|c| extract_string(c, row))
            .filter(|s| !s.is_empty())
            .or_else(|| extract_text_from_payload(&payload));

        out.push(VectorRecord {
            id,
            vector,
            payload,
            domain,
            collection,
            text,
        });
    }
    Ok((out, skipped_invalid))
}

fn extract_acervo_batch(
    batch: &RecordBatch,
    default_collection: &str,
    source_name: &str,
    limit: Option<usize>,
    base_row: usize,
) -> Result<(Vec<VectorRecord>, usize), VectorStoreError> {
    let num_rows = match limit {
        Some(max_r) => batch.num_rows().min(max_r),
        None => batch.num_rows(),
    };
    let emb_col = batch
        .column_by_name("embedding")
        .ok_or_else(|| VectorStoreError::UnsupportedSchema("missing 'embedding' column".into()))?;
    let doc_id_col = batch.column_by_name("doc_id");
    let nome_col = batch.column_by_name("nome_arquivo");
    let grande_area_col = batch.column_by_name("grande_area_cnpq");
    let area_col = batch.column_by_name("area_cnpq");
    let pagina_col = batch.column_by_name("pagina");
    let chunk_seq_col = batch.column_by_name("chunk_seq");
    let texto_col = batch.column_by_name("texto");

    let mut out = Vec::with_capacity(num_rows);
    let mut skipped_invalid = 0usize;
    for row in 0..num_rows {
        let Some(vector) = extract_f32_vector(emb_col, row)? else {
            skipped_invalid += 1;
            continue;
        };
        let doc_id = doc_id_col
            .and_then(|c| extract_i64(c, row))
            .unwrap_or((base_row + row) as i64);
        let pagina = pagina_col.and_then(|c| extract_i64(c, row)).unwrap_or(0);
        let chunk_seq = chunk_seq_col.and_then(|c| extract_i64(c, row)).unwrap_or(0);
        let nome_arquivo = nome_col
            .and_then(|c| extract_string(c, row))
            .unwrap_or_default();
        let grande_area = grande_area_col
            .and_then(|c| extract_string(c, row))
            .unwrap_or_else(|| "acervo".to_string());
        let area = area_col
            .and_then(|c| extract_string(c, row))
            .unwrap_or_default();
        let texto = texto_col
            .and_then(|c| extract_string(c, row))
            .filter(|s| !s.is_empty());

        let id = format!("doc:{doc_id}:p{pagina}:c{chunk_seq}");
        let payload = json!({
            "doc_id": doc_id,
            "nome_arquivo": nome_arquivo,
            "grande_area_cnpq": grande_area,
            "area_cnpq": area,
            "pagina": pagina,
            "chunk_seq": chunk_seq,
            "source_file": source_name,
        });

        out.push(VectorRecord {
            id,
            vector,
            payload,
            domain: grande_area,
            collection: default_collection.to_string(),
            text: texto,
        });
    }
    Ok((out, skipped_invalid))
}

fn extract_text_from_payload(payload: &Value) -> Option<String> {
    let obj = payload.as_object()?;
    for key in ["text", "texto", "content", "abstract", "title"] {
        if let Some(s) = obj.get(key).and_then(|v| v.as_str()) {
            if !s.is_empty() {
                return Some(s.to_string());
            }
        }
    }
    None
}

fn extract_f32_vector(col: &ArrayRef, row: usize) -> Result<Option<Vec<f32>>, VectorStoreError> {
    if col.is_null(row) {
        return Ok(None);
    }
    let inner: ArrayRef = match col.data_type() {
        DataType::FixedSizeList(_, _) => col
            .as_any()
            .downcast_ref::<FixedSizeListArray>()
            .ok_or_else(|| {
                VectorStoreError::UnsupportedSchema("failed downcast to FixedSizeListArray".into())
            })?
            .value(row),
        DataType::List(_) => col
            .as_any()
            .downcast_ref::<ListArray>()
            .ok_or_else(|| {
                VectorStoreError::UnsupportedSchema("failed downcast to ListArray".into())
            })?
            .value(row),
        DataType::LargeList(_) => col
            .as_any()
            .downcast_ref::<LargeListArray>()
            .ok_or_else(|| {
                VectorStoreError::UnsupportedSchema("failed downcast to LargeListArray".into())
            })?
            .value(row),
        other => {
            return Err(VectorStoreError::UnsupportedSchema(format!(
                "unsupported vector column data type: {other:?}"
            )));
        }
    };

    if let Some(f32_arr) = inner.as_any().downcast_ref::<Float32Array>() {
        return Ok(extract_finite_f32(f32_arr.len(), |i| {
            if f32_arr.is_null(i) {
                None
            } else {
                Some(f32_arr.value(i))
            }
        }));
    }
    if let Some(f64_arr) = inner.as_any().downcast_ref::<Float64Array>() {
        return Ok(extract_finite_f32(f64_arr.len(), |i| {
            if f64_arr.is_null(i) {
                None
            } else {
                Some(f64_arr.value(i) as f32)
            }
        }));
    }

    Err(VectorStoreError::UnsupportedSchema(format!(
        "unsupported vector element data type: {:?}",
        inner.data_type()
    )))
}

/// Strictly converts `len` vector elements to `f32`. Returns `None` (row is corrupt and
/// must be skipped) when any element is null, non-finite (NaN/Inf), or the vector is
/// empty — invalid elements are never silently coerced to `0.0`.
fn extract_finite_f32<F>(len: usize, mut get: F) -> Option<Vec<f32>>
where
    F: FnMut(usize) -> Option<f32>,
{
    if len == 0 {
        return None;
    }
    let mut v = Vec::with_capacity(len);
    for i in 0..len {
        let val = get(i)?;
        if !val.is_finite() {
            return None;
        }
        v.push(val);
    }
    Some(v)
}

fn extract_string(col: &ArrayRef, row: usize) -> Option<String> {
    if col.is_null(row) {
        return None;
    }
    match col.data_type() {
        DataType::Utf8 => col
            .as_any()
            .downcast_ref::<StringArray>()
            .map(|a| a.value(row).to_string()),
        DataType::LargeUtf8 => col
            .as_any()
            .downcast_ref::<LargeStringArray>()
            .map(|a| a.value(row).to_string()),
        DataType::Utf8View => col
            .as_any()
            .downcast_ref::<StringViewArray>()
            .map(|a| a.value(row).to_string()),
        DataType::Int64 => col
            .as_any()
            .downcast_ref::<Int64Array>()
            .map(|a| a.value(row).to_string()),
        DataType::Int32 => col
            .as_any()
            .downcast_ref::<Int32Array>()
            .map(|a| a.value(row).to_string()),
        DataType::UInt64 => col
            .as_any()
            .downcast_ref::<UInt64Array>()
            .map(|a| a.value(row).to_string()),
        DataType::Float64 => col
            .as_any()
            .downcast_ref::<Float64Array>()
            .map(|a| a.value(row).to_string()),
        DataType::Float32 => col
            .as_any()
            .downcast_ref::<Float32Array>()
            .map(|a| a.value(row).to_string()),
        _ => None,
    }
}

fn extract_i64(col: &ArrayRef, row: usize) -> Option<i64> {
    if col.is_null(row) {
        return None;
    }
    match col.data_type() {
        DataType::Int64 => col
            .as_any()
            .downcast_ref::<Int64Array>()
            .map(|a| a.value(row)),
        DataType::Int32 => col
            .as_any()
            .downcast_ref::<Int32Array>()
            .map(|a| a.value(row) as i64),
        DataType::UInt64 => col
            .as_any()
            .downcast_ref::<UInt64Array>()
            .map(|a| a.value(row) as i64),
        DataType::Utf8 => col
            .as_any()
            .downcast_ref::<StringArray>()
            .and_then(|a| a.value(row).parse::<i64>().ok()),
        _ => None,
    }
}

/// Strict write-side validation: every record must carry a non-empty vector whose
/// elements are all finite `f32` values. Rejects with `InvalidVector` naming the
/// offending record ID so corrupt vectors never reach the durable Parquet layer.
fn validate_vector_records(records: &[VectorRecord]) -> Result<(), VectorStoreError> {
    for rec in records {
        if rec.vector.is_empty() {
            return Err(VectorStoreError::InvalidVector(format!(
                "record '{}' has an empty vector",
                rec.id
            )));
        }
        if let Some(idx) = rec.vector.iter().position(|v| !v.is_finite()) {
            return Err(VectorStoreError::InvalidVector(format!(
                "record '{}' has a non-finite vector element at index {idx}",
                rec.id
            )));
        }
    }
    Ok(())
}

/// Current UTC time in nanoseconds. Uses `chrono::Utc::now()` (monotonic/infallible)
/// so a misbehaving `SystemTime` clock never silently collapses to epoch `0`.
fn utc_now_nanos() -> u128 {
    Utc::now()
        .timestamp_nanos_opt()
        .map(|n| n.max(0) as u128)
        .unwrap_or_else(|| PART_FILE_SEQ.fetch_add(1, Ordering::Relaxed) as u128)
}

fn build_record_batch(records: &[VectorRecord]) -> Result<RecordBatch, VectorStoreError> {
    let mut id_builder = StringBuilder::new();
    let mut payload_builder = StringBuilder::new();
    let mut domain_builder = StringBuilder::new();
    let mut collection_builder = StringBuilder::new();
    let mut text_builder = StringBuilder::new();

    for rec in records {
        id_builder.append_value(&rec.id);
        let payload_str = serde_json::to_string(&rec.payload)?;
        payload_builder.append_value(&payload_str);
        domain_builder.append_value(&rec.domain);
        collection_builder.append_value(&rec.collection);
        match &rec.text {
            Some(t) => text_builder.append_value(t),
            None => text_builder.append_null(),
        }
    }

    let uniform_dim: Option<usize> = if records.is_empty() {
        None
    } else {
        let first_dim = records[0].vector.len();
        if first_dim > 0 && records.iter().all(|r| r.vector.len() == first_dim) {
            Some(first_dim)
        } else {
            None
        }
    };

    let (vector_field, vector_array): (Field, ArrayRef) = if let Some(dim) = uniform_dim {
        let mut flat = Vec::with_capacity(records.len() * dim);
        for rec in records {
            flat.extend_from_slice(&rec.vector);
        }
        let item_field = Arc::new(Field::new("element", DataType::Float32, false));
        let values = Arc::new(Float32Array::from(flat));
        let arr = FixedSizeListArray::try_new(item_field.clone(), dim as i32, values, None)?;
        let field = Field::new(
            "vector",
            DataType::FixedSizeList(item_field, dim as i32),
            false,
        );
        (field, Arc::new(arr))
    } else {
        let mut list_builder = ListBuilder::new(Float32Builder::new());
        for rec in records {
            for &val in &rec.vector {
                list_builder.values().append_value(val);
            }
            list_builder.append(true);
        }
        let arr = list_builder.finish();
        let field = Field::new("vector", arr.data_type().clone(), false);
        (field, Arc::new(arr))
    };

    let schema = Arc::new(Schema::new(vec![
        Field::new("id", DataType::Utf8, false),
        vector_field,
        Field::new("payload", DataType::Utf8, false),
        Field::new("domain", DataType::Utf8, false),
        Field::new("collection", DataType::Utf8, false),
        Field::new("text", DataType::Utf8, true),
    ]));

    let batch = RecordBatch::try_new(
        schema,
        vec![
            Arc::new(id_builder.finish()),
            vector_array,
            Arc::new(payload_builder.finish()),
            Arc::new(domain_builder.finish()),
            Arc::new(collection_builder.finish()),
            Arc::new(text_builder.finish()),
        ],
    )?;

    Ok(batch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    /// Writes a raw Neuro-Bio-shaped Parquet file whose `vector` column is a
    /// `List<Float32>` (nullable elements) so null/NaN/Inf elements can be exercised.
    fn write_null_vector_fixture(path: &Path) {
        let vector_field = Arc::new(Field::new("item", DataType::Float32, true));
        let schema = Arc::new(Schema::new(vec![
            Field::new("id", DataType::Utf8, false),
            Field::new("vector", DataType::List(vector_field), true),
            Field::new("payload", DataType::Utf8, true),
            Field::new("domain", DataType::Utf8, true),
            Field::new("collection", DataType::Utf8, true),
        ]));

        let mut vb = ListBuilder::new(Float32Builder::new());
        // row 0: valid [1.0, 2.0, 3.0]
        vb.values().append_value(1.0);
        vb.values().append_value(2.0);
        vb.values().append_value(3.0);
        vb.append(true);
        // row 1: contains a NULL element
        vb.values().append_value(1.0);
        vb.values().append_null();
        vb.values().append_value(3.0);
        vb.append(true);
        // row 2: contains NaN
        vb.values().append_value(f32::NAN);
        vb.values().append_value(2.0);
        vb.values().append_value(3.0);
        vb.append(true);
        // row 3: contains +Inf
        vb.values().append_value(f32::INFINITY);
        vb.values().append_value(2.0);
        vb.values().append_value(3.0);
        vb.append(true);
        // row 4: whole vector is NULL
        vb.append(false);
        // row 5: empty vector
        vb.append(true);

        let ids = StringArray::from(vec![
            "ok",
            "null-elem",
            "nan-elem",
            "inf-elem",
            "null-row",
            "empty-vec",
        ]);
        let payloads = StringArray::from(vec![
            Some("{}"),
            Some("{}"),
            Some("{}"),
            Some("{}"),
            Some("{}"),
            Some("{}"),
        ]);
        let domains = StringArray::from(vec!["d"; 6]);
        let colls = StringArray::from(vec!["c"; 6]);

        let batch = RecordBatch::try_new(
            schema.clone(),
            vec![
                Arc::new(ids),
                Arc::new(vb.finish()),
                Arc::new(payloads),
                Arc::new(domains),
                Arc::new(colls),
            ],
        )
        .expect("build fixture batch");

        let file = File::create(path).expect("create fixture parquet");
        let mut writer = ArrowWriter::try_new(file, schema, None).expect("writer");
        writer.write(&batch).expect("write batch");
        writer.close().expect("close writer");
    }

    #[test]
    fn test_null_and_nonfinite_vector_elements_are_skipped_not_zeroed() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("null_vectors.parquet");
        write_null_vector_fixture(&path);

        let mut store = ParquetVectorStore::new();
        let loaded = store.load_parquet(&path, None).expect("load fixture");
        assert_eq!(loaded, 1, "only the fully-valid row may load");
        assert_eq!(store.len(), 1);
        assert_eq!(store.records()[0].id, "ok");
        assert_eq!(store.records()[0].vector, vec![1.0, 2.0, 3.0]);
        assert!(store.records()[0].vector.iter().all(|v| v.is_finite()));
        assert_eq!(
            store.skipped_invalid_vectors(),
            5,
            "null element, NaN, Inf, null row and empty vector must all be counted"
        );

        // The corrupt rows were skipped — not silently zeroed into the index.
        for bad_id in ["null-elem", "nan-elem", "inf-elem", "null-row", "empty-vec"] {
            assert!(store.get(bad_id).is_none(), "{bad_id} must not be indexed");
        }

        // `load_directory` surfaces the same count via ParquetLoadStats.
        let mut s2 = ParquetVectorStore::new();
        let stats = s2
            .load_directory(dir.path(), None, None)
            .expect("load_directory");
        assert_eq!(stats.files_loaded, 1);
        assert_eq!(stats.records_loaded, 1);
        assert_eq!(stats.skipped_invalid_vectors, 5);
    }

    #[test]
    fn test_write_parquet_rejects_invalid_vectors() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("strict.parquet");

        let nan_rec = VectorRecord::new("bad-nan", vec![1.0, f32::NAN], json!({}), "d", "c");
        let err = ParquetVectorStore::write_parquet(&path, std::slice::from_ref(&nan_rec))
            .expect_err("NaN vector must be rejected");
        assert!(matches!(err, VectorStoreError::InvalidVector(_)));
        assert!(err.to_string().contains("bad-nan"));
        assert!(!path.exists(), "rejected write must not leave a file");

        let empty_rec = VectorRecord::new("bad-empty", vec![], json!({}), "d", "c");
        let err = ParquetVectorStore::write_parquet(&path, &[empty_rec])
            .expect_err("empty vector must be rejected");
        assert!(matches!(err, VectorStoreError::InvalidVector(_)));

        let good = VectorRecord::new("good", vec![1.0, 2.0], json!({}), "d", "c");
        assert_eq!(
            ParquetVectorStore::write_parquet(&path, &[good]).expect("valid write"),
            1
        );
    }
}
