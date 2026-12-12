// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Snapshot Parquet do substrato psicoafetivo: **uma partição por ciclo**.
//!
//! Layout `parquet/affect_cycles/dt=YYYY-MM-DD/run=<run>/part-<cycle>.parquet`,
//! escrita atômica (`.tmp` + rename) e leitura de volta no mesmo ciclo para
//! verificar round-trip. Parquet é o caminho nativo de troca; não há Qdrant.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use arrow::array::{Array, Float64Array, Int64Array, StringArray, UInt32Array};
use arrow::datatypes::{DataType, Field, Schema};
use arrow::record_batch::RecordBatch;
use chrono::{DateTime, Utc};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::arrow::ArrowWriter;
use parquet::basic::Compression;
use parquet::file::properties::WriterProperties;

/// Versão do schema dos snapshots afetivos.
pub const SCHEMA_VERSION: &str = "omnimind-affect-cycle/v1";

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
    /// Canais com medição neste ciclo.
    pub channels_seen: u32,
    /// Afecções basais negativas (presentes/suprimidas).
    pub basal_neg: u32,
    /// Afecções basais em TRMU (ausentes).
    pub basal_zero: u32,
    /// Afecções basais positivas (ativas).
    pub basal_pos: u32,
    /// Afecções solerianas negativas.
    pub soler_neg: u32,
    /// Afecções solerianas em TRMU.
    pub soler_zero: u32,
    /// Afecções solerianas positivas.
    pub soler_pos: u32,
    /// Síndrome Hamming `[7,4,3]` dos 7 sistemas de Panksepp.
    pub panksepp_syndrome: u32,
    /// Sistemas de Panksepp com fault neste ciclo.
    pub faulty_systems: u32,
    /// Norma L2 do `AffectFrame28`.
    pub frame28_norm: f64,
    /// Entropia de Shannon (bits) do `AffectFrame28`.
    pub frame28_entropy: f64,
    /// Norma L2 da membrana afetiva.
    pub membrane_norm: f64,
    /// Fidelidade do round-trip membrana→trits.
    pub roundtrip_fidelity: f64,
    /// Leis de Kleene verificadas no ciclo.
    pub kleene_ok: bool,
    /// Soma dos 6 trytes (basal + soler + header).
    pub tryte_sum: i64,
    /// Trits basais como string (`-`, `0`, `+`).
    pub basal_trits: String,
    /// Trits solerianos como string.
    pub soler_trits: String,
    /// Trits de cabeçalho como string.
    pub header_trits: String,
    /// `AffectFrame28` em JSON (28 posições).
    pub frame28_json: String,
    /// Intensidades e faults dos 7 sistemas de Panksepp em JSON.
    pub panksepp_json: String,
    /// Duração do ciclo em ms.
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
        Field::new("channels_seen", DataType::UInt32, false),
        Field::new("basal_neg", DataType::UInt32, false),
        Field::new("basal_zero", DataType::UInt32, false),
        Field::new("basal_pos", DataType::UInt32, false),
        Field::new("soler_neg", DataType::UInt32, false),
        Field::new("soler_zero", DataType::UInt32, false),
        Field::new("soler_pos", DataType::UInt32, false),
        Field::new("panksepp_syndrome", DataType::UInt32, false),
        Field::new("faulty_systems", DataType::UInt32, false),
        Field::new("frame28_norm", DataType::Float64, false),
        Field::new("frame28_entropy", DataType::Float64, false),
        Field::new("membrane_norm", DataType::Float64, false),
        Field::new("roundtrip_fidelity", DataType::Float64, false),
        Field::new("kleene_ok", DataType::UInt32, false),
        Field::new("tryte_sum", DataType::Int64, false),
        Field::new("basal_trits", DataType::Utf8, false),
        Field::new("soler_trits", DataType::Utf8, false),
        Field::new("header_trits", DataType::Utf8, false),
        Field::new("frame28_json", DataType::Utf8, false),
        Field::new("panksepp_json", DataType::Utf8, false),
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
        Arc::new(UInt32Array::from(vec![snap.channels_seen])),
        Arc::new(UInt32Array::from(vec![snap.basal_neg])),
        Arc::new(UInt32Array::from(vec![snap.basal_zero])),
        Arc::new(UInt32Array::from(vec![snap.basal_pos])),
        Arc::new(UInt32Array::from(vec![snap.soler_neg])),
        Arc::new(UInt32Array::from(vec![snap.soler_zero])),
        Arc::new(UInt32Array::from(vec![snap.soler_pos])),
        Arc::new(UInt32Array::from(vec![snap.panksepp_syndrome])),
        Arc::new(UInt32Array::from(vec![snap.faulty_systems])),
        Arc::new(Float64Array::from(vec![snap.frame28_norm])),
        Arc::new(Float64Array::from(vec![snap.frame28_entropy])),
        Arc::new(Float64Array::from(vec![snap.membrane_norm])),
        Arc::new(Float64Array::from(vec![snap.roundtrip_fidelity])),
        Arc::new(UInt32Array::from(vec![u32::from(snap.kleene_ok)])),
        Arc::new(Int64Array::from(vec![snap.tryte_sum])),
        Arc::new(StringArray::from(vec![snap.basal_trits.as_str()])),
        Arc::new(StringArray::from(vec![snap.soler_trits.as_str()])),
        Arc::new(StringArray::from(vec![snap.header_trits.as_str()])),
        Arc::new(StringArray::from(vec![snap.frame28_json.as_str()])),
        Arc::new(StringArray::from(vec![snap.panksepp_json.as_str()])),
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
        .join("affect_cycles")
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
            .set_created_by("omnimind-affect/1.0".to_string())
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

fn col_i64(b: &RecordBatch, name: &str) -> Result<Vec<i64>, String> {
    let idx = b.schema().index_of(name).map_err(|_| format!("coluna {name}"))?;
    let arr = b
        .column(idx)
        .as_any()
        .downcast_ref::<Int64Array>()
        .ok_or_else(|| format!("{name} não é Int64"))?;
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

/// Lê as linhas de uma partição (usado para verificar round-trip).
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
        let channels_seen = col_u32(&b, "channels_seen")?;
        let basal_neg = col_u32(&b, "basal_neg")?;
        let basal_zero = col_u32(&b, "basal_zero")?;
        let basal_pos = col_u32(&b, "basal_pos")?;
        let soler_neg = col_u32(&b, "soler_neg")?;
        let soler_zero = col_u32(&b, "soler_zero")?;
        let soler_pos = col_u32(&b, "soler_pos")?;
        let panksepp_syndrome = col_u32(&b, "panksepp_syndrome")?;
        let faulty_systems = col_u32(&b, "faulty_systems")?;
        let frame28_norm = col_f64(&b, "frame28_norm")?;
        let frame28_entropy = col_f64(&b, "frame28_entropy")?;
        let membrane_norm = col_f64(&b, "membrane_norm")?;
        let roundtrip_fidelity = col_f64(&b, "roundtrip_fidelity")?;
        let kleene_ok = col_u32(&b, "kleene_ok")?;
        let tryte_sum = col_i64(&b, "tryte_sum")?;
        let basal_trits = col_str(&b, "basal_trits")?;
        let soler_trits = col_str(&b, "soler_trits")?;
        let header_trits = col_str(&b, "header_trits")?;
        let frame28_json = col_str(&b, "frame28_json")?;
        let panksepp_json = col_str(&b, "panksepp_json")?;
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
                channels_seen: channels_seen[i],
                basal_neg: basal_neg[i],
                basal_zero: basal_zero[i],
                basal_pos: basal_pos[i],
                soler_neg: soler_neg[i],
                soler_zero: soler_zero[i],
                soler_pos: soler_pos[i],
                panksepp_syndrome: panksepp_syndrome[i],
                faulty_systems: faulty_systems[i],
                frame28_norm: frame28_norm[i],
                frame28_entropy: frame28_entropy[i],
                membrane_norm: membrane_norm[i],
                roundtrip_fidelity: roundtrip_fidelity[i],
                kleene_ok: kleene_ok[i] != 0,
                tryte_sum: tryte_sum[i],
                basal_trits: basal_trits[i].clone(),
                soler_trits: soler_trits[i].clone(),
                header_trits: header_trits[i].clone(),
                frame28_json: frame28_json[i].clone(),
                panksepp_json: panksepp_json[i].clone(),
                duration_ms: duration_ms[i],
                reason: reason[i].clone(),
            });
        }
    }
    Ok(out)
}

/// Resumo do lake afetivo.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LakeSummary {
    /// Raiz.
    pub root: PathBuf,
    /// Número de partições.
    pub partitions: u64,
    /// Total de linhas.
    pub rows: u64,
    /// Último arquivo.
    pub last_file: Option<PathBuf>,
}

/// Varre as partições somando linhas pelos footers.
pub fn scan(root: &Path) -> LakeSummary {
    let dir = root.join("parquet").join("affect_cycles");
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
            run_id: "run/test".into(),
            cycle,
            ts: 1_767_000_000.0 + f64::from(cycle),
            status: "operational".into(),
            channels_seen: 20,
            basal_neg: 12,
            basal_zero: 3,
            basal_pos: 3,
            soler_neg: 8,
            soler_zero: 1,
            soler_pos: 3,
            panksepp_syndrome: 2,
            faulty_systems: 1,
            frame28_norm: 2.5,
            frame28_entropy: 4.1,
            membrane_norm: 1.0,
            roundtrip_fidelity: 1.0,
            kleene_ok: true,
            tryte_sum: -42,
            basal_trits: "+0-+0-+0-+0-+0-+0-".into(),
            soler_trits: "+-0+-0".into(),
            header_trits: "+-0+-0".into(),
            frame28_json: "[0.1,0.2]".into(),
            panksepp_json: "{\"SEEKING\":0.5}".into(),
            duration_ms: 0.5,
            reason: None,
        }
    }

    #[test]
    fn roundtrip_is_exact() {
        let dir = tempfile::tempdir().unwrap();
        let snap = sample(1);
        let path = write_cycle_partition(dir.path(), &snap).unwrap();
        assert!(path.exists());
        let rows = read_rows(&path).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0], snap);

        let mut with_reason = sample(2);
        with_reason.reason = Some("baseline aquecendo".into());
        let path2 = write_cycle_partition(dir.path(), &with_reason).unwrap();
        assert_eq!(read_rows(&path2).unwrap()[0].reason.as_deref(), Some("baseline aquecendo"));
    }

    #[test]
    fn scan_counts_partitions() {
        let dir = tempfile::tempdir().unwrap();
        for c in 1..=3 {
            write_cycle_partition(dir.path(), &sample(c)).unwrap();
        }
        let summary = scan(dir.path());
        assert_eq!(summary.partitions, 3);
        assert_eq!(summary.rows, 3);
        assert!(summary
            .last_file
            .unwrap()
            .to_string_lossy()
            .ends_with("part-000003.parquet"));
    }
}
