// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Snapshot Parquet do serviço bayesiano: **uma partição por ciclo**.
//!
//! Layout `parquet/bayesian_cycles/dt=YYYY-MM-DD/run=<run>/part-<cycle>.parquet`,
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

/// Versão do schema dos snapshots bayesianos.
pub const SCHEMA_VERSION: &str = "omnimind-bayesian-cycle/v1";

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
    /// Linhas completas da janela.
    pub window_rows: u32,
    /// Canais usados na série.
    pub channels_used: u32,
    /// Componentes principais retidos.
    pub pca_k: Option<u32>,
    /// Variância explicada pelos componentes retidos (`[0,1]`).
    pub pca_var_explained: Option<f64>,
    /// ELBO exato do modelo linear-gaussiano.
    pub elbo: Option<f64>,
    /// `-ELBO`.
    pub neg_elbo: Option<f64>,
    /// Termo de reconstrução esperado.
    pub expected_recon_nll: Option<f64>,
    /// Constante de normalização gaussiana.
    pub likelihood_norm_const: Option<f64>,
    /// KL até a prior.
    pub kl_to_prior: Option<f64>,
    /// Evidência exata de Laplace `log p(x)`.
    pub log_evidence: Option<f64>,
    /// Φ* gaussiano (multi-informação) em nats.
    pub phi_star_nats: Option<f64>,
    /// Φ* de Oizumi (VAR(1) + MIP) em nats.
    pub oizumi_phi_nats: Option<f64>,
    /// Pares de Granger calculados.
    pub granger_pairs_ok: Option<u32>,
    /// Maior `log_ratio` de Granger entre os pares.
    pub granger_max_log_ratio: Option<f64>,
    /// Menor p-valor de Granger entre os pares.
    pub granger_min_p: Option<f64>,
    /// Maior TE gaussiana (nats) entre os pares.
    pub te_max_nats: Option<f64>,
    /// Ação escolhida pelo risco bayesiano.
    pub risk_action: Option<u32>,
    /// Nome da ação escolhida.
    pub risk_action_name: Option<String>,
    /// Margem entre a melhor e a segunda ação.
    pub risk_margin: Option<f64>,
    /// Variância da embedding normalizada.
    pub embedding_var: Option<f64>,
    /// Estimativas completas em JSON.
    pub estimates_json: String,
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
        Field::new("window_rows", DataType::UInt32, false),
        Field::new("channels_used", DataType::UInt32, false),
        Field::new("pca_k", DataType::UInt32, true),
        Field::new("pca_var_explained", DataType::Float64, true),
        Field::new("elbo", DataType::Float64, true),
        Field::new("neg_elbo", DataType::Float64, true),
        Field::new("expected_recon_nll", DataType::Float64, true),
        Field::new("likelihood_norm_const", DataType::Float64, true),
        Field::new("kl_to_prior", DataType::Float64, true),
        Field::new("log_evidence", DataType::Float64, true),
        Field::new("phi_star_nats", DataType::Float64, true),
        Field::new("oizumi_phi_nats", DataType::Float64, true),
        Field::new("granger_pairs_ok", DataType::UInt32, true),
        Field::new("granger_max_log_ratio", DataType::Float64, true),
        Field::new("granger_min_p", DataType::Float64, true),
        Field::new("te_max_nats", DataType::Float64, true),
        Field::new("risk_action", DataType::UInt32, true),
        Field::new("risk_action_name", DataType::Utf8, true),
        Field::new("risk_margin", DataType::Float64, true),
        Field::new("embedding_var", DataType::Float64, true),
        Field::new("estimates_json", DataType::Utf8, false),
        Field::new("duration_ms", DataType::Float64, false),
        Field::new("reason", DataType::Utf8, true),
        Field::new("schema_version", DataType::Utf8, false),
    ]))
}

fn opt_f64(v: Option<f64>) -> Arc<dyn Array> {
    Arc::new(Float64Array::from(vec![v]))
}

fn opt_u32(v: Option<u32>) -> Arc<dyn Array> {
    Arc::new(UInt32Array::from(vec![v]))
}

fn opt_str(v: Option<&str>) -> Arc<dyn Array> {
    Arc::new(StringArray::from(vec![v]))
}

fn batch(snap: &CycleSnapshot) -> Result<RecordBatch, parquet::errors::ParquetError> {
    let schema = schema();
    let cols: Vec<Arc<dyn Array>> = vec![
        Arc::new(StringArray::from(vec![snap.run_id.as_str()])),
        Arc::new(UInt32Array::from(vec![snap.cycle])),
        Arc::new(Float64Array::from(vec![snap.ts])),
        Arc::new(StringArray::from(vec![snap.status.as_str()])),
        Arc::new(UInt32Array::from(vec![snap.window_rows])),
        Arc::new(UInt32Array::from(vec![snap.channels_used])),
        opt_u32(snap.pca_k),
        opt_f64(snap.pca_var_explained),
        opt_f64(snap.elbo),
        opt_f64(snap.neg_elbo),
        opt_f64(snap.expected_recon_nll),
        opt_f64(snap.likelihood_norm_const),
        opt_f64(snap.kl_to_prior),
        opt_f64(snap.log_evidence),
        opt_f64(snap.phi_star_nats),
        opt_f64(snap.oizumi_phi_nats),
        opt_u32(snap.granger_pairs_ok),
        opt_f64(snap.granger_max_log_ratio),
        opt_f64(snap.granger_min_p),
        opt_f64(snap.te_max_nats),
        opt_u32(snap.risk_action),
        opt_str(snap.risk_action_name.as_deref()),
        opt_f64(snap.risk_margin),
        opt_f64(snap.embedding_var),
        Arc::new(StringArray::from(vec![snap.estimates_json.as_str()])),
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
        .join("bayesian_cycles")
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
            .set_created_by("omnimind-bayesian/1.0".to_string())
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
    Ok((0..arr.len())
        .map(|i| if arr.is_null(i) { 0 } else { arr.value(i) })
        .collect())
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
        let window_rows = col_u32(&b, "window_rows")?;
        let channels_used = col_u32(&b, "channels_used")?;
        let pca_k = col_opt_u32(&b, "pca_k")?;
        let pca_var_explained = col_f64(&b, "pca_var_explained")?;
        let elbo = col_f64(&b, "elbo")?;
        let neg_elbo = col_f64(&b, "neg_elbo")?;
        let expected_recon_nll = col_f64(&b, "expected_recon_nll")?;
        let likelihood_norm_const = col_f64(&b, "likelihood_norm_const")?;
        let kl_to_prior = col_f64(&b, "kl_to_prior")?;
        let log_evidence = col_f64(&b, "log_evidence")?;
        let phi_star_nats = col_f64(&b, "phi_star_nats")?;
        let oizumi_phi_nats = col_f64(&b, "oizumi_phi_nats")?;
        let granger_pairs_ok = col_opt_u32(&b, "granger_pairs_ok")?;
        let granger_max_log_ratio = col_f64(&b, "granger_max_log_ratio")?;
        let granger_min_p = col_f64(&b, "granger_min_p")?;
        let te_max_nats = col_f64(&b, "te_max_nats")?;
        let risk_action = col_opt_u32(&b, "risk_action")?;
        let risk_action_name = col_opt_str(&b, "risk_action_name")?;
        let risk_margin = col_f64(&b, "risk_margin")?;
        let embedding_var = col_f64(&b, "embedding_var")?;
        let estimates_json = col_opt_str(&b, "estimates_json")?;
        let duration_ms = col_f64(&b, "duration_ms")?;
        let reason = col_opt_str(&b, "reason")?;
        for i in 0..b.num_rows() {
            out.push(CycleSnapshot {
                run_id: run_id[i].clone().unwrap_or_default(),
                cycle: cycle[i],
                ts: ts[i].unwrap_or(0.0),
                status: status[i].clone().unwrap_or_default(),
                window_rows: window_rows[i],
                channels_used: channels_used[i],
                pca_k: pca_k[i],
                pca_var_explained: pca_var_explained[i],
                elbo: elbo[i],
                neg_elbo: neg_elbo[i],
                expected_recon_nll: expected_recon_nll[i],
                likelihood_norm_const: likelihood_norm_const[i],
                kl_to_prior: kl_to_prior[i],
                log_evidence: log_evidence[i],
                phi_star_nats: phi_star_nats[i],
                oizumi_phi_nats: oizumi_phi_nats[i],
                granger_pairs_ok: granger_pairs_ok[i],
                granger_max_log_ratio: granger_max_log_ratio[i],
                granger_min_p: granger_min_p[i],
                te_max_nats: te_max_nats[i],
                risk_action: risk_action[i],
                risk_action_name: risk_action_name[i].clone(),
                risk_margin: risk_margin[i],
                embedding_var: embedding_var[i],
                estimates_json: estimates_json[i].clone().unwrap_or_default(),
                duration_ms: duration_ms[i].unwrap_or(0.0),
                reason: reason[i].clone(),
            });
        }
    }
    Ok(out)
}

/// Resumo do lake bayesiano.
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
    let dir = root.join("parquet").join("bayesian_cycles");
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
            window_rows: 32,
            channels_used: 8,
            pca_k: Some(3),
            pca_var_explained: Some(0.91),
            elbo: Some(-12.5),
            neg_elbo: Some(12.5),
            expected_recon_nll: Some(8.0),
            likelihood_norm_const: Some(3.5),
            kl_to_prior: Some(1.0),
            log_evidence: Some(-11.0),
            phi_star_nats: Some(0.7),
            oizumi_phi_nats: Some(0.6),
            granger_pairs_ok: Some(4),
            granger_max_log_ratio: Some(1.2),
            granger_min_p: Some(0.01),
            te_max_nats: Some(0.3),
            risk_action: Some(1),
            risk_action_name: Some("reduzir_amostragem".into()),
            risk_margin: Some(0.2),
            embedding_var: Some(0.25),
            estimates_json: "{\"elbo\":-12.5}".into(),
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

        let mut sparse = sample(2);
        sparse.elbo = None;
        sparse.log_evidence = None;
        sparse.risk_action = None;
        sparse.risk_action_name = None;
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
