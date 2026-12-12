// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Snapshot Parquet do serviço de consciência: **uma partição por ciclo**.
//!
//! Layout `parquet/consciousness_cycles/dt=YYYY-MM-DD/run=<run>/part-<cycle>.parquet`,
//! escrita atômica (`.tmp` + rename) e leitura de volta no mesmo ciclo para
//! verificar round-trip. Parquet é o caminho nativo de troca; não há Qdrant.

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

/// Versão do schema dos snapshots de consciência.
pub const SCHEMA_VERSION: &str = "omnimind-consciousness-cycle/v1";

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
    /// Canais medidos no ciclo.
    pub channels_seen: u32,
    /// Linhas completas da janela usada no cálculo.
    pub window_rows: u32,
    /// Φ (multi-informação gaussiana) em nats.
    pub phi_nats: Option<f64>,
    /// Φ normalizado em `[0,1]` (`normalize_phi_unit_aware("nats", 15)`).
    pub phi_normalized: Option<f64>,
    /// Estado do envelope (`measured|stale|absent`).
    pub phi_envelope: String,
    /// Trit do envelope (`POS|TRMU|NEG`).
    pub phi_trit: String,
    /// Z-score de Φ contra o histórico local.
    pub phi_zscore: Option<f64>,
    /// Coerência poliônica completa.
    pub coherence_full: Option<f64>,
    /// Coerência da banda soberana.
    pub coherence_sovereign: Option<f64>,
    /// Estado da federação.
    pub federation_state: Option<String>,
    /// Densidade de significado.
    pub meaning_density: Option<f64>,
    /// Entropia de produção.
    pub production_entropy: Option<f64>,
    /// Sinergia negativa.
    pub negative_synergy: Option<f64>,
    /// Fator de realização.
    pub realization_factor: Option<f64>,
    /// Entropia de Shannon média dos módulos (bits).
    pub complexity_mean: Option<f64>,
    /// Fração média de dimensões ativas.
    pub active_ratio_mean: Option<f64>,
    /// ECE da calibração (None enquanto não há amostras suficientes).
    pub calibration_ece: Option<f64>,
    /// Gate de calibração aprovado.
    pub calibration_passed: Option<bool>,
    /// Alfa do PotencyBoot (None em aquecimento).
    pub potency_alpha: Option<f64>,
    /// Módulos no workspace.
    pub workspace_modules: u32,
    /// Embeddings e complexidade por módulo (JSON).
    pub modules_json: String,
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
        Field::new("window_rows", DataType::UInt32, false),
        Field::new("phi_nats", DataType::Float64, true),
        Field::new("phi_normalized", DataType::Float64, true),
        Field::new("phi_envelope", DataType::Utf8, false),
        Field::new("phi_trit", DataType::Utf8, false),
        Field::new("phi_zscore", DataType::Float64, true),
        Field::new("coherence_full", DataType::Float64, true),
        Field::new("coherence_sovereign", DataType::Float64, true),
        Field::new("federation_state", DataType::Utf8, true),
        Field::new("meaning_density", DataType::Float64, true),
        Field::new("production_entropy", DataType::Float64, true),
        Field::new("negative_synergy", DataType::Float64, true),
        Field::new("realization_factor", DataType::Float64, true),
        Field::new("complexity_mean", DataType::Float64, true),
        Field::new("active_ratio_mean", DataType::Float64, true),
        Field::new("calibration_ece", DataType::Float64, true),
        Field::new("calibration_passed", DataType::UInt32, true),
        Field::new("potency_alpha", DataType::Float64, true),
        Field::new("workspace_modules", DataType::UInt32, false),
        Field::new("modules_json", DataType::Utf8, false),
        Field::new("duration_ms", DataType::Float64, false),
        Field::new("reason", DataType::Utf8, true),
        Field::new("schema_version", DataType::Utf8, false),
    ]))
}

fn opt_f64(v: Option<f64>) -> Arc<dyn Array> {
    Arc::new(Float64Array::from(vec![v]))
}

fn opt_str(v: Option<&str>) -> Arc<dyn Array> {
    Arc::new(StringArray::from(vec![v]))
}

fn opt_bool(v: Option<bool>) -> Arc<dyn Array> {
    Arc::new(UInt32Array::from(vec![v.map(u32::from)]))
}

fn batch(snap: &CycleSnapshot) -> Result<RecordBatch, parquet::errors::ParquetError> {
    let schema = schema();
    let cols: Vec<Arc<dyn Array>> = vec![
        Arc::new(StringArray::from(vec![snap.run_id.as_str()])),
        Arc::new(UInt32Array::from(vec![snap.cycle])),
        Arc::new(Float64Array::from(vec![snap.ts])),
        Arc::new(StringArray::from(vec![snap.status.as_str()])),
        Arc::new(UInt32Array::from(vec![snap.channels_seen])),
        Arc::new(UInt32Array::from(vec![snap.window_rows])),
        opt_f64(snap.phi_nats),
        opt_f64(snap.phi_normalized),
        Arc::new(StringArray::from(vec![snap.phi_envelope.as_str()])),
        Arc::new(StringArray::from(vec![snap.phi_trit.as_str()])),
        opt_f64(snap.phi_zscore),
        opt_f64(snap.coherence_full),
        opt_f64(snap.coherence_sovereign),
        opt_str(snap.federation_state.as_deref()),
        opt_f64(snap.meaning_density),
        opt_f64(snap.production_entropy),
        opt_f64(snap.negative_synergy),
        opt_f64(snap.realization_factor),
        opt_f64(snap.complexity_mean),
        opt_f64(snap.active_ratio_mean),
        opt_f64(snap.calibration_ece),
        opt_bool(snap.calibration_passed),
        opt_f64(snap.potency_alpha),
        Arc::new(UInt32Array::from(vec![snap.workspace_modules])),
        Arc::new(StringArray::from(vec![snap.modules_json.as_str()])),
        Arc::new(Float64Array::from(vec![snap.duration_ms])),
        opt_str(snap.reason.as_deref()),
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
        .join("consciousness_cycles")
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
            .set_created_by("omnimind-consciousness/1.0".to_string())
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
    let idx = b.schema().index_of(name).map_err(|_| format!("coluna {name}"))?;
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
    let idx = b.schema().index_of(name).map_err(|_| format!("coluna {name}"))?;
    let arr = b
        .column(idx)
        .as_any()
        .downcast_ref::<UInt32Array>()
        .ok_or_else(|| format!("{name} não é UInt32"))?;
    Ok((0..arr.len()).map(|i| arr.value(i)).collect())
}

fn col_opt_u32(b: &RecordBatch, name: &str) -> Result<Vec<Option<u32>>, String> {
    let idx = b.schema().index_of(name).map_err(|_| format!("coluna {name}"))?;
    let arr = b
        .column(idx)
        .as_any()
        .downcast_ref::<UInt32Array>()
        .ok_or_else(|| format!("{name} não é UInt32"))?;
    Ok((0..arr.len())
        .map(|i| if arr.is_null(i) { None } else { Some(arr.value(i)) })
        .collect())
}

fn col_opt_str(b: &RecordBatch, name: &str) -> Result<Vec<Option<String>>, String> {
    let idx = b.schema().index_of(name).map_err(|_| format!("coluna {name}"))?;
    let arr = b
        .column(idx)
        .as_any()
        .downcast_ref::<StringArray>()
        .ok_or_else(|| format!("{name} não é Utf8"))?;
    Ok((0..arr.len())
        .map(|i| if arr.is_null(i) { None } else { Some(arr.value(i).to_string()) })
        .collect())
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
        let run_id = col_opt_str(&b, "run_id")?;
        let cycle = col_u32(&b, "cycle")?;
        let ts = col_f64(&b, "ts")?;
        let status = col_opt_str(&b, "status")?;
        let channels_seen = col_u32(&b, "channels_seen")?;
        let window_rows = col_u32(&b, "window_rows")?;
        let phi_nats = col_f64(&b, "phi_nats")?;
        let phi_normalized = col_f64(&b, "phi_normalized")?;
        let phi_envelope = col_opt_str(&b, "phi_envelope")?;
        let phi_trit = col_opt_str(&b, "phi_trit")?;
        let phi_zscore = col_f64(&b, "phi_zscore")?;
        let coherence_full = col_f64(&b, "coherence_full")?;
        let coherence_sovereign = col_f64(&b, "coherence_sovereign")?;
        let federation_state = col_opt_str(&b, "federation_state")?;
        let meaning_density = col_f64(&b, "meaning_density")?;
        let production_entropy = col_f64(&b, "production_entropy")?;
        let negative_synergy = col_f64(&b, "negative_synergy")?;
        let realization_factor = col_f64(&b, "realization_factor")?;
        let complexity_mean = col_f64(&b, "complexity_mean")?;
        let active_ratio_mean = col_f64(&b, "active_ratio_mean")?;
        let calibration_ece = col_f64(&b, "calibration_ece")?;
        let calibration_passed = col_opt_u32(&b, "calibration_passed")?;
        let potency_alpha = col_f64(&b, "potency_alpha")?;
        let workspace_modules = col_u32(&b, "workspace_modules")?;
        let modules_json = col_opt_str(&b, "modules_json")?;
        let duration_ms = col_f64(&b, "duration_ms")?;
        let reason = col_opt_str(&b, "reason")?;
        for i in 0..b.num_rows() {
            out.push(CycleSnapshot {
                run_id: run_id[i].clone().unwrap_or_default(),
                cycle: cycle[i],
                ts: ts[i].unwrap_or(0.0),
                status: status[i].clone().unwrap_or_default(),
                channels_seen: channels_seen[i],
                window_rows: window_rows[i],
                phi_nats: phi_nats[i],
                phi_normalized: phi_normalized[i],
                phi_envelope: phi_envelope[i].clone().unwrap_or_default(),
                phi_trit: phi_trit[i].clone().unwrap_or_default(),
                phi_zscore: phi_zscore[i],
                coherence_full: coherence_full[i],
                coherence_sovereign: coherence_sovereign[i],
                federation_state: federation_state[i].clone(),
                meaning_density: meaning_density[i],
                production_entropy: production_entropy[i],
                negative_synergy: negative_synergy[i],
                realization_factor: realization_factor[i],
                complexity_mean: complexity_mean[i],
                active_ratio_mean: active_ratio_mean[i],
                calibration_ece: calibration_ece[i],
                calibration_passed: calibration_passed[i].map(|v| v != 0),
                potency_alpha: potency_alpha[i],
                workspace_modules: workspace_modules[i],
                modules_json: modules_json[i].clone().unwrap_or_default(),
                duration_ms: duration_ms[i].unwrap_or(0.0),
                reason: reason[i].clone(),
            });
        }
    }
    Ok(out)
}

/// Resumo do lake de consciência.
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
    let dir = root.join("parquet").join("consciousness_cycles");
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
            channels_seen: 12,
            window_rows: 24,
            phi_nats: Some(0.42),
            phi_normalized: Some(0.028),
            phi_envelope: "measured".into(),
            phi_trit: "POS".into(),
            phi_zscore: Some(0.7),
            coherence_full: Some(0.81),
            coherence_sovereign: Some(0.77),
            federation_state: Some("federated_multiplicity_operational".into()),
            meaning_density: Some(0.44),
            production_entropy: Some(0.91),
            negative_synergy: Some(0.05),
            realization_factor: Some(0.63),
            complexity_mean: Some(3.1),
            active_ratio_mean: Some(0.8),
            calibration_ece: Some(0.12),
            calibration_passed: Some(true),
            potency_alpha: Some(0.15),
            workspace_modules: 12,
            modules_json: "[{\"module\":\"cpu_busy\"}]".into(),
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

        // Nulos preservados.
        let mut sparse = sample(2);
        sparse.phi_nats = None;
        sparse.calibration_ece = None;
        sparse.calibration_passed = None;
        sparse.reason = Some("janela insuficiente".into());
        let path2 = write_cycle_partition(dir.path(), &sparse).unwrap();
        assert_eq!(read_rows(&path2).unwrap()[0], sparse);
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
