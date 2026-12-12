// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Lake Parquet da malha: **uma partição por ciclo** (imutável, append-only),
//! layout `parquet/mesh_cycles/dt=YYYY-MM-DD/run=<run_id>/part-<cycle>.parquet`.
//!
//! Parquet é o caminho nativo de troca (não Qdrant). Cada arquivo contém
//! exatamente a linha do ciclo, com o mesmo schema do `mesh_cycles` do
//! SQLite — **incluindo o vetor `z_464`** na coluna `vector`
//! (`fixed_size_list<float64, 464>`); a escrita é atômica (`.tmp` + fsync +
//! rename) para nunca deixar partição truncada no lake. Partições v1 (sem o
//! vetor, 40 campos) continuam legíveis.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use arrow::array::{
    Array, FixedSizeListArray, Float64Array, ListArray, StringArray, UInt32Array,
};
use arrow::datatypes::{DataType, Field, Schema};
use arrow::record_batch::RecordBatch;
use chrono::{DateTime, Utc};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::arrow::ArrowWriter;
use parquet::basic::Compression;
use parquet::file::properties::WriterProperties;

use crate::mesh::DIM;
use crate::store::CycleRecord;

/// Erros do lake.
#[derive(Debug, thiserror::Error)]
pub enum LakeError {
    /// I/O.
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    /// Parquet.
    #[error("parquet: {0}")]
    Parquet(#[from] parquet::errors::ParquetError),
    /// Arrow.
    #[error("arrow: {0}")]
    Arrow(#[from] arrow::error::ArrowError),
    /// Schema inesperado na leitura.
    #[error("schema inesperado: {0}")]
    Schema(String),
}

/// Schema canônico **v1** de uma partição de ciclo (sem o vetor; 40 campos).
///
/// Mantido para ler partições gravadas antes da publicação do `z_464`.
pub fn mesh_cycle_schema_v1() -> Arc<Schema> {
    Arc::new(Schema::new(vec![
        Field::new("run_id", DataType::Utf8, false),
        Field::new("cycle", DataType::UInt32, false),
        Field::new("ts", DataType::Float64, false),
        Field::new("status", DataType::Utf8, false),
        Field::new("dim", DataType::UInt32, false),
        Field::new("proj_dim", DataType::UInt32, false),
        Field::new("norm_s", DataType::Float64, false),
        Field::new("norm_r", DataType::Float64, false),
        Field::new("norm_c", DataType::Float64, false),
        Field::new("norm_proj64", DataType::Float64, false),
        Field::new("norm_lift", DataType::Float64, false),
        Field::new("projection_residual", DataType::Float64, false),
        Field::new("res_n2", DataType::Float64, false),
        Field::new("res_rc", DataType::Float64, false),
        Field::new("w_orth", DataType::Float64, false),
        Field::new("norm_ratio", DataType::Float64, false),
        Field::new("operator", DataType::Utf8, false),
        Field::new("clinical_norm", DataType::Float64, false),
        Field::new("regulatory_norm", DataType::Float64, false),
        Field::new("n2_dev", DataType::Float64, false),
        Field::new("r2_dev", DataType::Float64, false),
        Field::new("c_fixed_point", DataType::Float64, false),
        Field::new("c_lipschitz", DataType::Float64, false),
        Field::new("blocks_json", DataType::Utf8, false),
        Field::new("map10d_json", DataType::Utf8, false),
        Field::new("anchor_source", DataType::Utf8, false),
        Field::new("state_source", DataType::Utf8, false),
        Field::new("anchor_norm", DataType::Float64, true),
        Field::new("anchor_nodes", DataType::UInt32, true),
        Field::new("cpu_busy", DataType::Float64, true),
        Field::new("ram_used_fraction", DataType::Float64, true),
        Field::new("ram_total_mb", DataType::Float64, true),
        Field::new("gpu_util_pct", DataType::Float64, true),
        Field::new("gpu_mem_used_mb", DataType::Float64, true),
        Field::new("gpu_mem_total_mb", DataType::Float64, true),
        Field::new("gpu_temp_c", DataType::Float64, true),
        Field::new("duration_ms", DataType::Float64, false),
        Field::new("contracts_ok", DataType::UInt32, false),
        Field::new("reason", DataType::Utf8, true),
        Field::new("schema_version", DataType::Utf8, false),
    ]))
}

/// Tipo Arrow da coluna do vetor: `fixed_size_list<float64, 464>`.
pub fn vector_field() -> Field {
    Field::new(
        "vector",
        DataType::FixedSizeList(
            Arc::new(Field::new("item", DataType::Float64, true)),
            DIM as i32,
        ),
        true,
    )
}

fn loss_fields() -> Vec<Field> {
    vec![
        Field::new("loss_local", DataType::Float64, false),
        Field::new("loss_max", DataType::Float64, false),
        Field::new("loss_normalized", DataType::Float64, false),
        Field::new("loss_total", DataType::Float64, false),
        Field::new("loss_val", DataType::Float64, false),
        Field::new("loss_inv", DataType::Float64, false),
        Field::new("false_self_dominance", DataType::Float64, false),
        Field::new("false_self_alpha", DataType::Float64, false),
        Field::new("false_self_beta", DataType::Float64, false),
        Field::new("loss_regime", DataType::Utf8, false),
        Field::new("operational_confidence", DataType::Float64, false),
        Field::new("loss_components_json", DataType::Utf8, false),
        Field::new("loss_warnings_json", DataType::Utf8, false),
    ]
}

/// Schema canônico **v2** (41 campos: v1 + `vector`), mantido para ler as
/// partições gravadas antes do contrato de loss.
pub fn mesh_cycle_schema_v2() -> Arc<Schema> {
    let mut fields: Vec<Field> = mesh_cycle_schema_v1()
        .fields()
        .iter()
        .map(|f| f.as_ref().clone())
        .collect();
    // `vector` entra antes de `schema_version`, mantendo o resto idêntico.
    let version = fields.pop().expect("schema v1 tem schema_version");
    fields.push(vector_field());
    fields.push(version);
    Arc::new(Schema::new(fields))
}

/// Schema canônico **v3** (54 campos: v2 + 13 campos de loss/falso self).
pub fn mesh_cycle_schema() -> Arc<Schema> {
    let mut fields: Vec<Field> = mesh_cycle_schema_v1()
        .fields()
        .iter()
        .map(|f| f.as_ref().clone())
        .collect();
    let version = fields.pop().expect("schema v1 tem schema_version");
    // Loss entra logo após `c_lipschitz` (mesma ordem de `mesh_cycles`).
    let tail = fields.split_off(23);
    fields.extend(loss_fields());
    fields.extend(tail);
    fields.push(vector_field());
    fields.push(version);
    Arc::new(Schema::new(fields))
}

/// Versão do schema das partições atuais.
pub const SCHEMA_VERSION: &str = "omnimind-mesh-cycle/v3";
/// Versão anterior (partições com vetor e sem loss).
pub const SCHEMA_VERSION_V2: &str = "omnimind-mesh-cycle/v2";
/// Versão anterior (partições sem o vetor).
pub const SCHEMA_VERSION_V1: &str = "omnimind-mesh-cycle/v1";

/// Caminho da partição de um ciclo (sem tocar no disco).
pub fn partition_path(root: &Path, rec: &CycleRecord) -> PathBuf {
    let dt = DateTime::<Utc>::from_timestamp(rec.ts as i64, 0)
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "1970-01-01".to_string());
    let run = sanitize(&rec.run_id);
    root.join("parquet")
        .join("mesh_cycles")
        .join(format!("dt={dt}"))
        .join(format!("run={run}"))
        .join(format!("part-{:06}.parquet", rec.cycle))
}

fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect()
}

fn vector_array(values: Option<&[f64]>) -> Result<FixedSizeListArray, LakeError> {
    if let Some(v) = values {
        if v.len() != DIM {
            return Err(LakeError::Schema(format!(
                "vetor com {} valores (esperado {DIM})",
                v.len()
            )));
        }
        if v.iter().any(|x| !x.is_finite()) {
            return Err(LakeError::Schema("vetor com valor não finito".into()));
        }
    }
    Ok(FixedSizeListArray::from_iter_primitive::<
        arrow::datatypes::Float64Type,
        _,
        _,
    >(
        std::iter::once(values.map(|v| v.iter().copied().map(Some))),
        DIM as i32,
    ))
}

fn record_batch_with(
    rec: &CycleRecord,
    with_vector: bool,
    with_loss: bool,
) -> Result<RecordBatch, LakeError> {
    let schema = if with_loss {
        mesh_cycle_schema()
    } else if with_vector {
        mesh_cycle_schema_v2()
    } else {
        mesh_cycle_schema_v1()
    };
    let mut cols: Vec<Arc<dyn Array>> = vec![
        Arc::new(StringArray::from(vec![rec.run_id.as_str()])),
        Arc::new(UInt32Array::from(vec![rec.cycle])),
        Arc::new(Float64Array::from(vec![rec.ts])),
        Arc::new(StringArray::from(vec![rec.status.as_str()])),
        Arc::new(UInt32Array::from(vec![rec.dim])),
        Arc::new(UInt32Array::from(vec![rec.proj_dim])),
        Arc::new(Float64Array::from(vec![rec.norm_s])),
        Arc::new(Float64Array::from(vec![rec.norm_r])),
        Arc::new(Float64Array::from(vec![rec.norm_c])),
        Arc::new(Float64Array::from(vec![rec.norm_proj64])),
        Arc::new(Float64Array::from(vec![rec.norm_lift])),
        Arc::new(Float64Array::from(vec![rec.projection_residual])),
        Arc::new(Float64Array::from(vec![rec.res_n2])),
        Arc::new(Float64Array::from(vec![rec.res_rc])),
        Arc::new(Float64Array::from(vec![rec.w_orth])),
        Arc::new(Float64Array::from(vec![rec.norm_ratio])),
        Arc::new(StringArray::from(vec![rec.operator.as_str()])),
        Arc::new(Float64Array::from(vec![rec.clinical_norm])),
        Arc::new(Float64Array::from(vec![rec.regulatory_norm])),
        Arc::new(Float64Array::from(vec![rec.n2_dev])),
        Arc::new(Float64Array::from(vec![rec.r2_dev])),
        Arc::new(Float64Array::from(vec![rec.c_fixed_point])),
        Arc::new(Float64Array::from(vec![rec.c_lipschitz])),
    ];
    if with_loss {
        cols.extend([
            Arc::new(Float64Array::from(vec![rec.loss_local])) as Arc<dyn Array>,
            Arc::new(Float64Array::from(vec![rec.loss_max])),
            Arc::new(Float64Array::from(vec![rec.loss_normalized])),
            Arc::new(Float64Array::from(vec![rec.loss_total])),
            Arc::new(Float64Array::from(vec![rec.loss_val])),
            Arc::new(Float64Array::from(vec![rec.loss_inv])),
            Arc::new(Float64Array::from(vec![rec.false_self_dominance])),
            Arc::new(Float64Array::from(vec![rec.false_self_alpha])),
            Arc::new(Float64Array::from(vec![rec.false_self_beta])),
            Arc::new(StringArray::from(vec![rec.loss_regime.as_str()])),
            Arc::new(Float64Array::from(vec![rec.operational_confidence])),
            Arc::new(StringArray::from(vec![rec.loss_components_json.as_str()])),
            Arc::new(StringArray::from(vec![rec.loss_warnings_json.as_str()])),
        ]);
    }
    cols.extend([
        Arc::new(StringArray::from(vec![rec.blocks_json.as_str()])) as Arc<dyn Array>,
        Arc::new(StringArray::from(vec![rec.map10d_json.as_str()])),
        Arc::new(StringArray::from(vec![rec.anchor_source.as_str()])),
        Arc::new(StringArray::from(vec![rec.state_source.as_str()])),
        Arc::new(Float64Array::from(vec![rec.anchor_norm])),
        Arc::new(UInt32Array::from(vec![rec.anchor_nodes])),
        Arc::new(Float64Array::from(vec![rec.cpu_busy])),
        Arc::new(Float64Array::from(vec![rec.ram_used_fraction])),
        Arc::new(Float64Array::from(vec![rec.ram_total_mb])),
        Arc::new(Float64Array::from(vec![rec.gpu_util_pct])),
        Arc::new(Float64Array::from(vec![rec.gpu_mem_used_mb])),
        Arc::new(Float64Array::from(vec![rec.gpu_mem_total_mb])),
        Arc::new(Float64Array::from(vec![rec.gpu_temp_c])),
        Arc::new(Float64Array::from(vec![rec.duration_ms])),
        Arc::new(UInt32Array::from(vec![if rec.contracts_ok { 1 } else { 0 }])),
        Arc::new(StringArray::from(vec![rec.reason.as_deref()])),
    ]);
    if with_vector {
        cols.push(Arc::new(vector_array(rec.vector.as_deref())?));
        cols.push(Arc::new(StringArray::from(vec![SCHEMA_VERSION])));
    } else {
        cols.push(Arc::new(StringArray::from(vec![SCHEMA_VERSION_V1])));
    }
    Ok(RecordBatch::try_new(schema, cols)?)
}

fn write_partition(
    root: &Path,
    rec: &CycleRecord,
    with_vector: bool,
    with_loss: bool,
) -> Result<PathBuf, LakeError> {
    let path = partition_path(root, rec);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let batch = record_batch_with(rec, with_vector, with_loss)?;
    let tmp = PathBuf::from(format!("{}.tmp", path.display()));
    {
        let file = File::create(&tmp)?;
        let props = WriterProperties::builder()
            .set_compression(Compression::SNAPPY)
            .set_created_by("omnimind-mesh/1.0".to_string())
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

/// Escreve a partição do ciclo (schema v3: loss + vetor) de forma atômica e
/// devolve o caminho.
pub fn write_cycle_partition(root: &Path, rec: &CycleRecord) -> Result<PathBuf, LakeError> {
    write_partition(root, rec, true, true)
}

/// Escreve uma partição no schema v1 (sem o vetor). Existe para auditar
/// retrocompatibilidade de leitura das partições já gravadas no lake.
pub fn write_cycle_partition_v1(root: &Path, rec: &CycleRecord) -> Result<PathBuf, LakeError> {
    write_partition(root, rec, false, false)
}

/// Lê todas as linhas de um arquivo Parquet do lake.
pub fn read_rows(path: &Path) -> Result<Vec<CycleRecord>, LakeError> {
    let file = File::open(path)?;
    let builder = ParquetRecordBatchReaderBuilder::try_new(file)?;
    let schema = builder.schema().clone();
    // v3 = 54 campos (loss + vector); v2 = 41 (vector); v1 = 40 (sem vetor).
    let v3_fields = mesh_cycle_schema().fields().len();
    let v2_fields = mesh_cycle_schema_v2().fields().len();
    let v1_fields = mesh_cycle_schema_v1().fields().len();
    if schema.fields().len() != v1_fields
        && schema.fields().len() != v2_fields
        && schema.fields().len() != v3_fields
    {
        return Err(LakeError::Schema(format!(
            "esperado {v1_fields} (v1), {v2_fields} (v2) ou {v3_fields} (v3) campos, encontrado {}",
            schema.fields().len()
        )));
    }
    let has_vector = schema.index_of("vector").is_ok();
    let has_loss = schema.index_of("loss_local").is_ok();
    let neutral = crate::loss::neutral();
    let neutral_components = neutral.components_json();
    let neutral_warnings = neutral.warnings_json();
    let reader = builder.build()?;
    let mut out = Vec::new();
    for batch in reader {
        let batch = batch?;
        let run_id = col_str(&batch, "run_id")?;
        let cycle = col_u32(&batch, "cycle")?;
        let ts = col_f64(&batch, "ts")?;
        let status = col_str(&batch, "status")?;
        let dim = col_u32(&batch, "dim")?;
        let proj_dim = col_u32(&batch, "proj_dim")?;
        let norm_s = col_f64(&batch, "norm_s")?;
        let norm_r = col_f64(&batch, "norm_r")?;
        let norm_c = col_f64(&batch, "norm_c")?;
        let norm_proj64 = col_f64(&batch, "norm_proj64")?;
        let norm_lift = col_f64(&batch, "norm_lift")?;
        let projection_residual = col_f64(&batch, "projection_residual")?;
        let res_n2 = col_f64(&batch, "res_n2")?;
        let res_rc = col_f64(&batch, "res_rc")?;
        let w_orth = col_f64(&batch, "w_orth")?;
        let norm_ratio = col_f64(&batch, "norm_ratio")?;
        let operator = col_str(&batch, "operator")?;
        let clinical_norm = col_f64(&batch, "clinical_norm")?;
        let regulatory_norm = col_f64(&batch, "regulatory_norm")?;
        let n2_dev = col_f64(&batch, "n2_dev")?;
        let r2_dev = col_f64(&batch, "r2_dev")?;
        let c_fixed_point = col_f64(&batch, "c_fixed_point")?;
        let c_lipschitz = col_f64(&batch, "c_lipschitz")?;
        let blocks_json = col_str(&batch, "blocks_json")?;
        let map10d_json = col_str(&batch, "map10d_json")?;
        let anchor_source = col_str(&batch, "anchor_source")?;
        let state_source = col_str(&batch, "state_source")?;
        let anchor_norm = col_opt_f64(&batch, "anchor_norm")?;
        let anchor_nodes = col_opt_u32(&batch, "anchor_nodes")?;
        let cpu_busy = col_opt_f64(&batch, "cpu_busy")?;
        let ram_used_fraction = col_opt_f64(&batch, "ram_used_fraction")?;
        let ram_total_mb = col_opt_f64(&batch, "ram_total_mb")?;
        let gpu_util_pct = col_opt_f64(&batch, "gpu_util_pct")?;
        let gpu_mem_used_mb = col_opt_f64(&batch, "gpu_mem_used_mb")?;
        let gpu_mem_total_mb = col_opt_f64(&batch, "gpu_mem_total_mb")?;
        let gpu_temp_c = col_opt_f64(&batch, "gpu_temp_c")?;
        let duration_ms = col_f64(&batch, "duration_ms")?;
        let contracts_ok = col_u32(&batch, "contracts_ok")?;
        let reason = col_opt_str(&batch, "reason")?;
        let opt_f64 = |name: &str| -> Result<Option<Vec<f64>>, LakeError> {
            if has_loss {
                Ok(Some(col_f64(&batch, name)?))
            } else {
                Ok(None)
            }
        };
        let opt_str = |name: &str| -> Result<Option<Vec<String>>, LakeError> {
            if has_loss {
                Ok(Some(col_str(&batch, name)?))
            } else {
                Ok(None)
            }
        };
        let loss_local = opt_f64("loss_local")?;
        let loss_max = opt_f64("loss_max")?;
        let loss_normalized = opt_f64("loss_normalized")?;
        let loss_total = opt_f64("loss_total")?;
        let loss_val = opt_f64("loss_val")?;
        let loss_inv = opt_f64("loss_inv")?;
        let false_self_dominance = opt_f64("false_self_dominance")?;
        let false_self_alpha = opt_f64("false_self_alpha")?;
        let false_self_beta = opt_f64("false_self_beta")?;
        let loss_regime = opt_str("loss_regime")?;
        let operational_confidence = opt_f64("operational_confidence")?;
        let loss_components_json = opt_str("loss_components_json")?;
        let loss_warnings_json = opt_str("loss_warnings_json")?;
        let vector = if has_vector {
            Some(col_vector(&batch, "vector")?)
        } else {
            None
        };
        for i in 0..batch.num_rows() {
            out.push(CycleRecord {
                run_id: run_id[i].to_string(),
                cycle: cycle[i],
                ts: ts[i],
                status: status[i].to_string(),
                dim: dim[i],
                proj_dim: proj_dim[i],
                norm_s: norm_s[i],
                norm_r: norm_r[i],
                norm_c: norm_c[i],
                norm_proj64: norm_proj64[i],
                norm_lift: norm_lift[i],
                projection_residual: projection_residual[i],
                res_n2: res_n2[i],
                res_rc: res_rc[i],
                w_orth: w_orth[i],
                norm_ratio: norm_ratio[i],
                operator: operator[i].to_string(),
                clinical_norm: clinical_norm[i],
                regulatory_norm: regulatory_norm[i],
                n2_dev: n2_dev[i],
                r2_dev: r2_dev[i],
                c_fixed_point: c_fixed_point[i],
                c_lipschitz: c_lipschitz[i],
                loss_local: loss_local.as_ref().map(|v| v[i]).unwrap_or(neutral.loss_local),
                loss_max: loss_max.as_ref().map(|v| v[i]).unwrap_or(neutral.loss_max),
                loss_normalized: loss_normalized
                    .as_ref()
                    .map(|v| v[i])
                    .unwrap_or(neutral.loss_normalized),
                loss_total: loss_total.as_ref().map(|v| v[i]).unwrap_or(neutral.loss_total),
                loss_val: loss_val.as_ref().map(|v| v[i]).unwrap_or(neutral.loss_val),
                loss_inv: loss_inv.as_ref().map(|v| v[i]).unwrap_or(neutral.loss_inv),
                false_self_dominance: false_self_dominance
                    .as_ref()
                    .map(|v| v[i])
                    .unwrap_or(neutral.false_self.dominance),
                false_self_alpha: false_self_alpha
                    .as_ref()
                    .map(|v| v[i])
                    .unwrap_or(neutral.false_self.alpha),
                false_self_beta: false_self_beta
                    .as_ref()
                    .map(|v| v[i])
                    .unwrap_or(neutral.false_self.beta),
                loss_regime: loss_regime
                    .as_ref()
                    .map(|v| v[i].clone())
                    .unwrap_or_else(|| neutral.regime.clone()),
                operational_confidence: operational_confidence
                    .as_ref()
                    .map(|v| v[i])
                    .unwrap_or(neutral.operational_confidence),
                loss_components_json: loss_components_json
                    .as_ref()
                    .map(|v| v[i].clone())
                    .unwrap_or_else(|| neutral_components.clone()),
                loss_warnings_json: loss_warnings_json
                    .as_ref()
                    .map(|v| v[i].clone())
                    .unwrap_or_else(|| neutral_warnings.clone()),
                blocks_json: blocks_json[i].to_string(),
                map10d_json: map10d_json[i].to_string(),
                anchor_source: anchor_source[i].to_string(),
                state_source: state_source[i].to_string(),
                anchor_norm: anchor_norm[i],
                anchor_nodes: anchor_nodes[i],
                cpu_busy: cpu_busy[i],
                ram_used_fraction: ram_used_fraction[i],
                ram_total_mb: ram_total_mb[i],
                gpu_util_pct: gpu_util_pct[i],
                gpu_mem_used_mb: gpu_mem_used_mb[i],
                gpu_mem_total_mb: gpu_mem_total_mb[i],
                gpu_temp_c: gpu_temp_c[i],
                duration_ms: duration_ms[i],
                contracts_ok: contracts_ok[i] != 0,
                parquet_path: Some(path.display().to_string()),
                vector: vector.as_ref().and_then(|v| v[i].clone()),
                vector_sha256: vector
                    .as_ref()
                    .and_then(|v| v[i].as_ref())
                    .map(|v| crate::vector::sha256_vector(v)),
                vector_path: None,
                reason: reason[i].clone(),
            });
        }
    }
    Ok(out)
}

fn col(batch: &RecordBatch, name: &str) -> Result<Arc<dyn Array>, LakeError> {
    batch
        .schema()
        .index_of(name)
        .map(|idx| batch.column(idx).clone())
        .map_err(|_| LakeError::Schema(format!("coluna ausente: {name}")))
}

fn col_f64(batch: &RecordBatch, name: &str) -> Result<Vec<f64>, LakeError> {
    let arr = col(batch, name)?;
    let typed = arr
        .as_any()
        .downcast_ref::<Float64Array>()
        .ok_or_else(|| LakeError::Schema(format!("{name} não é Float64")))?;
    Ok((0..typed.len()).map(|i| typed.value(i)).collect())
}

fn col_opt_f64(batch: &RecordBatch, name: &str) -> Result<Vec<Option<f64>>, LakeError> {
    let arr = col(batch, name)?;
    let typed = arr
        .as_any()
        .downcast_ref::<Float64Array>()
        .ok_or_else(|| LakeError::Schema(format!("{name} não é Float64")))?;
    Ok((0..typed.len())
        .map(|i| if typed.is_null(i) { None } else { Some(typed.value(i)) })
        .collect())
}

fn col_u32(batch: &RecordBatch, name: &str) -> Result<Vec<u32>, LakeError> {
    let arr = col(batch, name)?;
    let typed = arr
        .as_any()
        .downcast_ref::<UInt32Array>()
        .ok_or_else(|| LakeError::Schema(format!("{name} não é UInt32")))?;
    Ok((0..typed.len()).map(|i| typed.value(i)).collect())
}

fn col_opt_u32(batch: &RecordBatch, name: &str) -> Result<Vec<Option<u32>>, LakeError> {
    let arr = col(batch, name)?;
    let typed = arr
        .as_any()
        .downcast_ref::<UInt32Array>()
        .ok_or_else(|| LakeError::Schema(format!("{name} não é UInt32")))?;
    Ok((0..typed.len())
        .map(|i| if typed.is_null(i) { None } else { Some(typed.value(i)) })
        .collect())
}

fn col_str(batch: &RecordBatch, name: &str) -> Result<Vec<String>, LakeError> {
    let arr = col(batch, name)?;
    let typed = arr
        .as_any()
        .downcast_ref::<StringArray>()
        .ok_or_else(|| LakeError::Schema(format!("{name} não é Utf8")))?;
    Ok((0..typed.len()).map(|i| typed.value(i).to_string()).collect())
}

fn col_opt_str(batch: &RecordBatch, name: &str) -> Result<Vec<Option<String>>, LakeError> {
    let arr = col(batch, name)?;
    let typed = arr
        .as_any()
        .downcast_ref::<StringArray>()
        .ok_or_else(|| LakeError::Schema(format!("{name} não é Utf8")))?;
    Ok((0..typed.len())
        .map(|i| if typed.is_null(i) { None } else { Some(typed.value(i).to_string()) })
        .collect())
}

/// Coluna `vector` (`fixed_size_list<float64, 464>`, com fallback para `list`
/// caso o leitor reconstrua o tipo aninhado de forma variável).
fn col_vector(batch: &RecordBatch, name: &str) -> Result<Vec<Option<Vec<f64>>>, LakeError> {
    let arr = col(batch, name)?;
    if let Some(list) = arr.as_any().downcast_ref::<FixedSizeListArray>() {
        if list.value_length() != DIM as i32 {
            return Err(LakeError::Schema(format!(
                "{name}: fixed_size_list com {} valores (esperado {DIM})",
                list.value_length()
            )));
        }
        let mut out = Vec::with_capacity(list.len());
        for i in 0..list.len() {
            if list.is_null(i) {
                out.push(None);
                continue;
            }
            let values = list.value(i);
            out.push(Some(f64_values(values.as_ref(), name)?));
        }
        return Ok(out);
    }
    if let Some(list) = arr.as_any().downcast_ref::<ListArray>() {
        let mut out = Vec::with_capacity(list.len());
        for i in 0..list.len() {
            if list.is_null(i) {
                out.push(None);
                continue;
            }
            let values = list.value(i);
            if values.len() != DIM {
                return Err(LakeError::Schema(format!(
                    "{name}: lista com {} valores (esperado {DIM})",
                    values.len()
                )));
            }
            out.push(Some(f64_values(values.as_ref(), name)?));
        }
        return Ok(out);
    }
    Err(LakeError::Schema(format!(
        "{name} não é fixed_size_list/list de Float64"
    )))
}

fn f64_values(values: &dyn Array, name: &str) -> Result<Vec<f64>, LakeError> {
    let typed = values
        .as_any()
        .downcast_ref::<Float64Array>()
        .ok_or_else(|| LakeError::Schema(format!("{name}: item não é Float64")))?;
    Ok((0..typed.len()).map(|i| typed.value(i)).collect())
}

/// Resumo do lake (partições, linhas, último arquivo) — lê só footers.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LakeSummary {
    /// Diretório raiz do lake.
    pub root: PathBuf,
    /// Número de arquivos Parquet.
    pub partitions: u64,
    /// Total de linhas (soma dos footers).
    pub rows: u64,
    /// Último arquivo em ordem de caminho.
    pub last_file: Option<PathBuf>,
}

/// Varre o lake somando linhas pelos metadados (sem descomprimir colunas).
pub fn scan(root: &Path) -> Result<LakeSummary, LakeError> {
    let dir = root.join("parquet").join("mesh_cycles");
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
pub fn read_all(root: &Path) -> Result<Vec<CycleRecord>, LakeError> {
    let dir = root.join("parquet").join("mesh_cycles");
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
    use crate::store::CycleRecord;
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    fn sample(cycle: u32) -> CycleRecord {
        CycleRecord {
            run_id: "run/parquet-test".into(),
            cycle,
            ts: 1_767_000_000.0 + cycle as f64,
            status: "operational".into(),
            dim: 464,
            proj_dim: 64,
            norm_s: 1.0000000000000002,
            norm_r: 0.9999999999999998,
            norm_c: 1.0,
            norm_proj64: 0.3713906763541037,
            norm_lift: 0.3713906763541037,
            projection_residual: 0.9284766908852592,
            res_n2: 0.0,
            res_rc: 0.0,
            w_orth: 2.220446049250313e-15,
            norm_ratio: 0.9999999999999998,
            anchor_source: "local_anchor_db:nodes+edges".into(),
            state_source: "local_anchor_db".into(),
            anchor_norm: Some(1.0),
            anchor_nodes: Some(464),
            cpu_busy: Some(0.125),
            ram_used_fraction: Some(0.077),
            ram_total_mb: Some(52_000.0),
            gpu_util_pct: Some(0.0),
            gpu_mem_used_mb: Some(16_224.0),
            gpu_mem_total_mb: Some(23_034.0),
            gpu_temp_c: Some(47.0),
            duration_ms: 1.25,
            contracts_ok: true,
            parquet_path: None,
            reason: None,
            ..CycleRecord::default()
        }
    }

    #[test]
    fn roundtrip_is_bit_exact_and_preserves_nulls() {
        let dir = tempfile::tempdir().unwrap();
        let rec = sample(1);
        let path = write_cycle_partition(dir.path(), &rec).unwrap();
        assert!(path.exists());
        let expected_day = chrono::DateTime::<chrono::Utc>::from_timestamp(rec.ts as i64, 0)
            .unwrap()
            .format("%Y-%m-%d")
            .to_string();
        assert!(
            path.to_string_lossy()
                .contains(&format!("dt={expected_day}")),
            "partição sem partição de data: {}",
            path.display()
        );
        let rows = read_rows(&path).unwrap();
        assert_eq!(rows.len(), 1);
        let got = &rows[0];
        assert_eq!(got.run_id, rec.run_id);
        assert_eq!(got.cycle, rec.cycle);
        assert_eq!(got.status, rec.status);
        assert_eq!(got.anchor_source, rec.anchor_source);
        assert_eq!(got.state_source, rec.state_source);
        assert_eq!(got.anchor_norm, rec.anchor_norm);
        assert_eq!(got.anchor_nodes, rec.anchor_nodes);
        assert_eq!(got.gpu_temp_c, rec.gpu_temp_c);
        assert_eq!(got.duration_ms, rec.duration_ms);
        assert_eq!(got.contracts_ok, rec.contracts_ok);
        for (a, b) in [
            (got.ts, rec.ts),
            (got.norm_s, rec.norm_s),
            (got.norm_r, rec.norm_r),
            (got.norm_c, rec.norm_c),
            (got.norm_proj64, rec.norm_proj64),
            (got.norm_lift, rec.norm_lift),
            (got.projection_residual, rec.projection_residual),
            (got.res_n2, rec.res_n2),
            (got.res_rc, rec.res_rc),
            (got.w_orth, rec.w_orth),
            (got.norm_ratio, rec.norm_ratio),
        ] {
            assert_eq!(
                a.to_bits(),
                b.to_bits(),
                "float divergente no round-trip: {a} != {b}"
            );
        }

        // Nulos preservados: registro sem telemetria/GPU/âncora.
        let mut null_rec = sample(2);
        null_rec.anchor_norm = None;
        null_rec.anchor_nodes = None;
        null_rec.cpu_busy = None;
        null_rec.gpu_util_pct = None;
        null_rec.gpu_temp_c = None;
        null_rec.reason = Some("gpu ausente".into());
        let path2 = write_cycle_partition(dir.path(), &null_rec).unwrap();
        let rows2 = read_rows(&path2).unwrap();
        assert_eq!(rows2[0].anchor_norm, None);
        assert_eq!(rows2[0].anchor_nodes, None);
        assert_eq!(rows2[0].cpu_busy, None);
        assert_eq!(rows2[0].gpu_util_pct, None);
        assert_eq!(rows2[0].gpu_temp_c, None);
        assert_eq!(rows2[0].reason.as_deref(), Some("gpu ausente"));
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
        assert!(summary.last_file.as_ref().unwrap().to_string_lossy().ends_with("part-000003.parquet"));
        let all = read_all(dir.path()).unwrap();
        assert_eq!(all.len(), 3);
        let cycles: Vec<u32> = all.iter().map(|r| r.cycle).collect();
        assert_eq!(cycles, vec![1, 2, 3]);
        // Determinismo do caminho de partição.
        assert_eq!(partition_path(dir.path(), &sample(1)), partition_path(dir.path(), &sample(1)));
        let mut h = DefaultHasher::new();
        sample(1).cycle.hash(&mut h);
        assert_ne!(h.finish(), 0);
    }
}
