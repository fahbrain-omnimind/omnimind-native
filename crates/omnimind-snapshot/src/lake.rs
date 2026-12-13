// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Lógica comum de partição Parquet por ciclo: escrita atômica, leitura de
//! round-trip e varredura/lake summary.
//!
//! Os 7 `snapshot.rs` do workspace implementam `SnapshotRow` para seus tipos de
//! domínio e delegam aqui: [`write_cycle_parquet`], [`read_rows`], [`scan`].

use std::fs::File;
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
    let mut sink = ParquetSink::new(path.clone(), created_by)?;
    sink.write(&batch)?;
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

/// Varre as partições de um lake somando linhas pelos footers.
pub fn scan<T: SnapshotRow>(root: &Path, lake: &str) -> LakeSummary {
    let dir = root.join("parquet").join(lake);
    let files = collect_files_sorted(&dir);
    let rows = rows_from_files(&files);
    LakeSummary {
        root: dir,
        partitions: files.len() as u64,
        rows,
        last_file: files.last().cloned(),
    }
}
