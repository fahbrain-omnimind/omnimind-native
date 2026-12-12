// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Partição Parquet por ciclo de Φ* (`iit_cycles`).
//!
//! Layout `parquet/iit_cycles/dt=YYYY-MM-DD/run=<run>/part-<cycle>.parquet`.
//! Uma linha por ciclo, com o valor de Φ*, o teto (ou `null`), a MIP e a
//! assinatura da série (canais + estatística por canal em JSON). Escrita
//! atômica (`.tmp` + rename) e relida no mesmo ciclo para verificar o
//! round-trip.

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

/// Versão do schema.
pub const SCHEMA_VERSION: &str = "omnimind-iit-cycle/v1";

/// Uma linha por ciclo IIT.
#[derive(Debug, Clone, PartialEq)]
pub struct IitSnapshot {
    /// Run lógico.
    pub run_id: String,
    /// Ciclo (1-based).
    pub cycle: u32,
    /// Epoch seconds.
    pub ts: f64,
    /// `operational|degraded`.
    pub status: String,
    /// Origem da série (`/proc/stat deltas`).
    pub source: String,
    /// Número de variáveis.
    pub n_vars: u32,
    /// Número de amostras.
    pub n_samples: u32,
    /// Intervalo de amostragem (ms).
    pub sample_interval_ms: u32,
    /// Lag τ.
    pub tau: u32,
    /// Método de busca da MIP.
    pub method: String,
    /// Φ* (nats) — `None` quando não houve cálculo.
    pub phi_star: Option<f64>,
    /// Φ* normalizado por `I(X_t;X_{t+1})`.
    pub phi_normalized: Option<f64>,
    /// Informação mútua total (nats).
    pub mi_full: Option<f64>,
    /// Teto declarado (`I(X_t;X_{t+1})`) ou `None`.
    pub ceiling_value: Option<f64>,
    /// `I(X_t;X_{t+1})` normalizado atingiu 1 (Φ* no teto).
    pub ceiling_hit: bool,
    /// MIP: lado 1.
    pub mip_m1: String,
    /// MIP: lado 2.
    pub mip_m2: String,
    /// φ da MIP.
    pub mip_phi: Option<f64>,
    /// Partições avaliadas.
    pub partitions_evaluated: u32,
    /// λ₂ do Laplaciano de Fiedler (só método espectral).
    pub spectral_lambda_2: Option<f64>,
    /// Regularização efetiva.
    pub reg_used: Option<f64>,
    /// Raio espectral do VAR(1).
    pub var1_spectral_radius: Option<f64>,
    /// VAR(1) estacionário.
    pub var1_stationary: bool,
    /// Valor exato em relação à MIP exaustiva.
    pub exact: bool,
    /// Canais da série (JSON).
    pub channels: String,
    /// Estatística por canal (JSON).
    pub channel_stats: String,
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
        Field::new("source", DataType::Utf8, false),
        Field::new("n_vars", DataType::UInt32, false),
        Field::new("n_samples", DataType::UInt32, false),
        Field::new("sample_interval_ms", DataType::UInt32, false),
        Field::new("tau", DataType::UInt32, false),
        Field::new("method", DataType::Utf8, false),
        Field::new("phi_star", DataType::Float64, true),
        Field::new("phi_normalized", DataType::Float64, true),
        Field::new("mi_full", DataType::Float64, true),
        Field::new("ceiling_value", DataType::Float64, true),
        Field::new("ceiling_hit", DataType::UInt32, false),
        Field::new("mip_m1", DataType::Utf8, false),
        Field::new("mip_m2", DataType::Utf8, false),
        Field::new("mip_phi", DataType::Float64, true),
        Field::new("partitions_evaluated", DataType::UInt32, false),
        Field::new("spectral_lambda_2", DataType::Float64, true),
        Field::new("reg_used", DataType::Float64, true),
        Field::new("var1_spectral_radius", DataType::Float64, true),
        Field::new("var1_stationary", DataType::UInt32, false),
        Field::new("exact", DataType::UInt32, false),
        Field::new("channels", DataType::Utf8, false),
        Field::new("channel_stats", DataType::Utf8, false),
        Field::new("duration_ms", DataType::Float64, false),
        Field::new("reason", DataType::Utf8, true),
        Field::new("schema_version", DataType::Utf8, false),
    ]))
}

fn batch(s: &IitSnapshot) -> Result<RecordBatch, parquet::errors::ParquetError> {
    let schema = schema();
    let cols: Vec<Arc<dyn Array>> = vec![
        Arc::new(StringArray::from(vec![s.run_id.as_str()])),
        Arc::new(UInt32Array::from(vec![s.cycle])),
        Arc::new(Float64Array::from(vec![s.ts])),
        Arc::new(StringArray::from(vec![s.status.as_str()])),
        Arc::new(StringArray::from(vec![s.source.as_str()])),
        Arc::new(UInt32Array::from(vec![s.n_vars])),
        Arc::new(UInt32Array::from(vec![s.n_samples])),
        Arc::new(UInt32Array::from(vec![s.sample_interval_ms])),
        Arc::new(UInt32Array::from(vec![s.tau])),
        Arc::new(StringArray::from(vec![s.method.as_str()])),
        Arc::new(Float64Array::from(vec![s.phi_star])),
        Arc::new(Float64Array::from(vec![s.phi_normalized])),
        Arc::new(Float64Array::from(vec![s.mi_full])),
        Arc::new(Float64Array::from(vec![s.ceiling_value])),
        Arc::new(UInt32Array::from(vec![u32::from(s.ceiling_hit)])),
        Arc::new(StringArray::from(vec![s.mip_m1.as_str()])),
        Arc::new(StringArray::from(vec![s.mip_m2.as_str()])),
        Arc::new(Float64Array::from(vec![s.mip_phi])),
        Arc::new(UInt32Array::from(vec![s.partitions_evaluated])),
        Arc::new(Float64Array::from(vec![s.spectral_lambda_2])),
        Arc::new(Float64Array::from(vec![s.reg_used])),
        Arc::new(Float64Array::from(vec![s.var1_spectral_radius])),
        Arc::new(UInt32Array::from(vec![u32::from(s.var1_stationary)])),
        Arc::new(UInt32Array::from(vec![u32::from(s.exact)])),
        Arc::new(StringArray::from(vec![s.channels.as_str()])),
        Arc::new(StringArray::from(vec![s.channel_stats.as_str()])),
        Arc::new(Float64Array::from(vec![s.duration_ms])),
        Arc::new(StringArray::from(vec![s.reason.as_deref()])),
        Arc::new(StringArray::from(vec![SCHEMA_VERSION])),
    ];
    RecordBatch::try_new(schema, cols).map_err(parquet::errors::ParquetError::from)
}

/// Caminho determinístico da partição.
pub fn partition_path(root: &Path, s: &IitSnapshot) -> PathBuf {
    let dt = DateTime::<Utc>::from_timestamp(s.ts as i64, 0)
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "1970-01-01".to_string());
    root.join("parquet")
        .join("iit_cycles")
        .join(format!("dt={dt}"))
        .join(format!("run={}", sanitize(&s.run_id)))
        .join(format!("part-{:06}.parquet", s.cycle))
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

/// Escreve a partição de forma atômica.
pub fn write_cycle_partition(root: &Path, s: &IitSnapshot) -> Result<PathBuf, String> {
    let path = partition_path(root, s);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("parquet mkdir: {e}"))?;
    }
    let record = batch(s).map_err(|e| format!("parquet batch: {e}"))?;
    let tmp = PathBuf::from(format!("{}.tmp", path.display()));
    {
        let file = File::create(&tmp).map_err(|e| format!("parquet create: {e}"))?;
        let props = WriterProperties::builder()
            .set_compression(Compression::SNAPPY)
            .set_created_by("omnimind-iit/1.0".to_string())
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

fn col_f64(b: &RecordBatch, name: &str) -> Result<Vec<Option<f64>>, String> {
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
        .map(|i| if arr.is_null(i) { None } else { Some(arr.value(i)) })
        .collect())
}

fn col_u32(b: &RecordBatch, name: &str) -> Result<Vec<u32>, String> {
    let idx = b
        .schema()
        .index_of(name)
        .map_err(|_| format!("coluna {name}"))?;
    let arr = b
        .column(idx)
        .as_any()
        .downcast_ref::<UInt32Array>()
        .ok_or_else(|| format!("{name} não é UInt32"))?;
    Ok((0..arr.len()).map(|i| arr.value(i)).collect())
}

fn col_str(b: &RecordBatch, name: &str) -> Result<Vec<String>, String> {
    let idx = b
        .schema()
        .index_of(name)
        .map_err(|_| format!("coluna {name}"))?;
    let arr = b
        .column(idx)
        .as_any()
        .downcast_ref::<StringArray>()
        .ok_or_else(|| format!("{name} não é Utf8"))?;
    Ok((0..arr.len()).map(|i| arr.value(i).to_string()).collect())
}

/// Lê as linhas de uma partição (round-trip).
pub fn read_rows(path: &Path) -> Result<Vec<IitSnapshot>, String> {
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
        let source = col_str(&b, "source")?;
        let n_vars = col_u32(&b, "n_vars")?;
        let n_samples = col_u32(&b, "n_samples")?;
        let sample_interval_ms = col_u32(&b, "sample_interval_ms")?;
        let tau = col_u32(&b, "tau")?;
        let method = col_str(&b, "method")?;
        let phi_star = col_f64(&b, "phi_star")?;
        let phi_normalized = col_f64(&b, "phi_normalized")?;
        let mi_full = col_f64(&b, "mi_full")?;
        let ceiling_value = col_f64(&b, "ceiling_value")?;
        let ceiling_hit = col_u32(&b, "ceiling_hit")?;
        let mip_m1 = col_str(&b, "mip_m1")?;
        let mip_m2 = col_str(&b, "mip_m2")?;
        let mip_phi = col_f64(&b, "mip_phi")?;
        let partitions_evaluated = col_u32(&b, "partitions_evaluated")?;
        let spectral_lambda_2 = col_f64(&b, "spectral_lambda_2")?;
        let reg_used = col_f64(&b, "reg_used")?;
        let var1_spectral_radius = col_f64(&b, "var1_spectral_radius")?;
        let var1_stationary = col_u32(&b, "var1_stationary")?;
        let exact = col_u32(&b, "exact")?;
        let channels = col_str(&b, "channels")?;
        let channel_stats = col_str(&b, "channel_stats")?;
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
            out.push(IitSnapshot {
                run_id: run_id[i].clone(),
                cycle: cycle[i],
                ts: ts[i].unwrap_or(0.0),
                status: status[i].clone(),
                source: source[i].clone(),
                n_vars: n_vars[i],
                n_samples: n_samples[i],
                sample_interval_ms: sample_interval_ms[i],
                tau: tau[i],
                method: method[i].clone(),
                phi_star: phi_star[i],
                phi_normalized: phi_normalized[i],
                mi_full: mi_full[i],
                ceiling_value: ceiling_value[i],
                ceiling_hit: ceiling_hit[i] != 0,
                mip_m1: mip_m1[i].clone(),
                mip_m2: mip_m2[i].clone(),
                mip_phi: mip_phi[i],
                partitions_evaluated: partitions_evaluated[i],
                spectral_lambda_2: spectral_lambda_2[i],
                reg_used: reg_used[i],
                var1_spectral_radius: var1_spectral_radius[i],
                var1_stationary: var1_stationary[i] != 0,
                exact: exact[i] != 0,
                channels: channels[i].clone(),
                channel_stats: channel_stats[i].clone(),
                duration_ms: duration_ms[i].unwrap_or(0.0),
                reason: reason[i].clone(),
            });
        }
    }
    Ok(out)
}

/// Resumo do lake IIT.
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
    let dir = root.join("parquet").join("iit_cycles");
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

    fn sample(cycle: u32) -> IitSnapshot {
        IitSnapshot {
            run_id: "run/iit".into(),
            cycle,
            ts: 1_767_000_000.0 + f64::from(cycle),
            status: "operational".into(),
            source: "/proc/stat deltas".into(),
            n_vars: 6,
            n_samples: 192,
            sample_interval_ms: 10,
            tau: 1,
            method: "brute_force".into(),
            phi_star: Some(0.021),
            phi_normalized: Some(0.31),
            mi_full: Some(0.068),
            ceiling_value: Some(0.068),
            ceiling_hit: false,
            mip_m1: "[0, 3]".into(),
            mip_m2: "[1, 2, 4, 5]".into(),
            mip_phi: Some(0.021),
            partitions_evaluated: 31,
            spectral_lambda_2: None,
            reg_used: Some(1e-8),
            var1_spectral_radius: Some(0.87),
            var1_stationary: true,
            exact: true,
            channels: "[\"cpu0\"]".into(),
            channel_stats: "[{\"mean\":0.2}]".into(),
            duration_ms: 12.5,
            reason: None,
        }
    }

    #[test]
    fn roundtrip_is_exact() {
        let dir = tempfile::tempdir().unwrap();
        let snap = sample(1);
        let path = write_cycle_partition(dir.path(), &snap).unwrap();
        assert_eq!(read_rows(&path).unwrap(), vec![snap]);
    }

    #[test]
    fn roundtrip_preserves_nulls() {
        let dir = tempfile::tempdir().unwrap();
        let mut snap = sample(2);
        snap.phi_star = None;
        snap.ceiling_value = None;
        snap.reason = Some("sem /proc/stat".into());
        let path = write_cycle_partition(dir.path(), &snap).unwrap();
        let rows = read_rows(&path).unwrap();
        assert_eq!(rows[0].phi_star, None);
        assert_eq!(rows[0].ceiling_value, None);
        assert_eq!(rows[0].reason.as_deref(), Some("sem /proc/stat"));
    }

    #[test]
    fn scan_counts_partitions() {
        let dir = tempfile::tempdir().unwrap();
        for c in 1..=3 {
            write_cycle_partition(dir.path(), &sample(c)).unwrap();
        }
        let s = scan(dir.path());
        assert_eq!(s.partitions, 3);
        assert_eq!(s.rows, 3);
    }
}
