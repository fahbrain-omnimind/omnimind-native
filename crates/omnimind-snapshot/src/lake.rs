// SPDX-License-Identifier: Apache-2.0
//! Lógica comum de partição Parquet por ciclo: escrita atômica, leitura de
//! round-trip e varredura/lake summary.
//!
//! Os 7 `snapshot.rs` do workspace implementam `SnapshotRow` para seus tipos de
//! domínio e delegam aqui: [`write_cycle_parquet`], [`read_rows`], [`scan`].

use std::fs::{self, File};
use std::path::{Path, PathBuf};

use arrow::record_batch::RecordBatch;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;

use crate::cycle::partition_path;
use crate::lake_files::{collect_files_sorted, rows_from_files};
use crate::macros::{SnapshotLocation, SnapshotRow};
use crate::parquet::ParquetSink;

/// Cria o batch de uma linha (schema + colunas Arrow).
pub fn batch<T: SnapshotRow>(row: &T) -> Result<RecordBatch, String> {
    let schema = T::schema();
    let cols = row.columns();
    if cols.len() != schema.fields().len() {
        return Err(format!(
            "schema tem {} colunas, row tem {}",
            schema.fields().len(),
            cols.len()
        ));
    }
    RecordBatch::try_new(schema, cols).map_err(|e| format!("parquet batch: {e}"))
}

/// Escreve uma partição Parquet atômica para `<root>/parquet/<lake>/...`.
///
/// `lake` é o segmento do diretório (ex.: `ternary_cycles`), `created_by` o
/// identificador de versão usado no Parquet (ex.: `omnimind-ternary/1.0`).
pub fn write_cycle_parquet<T: SnapshotLocation>(
    root: &Path,
    lake: &str,
    created_by: &str,
    row: &T,
) -> Result<PathBuf, String>
where
    T: SnapshotRow,
{
    let batch = batch(row)?;
    let path = partition_path(root, lake, row.run_id(), row.ts(), row.cycle());
    let already_existed = path.exists();
    let mut sink = ParquetSink::new(path.clone(), created_by)?;
    sink.write(&batch)?;
    if !already_existed {
        let dir = root.join("parquet").join(lake);
        if let Some(mut cached) = read_summary_cache(&dir) {
            cached.partitions += 1;
            cached.rows += 1;
            cached.last_file = Some(path.clone());
            write_summary_cache(&dir, &cached);
        }
    }
    Ok(path)
}

/// Lê as linhas de uma única partição Parquet (round-trip).
pub fn read_rows<T: SnapshotRow>(path: &Path) -> Result<Vec<T>, String> {
    let file = File::open(path).map_err(|e| format!("parquet open: {e}"))?;
    let builder =
        ParquetRecordBatchReaderBuilder::try_new(file).map_err(|e| format!("parquet: {e}"))?;
    let reader = builder
        .build()
        .map_err(|e| format!("parquet reader: {e}"))?;
    let batches: Vec<RecordBatch> = reader
        .map(|b| b.map_err(|e| format!("parquet batch: {e}")))
        .collect::<Result<Vec<_>, _>>()?;
    T::from_batches(&batches)
}

/// Resumo do lake: diretório, nº de partições, total de linhas e último arquivo.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LakeSummary {
    /// Raiz do lake (`<root>/parquet/<lake>`).
    pub root: PathBuf,
    /// Número de partições.
    pub partitions: u64,
    /// Total de linhas (footers).
    pub rows: u64,
    /// Último arquivo (ordem de caminho).
    pub last_file: Option<PathBuf>,
}

const SUMMARY_CACHE_FILE: &str = ".lake_summary";

fn read_summary_cache(dir: &Path) -> Option<LakeSummary> {
    let body = fs::read_to_string(dir.join(SUMMARY_CACHE_FILE)).ok()?;
    let mut lines = body.lines();
    let partitions = lines.next()?.trim().parse::<u64>().ok()?;
    let rows = lines.next()?.trim().parse::<u64>().ok()?;
    let last_line = lines.next().unwrap_or("").trim();
    let last_file = if last_line.is_empty() {
        None
    } else {
        let p = PathBuf::from(last_line);
        if !p.exists() {
            return None;
        }
        Some(p)
    };
    Some(LakeSummary {
        root: dir.to_path_buf(),
        partitions,
        rows,
        last_file,
    })
}

fn write_summary_cache(dir: &Path, summary: &LakeSummary) {
    if fs::create_dir_all(dir).is_err() {
        return;
    }
    let last = summary
        .last_file
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let body = format!("{}\n{}\n{}\n", summary.partitions, summary.rows, last);
    let tmp = dir.join(format!("{SUMMARY_CACHE_FILE}.tmp.{}", std::process::id()));
    if fs::write(&tmp, body).is_ok() {
        let _ = fs::rename(&tmp, dir.join(SUMMARY_CACHE_FILE));
    }
}

/// Varre as partições de um lake somando linhas pelos footers.
///
/// Usa o resumo incremental em `<dir>/.lake_summary` quando disponível e
/// consistente (O(1)), evitando reabrir dezenas de milhares de arquivos Parquet
/// a cada startup ou `--status`.
pub fn scan<T: SnapshotRow>(root: &Path, lake: &str) -> LakeSummary {
    let dir = root.join("parquet").join(lake);
    if let Some(cached) = read_summary_cache(&dir) {
        return cached;
    }
    let files = collect_files_sorted(&dir);
    let rows = rows_from_files(&files);
    let summary = LakeSummary {
        root: dir.clone(),
        partitions: files.len() as u64,
        rows,
        last_file: files.last().cloned(),
    };
    if summary.partitions > 0 {
        write_summary_cache(&dir, &summary);
    }
    summary
}
