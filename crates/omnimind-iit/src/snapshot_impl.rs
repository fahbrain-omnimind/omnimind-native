// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Implementação do snapshot IIT (par `IitSnapshot`/schema + API delegada para
//! `omnimind_snapshot`), reexportada por `snapshot::shared`.
//!
//! O schema Parquet (tipos/nulos) é definido aqui; a escrita atômica, a leitura
//! de round-trip e a varredura do lake vêm de `omnimind_snapshot`.

use std::path::{Path, PathBuf};

use arrow::array::Array;
use arrow::datatypes::{DataType, Schema};
use arrow::record_batch::RecordBatch;

use omnimind_snapshot::lake_files::{col_f64 as rd_f64, col_str as rd_str, col_u32 as rd_u32};
use omnimind_snapshot::macros::{
    f64_arr, f64_field, opt_f64, opt_field, opt_str, str_arr, string_field, u32_arr, u32_field,
    SnapshotLocation, SnapshotRow,
};

/// Versão do schema.
pub const SCHEMA_VERSION: &str = "omnimind-iit-cycle/v1";

/// Nome do lake (segmento de diretório Parquet).
pub const LAKE: &str = "iit_cycles";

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

impl SnapshotLocation for IitSnapshot {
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

impl SnapshotRow for IitSnapshot {
    fn column_names() -> Vec<String> {
        vec![
            "run_id".into(),
            "cycle".into(),
            "ts".into(),
            "status".into(),
            "source".into(),
            "n_vars".into(),
            "n_samples".into(),
            "sample_interval_ms".into(),
            "tau".into(),
            "method".into(),
            "phi_star".into(),
            "phi_normalized".into(),
            "mi_full".into(),
            "ceiling_value".into(),
            "ceiling_hit".into(),
            "mip_m1".into(),
            "mip_m2".into(),
            "mip_phi".into(),
            "partitions_evaluated".into(),
            "spectral_lambda_2".into(),
            "reg_used".into(),
            "var1_spectral_radius".into(),
            "var1_stationary".into(),
            "exact".into(),
            "channels".into(),
            "channel_stats".into(),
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
            str_arr(&self.source),
            u32_arr(self.n_vars),
            u32_arr(self.n_samples),
            u32_arr(self.sample_interval_ms),
            u32_arr(self.tau),
            str_arr(&self.method),
            opt_f64(self.phi_star),
            opt_f64(self.phi_normalized),
            opt_f64(self.mi_full),
            opt_f64(self.ceiling_value),
            u32_arr(u32::from(self.ceiling_hit)),
            str_arr(&self.mip_m1),
            str_arr(&self.mip_m2),
            opt_f64(self.mip_phi),
            u32_arr(self.partitions_evaluated),
            opt_f64(self.spectral_lambda_2),
            opt_f64(self.reg_used),
            opt_f64(self.var1_spectral_radius),
            u32_arr(u32::from(self.var1_stationary)),
            u32_arr(u32::from(self.exact)),
            str_arr(&self.channels),
            str_arr(&self.channel_stats),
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
            string_field("source"),
            u32_field("n_vars"),
            u32_field("n_samples"),
            u32_field("sample_interval_ms"),
            u32_field("tau"),
            string_field("method"),
            opt_field("phi_star", DataType::Float64),
            opt_field("phi_normalized", DataType::Float64),
            opt_field("mi_full", DataType::Float64),
            opt_field("ceiling_value", DataType::Float64),
            u32_field("ceiling_hit"),
            string_field("mip_m1"),
            string_field("mip_m2"),
            opt_field("mip_phi", DataType::Float64),
            u32_field("partitions_evaluated"),
            opt_field("spectral_lambda_2", DataType::Float64),
            opt_field("reg_used", DataType::Float64),
            opt_field("var1_spectral_radius", DataType::Float64),
            u32_field("var1_stationary"),
            u32_field("exact"),
            string_field("channels"),
            string_field("channel_stats"),
            f64_field("duration_ms"),
            opt_field("reason", DataType::Utf8),
            string_field("schema_version"),
        ]))
    }

    fn from_batches(batches: &[RecordBatch]) -> Result<Vec<IitSnapshot>, String> {
        let mut out = Vec::new();
        for b in batches {
            let run_id = rd_str(b, "run_id")?;
            let cycle = rd_u32(b, "cycle")?;
            let ts = rd_f64(b, "ts")?;
            let status = rd_str(b, "status")?;
            let source = rd_str(b, "source")?;
            let n_vars = rd_u32(b, "n_vars")?;
            let n_samples = rd_u32(b, "n_samples")?;
            let sample_interval_ms = rd_u32(b, "sample_interval_ms")?;
            let tau = rd_u32(b, "tau")?;
            let method = rd_str(b, "method")?;
            let phi_star = rd_f64(b, "phi_star")?;
            let phi_normalized = rd_f64(b, "phi_normalized")?;
            let mi_full = rd_f64(b, "mi_full")?;
            let ceiling_value = rd_f64(b, "ceiling_value")?;
            let ceiling_hit = rd_u32(b, "ceiling_hit")?;
            let mip_m1 = rd_str(b, "mip_m1")?;
            let mip_m2 = rd_str(b, "mip_m2")?;
            let mip_phi = rd_f64(b, "mip_phi")?;
            let partitions_evaluated = rd_u32(b, "partitions_evaluated")?;
            let spectral_lambda_2 = rd_f64(b, "spectral_lambda_2")?;
            let reg_used = rd_f64(b, "reg_used")?;
            let var1_spectral_radius = rd_f64(b, "var1_spectral_radius")?;
            let var1_stationary = rd_u32(b, "var1_stationary")?;
            let exact = rd_u32(b, "exact")?;
            let channels = rd_str(b, "channels")?;
            let channel_stats = rd_str(b, "channel_stats")?;
            let duration_ms = rd_f64(b, "duration_ms")?;
            let reason = rd_str(b, "reason")?;
            for i in 0..b.num_rows() {
                out.push(IitSnapshot {
                    run_id: run_id[i].clone().unwrap_or_default(),
                    cycle: cycle[i].unwrap_or(0),
                    ts: ts[i].unwrap_or(0.0),
                    status: status[i].clone().unwrap_or_default(),
                    source: source[i].clone().unwrap_or_default(),
                    n_vars: n_vars[i].unwrap_or(0),
                    n_samples: n_samples[i].unwrap_or(0),
                    sample_interval_ms: sample_interval_ms[i].unwrap_or(0),
                    tau: tau[i].unwrap_or(0),
                    method: method[i].clone().unwrap_or_default(),
                    phi_star: phi_star[i],
                    phi_normalized: phi_normalized[i],
                    mi_full: mi_full[i],
                    ceiling_value: ceiling_value[i],
                    ceiling_hit: ceiling_hit[i].unwrap_or(0) != 0,
                    mip_m1: mip_m1[i].clone().unwrap_or_default(),
                    mip_m2: mip_m2[i].clone().unwrap_or_default(),
                    mip_phi: mip_phi[i],
                    partitions_evaluated: partitions_evaluated[i].unwrap_or(0),
                    spectral_lambda_2: spectral_lambda_2[i],
                    reg_used: reg_used[i],
                    var1_spectral_radius: var1_spectral_radius[i],
                    var1_stationary: var1_stationary[i].unwrap_or(0) != 0,
                    exact: exact[i].unwrap_or(0) != 0,
                    channels: channels[i].clone().unwrap_or_default(),
                    channel_stats: channel_stats[i].clone().unwrap_or_default(),
                    duration_ms: duration_ms[i].unwrap_or(0.0),
                    reason: reason[i].clone(),
                });
            }
        }
        Ok(out)
    }
}

/// Caminho determinístico da partição.
pub fn partition_path(root: &Path, s: &IitSnapshot) -> PathBuf {
    omnimind_snapshot::cycle::partition_path(root, LAKE, &s.run_id, s.ts, s.cycle)
}

/// Escreve a partição de forma atômica.
pub fn write_cycle_partition(root: &Path, s: &IitSnapshot) -> Result<PathBuf, String> {
    omnimind_snapshot::write_cycle_parquet(root, LAKE, "omnimind-iit/1.0", s)
}

/// Lê as linhas de uma partição (round-trip).
pub fn read_rows(path: &Path) -> Result<Vec<IitSnapshot>, String> {
    omnimind_snapshot::read_rows(path)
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
    let summary = omnimind_snapshot::scan::<IitSnapshot>(root, LAKE);
    LakeSummary {
        root: summary.root,
        partitions: summary.partitions,
        rows: summary.rows,
        last_file: summary.last_file,
    }
}
