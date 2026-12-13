// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Implementação do snapshot de consciência (par `CycleSnapshot`/schema + API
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

/// Versão do schema dos snapshots de consciência.
pub const SCHEMA_VERSION: &str = "omnimind-consciousness-cycle/v1";

/// Nome do lake (segmento de diretório Parquet).
pub const LAKE: &str = "consciousness_cycles";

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
            "channels_seen".into(),
            "window_rows".into(),
            "phi_nats".into(),
            "phi_normalized".into(),
            "phi_envelope".into(),
            "phi_trit".into(),
            "phi_zscore".into(),
            "coherence_full".into(),
            "coherence_sovereign".into(),
            "federation_state".into(),
            "meaning_density".into(),
            "production_entropy".into(),
            "negative_synergy".into(),
            "realization_factor".into(),
            "complexity_mean".into(),
            "active_ratio_mean".into(),
            "calibration_ece".into(),
            "calibration_passed".into(),
            "potency_alpha".into(),
            "workspace_modules".into(),
            "modules_json".into(),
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
            u32_arr(self.channels_seen),
            u32_arr(self.window_rows),
            opt_f64(self.phi_nats),
            opt_f64(self.phi_normalized),
            str_arr(&self.phi_envelope),
            str_arr(&self.phi_trit),
            opt_f64(self.phi_zscore),
            opt_f64(self.coherence_full),
            opt_f64(self.coherence_sovereign),
            opt_str(self.federation_state.as_deref()),
            opt_f64(self.meaning_density),
            opt_f64(self.production_entropy),
            opt_f64(self.negative_synergy),
            opt_f64(self.realization_factor),
            opt_f64(self.complexity_mean),
            opt_f64(self.active_ratio_mean),
            opt_f64(self.calibration_ece),
            opt_u32(self.calibration_passed.map(u32::from)),
            opt_f64(self.potency_alpha),
            u32_arr(self.workspace_modules),
            str_arr(&self.modules_json),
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
            u32_field("channels_seen"),
            u32_field("window_rows"),
            opt_field("phi_nats", DataType::Float64),
            opt_field("phi_normalized", DataType::Float64),
            string_field("phi_envelope"),
            string_field("phi_trit"),
            opt_field("phi_zscore", DataType::Float64),
            opt_field("coherence_full", DataType::Float64),
            opt_field("coherence_sovereign", DataType::Float64),
            opt_field("federation_state", DataType::Utf8),
            opt_field("meaning_density", DataType::Float64),
            opt_field("production_entropy", DataType::Float64),
            opt_field("negative_synergy", DataType::Float64),
            opt_field("realization_factor", DataType::Float64),
            opt_field("complexity_mean", DataType::Float64),
            opt_field("active_ratio_mean", DataType::Float64),
            opt_field("calibration_ece", DataType::Float64),
            opt_field("calibration_passed", DataType::UInt32),
            opt_field("potency_alpha", DataType::Float64),
            u32_field("workspace_modules"),
            string_field("modules_json"),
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
            let channels_seen = rd_u32(b, "channels_seen")?;
            let window_rows = rd_u32(b, "window_rows")?;
            let phi_nats = rd_f64(b, "phi_nats")?;
            let phi_normalized = rd_f64(b, "phi_normalized")?;
            let phi_envelope = rd_str(b, "phi_envelope")?;
            let phi_trit = rd_str(b, "phi_trit")?;
            let phi_zscore = rd_f64(b, "phi_zscore")?;
            let coherence_full = rd_f64(b, "coherence_full")?;
            let coherence_sovereign = rd_f64(b, "coherence_sovereign")?;
            let federation_state = rd_str(b, "federation_state")?;
            let meaning_density = rd_f64(b, "meaning_density")?;
            let production_entropy = rd_f64(b, "production_entropy")?;
            let negative_synergy = rd_f64(b, "negative_synergy")?;
            let realization_factor = rd_f64(b, "realization_factor")?;
            let complexity_mean = rd_f64(b, "complexity_mean")?;
            let active_ratio_mean = rd_f64(b, "active_ratio_mean")?;
            let calibration_ece = rd_f64(b, "calibration_ece")?;
            let calibration_passed = rd_u32(b, "calibration_passed")?;
            let potency_alpha = rd_f64(b, "potency_alpha")?;
            let workspace_modules = rd_u32(b, "workspace_modules")?;
            let modules_json = rd_str(b, "modules_json")?;
            let duration_ms = rd_f64(b, "duration_ms")?;
            let reason = rd_str(b, "reason")?;
            for i in 0..b.num_rows() {
                out.push(CycleSnapshot {
                    run_id: run_id[i].clone().unwrap_or_default(),
                    cycle: cycle[i].unwrap_or(0),
                    ts: ts[i].unwrap_or(0.0),
                    status: status[i].clone().unwrap_or_default(),
                    channels_seen: channels_seen[i].unwrap_or(0),
                    window_rows: window_rows[i].unwrap_or(0),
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
                    workspace_modules: workspace_modules[i].unwrap_or(0),
                    modules_json: modules_json[i].clone().unwrap_or_default(),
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
    omnimind_snapshot::write_cycle_parquet(root, LAKE, "omnimind-consciousness/1.0", snap)
}

/// Lê as linhas de uma partição (usado para verificar round-trip).
pub fn read_rows(path: &Path) -> Result<Vec<CycleSnapshot>, String> {
    omnimind_snapshot::read_rows(path)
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
    let summary = omnimind_snapshot::scan::<CycleSnapshot>(root, LAKE);
    LakeSummary {
        root: summary.root,
        partitions: summary.partitions,
        rows: summary.rows,
        last_file: summary.last_file,
    }
}
