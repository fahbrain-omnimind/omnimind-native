// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Escaneamento de arquivos Parquet e leitura por coluna (tipos com nulos).
//!
//! Compartilhado pelos 7 `snapshot.rs`: coleta recursiva de `.parquet`, contagem
//! de linhas pelos footers e helpers de coluna (`f64`/`u32`/`i64`/`i8`/`String`
//! opcionais e não-opcionais).

use std::fs::{self, File};
use std::path::{Path, PathBuf};

use arrow::array::{Array, Float64Array, Int64Array, Int8Array, StringArray, UInt32Array};
use arrow::record_batch::RecordBatch;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;

/// Coleta recursivamente os arquivos `.parquet` sob `dir` (se não existir, no-op).
pub fn collect_parquet_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_parquet_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("parquet") {
            out.push(path);
        }
    }
}

/// Coleta ordenada (caminho) dos arquivos `.parquet` sob `dir`.
pub fn collect_files_sorted(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_parquet_files(dir, &mut files);
    files.sort();
    files
}

/// Soma as linhas das partições lidas pelos footers (sem decompor dados).
pub fn rows_from_files(files: &[PathBuf]) -> u64 {
    let mut rows = 0u64;
    for f in files {
        if let Ok(file) = File::open(f) {
            if let Ok(builder) = ParquetRecordBatchReaderBuilder::try_new(file) {
                rows += builder.metadata().file_metadata().num_rows().max(0) as u64;
            }
        }
    }
    rows
}

/// Baixa uma coluna como `f64` opcional (nulos → `None`).
pub fn col_f64(b: &RecordBatch, name: &str) -> Result<Vec<Option<f64>>, String> {
    let idx = b
        .schema()
        .index_of(name)
        .map_err(|_| format!("coluna {name}"))?;
    let arr = b
        .column(idx)
        .as_any()
        .downcast_ref::<Float64Array>()
        .ok_or_else(|| format!("{name} não é Float64"))?;
    Ok((0..arr.len())
        .map(|i| {
            if arr.is_null(i) {
                None
            } else {
                Some(arr.value(i))
            }
        })
        .collect())
}

/// Baixa uma coluna como `u32` opcional (nulos → `None`).
pub fn col_u32(b: &RecordBatch, name: &str) -> Result<Vec<Option<u32>>, String> {
    let idx = b
        .schema()
        .index_of(name)
        .map_err(|_| format!("coluna {name}"))?;
    let arr = b
        .column(idx)
        .as_any()
        .downcast_ref::<UInt32Array>()
        .ok_or_else(|| format!("{name} não é UInt32"))?;
    Ok((0..arr.len())
        .map(|i| {
            if arr.is_null(i) {
                None
            } else {
                Some(arr.value(i))
            }
        })
        .collect())
}

/// Baixa uma coluna como `i64` opcional (nulos → `None`).
pub fn col_i64(b: &RecordBatch, name: &str) -> Result<Vec<Option<i64>>, String> {
    let idx = b
        .schema()
        .index_of(name)
        .map_err(|_| format!("coluna {name}"))?;
    let arr = b
        .column(idx)
        .as_any()
        .downcast_ref::<Int64Array>()
        .ok_or_else(|| format!("{name} não é Int64"))?;
    Ok((0..arr.len())
        .map(|i| {
            if arr.is_null(i) {
                None
            } else {
                Some(arr.value(i))
            }
        })
        .collect())
}

/// Baixa uma coluna como `i8` (não nula).
pub fn col_i8(b: &RecordBatch, name: &str) -> Result<Vec<i8>, String> {
    let idx = b
        .schema()
        .index_of(name)
        .map_err(|_| format!("coluna {name}"))?;
    let arr = b
        .column(idx)
        .as_any()
        .downcast_ref::<Int8Array>()
        .ok_or_else(|| format!("{name} não é Int8"))?;
    Ok((0..arr.len()).map(|i| arr.value(i)).collect())
}

/// Baixa uma coluna como `String` opcional (nulos → `None`).
pub fn col_str(b: &RecordBatch, name: &str) -> Result<Vec<Option<String>>, String> {
    let idx = b
        .schema()
        .index_of(name)
        .map_err(|_| format!("coluna {name}"))?;
    let arr = b
        .column(idx)
        .as_any()
        .downcast_ref::<StringArray>()
        .ok_or_else(|| format!("{name} não é Utf8"))?;
    Ok((0..arr.len())
        .map(|i| {
            if arr.is_null(i) {
                None
            } else {
                Some(arr.value(i).to_string())
            }
        })
        .collect())
}

/// Baixa uma coluna como `i32` (não nula).
pub fn col_i32(b: &RecordBatch, name: &str) -> Result<Vec<i32>, String> {
    let idx = b
        .schema()
        .index_of(name)
        .map_err(|_| format!("coluna {name}"))?;
    let arr = b
        .column(idx)
        .as_any()
        .downcast_ref::<arrow::array::Int32Array>()
        .ok_or_else(|| format!("{name} não é Int32"))?;
    Ok((0..arr.len()).map(|i| arr.value(i)).collect())
}
