// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Implementação do snapshot afetivo (par `CycleSnapshot`/schema + API
//! delegada para `omnimind_snapshot`), reexportada por `snapshot::shared`.
//!
//! O schema Parquet (tipos/nulos) é definido aqui; a escrita atômica, a leitura
//! de round-trip e a varredura do lake vêm de `omnimind_snapshot`.

use std::path::{Path, PathBuf};

use arrow::array::Array;
use arrow::datatypes::{DataType, Schema};
use arrow::record_batch::RecordBatch;

use omnimind_snapshot::lake_files::{
    col_f64 as rd_f64, col_i64 as rd_i64, col_str as rd_str, col_u32 as rd_u32,
};
use omnimind_snapshot::macros::{
    f64_arr, f64_field, i64_arr, i64_field, opt_field, opt_str, str_arr, string_field, u32_arr,
    u32_field, SnapshotLocation, SnapshotRow,
};

/// Versão do schema dos snapshots afetivos.
pub const SCHEMA_VERSION: &str = "omnimind-affect-cycle/v1";

/// Nome do lake (segmento de diretório Parquet).
pub const LAKE: &str = "affect_cycles";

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
    /// Trits solerianas como string.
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
            "basal_neg".into(),
            "basal_zero".into(),
            "basal_pos".into(),
            "soler_neg".into(),
            "soler_zero".into(),
            "soler_pos".into(),
            "panksepp_syndrome".into(),
            "faulty_systems".into(),
            "frame28_norm".into(),
            "frame28_entropy".into(),
            "membrane_norm".into(),
            "roundtrip_fidelity".into(),
            "kleene_ok".into(),
            "tryte_sum".into(),
            "basal_trits".into(),
            "soler_trits".into(),
            "header_trits".into(),
            "frame28_json".into(),
            "panksepp_json".into(),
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
            u32_arr(self.basal_neg),
            u32_arr(self.basal_zero),
            u32_arr(self.basal_pos),
            u32_arr(self.soler_neg),
            u32_arr(self.soler_zero),
            u32_arr(self.soler_pos),
            u32_arr(self.panksepp_syndrome),
            u32_arr(self.faulty_systems),
            f64_arr(self.frame28_norm),
            f64_arr(self.frame28_entropy),
            f64_arr(self.membrane_norm),
            f64_arr(self.roundtrip_fidelity),
            u32_arr(u32::from(self.kleene_ok)),
            i64_arr(self.tryte_sum),
            str_arr(&self.basal_trits),
            str_arr(&self.soler_trits),
            str_arr(&self.header_trits),
            str_arr(&self.frame28_json),
            str_arr(&self.panksepp_json),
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
            u32_field("basal_neg"),
            u32_field("basal_zero"),
            u32_field("basal_pos"),
            u32_field("soler_neg"),
            u32_field("soler_zero"),
            u32_field("soler_pos"),
            u32_field("panksepp_syndrome"),
            u32_field("faulty_systems"),
            f64_field("frame28_norm"),
            f64_field("frame28_entropy"),
            f64_field("membrane_norm"),
            f64_field("roundtrip_fidelity"),
            u32_field("kleene_ok"),
            i64_field("tryte_sum"),
            string_field("basal_trits"),
            string_field("soler_trits"),
            string_field("header_trits"),
            string_field("frame28_json"),
            string_field("panksepp_json"),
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
            let basal_neg = rd_u32(b, "basal_neg")?;
            let basal_zero = rd_u32(b, "basal_zero")?;
            let basal_pos = rd_u32(b, "basal_pos")?;
            let soler_neg = rd_u32(b, "soler_neg")?;
            let soler_zero = rd_u32(b, "soler_zero")?;
            let soler_pos = rd_u32(b, "soler_pos")?;
            let panksepp_syndrome = rd_u32(b, "panksepp_syndrome")?;
            let faulty_systems = rd_u32(b, "faulty_systems")?;
            let frame28_norm = rd_f64(b, "frame28_norm")?;
            let frame28_entropy = rd_f64(b, "frame28_entropy")?;
            let membrane_norm = rd_f64(b, "membrane_norm")?;
            let roundtrip_fidelity = rd_f64(b, "roundtrip_fidelity")?;
            let kleene_ok = rd_u32(b, "kleene_ok")?;
            let tryte_sum = rd_i64(b, "tryte_sum")?;
            let basal_trits = rd_str(b, "basal_trits")?;
            let soler_trits = rd_str(b, "soler_trits")?;
            let header_trits = rd_str(b, "header_trits")?;
            let frame28_json = rd_str(b, "frame28_json")?;
            let panksepp_json = rd_str(b, "panksepp_json")?;
            let duration_ms = rd_f64(b, "duration_ms")?;
            let reason = rd_str(b, "reason")?;
            for i in 0..b.num_rows() {
                out.push(CycleSnapshot {
                    run_id: run_id[i].clone().unwrap_or_default(),
                    cycle: cycle[i].unwrap_or(0),
                    ts: ts[i].unwrap_or(0.0),
                    status: status[i].clone().unwrap_or_default(),
                    channels_seen: channels_seen[i].unwrap_or(0),
                    basal_neg: basal_neg[i].unwrap_or(0),
                    basal_zero: basal_zero[i].unwrap_or(0),
                    basal_pos: basal_pos[i].unwrap_or(0),
                    soler_neg: soler_neg[i].unwrap_or(0),
                    soler_zero: soler_zero[i].unwrap_or(0),
                    soler_pos: soler_pos[i].unwrap_or(0),
                    panksepp_syndrome: panksepp_syndrome[i].unwrap_or(0),
                    faulty_systems: faulty_systems[i].unwrap_or(0),
                    frame28_norm: frame28_norm[i].unwrap_or(0.0),
                    frame28_entropy: frame28_entropy[i].unwrap_or(0.0),
                    membrane_norm: membrane_norm[i].unwrap_or(0.0),
                    roundtrip_fidelity: roundtrip_fidelity[i].unwrap_or(0.0),
                    kleene_ok: kleene_ok[i].unwrap_or(0) != 0,
                    tryte_sum: tryte_sum[i].unwrap_or(0),
                    basal_trits: basal_trits[i].clone().unwrap_or_default(),
                    soler_trits: soler_trits[i].clone().unwrap_or_default(),
                    header_trits: header_trits[i].clone().unwrap_or_default(),
                    frame28_json: frame28_json[i].clone().unwrap_or_default(),
                    panksepp_json: panksepp_json[i].clone().unwrap_or_default(),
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
    omnimind_snapshot::write_cycle_parquet(root, LAKE, "omnimind-affect/1.0", snap)
}

/// Lê as linhas de uma partição (usado para verificar round-trip).
pub fn read_rows(path: &Path) -> Result<Vec<CycleSnapshot>, String> {
    omnimind_snapshot::read_rows(path)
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
    let summary = omnimind_snapshot::scan::<CycleSnapshot>(root, LAKE);
    LakeSummary {
        root: summary.root,
        partitions: summary.partitions,
        rows: summary.rows,
        last_file: summary.last_file,
    }
}
