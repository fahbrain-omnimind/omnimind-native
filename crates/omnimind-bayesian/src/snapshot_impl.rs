// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Implementação do snapshot bayesiano (par `CycleSnapshot`/schema + API
//! delegada para `omnimind_snapshot`), reexportada por `snapshot::shared`.
//!
//! O schema Parquet (tipos/nulos) é definido aqui; a escrita atômica, a leitura
//! de round-trip e a varredura do lake vêm de `omnimind_snapshot`.

use std::path::{Path, PathBuf};

use arrow::array::Array;
use arrow::datatypes::{DataType, Schema};
use arrow::record_batch::RecordBatch;

use omnimind_snapshot::lake_files::{col_f64 as rd_f64, col_str as rd_str, col_u32 as rd_u32};
use omnimind_snapshot::macros::{
    f64_arr, f64_field, opt_f64, opt_field, opt_str, opt_u32, str_arr, string_field, u32_arr,
    u32_field, SnapshotLocation, SnapshotRow,
};

/// Versão do schema dos snapshots bayesianos.
pub const SCHEMA_VERSION: &str = "omnimind-bayesian-cycle/v1";

/// Nome do lake (segmento de diretório Parquet).
pub const LAKE: &str = "bayesian_cycles";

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

impl SnapshotLocation for CycleSnapshot {
    fn run_id(&self) -> &str {
        &self.run_id
    }
    fn ts(&self) -> f64 {
        self.ts
    }
    fn cycle(&self) -> u32 {
        self.cycle
    }
}

impl SnapshotRow for CycleSnapshot {
    fn column_names() -> Vec<String> {
        vec![
            "run_id".into(),
            "cycle".into(),
            "ts".into(),
            "status".into(),
            "window_rows".into(),
            "channels_used".into(),
            "pca_k".into(),
            "pca_var_explained".into(),
            "elbo".into(),
            "neg_elbo".into(),
            "expected_recon_nll".into(),
            "likelihood_norm_const".into(),
            "kl_to_prior".into(),
            "log_evidence".into(),
            "phi_star_nats".into(),
            "oizumi_phi_nats".into(),
            "granger_pairs_ok".into(),
            "granger_max_log_ratio".into(),
            "granger_min_p".into(),
            "te_max_nats".into(),
            "risk_action".into(),
            "risk_action_name".into(),
            "risk_margin".into(),
            "embedding_var".into(),
            "estimates_json".into(),
            "duration_ms".into(),
            "reason".into(),
            "schema_version".into(),
        ]
    }

    fn columns(&self) -> Vec<std::sync::Arc<dyn Array>> {
        vec![
            str_arr(&self.run_id),
            u32_arr(self.cycle),
            f64_arr(self.ts),
            str_arr(&self.status),
            u32_arr(self.window_rows),
            u32_arr(self.channels_used),
            opt_u32(self.pca_k),
            opt_f64(self.pca_var_explained),
            opt_f64(self.elbo),
            opt_f64(self.neg_elbo),
            opt_f64(self.expected_recon_nll),
            opt_f64(self.likelihood_norm_const),
            opt_f64(self.kl_to_prior),
            opt_f64(self.log_evidence),
            opt_f64(self.phi_star_nats),
            opt_f64(self.oizumi_phi_nats),
            opt_u32(self.granger_pairs_ok),
            opt_f64(self.granger_max_log_ratio),
            opt_f64(self.granger_min_p),
            opt_f64(self.te_max_nats),
            opt_u32(self.risk_action),
            opt_str(self.risk_action_name.as_deref()),
            opt_f64(self.risk_margin),
            opt_f64(self.embedding_var),
            str_arr(&self.estimates_json),
            f64_arr(self.duration_ms),
            opt_str(self.reason.as_deref()),
            str_arr(SCHEMA_VERSION),
        ]
    }

    fn schema() -> std::sync::Arc<Schema> {
        std::sync::Arc::new(Schema::new(vec![
            string_field("run_id"),
            u32_field("cycle"),
            f64_field("ts"),
            string_field("status"),
            u32_field("window_rows"),
            u32_field("channels_used"),
            opt_field("pca_k", DataType::UInt32),
            opt_field("pca_var_explained", DataType::Float64),
            opt_field("elbo", DataType::Float64),
            opt_field("neg_elbo", DataType::Float64),
            opt_field("expected_recon_nll", DataType::Float64),
            opt_field("likelihood_norm_const", DataType::Float64),
            opt_field("kl_to_prior", DataType::Float64),
            opt_field("log_evidence", DataType::Float64),
            opt_field("phi_star_nats", DataType::Float64),
            opt_field("oizumi_phi_nats", DataType::Float64),
            opt_field("granger_pairs_ok", DataType::UInt32),
            opt_field("granger_max_log_ratio", DataType::Float64),
            opt_field("granger_min_p", DataType::Float64),
            opt_field("te_max_nats", DataType::Float64),
            opt_field("risk_action", DataType::UInt32),
            opt_field("risk_action_name", DataType::Utf8),
            opt_field("risk_margin", DataType::Float64),
            opt_field("embedding_var", DataType::Float64),
            string_field("estimates_json"),
            f64_field("duration_ms"),
            opt_field("reason", DataType::Utf8),
            string_field("schema_version"),
        ]))
    }

    fn from_batches(batches: &[RecordBatch]) -> Result<Vec<CycleSnapshot>, String> {
        let mut out = Vec::new();
        for b in batches {
            let run_id = rd_str(b, "run_id")?;
            let cycle = rd_u32(b, "cycle")?;
            let ts = rd_f64(b, "ts")?;
            let status = rd_str(b, "status")?;
            let window_rows = rd_u32(b, "window_rows")?;
            let channels_used = rd_u32(b, "channels_used")?;
            let pca_k = rd_u32(b, "pca_k")?;
            let pca_var_explained = rd_f64(b, "pca_var_explained")?;
            let elbo = rd_f64(b, "elbo")?;
            let neg_elbo = rd_f64(b, "neg_elbo")?;
            let expected_recon_nll = rd_f64(b, "expected_recon_nll")?;
            let likelihood_norm_const = rd_f64(b, "likelihood_norm_const")?;
            let kl_to_prior = rd_f64(b, "kl_to_prior")?;
            let log_evidence = rd_f64(b, "log_evidence")?;
            let phi_star_nats = rd_f64(b, "phi_star_nats")?;
            let oizumi_phi_nats = rd_f64(b, "oizumi_phi_nats")?;
            let granger_pairs_ok = rd_u32(b, "granger_pairs_ok")?;
            let granger_max_log_ratio = rd_f64(b, "granger_max_log_ratio")?;
            let granger_min_p = rd_f64(b, "granger_min_p")?;
            let te_max_nats = rd_f64(b, "te_max_nats")?;
            let risk_action = rd_u32(b, "risk_action")?;
            let risk_action_name = rd_str(b, "risk_action_name")?;
            let risk_margin = rd_f64(b, "risk_margin")?;
            let embedding_var = rd_f64(b, "embedding_var")?;
            let estimates_json = rd_str(b, "estimates_json")?;
            let duration_ms = rd_f64(b, "duration_ms")?;
            let reason = rd_str(b, "reason")?;
            for i in 0..b.num_rows() {
                out.push(CycleSnapshot {
                    run_id: run_id[i].clone().unwrap_or_default(),
                    cycle: cycle[i].unwrap_or(0),
                    ts: ts[i].unwrap_or(0.0),
                    status: status[i].clone().unwrap_or_default(),
                    window_rows: window_rows[i].unwrap_or(0),
                    channels_used: channels_used[i].unwrap_or(0),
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
}

/// Caminho determinístico da partição do ciclo.
pub fn partition_path(root: &Path, snap: &CycleSnapshot) -> PathBuf {
    omnimind_snapshot::cycle::partition_path(root, LAKE, &snap.run_id, snap.ts, snap.cycle)
}

/// Escreve a partição do ciclo de forma atômica.
pub fn write_cycle_partition(root: &Path, snap: &CycleSnapshot) -> Result<PathBuf, String> {
    omnimind_snapshot::write_cycle_parquet(root, LAKE, "omnimind-bayesian/1.0", snap)
}

/// Lê as linhas de uma partição (usado para verificar round-trip).
pub fn read_rows(path: &Path) -> Result<Vec<CycleSnapshot>, String> {
    omnimind_snapshot::read_rows(path)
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
    let summary = omnimind_snapshot::scan::<CycleSnapshot>(root, LAKE);
    LakeSummary {
        root: summary.root,
        partitions: summary.partitions,
        rows: summary.rows,
        last_file: summary.last_file,
    }
}
