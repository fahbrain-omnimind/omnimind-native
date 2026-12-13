// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Implementação do snapshot de ticks do gêmeo (par `ShadowSnapshot`/schema +
//! API delegada para `omnimind_snapshot`), reexportada por `snapshot::shared`.
//!
//! O schema Parquet (tipos/nulos, incl. Int8 kleene, Int32 tryte e campos
//! opcionais) é definido aqui; a escrita atômica, a leitura de round-trip e a
//! varredura do lake vêm de `omnimind_snapshot`.

use std::path::{Path, PathBuf};

use arrow::array::Array;
use arrow::datatypes::{DataType, Schema};
use arrow::record_batch::RecordBatch;

use omnimind_snapshot::lake_files::{
    col_f64 as rd_f64, col_i32 as rd_i32, col_i8 as rd_i8, col_str as rd_str, col_u32 as rd_u32,
};
use omnimind_snapshot::macros::{
    f64_arr, f64_field, i32_arr, i32_field, i8_arr, i8_field, opt_f64, opt_field, opt_str, opt_u32,
    str_arr, string_field, u32_arr, u32_field, SnapshotLocation, SnapshotRow,
};

/// Versão do schema.
pub const SCHEMA_VERSION: &str = "omnimind-shadow-tick/v1";

/// Nome do lake (segmento de diretório Parquet).
pub const LAKE: &str = "shadow_ticks";

/// Uma linha por tick.
#[derive(Debug, Clone, PartialEq)]
pub struct ShadowSnapshot {
    /// Run lógico.
    pub run_id: String,
    /// Tick (1-based).
    pub cycle: u32,
    /// Epoch seconds.
    pub ts: f64,
    /// `operational|degraded`.
    pub status: String,
    /// Modo configurado (`observer_only|native_full_twin|auto_failover`).
    pub mode: String,
    /// Tipo do tick executado (`observer|native_full_twin`).
    pub kind: String,
    /// Failover engajado.
    pub failover_engaged: bool,
    /// Porta de Kleene (`-1|0|+1`).
    pub kleene: i8,
    /// Síndrome Hamming `[7,4,3]`.
    pub syndrome_7: u32,
    /// Canal faltoso (`null` = nenhum).
    pub faulty_channel: Option<u32>,
    /// Hold consultivo (nunca executa kill).
    pub advisory_hold: bool,
    /// Tryte empacotado.
    pub tryte: i32,
    /// Frame NSH publicado.
    pub nsh_published: bool,
    /// Bytes do frame NSH.
    pub nsh_frame_bytes: u32,
    /// `contract.fresh_enough` (`null` sem relatório).
    pub contract_fresh_enough: Option<u32>,
    /// `contract.decoupled_but_linked`.
    pub contract_decoupled_but_linked: Option<u32>,
    /// `contract.writer_visible_in_live`.
    pub contract_writer_visible_in_live: Option<u32>,
    /// Idade do estado primário (s) — `null` quando o primário está ausente.
    pub primary_age_s: Option<f64>,
    /// σ lido do payload do gêmeo.
    pub sigma: Option<f64>,
    /// maat lido do payload do gêmeo.
    pub maat: Option<f64>,
    /// Φ do payload (full-twin/loop) — `null` no observer.
    pub phi: Option<f64>,
    /// ψ do payload.
    pub psi: Option<f64>,
    /// ε do payload.
    pub epsilon: Option<f64>,
    /// Nível de pressão calibrado (`nominal|moderate|critical`).
    pub pressure_level: String,
    /// RAM usada (%).
    pub mem_used_pct: f64,
    /// Carga 1 min.
    pub load1: f64,
    /// Temperatura máxima de CPU (°C; 0.0 = ilegível).
    pub max_cpu_temp_c: f64,
    /// Duração do tick (ms).
    pub duration_ms: f64,
    /// Motivo de degradação.
    pub reason: Option<String>,
}

impl SnapshotLocation for ShadowSnapshot {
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

impl SnapshotRow for ShadowSnapshot {
    fn column_names() -> Vec<String> {
        vec![
            "run_id".into(),
            "cycle".into(),
            "ts".into(),
            "status".into(),
            "mode".into(),
            "kind".into(),
            "failover_engaged".into(),
            "kleene".into(),
            "syndrome_7".into(),
            "faulty_channel".into(),
            "advisory_hold".into(),
            "tryte".into(),
            "nsh_published".into(),
            "nsh_frame_bytes".into(),
            "contract_fresh_enough".into(),
            "contract_decoupled_but_linked".into(),
            "contract_writer_visible_in_live".into(),
            "primary_age_s".into(),
            "sigma".into(),
            "maat".into(),
            "phi".into(),
            "psi".into(),
            "epsilon".into(),
            "pressure_level".into(),
            "mem_used_pct".into(),
            "load1".into(),
            "max_cpu_temp_c".into(),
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
            str_arr(&self.mode),
            str_arr(&self.kind),
            u32_arr(u32::from(self.failover_engaged)),
            i8_arr(self.kleene),
            u32_arr(self.syndrome_7),
            opt_u32(self.faulty_channel),
            u32_arr(u32::from(self.advisory_hold)),
            i32_arr(self.tryte),
            u32_arr(u32::from(self.nsh_published)),
            u32_arr(self.nsh_frame_bytes),
            opt_u32(self.contract_fresh_enough),
            opt_u32(self.contract_decoupled_but_linked),
            opt_u32(self.contract_writer_visible_in_live),
            opt_f64(self.primary_age_s),
            opt_f64(self.sigma),
            opt_f64(self.maat),
            opt_f64(self.phi),
            opt_f64(self.psi),
            opt_f64(self.epsilon),
            str_arr(&self.pressure_level),
            f64_arr(self.mem_used_pct),
            f64_arr(self.load1),
            f64_arr(self.max_cpu_temp_c),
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
            string_field("mode"),
            string_field("kind"),
            u32_field("failover_engaged"),
            i8_field("kleene"),
            u32_field("syndrome_7"),
            opt_field("faulty_channel", DataType::UInt32),
            u32_field("advisory_hold"),
            i32_field("tryte"),
            u32_field("nsh_published"),
            u32_field("nsh_frame_bytes"),
            opt_field("contract_fresh_enough", DataType::UInt32),
            opt_field("contract_decoupled_but_linked", DataType::UInt32),
            opt_field("contract_writer_visible_in_live", DataType::UInt32),
            opt_field("primary_age_s", DataType::Float64),
            opt_field("sigma", DataType::Float64),
            opt_field("maat", DataType::Float64),
            opt_field("phi", DataType::Float64),
            opt_field("psi", DataType::Float64),
            opt_field("epsilon", DataType::Float64),
            string_field("pressure_level"),
            f64_field("mem_used_pct"),
            f64_field("load1"),
            f64_field("max_cpu_temp_c"),
            f64_field("duration_ms"),
            opt_field("reason", DataType::Utf8),
            string_field("schema_version"),
        ]))
    }

    fn from_batches(batches: &[RecordBatch]) -> Result<Vec<ShadowSnapshot>, String> {
        let mut out = Vec::new();
        for b in batches {
            let run_id = rd_str(b, "run_id")?;
            let cycle = rd_u32(b, "cycle")?;
            let ts = rd_f64(b, "ts")?;
            let status = rd_str(b, "status")?;
            let mode = rd_str(b, "mode")?;
            let kind = rd_str(b, "kind")?;
            let failover = rd_u32(b, "failover_engaged")?;
            let kleene = rd_i8(b, "kleene")?;
            let syndrome = rd_u32(b, "syndrome_7")?;
            let faulty = rd_u32(b, "faulty_channel")?;
            let hold = rd_u32(b, "advisory_hold")?;
            let tryte = rd_i32(b, "tryte")?;
            let nsh_published = rd_u32(b, "nsh_published")?;
            let nsh_bytes = rd_u32(b, "nsh_frame_bytes")?;
            let fresh = rd_u32(b, "contract_fresh_enough")?;
            let decoupled = rd_u32(b, "contract_decoupled_but_linked")?;
            let visible = rd_u32(b, "contract_writer_visible_in_live")?;
            let primary_age = rd_f64(b, "primary_age_s")?;
            let sigma = rd_f64(b, "sigma")?;
            let maat = rd_f64(b, "maat")?;
            let phi = rd_f64(b, "phi")?;
            let psi = rd_f64(b, "psi")?;
            let epsilon = rd_f64(b, "epsilon")?;
            let pressure = rd_str(b, "pressure_level")?;
            let mem = rd_f64(b, "mem_used_pct")?;
            let load1 = rd_f64(b, "load1")?;
            let temp = rd_f64(b, "max_cpu_temp_c")?;
            let duration = rd_f64(b, "duration_ms")?;
            let reason = rd_str(b, "reason")?;
            for i in 0..b.num_rows() {
                out.push(ShadowSnapshot {
                    run_id: run_id[i].clone().unwrap_or_default(),
                    cycle: cycle[i].unwrap_or(0),
                    ts: ts[i].unwrap_or(0.0),
                    status: status[i].clone().unwrap_or_default(),
                    mode: mode[i].clone().unwrap_or_default(),
                    kind: kind[i].clone().unwrap_or_default(),
                    failover_engaged: failover[i].unwrap_or(0) != 0,
                    kleene: kleene[i],
                    syndrome_7: syndrome[i].unwrap_or(0),
                    faulty_channel: faulty[i],
                    advisory_hold: hold[i].unwrap_or(0) != 0,
                    tryte: tryte[i],
                    nsh_published: nsh_published[i].unwrap_or(0) != 0,
                    nsh_frame_bytes: nsh_bytes[i].unwrap_or(0),
                    contract_fresh_enough: fresh[i],
                    contract_decoupled_but_linked: decoupled[i],
                    contract_writer_visible_in_live: visible[i],
                    primary_age_s: primary_age[i],
                    sigma: sigma[i],
                    maat: maat[i],
                    phi: phi[i],
                    psi: psi[i],
                    epsilon: epsilon[i],
                    pressure_level: pressure[i].clone().unwrap_or_default(),
                    mem_used_pct: mem[i].unwrap_or(0.0),
                    load1: load1[i].unwrap_or(0.0),
                    max_cpu_temp_c: temp[i].unwrap_or(0.0),
                    duration_ms: duration[i].unwrap_or(0.0),
                    reason: reason[i].clone(),
                });
            }
        }
        Ok(out)
    }
}

/// Caminho determinístico da partição.
pub fn partition_path(root: &Path, s: &ShadowSnapshot) -> PathBuf {
    omnimind_snapshot::cycle::partition_path(root, LAKE, &s.run_id, s.ts, s.cycle)
}

/// Escreve a partição de forma atômica.
pub fn write_cycle_partition(root: &Path, s: &ShadowSnapshot) -> Result<PathBuf, String> {
    omnimind_snapshot::write_cycle_parquet(root, LAKE, "omnimind-shadow/1.0", s)
}

/// Lê as linhas de uma partição (round-trip).
pub fn read_rows(path: &Path) -> Result<Vec<ShadowSnapshot>, String> {
    omnimind_snapshot::read_rows(path)
}

/// Resumo do lake de ticks.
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
    let summary = omnimind_snapshot::scan::<ShadowSnapshot>(root, LAKE);
    LakeSummary {
        root: summary.root,
        partitions: summary.partitions,
        rows: summary.rows,
        last_file: summary.last_file,
    }
}
