// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Implementação do snapshot ternário (par `CycleSnapshot`/schema + API
//! histórica) delegando a lógica comum para `omnimind_snapshot`.
//!
//! Reexportado por `omnimind_ternary::snapshot` (`mod shared`), preservando o
//! contrato público (`partition_path`, `write_cycle_partition`, `read_rows`,
//! `scan`, `LakeSummary`, `SCHEMA_VERSION`, `CycleSnapshot`).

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

/// Versão do schema dos snapshots ternários.
pub const SCHEMA_VERSION: &str = "omnimind-ternary-cycle/v1";

/// Nome do lake (segmento de diretório Parquet).
pub const LAKE: &str = "ternary_cycles";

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
    /// Trits negativos.
    pub trits_neg: u32,
    /// Trits zero (TRMU).
    pub trits_zero: u32,
    /// Trits positivos.
    pub trits_pos: u32,
    /// Fração TRMU.
    pub tmu_ratio: f64,
    /// Entropia de Shannon (bits) da distribuição de trits.
    pub entropy_bits: f64,
    /// Checksum em base 3 balanceada (`Σ t_i 3^i`).
    pub checksum: i64,
    /// Soma dos trytes empacotados.
    pub tryte_sum: i64,
    /// Síndrome Hamming `[7,4,3]` dos 7 grupos.
    pub syndrome7: u32,
    /// Síndrome Hamming `[15,11,3]` dos 15 setores.
    pub syndrome15: u32,
    /// Grupos com fault.
    pub faulty_groups: u32,
    /// Setores com fault.
    pub faulty_sectors: u32,
    /// Decodificador `[7,4,3]` corrigiu o word recebido.
    pub ecc_corrected: bool,
    /// Autoteste encode→decode do `[7,4,3]`.
    pub ecc_selfcheck_ok: bool,
    /// Fidelidade do round-trip membrana→trits.
    pub roundtrip_fidelity: f64,
    /// Leis de Kleene verificadas no ciclo.
    pub kleene_ok: bool,
    /// Norma L2 da membrana.
    pub membrane_norm: f64,
    /// Trits como string (`-`, `0`, `+`).
    pub trits: String,
    /// Z-scores por canal (JSON).
    pub zscores_json: String,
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
            "trits_neg".into(),
            "trits_zero".into(),
            "trits_pos".into(),
            "tmu_ratio".into(),
            "entropy_bits".into(),
            "checksum".into(),
            "tryte_sum".into(),
            "syndrome7".into(),
            "syndrome15".into(),
            "faulty_groups".into(),
            "faulty_sectors".into(),
            "ecc_corrected".into(),
            "ecc_selfcheck_ok".into(),
            "roundtrip_fidelity".into(),
            "kleene_ok".into(),
            "membrane_norm".into(),
            "trits".into(),
            "zscores_json".into(),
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
            u32_arr(self.trits_neg),
            u32_arr(self.trits_zero),
            u32_arr(self.trits_pos),
            f64_arr(self.tmu_ratio),
            f64_arr(self.entropy_bits),
            i64_arr(self.checksum),
            i64_arr(self.tryte_sum),
            u32_arr(self.syndrome7),
            u32_arr(self.syndrome15),
            u32_arr(self.faulty_groups),
            u32_arr(self.faulty_sectors),
            u32_arr(u32::from(self.ecc_corrected)),
            u32_arr(u32::from(self.ecc_selfcheck_ok)),
            f64_arr(self.roundtrip_fidelity),
            u32_arr(u32::from(self.kleene_ok)),
            f64_arr(self.membrane_norm),
            str_arr(&self.trits),
            str_arr(&self.zscores_json),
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
            u32_field("trits_neg"),
            u32_field("trits_zero"),
            u32_field("trits_pos"),
            f64_field("tmu_ratio"),
            f64_field("entropy_bits"),
            i64_field("checksum"),
            i64_field("tryte_sum"),
            u32_field("syndrome7"),
            u32_field("syndrome15"),
            u32_field("faulty_groups"),
            u32_field("faulty_sectors"),
            u32_field("ecc_corrected"),
            u32_field("ecc_selfcheck_ok"),
            f64_field("roundtrip_fidelity"),
            u32_field("kleene_ok"),
            f64_field("membrane_norm"),
            string_field("trits"),
            string_field("zscores_json"),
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
            let trits_neg = rd_u32(b, "trits_neg")?;
            let trits_zero = rd_u32(b, "trits_zero")?;
            let trits_pos = rd_u32(b, "trits_pos")?;
            let tmu_ratio = rd_f64(b, "tmu_ratio")?;
            let entropy_bits = rd_f64(b, "entropy_bits")?;
            let checksum = rd_i64(b, "checksum")?;
            let tryte_sum = rd_i64(b, "tryte_sum")?;
            let syndrome7 = rd_u32(b, "syndrome7")?;
            let syndrome15 = rd_u32(b, "syndrome15")?;
            let faulty_groups = rd_u32(b, "faulty_groups")?;
            let faulty_sectors = rd_u32(b, "faulty_sectors")?;
            let ecc_corrected = rd_u32(b, "ecc_corrected")?;
            let ecc_selfcheck_ok = rd_u32(b, "ecc_selfcheck_ok")?;
            let roundtrip_fidelity = rd_f64(b, "roundtrip_fidelity")?;
            let kleene_ok = rd_u32(b, "kleene_ok")?;
            let membrane_norm = rd_f64(b, "membrane_norm")?;
            let trits = rd_str(b, "trits")?;
            let zscores_json = rd_str(b, "zscores_json")?;
            let duration_ms = rd_f64(b, "duration_ms")?;
            let reason = rd_str(b, "reason")?;
            for i in 0..b.num_rows() {
                out.push(CycleSnapshot {
                    run_id: run_id[i].clone().unwrap_or_default(),
                    cycle: cycle[i].unwrap_or(0),
                    ts: ts[i].unwrap_or(0.0),
                    status: status[i].clone().unwrap_or_default(),
                    channels_seen: channels_seen[i].unwrap_or(0),
                    trits_neg: trits_neg[i].unwrap_or(0),
                    trits_zero: trits_zero[i].unwrap_or(0),
                    trits_pos: trits_pos[i].unwrap_or(0),
                    tmu_ratio: tmu_ratio[i].unwrap_or(0.0),
                    entropy_bits: entropy_bits[i].unwrap_or(0.0),
                    checksum: checksum[i].unwrap_or(0),
                    tryte_sum: tryte_sum[i].unwrap_or(0),
                    syndrome7: syndrome7[i].unwrap_or(0),
                    syndrome15: syndrome15[i].unwrap_or(0),
                    faulty_groups: faulty_groups[i].unwrap_or(0),
                    faulty_sectors: faulty_sectors[i].unwrap_or(0),
                    ecc_corrected: ecc_corrected[i].unwrap_or(0) != 0,
                    ecc_selfcheck_ok: ecc_selfcheck_ok[i].unwrap_or(0) != 0,
                    roundtrip_fidelity: roundtrip_fidelity[i].unwrap_or(0.0),
                    kleene_ok: kleene_ok[i].unwrap_or(0) != 0,
                    membrane_norm: membrane_norm[i].unwrap_or(0.0),
                    trits: trits[i].clone().unwrap_or_default(),
                    zscores_json: zscores_json[i].clone().unwrap_or_default(),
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
    omnimind_snapshot::write_cycle_parquet(root, LAKE, "omnimind-ternary/1.0", snap)
}

/// Lê as linhas de uma partição (usado para verificar round-trip).
pub fn read_rows(path: &Path) -> Result<Vec<CycleSnapshot>, String> {
    omnimind_snapshot::read_rows(path)
}

/// Resumo do lake ternário.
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
