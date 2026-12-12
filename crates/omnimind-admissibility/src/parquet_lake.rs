// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Lake Parquet da admissibilidade: **uma partição por ciclo** (append-only),
//! layout
//! `parquet/admissibility_cycles/dt=YYYY-MM-DD/run=<run_id>/part-<cycle>.parquet`.
//!
//! Parquet é o caminho nativo de troca (Qdrant não é caminho nativo). Cada
//! arquivo contém exatamente a linha do ciclo, com o mesmo schema do
//! `admissibility_cycles` do SQLite; escrita atômica (`.tmp` + fsync +
//! rename) para nunca deixar partição truncada no lake.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use arrow::array::{Array, Float64Array, StringArray, UInt32Array};
use arrow::datatypes::{DataType, Field, Schema};
use arrow::record_batch::RecordBatch;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::arrow::ArrowWriter;
use parquet::basic::Compression;
use parquet::file::properties::WriterProperties;

use crate::store::AdmissibilityCycle;

/// Erros do lake.
#[derive(Debug, thiserror::Error)]
pub enum LakeError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("parquet: {0}")]
    Parquet(#[from] parquet::errors::ParquetError),
    #[error("arrow: {0}")]
    Arrow(#[from] arrow::error::ArrowError),
    #[error("schema inesperado: {0}")]
    Schema(String),
}

/// Versão do schema das partições.
pub const SCHEMA_VERSION: &str = "omnimind-admissibility-cycle/v1";

/// Schema canônico de uma partição de ciclo.
pub fn cycle_schema() -> Arc<Schema> {
    Arc::new(Schema::new(vec![
        Field::new("run_id", DataType::Utf8, false),
        Field::new("cycle", DataType::UInt32, false),
        Field::new("ts", DataType::Float64, false),
        Field::new("status", DataType::Utf8, false),
        Field::new("history_length", DataType::UInt32, false),
        Field::new("changed", DataType::UInt32, false),
        Field::new("change_reason", DataType::Utf8, false),
        Field::new("active_components", DataType::UInt32, false),
        Field::new("active_heads", DataType::UInt32, false),
        Field::new("active_faces", DataType::UInt32, false),
        Field::new("active_operators", DataType::UInt32, false),
        Field::new("active_pathways", DataType::UInt32, false),
        Field::new("activation_candidates", DataType::Utf8, false),
        Field::new("deactivation_candidates", DataType::Utf8, false),
        Field::new("pathway_candidates", DataType::Utf8, false),
        Field::new("nsm_aggregate", DataType::Float64, true),
        Field::new("rizo_z", DataType::Float64, true),
        Field::new("precision_weights_json", DataType::Utf8, false),
        Field::new("indeterminacy_json", DataType::Utf8, false),
        Field::new("granger_json", DataType::Utf8, false),
        Field::new("latencies_json", DataType::Utf8, false),
        Field::new("frame_verified", DataType::UInt32, false),
        Field::new("frame_cycle", DataType::UInt32, true),
        Field::new("frame_modules", DataType::UInt32, true),
        Field::new("frame_sha256", DataType::Utf8, true),
        Field::new("dodecatiad_cycle", DataType::UInt32, true),
        Field::new("houses_count", DataType::UInt32, false),
        Field::new("duration_ms", DataType::Float64, false),
        Field::new("parquet_path", DataType::Utf8, true),
        Field::new("reason", DataType::Utf8, true),
        Field::new("schema_version", DataType::Utf8, false),
    ]))
}

/// Data civil `YYYY-MM-DD` a partir de epoch seconds (Hinnant).
fn date_from_epoch(ts: f64) -> String {
    let secs = if ts.is_finite() && ts >= 0.0 { ts as i64 } else { 0 };
    let days = secs.div_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect()
}

/// Caminho da partição de um ciclo (sem tocar no disco).
pub fn partition_path(root: &Path, rec: &AdmissibilityCycle) -> PathBuf {
    root.join("parquet")
        .join("admissibility_cycles")
        .join(format!("dt={}", date_from_epoch(rec.ts)))
        .join(format!("run={}", sanitize(&rec.run_id)))
        .join(format!("part-{:06}.parquet", rec.cycle))
}

fn record_batch(rec: &AdmissibilityCycle) -> Result<RecordBatch, LakeError> {
    let schema = cycle_schema();
    let cols: Vec<Arc<dyn Array>> = vec![
        Arc::new(StringArray::from(vec![rec.run_id.as_str()])),
        Arc::new(UInt32Array::from(vec![rec.cycle])),
        Arc::new(Float64Array::from(vec![rec.ts])),
        Arc::new(StringArray::from(vec![rec.status.as_str()])),
        Arc::new(UInt32Array::from(vec![rec.history_length])),
        Arc::new(UInt32Array::from(vec![u32::from(rec.changed)])),
        Arc::new(StringArray::from(vec![rec.change_reason.as_str()])),
        Arc::new(UInt32Array::from(vec![rec.active_components])),
        Arc::new(UInt32Array::from(vec![rec.active_heads])),
        Arc::new(UInt32Array::from(vec![rec.active_faces])),
        Arc::new(UInt32Array::from(vec![rec.active_operators])),
        Arc::new(UInt32Array::from(vec![rec.active_pathways])),
        Arc::new(StringArray::from(vec![rec.activation_candidates.as_str()])),
        Arc::new(StringArray::from(vec![rec.deactivation_candidates.as_str()])),
        Arc::new(StringArray::from(vec![rec.pathway_candidates.as_str()])),
        Arc::new(Float64Array::from(vec![rec.nsm_aggregate])),
        Arc::new(Float64Array::from(vec![rec.rizo_z])),
        Arc::new(StringArray::from(vec![rec.precision_weights_json.as_str()])),
        Arc::new(StringArray::from(vec![rec.indeterminacy_json.as_str()])),
        Arc::new(StringArray::from(vec![rec.granger_json.as_str()])),
        Arc::new(StringArray::from(vec![rec.latencies_json.as_str()])),
        Arc::new(UInt32Array::from(vec![u32::from(rec.frame_verified)])),
        Arc::new(UInt32Array::from(vec![rec.frame_cycle])),
        Arc::new(UInt32Array::from(vec![rec.frame_modules])),
        Arc::new(StringArray::from(vec![rec.frame_sha256.as_deref()])),
        Arc::new(UInt32Array::from(vec![rec.dodecatiad_cycle])),
        Arc::new(UInt32Array::from(vec![rec.houses_count])),
        Arc::new(Float64Array::from(vec![rec.duration_ms])),
        Arc::new(StringArray::from(vec![rec.parquet_path.as_deref()])),
        Arc::new(StringArray::from(vec![rec.reason.as_deref()])),
        Arc::new(StringArray::from(vec![SCHEMA_VERSION])),
    ];
    Ok(RecordBatch::try_new(schema, cols)?)
}

/// Escreve a partição do ciclo de forma atômica e devolve o caminho.
pub fn write_cycle_partition(root: &Path, rec: &AdmissibilityCycle) -> Result<PathBuf, LakeError> {
    let path = partition_path(root, rec);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let batch = record_batch(rec)?;
    let tmp = PathBuf::from(format!("{}.tmp", path.display()));
    {
        let file = File::create(&tmp)?;
        let props = WriterProperties::builder()
            .set_compression(Compression::SNAPPY)
            .set_created_by("omnimind-admissibility/1.0".to_string())
            .build();
        let mut writer = ArrowWriter::try_new(file, batch.schema(), Some(props))?;
        writer.write(&batch)?;
        writer.close()?;
    }
    fs::rename(&tmp, &path)?;
    if let Some(parent) = path.parent() {
        if let Ok(dir) = File::open(parent) {
            let _ = dir.sync_all();
        }
    }
    Ok(path)
}

fn col(batch: &RecordBatch, name: &str) -> Result<Arc<dyn Array>, LakeError> {
    batch
        .schema()
        .index_of(name)
        .map(|idx| batch.column(idx).clone())
        .map_err(|_| LakeError::Schema(format!("coluna ausente: {name}")))
}

fn col_f64(batch: &RecordBatch, name: &str) -> Result<Vec<Option<f64>>, LakeError> {
    let arr = col(batch, name)?;
    let typed = arr
        .as_any()
        .downcast_ref::<Float64Array>()
        .ok_or_else(|| LakeError::Schema(format!("{name} não é Float64")))?;
    Ok((0..typed.len())
        .map(|i| if typed.is_null(i) { None } else { Some(typed.value(i)) })
        .collect())
}

fn col_u32(batch: &RecordBatch, name: &str) -> Result<Vec<Option<u32>>, LakeError> {
    let arr = col(batch, name)?;
    let typed = arr
        .as_any()
        .downcast_ref::<UInt32Array>()
        .ok_or_else(|| LakeError::Schema(format!("{name} não é UInt32")))?;
    Ok((0..typed.len())
        .map(|i| if typed.is_null(i) { None } else { Some(typed.value(i)) })
        .collect())
}

fn col_str(batch: &RecordBatch, name: &str) -> Result<Vec<Option<String>>, LakeError> {
    let arr = col(batch, name)?;
    let typed = arr
        .as_any()
        .downcast_ref::<StringArray>()
        .ok_or_else(|| LakeError::Schema(format!("{name} não é Utf8")))?;
    Ok((0..typed.len())
        .map(|i| if typed.is_null(i) { None } else { Some(typed.value(i).to_string()) })
        .collect())
}

/// Lê todas as linhas de um arquivo Parquet do lake.
pub fn read_rows(path: &Path) -> Result<Vec<AdmissibilityCycle>, LakeError> {
    let file = File::open(path)?;
    let builder = ParquetRecordBatchReaderBuilder::try_new(file)?;
    let schema = builder.schema().clone();
    let expected = cycle_schema();
    if schema.fields().len() != expected.fields().len() {
        return Err(LakeError::Schema(format!(
            "esperado {} campos, encontrado {}",
            expected.fields().len(),
            schema.fields().len()
        )));
    }
    let reader = builder.build()?;
    let mut out = Vec::new();
    for batch in reader {
        let batch = batch?;
        let run_id = col_str(&batch, "run_id")?;
        let cycle = col_u32(&batch, "cycle")?;
        let ts = col_f64(&batch, "ts")?;
        let status = col_str(&batch, "status")?;
        let history_length = col_u32(&batch, "history_length")?;
        let changed = col_u32(&batch, "changed")?;
        let change_reason = col_str(&batch, "change_reason")?;
        let active_components = col_u32(&batch, "active_components")?;
        let active_heads = col_u32(&batch, "active_heads")?;
        let active_faces = col_u32(&batch, "active_faces")?;
        let active_operators = col_u32(&batch, "active_operators")?;
        let active_pathways = col_u32(&batch, "active_pathways")?;
        let activation_candidates = col_str(&batch, "activation_candidates")?;
        let deactivation_candidates = col_str(&batch, "deactivation_candidates")?;
        let pathway_candidates = col_str(&batch, "pathway_candidates")?;
        let nsm_aggregate = col_f64(&batch, "nsm_aggregate")?;
        let rizo_z = col_f64(&batch, "rizo_z")?;
        let precision_weights_json = col_str(&batch, "precision_weights_json")?;
        let indeterminacy_json = col_str(&batch, "indeterminacy_json")?;
        let granger_json = col_str(&batch, "granger_json")?;
        let latencies_json = col_str(&batch, "latencies_json")?;
        let frame_verified = col_u32(&batch, "frame_verified")?;
        let frame_cycle = col_u32(&batch, "frame_cycle")?;
        let frame_modules = col_u32(&batch, "frame_modules")?;
        let frame_sha256 = col_str(&batch, "frame_sha256")?;
        let dodecatiad_cycle = col_u32(&batch, "dodecatiad_cycle")?;
        let houses_count = col_u32(&batch, "houses_count")?;
        let duration_ms = col_f64(&batch, "duration_ms")?;
        let parquet_path = col_str(&batch, "parquet_path")?;
        let reason = col_str(&batch, "reason")?;
        for i in 0..batch.num_rows() {
            out.push(AdmissibilityCycle {
                run_id: run_id[i].clone().unwrap_or_default(),
                cycle: cycle[i].unwrap_or(0),
                ts: ts[i].unwrap_or(0.0),
                status: status[i].clone().unwrap_or_default(),
                history_length: history_length[i].unwrap_or(0),
                changed: changed[i].unwrap_or(0) != 0,
                change_reason: change_reason[i].clone().unwrap_or_default(),
                active_components: active_components[i].unwrap_or(0),
                active_heads: active_heads[i].unwrap_or(0),
                active_faces: active_faces[i].unwrap_or(0),
                active_operators: active_operators[i].unwrap_or(0),
                active_pathways: active_pathways[i].unwrap_or(0),
                activation_candidates: activation_candidates[i].clone().unwrap_or_default(),
                deactivation_candidates: deactivation_candidates[i].clone().unwrap_or_default(),
                pathway_candidates: pathway_candidates[i].clone().unwrap_or_default(),
                nsm_aggregate: nsm_aggregate[i],
                rizo_z: rizo_z[i],
                precision_weights_json: precision_weights_json[i].clone().unwrap_or_default(),
                indeterminacy_json: indeterminacy_json[i].clone().unwrap_or_default(),
                granger_json: granger_json[i].clone().unwrap_or_default(),
                latencies_json: latencies_json[i].clone().unwrap_or_default(),
                frame_verified: frame_verified[i].unwrap_or(0) != 0,
                frame_cycle: frame_cycle[i],
                frame_modules: frame_modules[i],
                frame_sha256: frame_sha256[i].clone(),
                dodecatiad_cycle: dodecatiad_cycle[i],
                houses_count: houses_count[i].unwrap_or(0),
                parquet_verified: false,
                duration_ms: duration_ms[i].unwrap_or(0.0),
                parquet_path: parquet_path[i].clone(),
                reason: reason[i].clone(),
            });
        }
    }
    Ok(out)
}

/// Resumo do lake (partições, linhas, último arquivo) — lê só footers.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LakeSummary {
    pub root: PathBuf,
    pub partitions: u64,
    pub rows: u64,
    pub last_file: Option<PathBuf>,
}

/// Varre o lake somando linhas pelos metadados (sem descomprimir colunas).
pub fn scan(root: &Path) -> Result<LakeSummary, LakeError> {
    let dir = root.join("parquet").join("admissibility_cycles");
    let mut files: Vec<PathBuf> = Vec::new();
    collect_parquet(&dir, &mut files)?;
    files.sort();
    let mut rows = 0u64;
    for f in &files {
        let file = File::open(f)?;
        let builder = ParquetRecordBatchReaderBuilder::try_new(file)?;
        rows += builder.metadata().file_metadata().num_rows().max(0) as u64;
    }
    Ok(LakeSummary {
        root: root.to_path_buf(),
        partitions: files.len() as u64,
        rows,
        last_file: files.last().cloned(),
    })
}

fn collect_parquet(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), LakeError> {
    if !dir.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_parquet(&path, out)?;
        } else if path.extension().and_then(|e| e.to_str()) == Some("parquet") {
            out.push(path);
        }
    }
    Ok(())
}

/// Lê e concatena todas as partições (ordem de caminho), para auditoria.
pub fn read_all(root: &Path) -> Result<Vec<AdmissibilityCycle>, LakeError> {
    let dir = root.join("parquet").join("admissibility_cycles");
    let mut files = Vec::new();
    collect_parquet(&dir, &mut files)?;
    files.sort();
    let mut out = Vec::new();
    for f in files {
        out.extend(read_rows(&f)?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(cycle: u32) -> AdmissibilityCycle {
        AdmissibilityCycle {
            run_id: "run/adm-parquet".into(),
            cycle,
            ts: 1_767_000_000.0 + cycle as f64,
            status: "operational".into(),
            history_length: cycle + 1,
            changed: cycle == 2,
            change_reason: "neutrosophic_activation:phi(1steps)".into(),
            active_components: 10,
            active_heads: 6,
            active_faces: 12,
            active_operators: 4,
            active_pathways: 2,
            activation_candidates: "[\"phi\"]".into(),
            deactivation_candidates: "[]".into(),
            pathway_candidates: "[\"a->b\"]".into(),
            nsm_aggregate: Some(0.5),
            rizo_z: Some(0.25),
            precision_weights_json: "{\"delta\":0.0}".into(),
            indeterminacy_json: "{\"phi\":0.8}".into(),
            granger_json: "{\"a->b\":0.9}".into(),
            latencies_json: "{\"frame\":1.5}".into(),
            frame_verified: true,
            frame_cycle: Some(cycle),
            frame_modules: Some(14),
            frame_sha256: Some("deadbeef".into()),
            dodecatiad_cycle: Some(cycle),
            houses_count: 12,
            parquet_verified: true,
            duration_ms: 2.5,
            parquet_path: None,
            reason: None,
        }
    }

    #[test]
    fn roundtrip_is_bit_exact_and_preserves_nulls() {
        let dir = tempfile::tempdir().unwrap();
        let rec = sample(1);
        let path = write_cycle_partition(dir.path(), &rec).unwrap();
        assert!(path.exists());
        assert!(
            path.to_string_lossy()
                .contains(&format!("dt={}", date_from_epoch(rec.ts))),
            "partição sem data: {}",
            path.display()
        );
        let rows = read_rows(&path).unwrap();
        assert_eq!(rows.len(), 1);
        let got = &rows[0];
        assert_eq!(got.run_id, rec.run_id);
        assert_eq!(got.cycle, rec.cycle);
        assert_eq!(got.history_length, rec.history_length);
        assert_eq!(got.changed, rec.changed);
        assert_eq!(got.change_reason, rec.change_reason);
        assert_eq!(got.frame_sha256, rec.frame_sha256);
        assert_eq!(got.ts.to_bits(), rec.ts.to_bits());
        assert_eq!(got.duration_ms.to_bits(), rec.duration_ms.to_bits());

        let mut null_rec = sample(2);
        null_rec.nsm_aggregate = None;
        null_rec.rizo_z = None;
        null_rec.frame_sha256 = None;
        null_rec.frame_cycle = None;
        null_rec.reason = Some("frame ausente".into());
        let path2 = write_cycle_partition(dir.path(), &null_rec).unwrap();
        let rows2 = read_rows(&path2).unwrap();
        assert_eq!(rows2[0].nsm_aggregate, None);
        assert_eq!(rows2[0].rizo_z, None);
        assert_eq!(rows2[0].frame_sha256, None);
        assert_eq!(rows2[0].frame_cycle, None);
        assert_eq!(rows2[0].reason.as_deref(), Some("frame ausente"));
    }

    #[test]
    fn scan_counts_partitions_and_rows() {
        let dir = tempfile::tempdir().unwrap();
        for cycle in 1..=3 {
            write_cycle_partition(dir.path(), &sample(cycle)).unwrap();
        }
        let summary = scan(dir.path()).unwrap();
        assert_eq!(summary.partitions, 3);
        assert_eq!(summary.rows, 3);
        assert!(summary
            .last_file
            .as_ref()
            .unwrap()
            .to_string_lossy()
            .ends_with("part-000003.parquet"));
        let all = read_all(dir.path()).unwrap();
        let cycles: Vec<u32> = all.iter().map(|r| r.cycle).collect();
        assert_eq!(cycles, vec![1, 2, 3]);
        assert_eq!(
            partition_path(dir.path(), &sample(1)),
            partition_path(dir.path(), &sample(1))
        );
    }
}
