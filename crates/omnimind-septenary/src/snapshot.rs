// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Snapshot Parquet do ciclo septenário (3+4=7): uma partição por ciclo.
//!
//! Layout `parquet/septenary_cycles/dt=YYYY-MM-DD/run=<run>/part-<cycle>.parquet`,
//! escrita atômica e relida no mesmo ciclo para verificar round-trip.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use arrow::array::{Array, Float64Array, StringArray, UInt32Array};
use arrow::datatypes::{DataType, Field, Schema};
use arrow::record_batch::RecordBatch;
use chrono::{DateTime, Utc};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::arrow::ArrowWriter;
use parquet::basic::Compression;
use parquet::file::properties::WriterProperties;

/// Versão do schema dos snapshots septenários.
pub const SCHEMA_VERSION: &str = "omnimind-septenary-cycle/v1";

/// Uma linha de snapshot por ciclo.
#[derive(Debug, Clone, PartialEq)]
pub struct CycleSnapshot {
    /// Run lógico.
    pub run_id: String,
    /// Ciclo (1-based).
    pub cycle: u32,
    /// Epoch seconds.
    pub ts: f64,
    /// `operational|degraded`.
    pub status: String,
    /// Sinal de entrada derivado da máquina, em `[-1, 1]`.
    pub input_signal: f64,
    /// Ação de política selecionada (Born).
    pub action: String,
    /// Tipo do ciclo (`MICRO|MESO|MACRO`).
    pub cycle_type: String,
    /// |RSI[0]|.
    pub rsi_0: f64,
    /// |RSI[1]|.
    pub rsi_1: f64,
    /// |RSI[2]|.
    pub rsi_2: f64,
    /// |Thermo[0]|.
    pub thermo_0: f64,
    /// |Thermo[1]|.
    pub thermo_1: f64,
    /// |Thermo[2]|.
    pub thermo_2: f64,
    /// |Thermo[3]|.
    pub thermo_3: f64,
    /// Entropia de Shannon do RSI (bits).
    pub rsi_entropy_bits: f64,
    /// Entropia de Shannon do ququart térmico (bits).
    pub thermo_entropy_bits: f64,
    /// Probabilidade Born máxima do ququart.
    pub born_max: f64,
    /// Sombra ternária dos 7 níveis (`-`, `0`, `+`).
    pub shadow: String,
    /// Norma da membrana `float32`.
    pub membrane_norm: f64,
    /// Norma da membrana ternária (sombra).
    pub ternary_membrane_norm: f64,
    /// Ações do batch paralelo, separadas por `,`.
    pub batch_actions: String,
    /// Invariantes (normas, Born) verificados.
    pub invariants_ok: bool,
    /// Duração do ciclo (ms).
    pub duration_ms: f64,
    /// Motivo de degradação.
    pub reason: Option<String>,
}

fn schema() -> Arc<Schema> {
    Arc::new(Schema::new(vec![
        Field::new("run_id", DataType::Utf8, false),
        Field::new("cycle", DataType::UInt32, false),
        Field::new("ts", DataType::Float64, false),
        Field::new("status", DataType::Utf8, false),
        Field::new("input_signal", DataType::Float64, false),
        Field::new("action", DataType::Utf8, false),
        Field::new("cycle_type", DataType::Utf8, false),
        Field::new("rsi_0", DataType::Float64, false),
        Field::new("rsi_1", DataType::Float64, false),
        Field::new("rsi_2", DataType::Float64, false),
        Field::new("thermo_0", DataType::Float64, false),
        Field::new("thermo_1", DataType::Float64, false),
        Field::new("thermo_2", DataType::Float64, false),
        Field::new("thermo_3", DataType::Float64, false),
        Field::new("rsi_entropy_bits", DataType::Float64, false),
        Field::new("thermo_entropy_bits", DataType::Float64, false),
        Field::new("born_max", DataType::Float64, false),
        Field::new("shadow", DataType::Utf8, false),
        Field::new("membrane_norm", DataType::Float64, false),
        Field::new("ternary_membrane_norm", DataType::Float64, false),
        Field::new("batch_actions", DataType::Utf8, false),
        Field::new("invariants_ok", DataType::UInt32, false),
        Field::new("duration_ms", DataType::Float64, false),
        Field::new("reason", DataType::Utf8, true),
        Field::new("schema_version", DataType::Utf8, false),
    ]))
}

fn batch(snap: &CycleSnapshot) -> Result<RecordBatch, parquet::errors::ParquetError> {
    let schema = schema();
    let cols: Vec<Arc<dyn Array>> = vec![
        Arc::new(StringArray::from(vec![snap.run_id.as_str()])),
        Arc::new(UInt32Array::from(vec![snap.cycle])),
        Arc::new(Float64Array::from(vec![snap.ts])),
        Arc::new(StringArray::from(vec![snap.status.as_str()])),
        Arc::new(Float64Array::from(vec![snap.input_signal])),
        Arc::new(StringArray::from(vec![snap.action.as_str()])),
        Arc::new(StringArray::from(vec![snap.cycle_type.as_str()])),
        Arc::new(Float64Array::from(vec![snap.rsi_0])),
        Arc::new(Float64Array::from(vec![snap.rsi_1])),
        Arc::new(Float64Array::from(vec![snap.rsi_2])),
        Arc::new(Float64Array::from(vec![snap.thermo_0])),
        Arc::new(Float64Array::from(vec![snap.thermo_1])),
        Arc::new(Float64Array::from(vec![snap.thermo_2])),
        Arc::new(Float64Array::from(vec![snap.thermo_3])),
        Arc::new(Float64Array::from(vec![snap.rsi_entropy_bits])),
        Arc::new(Float64Array::from(vec![snap.thermo_entropy_bits])),
        Arc::new(Float64Array::from(vec![snap.born_max])),
        Arc::new(StringArray::from(vec![snap.shadow.as_str()])),
        Arc::new(Float64Array::from(vec![snap.membrane_norm])),
        Arc::new(Float64Array::from(vec![snap.ternary_membrane_norm])),
        Arc::new(StringArray::from(vec![snap.batch_actions.as_str()])),
        Arc::new(UInt32Array::from(vec![u32::from(snap.invariants_ok)])),
        Arc::new(Float64Array::from(vec![snap.duration_ms])),
        Arc::new(StringArray::from(vec![snap.reason.as_deref()])),
        Arc::new(StringArray::from(vec![SCHEMA_VERSION])),
    ];
    RecordBatch::try_new(schema, cols).map_err(parquet::errors::ParquetError::from)
}

/// Caminho determinístico da partição do ciclo.
pub fn partition_path(root: &Path, snap: &CycleSnapshot) -> PathBuf {
    let dt = DateTime::<Utc>::from_timestamp(snap.ts as i64, 0)
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "1970-01-01".to_string());
    root.join("parquet")
        .join("septenary_cycles")
        .join(format!("dt={dt}"))
        .join(format!("run={}", sanitize(&snap.run_id)))
        .join(format!("part-{:06}.parquet", snap.cycle))
}

fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Escreve a partição do ciclo de forma atômica.
pub fn write_cycle_partition(root: &Path, snap: &CycleSnapshot) -> Result<PathBuf, String> {
    let path = partition_path(root, snap);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("parquet mkdir: {e}"))?;
    }
    let record = batch(snap).map_err(|e| format!("parquet batch: {e}"))?;
    let tmp = PathBuf::from(format!("{}.tmp", path.display()));
    {
        let file = File::create(&tmp).map_err(|e| format!("parquet create: {e}"))?;
        let props = WriterProperties::builder()
            .set_compression(Compression::SNAPPY)
            .set_created_by("omnimind-septenary/1.0".to_string())
            .build();
        let mut writer =
            ArrowWriter::try_new(file, record.schema(), Some(props)).map_err(|e| e.to_string())?;
        writer.write(&record).map_err(|e| e.to_string())?;
        writer.close().map_err(|e| e.to_string())?;
    }
    fs::rename(&tmp, &path).map_err(|e| format!("parquet rename: {e}"))?;
    if let Some(parent) = path.parent() {
        if let Ok(dir) = File::open(parent) {
            let _ = dir.sync_all();
        }
    }
    Ok(path)
}

fn col_f64(b: &RecordBatch, name: &str) -> Result<Vec<f64>, String> {
    let idx = b.schema().index_of(name).map_err(|_| format!("coluna {name}"))?;
    let arr = b
        .column(idx)
        .as_any()
        .downcast_ref::<Float64Array>()
        .ok_or_else(|| format!("{name} não é Float64"))?;
    Ok((0..arr.len()).map(|i| arr.value(i)).collect())
}

fn col_u32(b: &RecordBatch, name: &str) -> Result<Vec<u32>, String> {
    let idx = b.schema().index_of(name).map_err(|_| format!("coluna {name}"))?;
    let arr = b
        .column(idx)
        .as_any()
        .downcast_ref::<UInt32Array>()
        .ok_or_else(|| format!("{name} não é UInt32"))?;
    Ok((0..arr.len()).map(|i| arr.value(i)).collect())
}

fn col_str(b: &RecordBatch, name: &str) -> Result<Vec<String>, String> {
    let idx = b.schema().index_of(name).map_err(|_| format!("coluna {name}"))?;
    let arr = b
        .column(idx)
        .as_any()
        .downcast_ref::<StringArray>()
        .ok_or_else(|| format!("{name} não é Utf8"))?;
    Ok((0..arr.len()).map(|i| arr.value(i).to_string()).collect())
}

/// Lê as linhas de uma partição (verificação de round-trip).
pub fn read_rows(path: &Path) -> Result<Vec<CycleSnapshot>, String> {
    let file = File::open(path).map_err(|e| format!("parquet open: {e}"))?;
    let builder =
        ParquetRecordBatchReaderBuilder::try_new(file).map_err(|e| format!("parquet: {e}"))?;
    let reader = builder.build().map_err(|e| format!("parquet reader: {e}"))?;
    let mut out = Vec::new();
    for b in reader {
        let b = b.map_err(|e| format!("parquet batch: {e}"))?;
        let run_id = col_str(&b, "run_id")?;
        let cycle = col_u32(&b, "cycle")?;
        let ts = col_f64(&b, "ts")?;
        let status = col_str(&b, "status")?;
        let input_signal = col_f64(&b, "input_signal")?;
        let action = col_str(&b, "action")?;
        let cycle_type = col_str(&b, "cycle_type")?;
        let rsi_0 = col_f64(&b, "rsi_0")?;
        let rsi_1 = col_f64(&b, "rsi_1")?;
        let rsi_2 = col_f64(&b, "rsi_2")?;
        let thermo_0 = col_f64(&b, "thermo_0")?;
        let thermo_1 = col_f64(&b, "thermo_1")?;
        let thermo_2 = col_f64(&b, "thermo_2")?;
        let thermo_3 = col_f64(&b, "thermo_3")?;
        let rsi_entropy_bits = col_f64(&b, "rsi_entropy_bits")?;
        let thermo_entropy_bits = col_f64(&b, "thermo_entropy_bits")?;
        let born_max = col_f64(&b, "born_max")?;
        let shadow = col_str(&b, "shadow")?;
        let membrane_norm = col_f64(&b, "membrane_norm")?;
        let ternary_membrane_norm = col_f64(&b, "ternary_membrane_norm")?;
        let batch_actions = col_str(&b, "batch_actions")?;
        let invariants_ok = col_u32(&b, "invariants_ok")?;
        let duration_ms = col_f64(&b, "duration_ms")?;
        let reason = {
            let idx = b.schema().index_of("reason").map_err(|_| "coluna reason")?;
            let arr = b
                .column(idx)
                .as_any()
                .downcast_ref::<StringArray>()
                .ok_or_else(|| "reason não é Utf8".to_string())?;
            (0..arr.len())
                .map(|i| {
                    if arr.is_null(i) {
                        None
                    } else {
                        Some(arr.value(i).to_string())
                    }
                })
                .collect::<Vec<_>>()
        };
        for i in 0..b.num_rows() {
            out.push(CycleSnapshot {
                run_id: run_id[i].clone(),
                cycle: cycle[i],
                ts: ts[i],
                status: status[i].clone(),
                input_signal: input_signal[i],
                action: action[i].clone(),
                cycle_type: cycle_type[i].clone(),
                rsi_0: rsi_0[i],
                rsi_1: rsi_1[i],
                rsi_2: rsi_2[i],
                thermo_0: thermo_0[i],
                thermo_1: thermo_1[i],
                thermo_2: thermo_2[i],
                thermo_3: thermo_3[i],
                rsi_entropy_bits: rsi_entropy_bits[i],
                thermo_entropy_bits: thermo_entropy_bits[i],
                born_max: born_max[i],
                shadow: shadow[i].clone(),
                membrane_norm: membrane_norm[i],
                ternary_membrane_norm: ternary_membrane_norm[i],
                batch_actions: batch_actions[i].clone(),
                invariants_ok: invariants_ok[i] != 0,
                duration_ms: duration_ms[i],
                reason: reason[i].clone(),
            });
        }
    }
    Ok(out)
}

/// Resumo do lake septenário.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LakeSummary {
    /// Raiz.
    pub root: PathBuf,
    /// Partições.
    pub partitions: u64,
    /// Linhas.
    pub rows: u64,
    /// Último arquivo.
    pub last_file: Option<PathBuf>,
}

/// Varre as partições somando linhas pelos footers.
pub fn scan(root: &Path) -> LakeSummary {
    let dir = root.join("parquet").join("septenary_cycles");
    let mut files = Vec::new();
    collect(&dir, &mut files);
    files.sort();
    let mut rows = 0u64;
    for f in &files {
        if let Ok(file) = File::open(f) {
            if let Ok(builder) = ParquetRecordBatchReaderBuilder::try_new(file) {
                rows += builder.metadata().file_metadata().num_rows().max(0) as u64;
            }
        }
    }
    LakeSummary {
        root: root.to_path_buf(),
        partitions: files.len() as u64,
        rows,
        last_file: files.last().cloned(),
    }
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("parquet") {
            out.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(cycle: u32) -> CycleSnapshot {
        CycleSnapshot {
            run_id: "run/sept".into(),
            cycle,
            ts: 1_767_000_000.0 + f64::from(cycle),
            status: "operational".into(),
            input_signal: 0.25,
            action: "SYMBOLIC_ARTICULATION".into(),
            cycle_type: "MICRO".into(),
            rsi_0: 0.1,
            rsi_1: 0.9,
            rsi_2: 0.3,
            thermo_0: 0.8,
            thermo_1: 0.4,
            thermo_2: 0.2,
            thermo_3: 0.1,
            rsi_entropy_bits: 1.2,
            thermo_entropy_bits: 1.4,
            born_max: 0.61,
            shadow: "+0-+0-+".into(),
            membrane_norm: 1.0,
            ternary_membrane_norm: 1.0,
            batch_actions: "WAIT_FOR_INPUT,SYMBOLIC_ARTICULATION".into(),
            invariants_ok: true,
            duration_ms: 0.4,
            reason: None,
        }
    }

    #[test]
    fn roundtrip_is_exact() {
        let dir = tempfile::tempdir().unwrap();
        let snap = sample(1);
        let path = write_cycle_partition(dir.path(), &snap).unwrap();
        let rows = read_rows(&path).unwrap();
        assert_eq!(rows, vec![snap]);
        let mut with_reason = sample(2);
        with_reason.reason = Some("sem máquina".into());
        let p2 = write_cycle_partition(dir.path(), &with_reason).unwrap();
        assert_eq!(read_rows(&p2).unwrap()[0].reason.as_deref(), Some("sem máquina"));
    }

    #[test]
    fn scan_counts_partitions() {
        let dir = tempfile::tempdir().unwrap();
        for c in 1..=2 {
            write_cycle_partition(dir.path(), &sample(c)).unwrap();
        }
        let s = scan(dir.path());
        assert_eq!(s.partitions, 2);
        assert_eq!(s.rows, 2);
    }
}
