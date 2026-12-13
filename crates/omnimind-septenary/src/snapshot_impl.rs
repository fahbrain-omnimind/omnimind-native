// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Implementação do snapshot septenário (par `CycleSnapshot`/schema + API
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
    f64_arr, f64_field, opt_field, opt_str, str_arr, string_field, u32_arr, u32_field,
    SnapshotLocation, SnapshotRow,
};

/// Versão do schema dos snapshots septenários.
pub const SCHEMA_VERSION: &str = "omnimind-septenary-cycle/v1";

/// Nome do lake (segmento de diretório Parquet).
pub const LAKE: &str = "septenary_cycles";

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
            "input_signal".into(),
            "action".into(),
            "cycle_type".into(),
            "rsi_0".into(),
            "rsi_1".into(),
            "rsi_2".into(),
            "thermo_0".into(),
            "thermo_1".into(),
            "thermo_2".into(),
            "thermo_3".into(),
            "rsi_entropy_bits".into(),
            "thermo_entropy_bits".into(),
            "born_max".into(),
            "shadow".into(),
            "membrane_norm".into(),
            "ternary_membrane_norm".into(),
            "batch_actions".into(),
            "invariants_ok".into(),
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
            f64_arr(self.input_signal),
            str_arr(&self.action),
            str_arr(&self.cycle_type),
            f64_arr(self.rsi_0),
            f64_arr(self.rsi_1),
            f64_arr(self.rsi_2),
            f64_arr(self.thermo_0),
            f64_arr(self.thermo_1),
            f64_arr(self.thermo_2),
            f64_arr(self.thermo_3),
            f64_arr(self.rsi_entropy_bits),
            f64_arr(self.thermo_entropy_bits),
            f64_arr(self.born_max),
            str_arr(&self.shadow),
            f64_arr(self.membrane_norm),
            f64_arr(self.ternary_membrane_norm),
            str_arr(&self.batch_actions),
            u32_arr(u32::from(self.invariants_ok)),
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
            f64_field("input_signal"),
            string_field("action"),
            string_field("cycle_type"),
            f64_field("rsi_0"),
            f64_field("rsi_1"),
            f64_field("rsi_2"),
            f64_field("thermo_0"),
            f64_field("thermo_1"),
            f64_field("thermo_2"),
            f64_field("thermo_3"),
            f64_field("rsi_entropy_bits"),
            f64_field("thermo_entropy_bits"),
            f64_field("born_max"),
            string_field("shadow"),
            f64_field("membrane_norm"),
            f64_field("ternary_membrane_norm"),
            string_field("batch_actions"),
            u32_field("invariants_ok"),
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
            let input_signal = rd_f64(b, "input_signal")?;
            let action = rd_str(b, "action")?;
            let cycle_type = rd_str(b, "cycle_type")?;
            let rsi_0 = rd_f64(b, "rsi_0")?;
            let rsi_1 = rd_f64(b, "rsi_1")?;
            let rsi_2 = rd_f64(b, "rsi_2")?;
            let thermo_0 = rd_f64(b, "thermo_0")?;
            let thermo_1 = rd_f64(b, "thermo_1")?;
            let thermo_2 = rd_f64(b, "thermo_2")?;
            let thermo_3 = rd_f64(b, "thermo_3")?;
            let rsi_entropy_bits = rd_f64(b, "rsi_entropy_bits")?;
            let thermo_entropy_bits = rd_f64(b, "thermo_entropy_bits")?;
            let born_max = rd_f64(b, "born_max")?;
            let shadow = rd_str(b, "shadow")?;
            let membrane_norm = rd_f64(b, "membrane_norm")?;
            let ternary_membrane_norm = rd_f64(b, "ternary_membrane_norm")?;
            let batch_actions = rd_str(b, "batch_actions")?;
            let invariants_ok = rd_u32(b, "invariants_ok")?;
            let duration_ms = rd_f64(b, "duration_ms")?;
            let reason = rd_str(b, "reason")?;
            for i in 0..b.num_rows() {
                out.push(CycleSnapshot {
                    run_id: run_id[i].clone().unwrap_or_default(),
                    cycle: cycle[i].unwrap_or(0),
                    ts: ts[i].unwrap_or(0.0),
                    status: status[i].clone().unwrap_or_default(),
                    input_signal: input_signal[i].unwrap_or(0.0),
                    action: action[i].clone().unwrap_or_default(),
                    cycle_type: cycle_type[i].clone().unwrap_or_default(),
                    rsi_0: rsi_0[i].unwrap_or(0.0),
                    rsi_1: rsi_1[i].unwrap_or(0.0),
                    rsi_2: rsi_2[i].unwrap_or(0.0),
                    thermo_0: thermo_0[i].unwrap_or(0.0),
                    thermo_1: thermo_1[i].unwrap_or(0.0),
                    thermo_2: thermo_2[i].unwrap_or(0.0),
                    thermo_3: thermo_3[i].unwrap_or(0.0),
                    rsi_entropy_bits: rsi_entropy_bits[i].unwrap_or(0.0),
                    thermo_entropy_bits: thermo_entropy_bits[i].unwrap_or(0.0),
                    born_max: born_max[i].unwrap_or(0.0),
                    shadow: shadow[i].clone().unwrap_or_default(),
                    membrane_norm: membrane_norm[i].unwrap_or(0.0),
                    ternary_membrane_norm: ternary_membrane_norm[i].unwrap_or(0.0),
                    batch_actions: batch_actions[i].clone().unwrap_or_default(),
                    invariants_ok: invariants_ok[i].unwrap_or(0) != 0,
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
    omnimind_snapshot::write_cycle_parquet(root, LAKE, "omnimind-septenary/1.0", snap)
}

/// Lê as linhas de uma partição (verificação de round-trip).
pub fn read_rows(path: &Path) -> Result<Vec<CycleSnapshot>, String> {
    omnimind_snapshot::read_rows(path)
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
    let summary = omnimind_snapshot::scan::<CycleSnapshot>(root, LAKE);
    LakeSummary {
        root: summary.root,
        partitions: summary.partitions,
        rows: summary.rows,
        last_file: summary.last_file,
    }
}
