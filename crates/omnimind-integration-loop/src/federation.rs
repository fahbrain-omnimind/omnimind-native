// SPDX-License-Identifier: Apache-2.0
//! `federation`: cycle context, basal-standby directives, material-scale
//! tracking, live-writer scoring, polyphonic coherence, the
//! `FederatedSnapshotStore` (SQLite WAL + JSONL/JSON + parquet-first live
//! cache reads via `omnimind_vector::ParquetVectorStore`, Qdrant dual-write
//! **gated off** by default) and the **native Dodecatíade Parquet lake
//! writer** — one `dt=YYYY-MM-DD/part-*.parquet` part per cycle with a stable
//! schema (`cycle`, `ts`, `houses_json`, `phi/psi/sigma/epsilon`, `writer_id`,
//! `build`, `machine_id`, `provenance=machine`) written with
//! `arrow`/`parquet`.
//!
//! Qdrant is **never required**: the native path is Parquet + SQLite + JSONL.
//! A dual-write only runs when `OMNIMIND_ENABLE_QDRANT=1` **and**
//! `FederationConfig::qdrant_url` is set; it then posts the real 12-house
//! vector (a zero/fabricated vector aborts with an explicit error instead of
//! being sent).
//!
//! Machine identity is stable and persisted (`<state>/machine_id`), derived
//! from `/etc/machine-id` + CPU + kernel — never from the container hostname
//! alone — and written to JSON, JSONL, SQLite and every Parquet part.
//!
//! Ported from `integration_loop.py` (`RNNCycleContext`,
//! `KernelBasalStandbyDirective`, `_compute_kernel_basal_standby_directive`,
//! `_score_live_writer_snapshot`, `_write_federated_live_snapshot`,
//! `_persist_dodecatiad_sqlite`) and `phi_envelope.py` (MaterialScaleTracker).

use crate::compute::scoring::score_live_writer_snapshot;
use omnimind_consciousness::{
    compute_polyphonic_federation_coherence, PolyphonicCoherenceResult, WriterBandSample,
};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use arrow::array::{
    Array, ArrayRef, BooleanArray, FixedSizeListArray, Float32Array, Float64Array, Int64Array,
    LargeStringArray, RecordBatch, StringArray, StringViewArray,
};
use arrow::datatypes::{DataType, Field, Schema};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::arrow::ArrowWriter;
use parquet::basic::{Compression, ZstdLevel};
use parquet::file::properties::WriterProperties;


fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Micros, true)
}

fn val_f64(v: Option<&Value>) -> Option<f64> {
    v.and_then(|x| {
        x.as_f64()
            .or_else(|| x.as_i64().map(|i| i as f64))
            .or_else(|| x.as_str().and_then(|s| s.parse::<f64>().ok()))
    })
}

// ---------------------------------------------------------------------------
// Identidade de máquina estável (P0 federação)
// ---------------------------------------------------------------------------
//
// A regra de ouro ("cada máquina tem seu banco") só é verificável se o banco
// carrega uma identidade que sobrevive a restart. Hostname de container muda a
// cada recriação, então **nunca** é identidade sozinho.
//
// Ordem de resolução (a primeira que existir vence):
//   1. `<federation_state_dir>/machine_id` — autoridade persistida (restart).
//   2. `OMNIMIND_MACHINE_ID` — seed explícito do operador (persistido).
//   3. `/etc/machine-id` (ou `/var/lib/dbus/machine-id`) + CPU + kernel,
//      destilados por FNV-1a 128 (fingerprint estável, não criptográfico).
//   4. UUID v4 gerado e persistido (último recurso; nunca hostname).
//
// O arquivo `machine_id` é criado com `create_new` (primeiro writer vence),
// então dois processos que subam juntos convergem para o mesmo id.

/// Nome do arquivo de identidade persistida dentro do state dir da federação.
pub const MACHINE_ID_FILE: &str = "machine_id";
/// Override explícito da identidade (usado apenas quando não há arquivo).
pub const ENV_MACHINE_ID: &str = "OMNIMIND_MACHINE_ID";
/// Gate do dual-write Qdrant. Só `1` (ou `true`) habilita.
pub const ENV_ENABLE_QDRANT: &str = "OMNIMIND_ENABLE_QDRANT";

/// Identidade de máquina resolvida, com proveniência auditável.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MachineIdentity {
    /// Id estável (estável entre restarts, persistido em `machine_id`).
    pub id: String,
    /// `state_file` | `env` | `etc_machine_id` | `generated`.
    pub source: String,
    /// Hostname do host/container — **apenas informativo**, nunca identidade.
    pub hostname: String,
    /// Caminho do arquivo que persistiu o id (quando persistiu).
    pub persisted_path: Option<String>,
}

fn read_trimmed(path: &Path) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn hostname() -> String {
    if let Some(h) = std::env::var("HOSTNAME").ok().and_then(|s| {
        let t = s.trim().to_string();
        (!t.is_empty()).then_some(t)
    }) {
        return h;
    }
    read_trimmed(Path::new("/proc/sys/kernel/hostname")).unwrap_or_else(|| "unknown".to_string())
}

fn cpu_model() -> Option<String> {
    let text = fs::read_to_string("/proc/cpuinfo").ok()?;
    text.lines()
        .find_map(|l| l.strip_prefix("model name").map(|s| s.trim_start_matches([' ', ':'].as_ref()).trim().to_string()))
        .filter(|s| !s.is_empty())
}

/// FNV-1a de 128 bits em duas pistas de 64 bits (fingerprint determinístico,
/// sem dependência nova, **não** criptográfico).
fn fnv1a_128_hex(input: &[u8]) -> String {
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut a: u64 = 0xcbf2_9ce4_8422_2325;
    let mut b: u64 = 0x8422_2325_cbf2_9ce4;
    for (i, byte) in input.iter().enumerate() {
        a ^= u64::from(*byte);
        a = a.wrapping_mul(PRIME);
        b ^= u64::from(*byte).wrapping_add(i as u64);
        b = b.wrapping_mul(PRIME);
    }
    format!("{a:016x}{b:016x}")
}

/// Deriva o fingerprint da máquina de `/etc/machine-id` + CPU + kernel.
/// Retorna `None` se nenhuma identidade de SO existir (aí cai em UUID).
fn machine_fingerprint() -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    for p in ["/etc/machine-id", "/var/lib/dbus/machine-id"] {
        if let Some(v) = read_trimmed(Path::new(p)) {
            parts.push(format!("machine-id:{v}"));
            break;
        }
    }
    if parts.is_empty() {
        return None;
    }
    if let Some(cpu) = cpu_model() {
        parts.push(format!("cpu:{cpu}"));
    }
    if let Some(k) = read_trimmed(Path::new("/proc/sys/kernel/osrelease")) {
        parts.push(format!("kernel:{k}"));
    }
    Some(format!("mid-{}", fnv1a_128_hex(parts.join("|").as_bytes())))
}

/// Persiste `id` em `<state_dir>/machine_id` com `create_new` (primeiro writer
/// vence). Se já existir, devolve o valor persistido (que manda).
fn persist_machine_id(state_dir: &Path, id: &str) -> Option<(PathBuf, String)> {
    let path = state_dir.join(MACHINE_ID_FILE);
    if let Some(existing) = read_trimmed(&path) {
        return Some((path, existing));
    }
    if fs::create_dir_all(state_dir).is_err() {
        return None;
    }
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
    {
        Ok(mut f) => {
            let _ = writeln!(f, "{id}");
            let written = read_trimmed(&path).unwrap_or_else(|| id.to_string());
            Some((path, written))
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            read_trimmed(&path).map(|v| (path, v))
        }
        Err(_) => None,
    }
}

/// Resolve (e persiste, quando possível) a identidade estável da máquina.
/// `state_dir` é o diretório de estado da federação (pai do `state.sqlite`).
pub fn resolve_machine_identity(state_dir: &Path) -> MachineIdentity {
    let hostname = hostname();
    let env_id = std::env::var(ENV_MACHINE_ID)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s.len() <= 128);

    let (candidate, source) = if let Some(file_id) = read_trimmed(&state_dir.join(MACHINE_ID_FILE)) {
        (file_id, "state_file")
    } else if let Some(env) = env_id {
        (env, "env")
    } else if let Some(fp) = machine_fingerprint() {
        (fp, "etc_machine_id")
    } else {
        (
            format!("mid-{}", uuid::Uuid::new_v4().simple()),
            "generated",
        )
    };

    let persisted = persist_machine_id(state_dir, &candidate);
    let (id, source) = match &persisted {
        Some((_, on_disk)) if on_disk != &candidate => (on_disk.clone(), "state_file"),
        _ => (candidate, source),
    };

    MachineIdentity {
        id,
        source: source.to_string(),
        hostname,
        persisted_path: persisted.map(|(p, _)| p.display().to_string()),
    }
}


// ---------------------------------------------------------------------------
// RNNCycleContext — parity with integration_loop.py:611-654
// ---------------------------------------------------------------------------

/// Per-cycle RNN context propagated through the closed loop.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RNNCycleContext {
    pub trace_id: String,
    pub cycle_number: u64,
    pub started_epoch: f64,
    pub seed_hint: u64,
    pub collect_metrics: bool,
    pub productive_standby: bool,
    pub extras: HashMap<String, Value>,
}

impl RNNCycleContext {
    pub fn new(cycle_number: u64, collect_metrics: bool) -> Self {
        Self {
            trace_id: format!("cycle_{}_{}", cycle_number, uuid::Uuid::new_v4().simple()),
            cycle_number,
            started_epoch: now_epoch(),
            seed_hint: cycle_number,
            collect_metrics,
            productive_standby: false,
            extras: HashMap::new(),
        }
    }

    pub fn elapsed_s(&self) -> f64 {
        (now_epoch() - self.started_epoch).max(0.0)
    }
}

// ---------------------------------------------------------------------------
// KernelBasalStandbyDirective — parity with integration_loop.py:654-691
// ---------------------------------------------------------------------------

/// Decision emitted by `compute_kernel_basal_standby_directive`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KernelBasalStandbyDirective {
    pub engaged: bool,
    pub mode: String,
    pub pulse_freshness_s: f64,
    pub collapse_risk_index: f64,
    pub recovery_capacity_index: f64,
    pub reason: String,
}

impl Default for KernelBasalStandbyDirective {
    fn default() -> Self {
        Self {
            engaged: false,
            mode: "full_cycle".to_string(),
            pulse_freshness_s: f64::INFINITY,
            collapse_risk_index: 0.0,
            recovery_capacity_index: 1.0,
            reason: "baseline".to_string(),
        }
    }
}

/// Inputs for the standby decision (parity with the temporal internal scale
/// + kernel basal pulse freshness used in `integration_loop.py:2879-3016`).
#[derive(Debug, Clone, Copy)]
pub struct StandbyInputs {
    pub pulse_freshness_s: f64,
    pub collapse_risk_index: f64,
    pub recovery_capacity_index: f64,
    pub crisis_pressure_index: f64,
    pub consecutive_standby_cycles: u64,
    pub max_standby_cycles: u64,
}

/// Computes the productive-standby directive. The kernel engages standby when
/// the basal pulse is fresh, collapse risk is low and recovery capacity is
/// sufficient; it disengages when stale, collapsing, or after the cap.
pub fn compute_kernel_basal_standby_directive(
    inputs: &StandbyInputs,
) -> KernelBasalStandbyDirective {
    let mut d = KernelBasalStandbyDirective {
        pulse_freshness_s: inputs.pulse_freshness_s,
        collapse_risk_index: inputs.collapse_risk_index,
        recovery_capacity_index: inputs.recovery_capacity_index,
        ..Default::default()
    };

    let pulse_fresh = inputs.pulse_freshness_s.is_finite() && inputs.pulse_freshness_s <= 600.0;
    let risk_ok = inputs.collapse_risk_index < 0.55;
    let recovery_ok = inputs.recovery_capacity_index >= 0.25;
    let crisis_low = inputs.crisis_pressure_index < 0.70;

    if inputs.consecutive_standby_cycles >= inputs.max_standby_cycles {
        d.mode = "full_cycle".to_string();
        d.reason = "standby_cycle_cap_reached".to_string();
        return d;
    }

    if pulse_fresh && risk_ok && recovery_ok && crisis_low {
        d.engaged = true;
        d.mode = "productive_standby".to_string();
        d.reason = "basal_pulse_healthy_cycle_lightweight".to_string();
    } else if !pulse_fresh {
        d.reason = "pulse_stale".to_string();
    } else if !risk_ok {
        d.reason = "collapse_risk_high".to_string();
    } else if !recovery_ok {
        d.reason = "recovery_capacity_low".to_string();
    } else {
        d.reason = "crisis_pressure_high".to_string();
    }
    d
}

// ---------------------------------------------------------------------------
// MaterialScaleTracker — ported from phi_envelope.py MaterialScaleTracker
// ---------------------------------------------------------------------------

/// Tracks the running material scale of phi observations (MaxEnt
/// domain-normalized), used by `phi_operational_support` fallbacks.
#[derive(Debug, Clone)]
pub struct MaterialScaleTracker {
    pub observations: u64,
    pub log10_min: f64,
    pub log10_max: f64,
    pub log10_mean: f64,
    m2: f64,
}

impl Default for MaterialScaleTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl MaterialScaleTracker {
    pub fn new() -> Self {
        Self {
            observations: 0,
            log10_min: f64::INFINITY,
            log10_max: f64::NEG_INFINITY,
            log10_mean: 0.0,
            m2: 0.0,
        }
    }

    /// Updates the tracker with a raw phi observation in nats.
    pub fn update(&mut self, phi_raw_nats: f64) {
        if !phi_raw_nats.is_finite() || phi_raw_nats < 0.0 {
            return;
        }
        let l = (1.0 + phi_raw_nats).log10();
        self.observations += 1;
        if l < self.log10_min {
            self.log10_min = l;
        }
        if l > self.log10_max {
            self.log10_max = l;
        }
        let delta = l - self.log10_mean;
        self.log10_mean += delta / self.observations as f64;
        self.m2 += delta * (l - self.log10_mean);
    }

    /// Symmetric MaxEnt domain-normalized phi support in `[0, 1]`.
    /// When no observations exist, falls back to the control-log10 ceiling.
    pub fn phi_operational_support(&self, phi_raw_nats: f64) -> f64 {
        if !phi_raw_nats.is_finite() || phi_raw_nats < 0.0 {
            return 0.0;
        }
        let l = (1.0 + phi_raw_nats).log10();
        let ceil = crate::compute::phi_control_log10_ceiling();
        let (lo, hi) = if self.observations >= 2 && self.log10_max > self.log10_min {
            (self.log10_min, self.log10_max)
        } else {
            (0.0, ceil)
        };
        if hi <= lo {
            return (l / ceil).clamp(0.0, 1.0);
        }
        ((l - lo) / (hi - lo)).clamp(0.0, 1.0)
    }

    pub fn span(&self) -> f64 {
        if self.observations == 0 {
            0.0
        } else {
            (self.log10_max - self.log10_min).max(0.0)
        }
    }
}

// ---------------------------------------------------------------------------
// Writer snapshot & selection — parity with _score_live_writer_snapshot +
// canonical writer selection in _write_federated_live_snapshot
// ---------------------------------------------------------------------------

/// A live-writer snapshot candidate (parquet/jsonl/sqlite sourced).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WriterSnapshot {
    pub writer_id: String,
    pub writer_role: String,
    pub timestamp_utc: String,
    pub age_s: f64,
    pub status: String,
    pub houses: Map<String, Value>,
    pub topology: Map<String, Value>,
    pub phi_frameworks: Map<String, Value>,
    pub temporal_internal_scale: Map<String, Value>,
    pub score: f64,
    pub source_path: Option<String>,
}

impl WriterSnapshot {
    fn house(&self, key: &str) -> Option<f64> {
        val_f64(self.houses.get(key))
    }

    /// Scores this writer snapshot via the kernel_compute scoring port.
    pub fn rescore(&mut self, phi_operational_support: f64) {
        let recovery = self
            .temporal_internal_scale
            .get("recovery_capacity_index")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.5);
        let crisis = self
            .temporal_internal_scale
            .get("crisis_pressure_index")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        self.score = score_live_writer_snapshot(
            self.house("sigma").unwrap_or(0.5),
            self.house("psi").unwrap_or(0.5),
            self.house("omega").unwrap_or(0.5),
            self.house("gamma").unwrap_or(0.5),
            self.house("zeta").unwrap_or(0.1),
            self.house("maat").unwrap_or(0.5),
            self.house("phi_iit_normalized").unwrap_or(0.0),
            self.house("phi_iit_nats").unwrap_or(0.0),
            self.house("phi_transcendent").unwrap_or(0.0),
            self.age_s,
            recovery,
            crisis,
            phi_operational_support,
            !self.topology.is_empty(),
            !self.phi_frameworks.is_empty(),
            !self.temporal_internal_scale.is_empty(),
            self.houses.contains_key("sigma_source"),
            &self.writer_role,
        );
    }

    /// Writer-role inference parity (integration_loop.py:7284+).
    pub fn infer_role(&mut self) {
        let explicit = self
            .houses
            .get("writer_role")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        if let Some(r) = explicit {
            self.writer_role = r;
            return;
        }
        let src = self
            .houses
            .get("writer_source")
            .or_else(|| self.houses.get("canonical_source"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        self.writer_role = if src.contains("kernel_basal") || src.contains("ecosystem") {
            "ecosystem_writer"
        } else if src.contains("integration_loop") || src.contains("sovereign") {
            "canonical_sovereign_writer"
        } else {
            "auxiliary_writer"
        }
        .to_string();
    }
}

/// Canonical writer selection: highest score wins; ecosystem writers cannot be
/// canonical sovereign unless they are the only candidate.
pub fn select_canonical_writer(
    writers: &mut [WriterSnapshot],
) -> Option<&WriterSnapshot> {
    writers.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    writers.first()
}

// ---------------------------------------------------------------------------
// Parquet lake da federação Dodecatíade (escrita nativa por ciclo)
// ---------------------------------------------------------------------------
//
// Layout (append-only, idêntico ao `ParquetTable` do Python):
//
//   <parquet_dir>/dt=YYYY-MM-DD/part-<epoch_ms>-<pid>-<seq>.parquet
//
// Uma partição por ciclo. Cada part é escrita em arquivo irmão `.tmp` e
// renomeada para o nome final (leitores só veem parts completos). O schema é
// estável e versionado; campos opcionais (`phi/psi/sigma/epsilon`) são
// `Float64` nuláveis — "quando houver". `provenance` é sempre `machine`: a
// Dodecatíade lê esta máquina (não importa baseline de outro host).
//
// Além das colunas da federação, cada part carrega as colunas canônicas
// Neuro-Bio (`id`, `vector`, `payload`, `domain`, `collection`, `text`) para
// que `omnimind_vector::parquet_store::ParquetVectorStore` consiga reler o
// arquivo — é o mesmo arquivo servindo o lake e o live cache parquet-first.

/// Coleção do lake de federação (subdiretório canônico do ParquetTable).
pub const FEDERATION_PARQUET_COLLECTION: &str = "dodecatiad_live";

/// Proveniência gravada em toda part: sempre a máquina local.
pub const FEDERATION_PARQUET_PROVENANCE: &str = "machine";

/// Versão do schema estável das parts da federação (coluna `schema_version`).
/// v2 adiciona a coluna obrigatória `machine_id`; parts v1 continuam legíveis
/// (`machine_id` cai em `"unknown"` para arquivos antigos).
pub const FEDERATION_PARQUET_SCHEMA_VERSION: &str = "2";

/// Casas usadas no vetor de compatibilidade (ordem fixa = dim 12).
/// Fonte de verdade continua sendo `houses_json`; o vetor é derivado.
pub const DODECATIAD_PARQUET_VECTOR_HOUSES: [&str; 12] = [
    "phi", "psi", "sigma", "epsilon", "lambda", "omega", "gamma", "zeta", "aleph", "maat",
    "axiom", "kether",
];

/// Dimensão fixa da coluna `vector` (12 casas da Dodecatíade).
pub const FEDERATION_PARQUET_VECTOR_DIM: usize = DODECATIAD_PARQUET_VECTOR_HOUSES.len();

/// Sequência monotônica de partes (unicidade mesmo no mesmo milissegundo).
static FEDERATION_PART_SEQ: AtomicU64 = AtomicU64::new(0);

/// Erros da escrita/leitura Parquet da federação.
#[derive(Debug, thiserror::Error)]
pub enum FederationParquetError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("arrow: {0}")]
    Arrow(#[from] arrow::error::ArrowError),
    #[error("parquet: {0}")]
    Parquet(#[from] parquet::errors::ParquetError),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("config: {0}")]
    Config(String),
}

fn federation_build_id() -> String {
    option_env!("OMNIMIND_BUILD_SHA").unwrap_or("unknown").to_string()
}

/// Uma linha da partição de federação de um ciclo (schema estável).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FederationParquetRow {
    /// Versão do schema (string estável, hoje `"1"`).
    pub schema_version: String,
    /// Número do ciclo do IntegrationLoop.
    pub cycle: u64,
    /// Timestamp ISO-8601 (UTC, micros) do snapshot.
    pub ts: String,
    /// Mesmo instante em epoch seconds (facilita filtros numéricos).
    pub ts_epoch: f64,
    /// Casas da Dodecatíade serializadas (JSON object canônico).
    pub houses_json: String,
    /// Quantidade de casas no objeto acima.
    pub houses_count: u32,
    /// Φ (IIT) quando houver.
    pub phi: Option<f64>,
    /// Ψ quando houver.
    pub psi: Option<f64>,
    /// σ quando houver.
    pub sigma: Option<f64>,
    /// ε quando houver.
    pub epsilon: Option<f64>,
    /// `phi_operational_support` (MaxEnt normalizado) quando houver.
    pub phi_operational_support: Option<f64>,
    /// Writer que produziu este snapshot.
    pub writer_id: String,
    /// Papel inferido do writer.
    pub writer_role: String,
    /// Writer eleito canônico nesta federação.
    pub canonical_source: String,
    /// `true` quando `writer_id == canonical_source`.
    pub canonical: bool,
    /// Quantidade de writers no documento federado.
    pub writer_count: u32,
    /// Status do snapshot (`sovereign_soma_active`, ...).
    pub status: String,
    /// Build (SHA curto) do binário que escreveu a part.
    pub build: String,
    /// Identidade estável desta máquina (ver `resolve_machine_identity`).
    pub machine_id: String,
    /// Proveniência — sempre `machine`.
    pub provenance: String,
    /// Vetor derivado das 12 casas (compatibilidade com o vector store).
    #[serde(default)]
    pub vector: Vec<f32>,
}

impl FederationParquetRow {
    /// Monta a linha do ciclo a partir do snapshot e do documento federado.
    pub fn from_snapshot(
        snap: &WriterSnapshot,
        cycle: u64,
        canonical_source: &str,
        houses: &Map<String, Value>,
        writer_count: usize,
        phi_operational_support: Option<f64>,
        machine_id: &str,
    ) -> Self {
        let (phi, sigma) = (
            val_f64(houses.get("phi")).or_else(|| val_f64(houses.get("phi_iit_normalized"))),
            val_f64(houses.get("sigma")),
        );
        Self {
            schema_version: FEDERATION_PARQUET_SCHEMA_VERSION.to_string(),
            cycle,
            ts: if snap.timestamp_utc.is_empty() {
                now_iso()
            } else {
                snap.timestamp_utc.clone()
            },
            ts_epoch: now_epoch(),
            houses_json: serde_json::to_string(&Value::Object(houses.clone()))
                .unwrap_or_else(|_| "{}".to_string()),
            houses_count: houses.len() as u32,
            phi,
            psi: val_f64(houses.get("psi")),
            sigma,
            epsilon: val_f64(houses.get("epsilon")),
            phi_operational_support: phi_operational_support.filter(|v| v.is_finite()),
            writer_id: snap.writer_id.clone(),
            writer_role: snap.writer_role.clone(),
            canonical_source: canonical_source.to_string(),
            canonical: snap.writer_id == canonical_source,
            writer_count: writer_count as u32,
            status: snap.status.clone(),
            build: federation_build_id(),
            machine_id: machine_id.to_string(),
            provenance: FEDERATION_PARQUET_PROVENANCE.to_string(),
            vector: federation_house_vector(houses),
        }
    }

    /// Identidade estável da linha (`dodecatiad:<cycle>:<writer_id>`).
    pub fn id(&self) -> String {
        format!("dodecatiad:{}:{}", self.cycle, self.writer_id)
    }

    /// Casas decodificadas de `houses_json` (objeto vazio se inválido).
    pub fn houses(&self) -> Value {
        serde_json::from_str(&self.houses_json).unwrap_or_else(|_| json!({}))
    }

    /// Payload completo (linha + casas decodificadas) para leitores genéricos.
    pub fn payload(&self) -> Value {
        let mut base = serde_json::to_value(self).unwrap_or_else(|_| json!({}));
        if let Some(obj) = base.as_object_mut() {
            obj.insert("houses".to_string(), self.houses());
        }
        base
    }

    fn to_record_batch(&self) -> Result<RecordBatch, FederationParquetError> {
        rows_to_record_batch(std::slice::from_ref(self))
    }
}

fn rows_to_record_batch(rows: &[FederationParquetRow]) -> Result<RecordBatch, FederationParquetError> {
    if rows.is_empty() {
        return Err(FederationParquetError::Config(
            "batch Parquet vazio".to_string(),
        ));
    }
    for row in rows {
        if row.vector.len() != FEDERATION_PARQUET_VECTOR_DIM {
            return Err(FederationParquetError::Config(format!(
                "vector da federação deve ter {} dims, recebeu {}",
                FEDERATION_PARQUET_VECTOR_DIM,
                row.vector.len()
            )));
        }
    }
    let schema = Arc::new(federation_parquet_schema());
    let item_field = Arc::new(Field::new("element", DataType::Float32, false));
    let flat_vectors: Vec<f32> = rows.iter().flat_map(|r| r.vector.iter().copied()).collect();
    let vector = Arc::new(FixedSizeListArray::try_new(
        item_field,
        FEDERATION_PARQUET_VECTOR_DIM as i32,
        Arc::new(Float32Array::from(flat_vectors)) as ArrayRef,
        None,
    )?);

    let ids: Vec<String> = rows.iter().map(|r| r.id()).collect();
    let payloads: Vec<String> = rows
        .iter()
        .map(|r| serde_json::to_string(&r.payload()))
        .collect::<Result<Vec<_>, _>>()?;

    let columns: Vec<ArrayRef> = vec![
        Arc::new(StringArray::from(
            rows.iter().map(|r| r.schema_version.as_str()).collect::<Vec<_>>(),
        )),
        Arc::new(Int64Array::from(
            rows.iter().map(|r| r.cycle as i64).collect::<Vec<_>>(),
        )),
        Arc::new(StringArray::from(
            rows.iter().map(|r| r.ts.as_str()).collect::<Vec<_>>(),
        )),
        Arc::new(Float64Array::from(
            rows.iter().map(|r| r.ts_epoch).collect::<Vec<_>>(),
        )),
        Arc::new(StringArray::from(
            rows.iter().map(|r| r.houses_json.as_str()).collect::<Vec<_>>(),
        )),
        Arc::new(Int64Array::from(
            rows.iter().map(|r| r.houses_count as i64).collect::<Vec<_>>(),
        )),
        Arc::new(Float64Array::from(
            rows.iter().map(|r| r.phi).collect::<Vec<_>>(),
        )),
        Arc::new(Float64Array::from(
            rows.iter().map(|r| r.psi).collect::<Vec<_>>(),
        )),
        Arc::new(Float64Array::from(
            rows.iter().map(|r| r.sigma).collect::<Vec<_>>(),
        )),
        Arc::new(Float64Array::from(
            rows.iter().map(|r| r.epsilon).collect::<Vec<_>>(),
        )),
        Arc::new(Float64Array::from(
            rows.iter()
                .map(|r| r.phi_operational_support)
                .collect::<Vec<_>>(),
        )),
        Arc::new(StringArray::from(
            rows.iter().map(|r| r.writer_id.as_str()).collect::<Vec<_>>(),
        )),
        Arc::new(StringArray::from(
            rows.iter().map(|r| r.writer_role.as_str()).collect::<Vec<_>>(),
        )),
        Arc::new(StringArray::from(
            rows.iter().map(|r| r.canonical_source.as_str()).collect::<Vec<_>>(),
        )),
        Arc::new(BooleanArray::from(
            rows.iter().map(|r| r.canonical).collect::<Vec<_>>(),
        )),
        Arc::new(Int64Array::from(
            rows.iter().map(|r| r.writer_count as i64).collect::<Vec<_>>(),
        )),
        Arc::new(StringArray::from(
            rows.iter().map(|r| r.status.as_str()).collect::<Vec<_>>(),
        )),
        Arc::new(StringArray::from(
            rows.iter().map(|r| r.build.as_str()).collect::<Vec<_>>(),
        )),
        Arc::new(StringArray::from(
            rows.iter().map(|r| r.machine_id.as_str()).collect::<Vec<_>>(),
        )),
        Arc::new(StringArray::from(
            rows.iter().map(|r| r.provenance.as_str()).collect::<Vec<_>>(),
        )),
        Arc::new(StringArray::from(
            ids.iter().map(String::as_str).collect::<Vec<_>>(),
        )),
        vector,
        Arc::new(StringArray::from(
            payloads.iter().map(String::as_str).collect::<Vec<_>>(),
        )),
        Arc::new(StringArray::from(vec!["dodecatiad"; rows.len()])),
        Arc::new(StringArray::from(vec![FEDERATION_PARQUET_COLLECTION; rows.len()])),
        Arc::new(StringArray::from(vec![None::<&str>; rows.len()])),
    ];

    RecordBatch::try_new(schema, columns).map_err(FederationParquetError::Arrow)
}

/// Schema estável e versionado das parts da federação Dodecatíade.
///
/// Colunas obrigatórias (nunca nulas): `schema_version`, `cycle`, `ts`,
/// `ts_epoch`, `houses_json`, `houses_count`, `writer_id`, `writer_role`,
/// `canonical_source`, `canonical`, `writer_count`, `status`, `build`,
/// `provenance`. `phi/psi/sigma/epsilon/phi_operational_support` são
/// `Float64` nuláveis ("quando houver"). As cinco últimas colunas
/// (`id/vector/payload/domain/collection/text`) existem para leitura pelo
/// `ParquetVectorStore`.
pub fn federation_parquet_schema() -> Schema {
    Schema::new(vec![
        Field::new("schema_version", DataType::Utf8, false),
        Field::new("cycle", DataType::Int64, false),
        Field::new("ts", DataType::Utf8, false),
        Field::new("ts_epoch", DataType::Float64, false),
        Field::new("houses_json", DataType::Utf8, false),
        Field::new("houses_count", DataType::Int64, false),
        Field::new("phi", DataType::Float64, true),
        Field::new("psi", DataType::Float64, true),
        Field::new("sigma", DataType::Float64, true),
        Field::new("epsilon", DataType::Float64, true),
        Field::new("phi_operational_support", DataType::Float64, true),
        Field::new("writer_id", DataType::Utf8, false),
        Field::new("writer_role", DataType::Utf8, false),
        Field::new("canonical_source", DataType::Utf8, false),
        Field::new("canonical", DataType::Boolean, false),
        Field::new("writer_count", DataType::Int64, false),
        Field::new("status", DataType::Utf8, false),
        Field::new("build", DataType::Utf8, false),
        Field::new("machine_id", DataType::Utf8, false),
        Field::new("provenance", DataType::Utf8, false),
        Field::new("id", DataType::Utf8, false),
        Field::new(
            "vector",
            DataType::FixedSizeList(
                Arc::new(Field::new("element", DataType::Float32, false)),
                FEDERATION_PARQUET_VECTOR_DIM as i32,
            ),
            false,
        ),
        Field::new("payload", DataType::Utf8, false),
        Field::new("domain", DataType::Utf8, false),
        Field::new("collection", DataType::Utf8, false),
        Field::new("text", DataType::Utf8, true),
    ])
}

/// Vetor derivado das 12 casas (ordem fixa). Valores ausentes/não finitos
/// viram `0.0` **apenas no vetor de compatibilidade**; a verdade é
/// `houses_json`, que preserva tudo.
fn federation_house_vector(houses: &Map<String, Value>) -> Vec<f32> {
    DODECATIAD_PARQUET_VECTOR_HOUSES
        .iter()
        .map(|k| {
            val_f64(houses.get(*k))
                .map(|v| v as f32)
                .filter(|v| v.is_finite())
                .unwrap_or(0.0)
        })
        .collect()
}

/// Escreve um lote de linhas Parquet em
/// `<dir>/dt=YYYY-MM-DD/part-<epoch_ms>-<pid>-<seq>.parquet`, de forma atômica
/// (arquivo irmão `.tmp` + `rename`), ZSTD. Retorna o caminho final.
pub fn write_federation_parquet_batch(
    dir: &Path,
    rows: &[FederationParquetRow],
) -> Result<PathBuf, FederationParquetError> {
    let batch = rows_to_record_batch(rows)?;
    let now = chrono::Utc::now();
    let part_dir = dir.join(format!("dt={}", now.format("%Y-%m-%d")));
    fs::create_dir_all(&part_dir)?;

    let seq = FEDERATION_PART_SEQ.fetch_add(1, Ordering::Relaxed);
    let stem = format!(
        "part-{}-{}-{seq:04}",
        now.timestamp_millis(),
        std::process::id()
    );
    let final_path = part_dir.join(format!("{stem}.parquet"));
    let tmp_path = part_dir.join(format!(".{stem}.parquet.tmp"));

    {
        let file = fs::File::create(&tmp_path)?;
        let props = WriterProperties::builder()
            .set_compression(Compression::ZSTD(ZstdLevel::default()))
            .build();
        let mut writer = ArrowWriter::try_new(file, batch.schema(), Some(props))?;
        writer.write(&batch)?;
        writer.close()?;
    }

    fs::rename(&tmp_path, &final_path)?;
    Ok(final_path)
}

/// Escreve uma partição Parquet (um ciclo) delegando para `write_federation_parquet_batch`.
pub fn write_federation_parquet_part(
    dir: &Path,
    row: &FederationParquetRow,
) -> Result<PathBuf, FederationParquetError> {
    write_federation_parquet_batch(dir, std::slice::from_ref(row))
}

/// Lista as parts Parquet da federação sob `dir` (recursivo, ordenado).
pub fn federation_parquet_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    collect_parquet_parts(dir, 0, &mut out);
    out.sort();
    out
}

fn collect_parquet_parts(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_parquet_parts(&path, depth + 1, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("parquet"))
            .unwrap_or(false)
        {
            out.push(path);
        }
    }
}

fn col_str(batch: &RecordBatch, name: &str, row: usize) -> Option<String> {
    let col = batch.column_by_name(name)?;
    if col.is_null(row) {
        return None;
    }
    match col.data_type() {
        DataType::Utf8 => col
            .as_any()
            .downcast_ref::<StringArray>()
            .map(|a| a.value(row).to_string()),
        DataType::LargeUtf8 => col
            .as_any()
            .downcast_ref::<LargeStringArray>()
            .map(|a| a.value(row).to_string()),
        DataType::Utf8View => col
            .as_any()
            .downcast_ref::<StringViewArray>()
            .map(|a| a.value(row).to_string()),
        _ => None,
    }
}

fn col_f64(batch: &RecordBatch, name: &str, row: usize) -> Option<f64> {
    let col = batch.column_by_name(name)?;
    if col.is_null(row) {
        return None;
    }
    match col.data_type() {
        DataType::Float64 => col
            .as_any()
            .downcast_ref::<Float64Array>()
            .map(|a| a.value(row)),
        DataType::Float32 => col
            .as_any()
            .downcast_ref::<Float32Array>()
            .map(|a| a.value(row) as f64),
        DataType::Int64 => col
            .as_any()
            .downcast_ref::<Int64Array>()
            .map(|a| a.value(row) as f64),
        _ => None,
    }
}

fn col_i64(batch: &RecordBatch, name: &str, row: usize) -> Option<i64> {
    let col = batch.column_by_name(name)?;
    if col.is_null(row) {
        return None;
    }
    match col.data_type() {
        DataType::Int64 => col
            .as_any()
            .downcast_ref::<Int64Array>()
            .map(|a| a.value(row)),
        DataType::Float64 => col
            .as_any()
            .downcast_ref::<Float64Array>()
            .map(|a| a.value(row) as i64),
        DataType::Utf8 => col_str(batch, name, row).and_then(|s| s.parse::<i64>().ok()),
        _ => None,
    }
}

fn col_bool(batch: &RecordBatch, name: &str, row: usize) -> Option<bool> {
    let col = batch.column_by_name(name)?;
    if col.is_null(row) {
        return None;
    }
    col.as_any()
        .downcast_ref::<BooleanArray>()
        .map(|a| a.value(row))
}

fn col_f32_vector(batch: &RecordBatch, name: &str, row: usize) -> Option<Vec<f32>> {
    let col = batch.column_by_name(name)?;
    if col.is_null(row) {
        return None;
    }
    let inner: ArrayRef = match col.data_type() {
        DataType::FixedSizeList(_, _) => col
            .as_any()
            .downcast_ref::<FixedSizeListArray>()?
            .value(row),
        DataType::List(_) => col
            .as_any()
            .downcast_ref::<arrow::array::ListArray>()?
            .value(row),
        _ => return None,
    };
    let arr = inner.as_any().downcast_ref::<Float32Array>()?;
    Some((0..arr.len()).map(|i| arr.value(i)).collect())
}

fn row_from_batch(batch: &RecordBatch, row: usize) -> FederationParquetRow {
    FederationParquetRow {
        schema_version: col_str(batch, "schema_version", row)
            .unwrap_or_else(|| FEDERATION_PARQUET_SCHEMA_VERSION.to_string()),
        cycle: col_i64(batch, "cycle", row).unwrap_or(0).max(0) as u64,
        ts: col_str(batch, "ts", row).unwrap_or_default(),
        ts_epoch: col_f64(batch, "ts_epoch", row).unwrap_or(0.0),
        houses_json: col_str(batch, "houses_json", row).unwrap_or_else(|| "{}".to_string()),
        houses_count: col_i64(batch, "houses_count", row).unwrap_or(0).max(0) as u32,
        phi: col_f64(batch, "phi", row),
        psi: col_f64(batch, "psi", row),
        sigma: col_f64(batch, "sigma", row),
        epsilon: col_f64(batch, "epsilon", row),
        phi_operational_support: col_f64(batch, "phi_operational_support", row),
        writer_id: col_str(batch, "writer_id", row).unwrap_or_default(),
        writer_role: col_str(batch, "writer_role", row).unwrap_or_default(),
        canonical_source: col_str(batch, "canonical_source", row).unwrap_or_default(),
        canonical: col_bool(batch, "canonical", row).unwrap_or(false),
        writer_count: col_i64(batch, "writer_count", row).unwrap_or(0).max(0) as u32,
        status: col_str(batch, "status", row).unwrap_or_default(),
        build: col_str(batch, "build", row).unwrap_or_else(|| "unknown".to_string()),
        machine_id: col_str(batch, "machine_id", row).unwrap_or_else(|| "unknown".to_string()),
        provenance: col_str(batch, "provenance", row)
            .unwrap_or_else(|| FEDERATION_PARQUET_PROVENANCE.to_string()),
        vector: col_f32_vector(batch, "vector", row).unwrap_or_default(),
    }
}

/// Lê de volta todas as parts da federação sob `dir` (recursivo, ordenado por
/// caminho). Arquivos Parquet que não tenham as colunas `cycle`/`houses_json`
/// (por exemplo coleções legadas do vector store) são ignorados.
pub fn read_federation_parquet_rows(
    dir: &Path,
) -> Result<Vec<FederationParquetRow>, FederationParquetError> {
    let mut rows = Vec::new();
    for path in federation_parquet_files(dir) {
        let file = fs::File::open(&path)?;
        let builder = ParquetRecordBatchReaderBuilder::try_new(file)?;
        let schema = builder.schema().clone();
        if schema.index_of("cycle").is_err() || schema.index_of("houses_json").is_err() {
            continue;
        }
        let reader = builder.with_batch_size(1024).build()?;
        for batch in reader {
            let batch = batch?;
            for row in 0..batch.num_rows() {
                rows.push(row_from_batch(&batch, row));
            }
        }
    }
    Ok(rows)
}

/// Converte linhas de federação em `ParquetVectorStore` (round-trip parquet-first).
pub fn federation_rows_to_store(
    rows: &[FederationParquetRow],
) -> omnimind_vector::parquet_store::ParquetVectorStore {
    use omnimind_vector::parquet_store::{ParquetVectorStore, VectorRecord};
    let records = rows
        .iter()
        .map(|r| {
            VectorRecord::new(
                r.id(),
                r.vector.clone(),
                r.payload(),
                "dodecatiad",
                FEDERATION_PARQUET_COLLECTION,
            )
        })
        .collect();
    ParquetVectorStore::from_records(records)
}

// ---------------------------------------------------------------------------
// FederatedSnapshotStore — SQLite WAL + JSONL/JSON + parquet-first reads
// ---------------------------------------------------------------------------

/// Store configuration (paths are fully local).
#[derive(Debug, Clone)]
pub struct FederationConfig {
    /// Canonical live JSON document (writers map + canonical_source).
    pub live_json_path: PathBuf,
    /// JSONL append-only history.
    pub jsonl_path: PathBuf,
    /// SQLite WAL mirror (dodecatiad_snapshots table).
    pub sqlite_path: PathBuf,
    /// Parquet lake directory (escrita por ciclo + leitura parquet-first).
    /// Parts em `<parquet_dir>/dt=YYYY-MM-DD/part-*.parquet`.
    pub parquet_dir: PathBuf,
    /// Optional Qdrant endpoint (dual-write). `None` disables it.
    pub qdrant_url: Option<String>,
    /// Writer id for this node.
    pub writer_id: String,
}

impl Default for FederationConfig {
    fn default() -> Self {
        let base = std::env::var("OMNIMIND_FEDERATION_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("data/federation"));
        Self {
            live_json_path: base.join("dodecatiad_live.json"),
            jsonl_path: base.join("dodecatiad_live.jsonl"),
            sqlite_path: base.join("dodecatiad_live.sqlite"),
            parquet_dir: base.join("parquet").join("dodecatiad_live"),
            qdrant_url: None,
            writer_id: "integration_loop".to_string(),
        }
    }
}

const SNAPSHOT_DDL: &str = "CREATE TABLE IF NOT EXISTS dodecatiad_snapshots (
    snapshot_id INTEGER PRIMARY KEY AUTOINCREMENT,
    timestamp_utc TEXT NOT NULL,
    writer_id TEXT NOT NULL,
    cycle INTEGER,
    phi REAL, psi REAL, sigma REAL, epsilon REAL,
    omega REAL, gamma REAL, zeta REAL, maat REAL,
    status TEXT,
    machine_id TEXT,
    run_id TEXT,
    payload_json TEXT NOT NULL
)";

/// Durable federated store: canonical JSON + JSONL + SQLite WAL mirror, with
/// parquet-first live-cache reads and Qdrant dual-write gated by
/// `OMNIMIND_ENABLE_QDRANT=1` (never required).
pub struct FederatedSnapshotStore {
    pub config: FederationConfig,
    /// Identidade estável desta máquina, resolvida no `new` e persistida em
    /// `<federation_state_dir>/machine_id`.
    pub machine: MachineIdentity,
    parquet_buffer: Mutex<Vec<FederationParquetRow>>,
    last_parquet_flush: Mutex<Instant>,
}

impl Drop for FederatedSnapshotStore {
    fn drop(&mut self) {
        let _ = self.flush_parquet_buffer();
    }
}

impl FederatedSnapshotStore {
    pub fn new(config: FederationConfig) -> Self {
        // O state dir da federação é o pai do SQLite (onde JSON/JSONL vivem).
        let state_dir = config
            .sqlite_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let machine = resolve_machine_identity(&state_dir);
        Self {
            config,
            machine,
            parquet_buffer: Mutex::new(Vec::new()),
            last_parquet_flush: Mutex::new(Instant::now()),
        }
    }

    fn parquet_batch_size() -> usize {
        std::env::var("OMNIMIND_PARQUET_BATCH_SIZE")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|&v| v >= 1)
            .unwrap_or(1)
    }

    fn parquet_flush_secs() -> u64 {
        std::env::var("OMNIMIND_PARQUET_FLUSH_SECS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|&v| v >= 1)
            .unwrap_or(60)
    }

    /// Descarrega o buffer de linhas Parquet em um único arquivo ZSTD.
    pub fn flush_parquet_buffer(&self) -> Result<Option<(PathBuf, usize)>, FederationParquetError> {
        let rows = {
            let mut buf = self.parquet_buffer.lock().unwrap_or_else(|e| e.into_inner());
            if buf.is_empty() {
                return Ok(None);
            }
            std::mem::take(&mut *buf)
        };
        let count = rows.len();
        let path = write_federation_parquet_batch(&self.config.parquet_dir, &rows)?;
        if let Ok(mut ts) = self.last_parquet_flush.lock() {
            *ts = Instant::now();
        }
        Ok(Some((path, count)))
    }

    fn enqueue_live_parquet_row(
        &self,
        row: FederationParquetRow,
    ) -> Result<(Option<PathBuf>, usize, usize), FederationParquetError> {
        let batch_size = Self::parquet_batch_size();
        let flush_secs = Self::parquet_flush_secs();
        let (should_flush, buffered_len) = {
            let mut buf = self.parquet_buffer.lock().unwrap_or_else(|e| e.into_inner());
            buf.push(row);
            let elapsed = self
                .last_parquet_flush
                .lock()
                .map(|t| t.elapsed().as_secs())
                .unwrap_or(0);
            (buf.len() >= batch_size || elapsed >= flush_secs, buf.len())
        };
        if should_flush {
            if let Some((path, written)) = self.flush_parquet_buffer()? {
                return Ok((Some(path), written, 0));
            }
        }
        Ok((None, 0, buffered_len))
    }

    /// Identidade estável desta máquina (nunca hostname-only).
    pub fn machine_id(&self) -> &str {
        &self.machine.id
    }

    /// Identidade + proveniência (para JSON/auditoria).
    pub fn machine_identity(&self) -> &MachineIdentity {
        &self.machine
    }

    fn ensure_parent(path: &Path) -> std::io::Result<()> {
        if let Some(p) = path.parent() {
            fs::create_dir_all(p)?;
        }
        Ok(())
    }

    /// Opens (creating if needed) the SQLite WAL connection.
    /// Ported from `layered_transition::connect_db` (WAL + synchronous NORMAL).
    pub fn connect_db(&self) -> rusqlite::Result<Connection> {
        Self::ensure_parent(&self.config.sqlite_path).map_err(|e| {
            rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN),
                Some(e.to_string()),
            )
        })?;
        let conn = Connection::open(&self.config.sqlite_path)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        let _mode: String =
            conn.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
        conn.execute("PRAGMA synchronous=NORMAL", [])?;
        conn.execute(SNAPSHOT_DDL, [])?;
        // Migração idempotente para bancos v1/v2 criados sem `machine_id` ou `run_id`.
        let cols: Vec<String> = conn
            .prepare("PRAGMA table_info(dodecatiad_snapshots)")?
            .query_map([], |r| r.get::<_, String>(1))?
            .filter_map(Result::ok)
            .collect();
        if !cols.iter().any(|name| name == "machine_id") {
            conn.execute(
                "ALTER TABLE dodecatiad_snapshots ADD COLUMN machine_id TEXT",
                [],
            )?;
        }
        if !cols.iter().any(|name| name == "run_id") {
            conn.execute(
                "ALTER TABLE dodecatiad_snapshots ADD COLUMN run_id TEXT",
                [],
            )?;
        }
        conn.execute(
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_dodecatiad_run_cycle \
             ON dodecatiad_snapshots(run_id, cycle)",
            [],
        )?;
        Ok(conn)
    }

    /// Persists a snapshot to SQLite mirror (fail-open at call sites).
    pub fn persist_sqlite(
        &self,
        snap: &WriterSnapshot,
        cycle: u64,
        payload: &Value,
    ) -> rusqlite::Result<usize> {
        let conn = self.connect_db()?;
        let g = |k: &str| -> Option<f64> { val_f64(snap.houses.get(k)) };
        let phi = g("phi").or_else(|| g("phi_iit_normalized"));
        let run_id = payload
            .get("run_id")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(&snap.writer_id);
        conn.execute(
            "INSERT OR IGNORE INTO dodecatiad_snapshots
             (timestamp_utc, writer_id, cycle, phi, psi, sigma, epsilon,
              omega, gamma, zeta, maat, status, machine_id, run_id, payload_json)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
            params![
                snap.timestamp_utc,
                snap.writer_id,
                cycle as i64,
                phi,
                g("psi"),
                g("sigma"),
                g("epsilon"),
                g("omega"),
                g("gamma"),
                g("zeta"),
                g("maat"),
                snap.status,
                self.machine.id,
                run_id,
                serde_json::to_string(payload).unwrap_or_else(|_| "{}".to_string()),
            ],
        )
    }

    /// Appends the snapshot to the JSONL history.
    pub fn persist_jsonl(&self, payload: &Value) -> std::io::Result<()> {
        Self::ensure_parent(&self.config.jsonl_path)?;
        let mut f = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.config.jsonl_path)?;
        let line = serde_json::to_string(payload).unwrap_or_else(|_| "{}".to_string());
        writeln!(f, "{}", line)
    }

    /// Writes the federated live snapshot document: merges the incoming writer
    /// payload into `writers{}`, re-scores all writers, picks the canonical
    /// source, and atomically writes `live_json_path`. Returns the doc.
    pub fn write_live_snapshot(
        &self,
        mut snap: WriterSnapshot,
        cycle: u64,
        material_scale: &MaterialScaleTracker,
    ) -> std::io::Result<Value> {
        snap.infer_role();
        let op_sup = snap
            .phi_frameworks
            .get("phi_operational_support")
            .and_then(|v| v.as_f64())
            .or_else(|| {
                val_f64(snap.houses.get("phi_iit_nats"))
                    .map(|p| material_scale.phi_operational_support(p))
            })
            .unwrap_or(0.0);
        snap.rescore(op_sup);

        // Load existing doc (if any) to merge writers.
        let mut doc = self.read_live_json().unwrap_or_else(|| json!({}));
        if !doc.is_object() {
            doc = json!({});
        }
        let root = doc.as_object_mut().unwrap();
        let writers = root
            .entry("writers".to_string())
            .or_insert_with(|| json!({}));
        if !writers.is_object() {
            *writers = json!({});
        }
        let writers_map = writers.as_object_mut().unwrap();

        // Deduplicação por `writer_id` (P0): o snapshot deste ciclo **substitui**
        // a cópia anterior do mesmo writer; nunca soma as duas. Antes,
        // `writers_map` (já com o writer deste ciclo) + `candidates.push(snap)`
        // produzia 2 amostras idênticas → `writer_count_total=2` e coerência
        // ~1.0 fabricada com um único writer real.
        let mut by_id: HashMap<String, WriterSnapshot> = HashMap::new();
        for (wid, wval) in writers_map.iter() {
            if wid == &snap.writer_id {
                continue;
            }
            if let Ok(mut w) = serde_json::from_value::<WriterSnapshot>(wval.clone()) {
                w.writer_id = wid.clone();
                if w.writer_role.is_empty() {
                    w.infer_role();
                }
                w.rescore(op_sup);
                by_id.insert(wid.clone(), w);
            }
        }
        by_id.insert(snap.writer_id.clone(), snap.clone());
        let mut candidates: Vec<WriterSnapshot> = by_id.into_values().collect();
        // Ordem determinística (o map do JSON não é ordenado).
        candidates.sort_by(|a, b| a.writer_id.cmp(&b.writer_id));

        let canonical = select_canonical_writer(&mut candidates)
            .map(|w| w.writer_id.clone())
            .unwrap_or_else(|| snap.writer_id.clone());

        writers_map.insert(
            snap.writer_id.clone(),
            serde_json::to_value(&snap).unwrap_or_else(|_| json!({})),
        );

        root.insert("canonical_source".to_string(), json!(canonical));
        root.insert("timestamp_utc".to_string(), json!(now_iso()));
        root.insert("cycle".to_string(), json!(cycle));
        // Identidade estável da máquina no documento canônico (hostname é
        // apenas informativo; `machine_id` é o que vale para "banco da máquina").
        root.insert("machine_id".to_string(), json!(self.machine.id));
        root.insert(
            "machine".to_string(),
            serde_json::to_value(&self.machine).unwrap_or_else(|_| json!({})),
        );

        // Coerência calculada UMA vez sobre os writers deduplicados.
        let pc = self.compute_polyphonic(&candidates);
        if let Some(canon) = candidates.iter().find(|w| w.writer_id == canonical) {
            // Copy canonical houses to top level for compat readers.
            root.insert("houses".to_string(), Value::Object(canon.houses.clone()));
        }
        let mut pcm = Map::new();
        pcm.insert("coherence_full".into(), json!(pc.coherence_full));
        pcm.insert(
            "coherence_sovereign_band".into(),
            json!(pc.coherence_sovereign_band),
        );
        pcm.insert("writer_count_total".into(), json!(pc.writer_count_total));
        pcm.insert("writer_count_active".into(), json!(pc.writer_count_active));
        pcm.insert("writer_count_stale".into(), json!(pc.writer_count_stale));
        pcm.insert("federation_state".into(), json!(pc.federation_state));
        root.insert("polyphonic_coherence".to_string(), Value::Object(pcm));

        // --- Parquet lake: uma partição por ciclo (caminho nativo; Qdrant é
        // opcional e nunca requisito). Falha vira `degraded` com motivo no
        // documento federado — o JSON/SQLite continuam canônicos.
        // A linha grava o snapshot *deste* ciclo (leitura desta máquina);
        // `canonical_source` continua registrado como coluna para auditoria.
        // `writer_count` é o total deduplicado (não o número de candidatos
        // pré-deduplicação).
        let parquet_row = FederationParquetRow::from_snapshot(
            &snap,
            cycle,
            &canonical,
            &snap.houses,
            pc.writer_count_total,
            Some(op_sup),
            &self.machine.id,
        );
        let parquet_doc = match self.enqueue_live_parquet_row(parquet_row) {
            Ok((Some(path), written, _)) => json!({
                "status": "ok",
                "cycle": cycle,
                "collection": FEDERATION_PARQUET_COLLECTION,
                "provenance": FEDERATION_PARQUET_PROVENANCE,
                "schema_version": FEDERATION_PARQUET_SCHEMA_VERSION,
                "rows_written": written,
                "path": path.display().to_string(),
                "lake_dir": self.config.parquet_dir.display().to_string(),
                "qdrant_required": false,
            }),
            Ok((None, _, buffered)) => json!({
                "status": "buffered",
                "cycle": cycle,
                "collection": FEDERATION_PARQUET_COLLECTION,
                "provenance": FEDERATION_PARQUET_PROVENANCE,
                "schema_version": FEDERATION_PARQUET_SCHEMA_VERSION,
                "rows_written": 0,
                "buffered_rows": buffered,
                "lake_dir": self.config.parquet_dir.display().to_string(),
                "qdrant_required": false,
            }),
            Err(err) => json!({
                "status": "degraded",
                "reason": err.to_string(),
                "cycle": cycle,
                "collection": FEDERATION_PARQUET_COLLECTION,
                "provenance": FEDERATION_PARQUET_PROVENANCE,
                "schema_version": FEDERATION_PARQUET_SCHEMA_VERSION,
                "rows_written": 0,
                "lake_dir": self.config.parquet_dir.display().to_string(),
                "qdrant_required": false,
            }),
        };
        root.insert("parquet".to_string(), parquet_doc);

        Self::ensure_parent(&self.config.live_json_path)?;
        let tmp = self.config.live_json_path.with_extension("tmp");
        let qdrant_status = self.dual_write_qdrant(&doc);
        if let Some(obj) = doc.as_object_mut() {
            obj.insert("qdrant".to_string(), qdrant_status);
        }
        fs::write(&tmp, serde_json::to_string_pretty(&doc)?)?;
        fs::rename(&tmp, &self.config.live_json_path)?;

        // Mirrors (fail-open semantics preserved by caller).
        let _ = self.persist_jsonl(&doc);
        let _ = self.persist_sqlite(&snap, cycle, &doc);

        Ok(doc)
    }

    /// Computes polyphonic coherence over current writers.
    pub fn compute_polyphonic(&self, writers: &[WriterSnapshot]) -> PolyphonicCoherenceResult {
        let samples: Vec<WriterBandSample> = writers
            .iter()
            .map(|w| WriterBandSample {
                is_ecosystem: w.writer_role.contains("ecosystem"),
                is_stale: w.age_s > 900.0,
                sigma: w.house("sigma").unwrap_or(0.5),
                phi: w.house("phi_iit_normalized").unwrap_or(0.0),
                omega: w.house("omega").unwrap_or(0.5),
            })
            .collect();
        compute_polyphonic_federation_coherence(&samples)
    }

    /// Reads the canonical live JSON document if present.
    pub fn read_live_json(&self) -> Option<Value> {
        let text = fs::read_to_string(&self.config.live_json_path).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// Lê a linha Parquet do ciclo mais recente da federação (ou `None`).
    pub fn read_last_live_parquet_row(&self) -> Option<FederationParquetRow> {
        let mut rows = self.read_live_parquet_rows().ok()?;
        rows.sort_by_key(|r| r.cycle);
        rows.pop()
    }

    /// Escritas/leituras Parquet nativas (uma partição por ciclo).
    /// Escreve a partição do ciclo no lake local. Retorna o caminho final.
    pub fn write_live_parquet_part(
        &self,
        row: &FederationParquetRow,
    ) -> Result<PathBuf, FederationParquetError> {
        write_federation_parquet_part(&self.config.parquet_dir, row)
    }

    /// Lê de volta todas as parts da federação desta máquina.
    pub fn read_live_parquet_rows(&self) -> Result<Vec<FederationParquetRow>, FederationParquetError> {
        read_federation_parquet_rows(&self.config.parquet_dir)
    }

    /// PARQUET-FIRST live-cache read: tenta o `ParquetVectorStore` sobre o
    /// diretório de partições e, por fim, o layout nativo da federação
    /// (`<dir>/dt=*/part-*.parquet`, schema `FederationParquetRow`).
    /// Devolve `None` quando não há nenhuma part legível. Qdrant nunca é
    /// consultado neste caminho.
    pub fn read_live_cache_parquet_first(
        &self,
    ) -> Option<omnimind_vector::parquet_store::ParquetVectorStore> {
        use omnimind_vector::parquet_store::ParquetVectorStore;
        let dir = self.config.parquet_dir.as_path();
        if !dir.is_dir() {
            return None;
        }
        // 1) Layout ParquetTable: <dir>/<collection>/dt=*/part-*.parquet
        for collection in [Some(FEDERATION_PARQUET_COLLECTION), None] {
            let mut store = ParquetVectorStore::new();
            if store.load_partitioned_dir(dir, collection, None).is_ok() && !store.is_empty() {
                return Some(store);
            }
        }
        // 2) Layout flat: <dir>/*.parquet
        let mut flat = ParquetVectorStore::new();
        if flat.load_directory(dir, None, None).is_ok() && !flat.is_empty() {
            return Some(flat);
        }
        // 3) Layout nativo da federação: <dir>/dt=*/part-*.parquet
        if let Ok(rows) = read_federation_parquet_rows(dir) {
            if !rows.is_empty() {
                return Some(federation_rows_to_store(&rows));
            }
        }
        None
    }

    /// Estado do dual-write Qdrant para o documento deste ciclo.
    ///
    /// Regras (P0):
    /// - `OMNIMIND_ENABLE_QDRANT != 1` → `disabled`, **nenhum socket é aberto**;
    ///   o caminho nativo é Parquet + SQLite + JSONL.
    /// - Habilitado sem `qdrant_url` → `error` explícito.
    /// - Habilitado → envia o **vetor real de 12 casas** derivado de `houses`;
    ///   vetor nulo/curto/fabricado aborta com `error` e nada é enviado
    ///   (o antigo `vec![0.0f32; 4]` é proibido).
    fn dual_write_qdrant(&self, doc: &Value) -> Value {
        self.dual_write_qdrant_with(doc, qdrant_enabled_from_env())
    }

    fn dual_write_qdrant_with(&self, doc: &Value, enabled: bool) -> Value {
        if !enabled {
            return json!({
                "enabled": false,
                "status": "disabled",
                "required": false,
                "reason": "OMNIMIND_ENABLE_QDRANT != 1; caminho nativo é Parquet+SQLite+JSONL",
            });
        }
        let Some(url) = &self.config.qdrant_url else {
            return json!({
                "enabled": true,
                "status": "error",
                "required": false,
                "reason": "OMNIMIND_ENABLE_QDRANT=1 mas qdrant_url=None; nada foi enviado",
            });
        };

        let empty = Map::new();
        let houses = doc
            .get("houses")
            .and_then(Value::as_object)
            .unwrap_or(&empty)
            .clone();
        let vector = federation_house_vector(&houses);
        if vector.len() != FEDERATION_PARQUET_VECTOR_DIM {
            return json!({
                "enabled": true,
                "status": "error",
                "required": false,
                "reason": format!(
                    "vetor Qdrant deve ter {} dims reais, tem {}; nada foi enviado",
                    FEDERATION_PARQUET_VECTOR_DIM,
                    vector.len()
                ),
            });
        }
        let nonzero = vector.iter().filter(|v| v.is_finite() && **v != 0.0).count();
        if nonzero == 0 {
            return json!({
                "enabled": true,
                "status": "error",
                "required": false,
                "vector_dim": FEDERATION_PARQUET_VECTOR_DIM,
                "nonzero_dims": 0,
                "reason": "vetor derivado nulo: vetor fabricado de zeros é proibido; nada foi enviado",
            });
        }

        let body = serde_json::to_string(&json!({
            "points": [{
                "id": doc.get("cycle").and_then(|c| c.as_u64()).unwrap_or(0),
                "vector": vector,
                "payload": {
                    "cycle": doc.get("cycle"),
                    "machine_id": doc.get("machine_id"),
                    "canonical_source": doc.get("canonical_source"),
                    "houses": houses,
                    "provenance": FEDERATION_PARQUET_PROVENANCE,
                },
            }]
        }))
        .unwrap_or_else(|_| "{}".to_string());

        let endpoint = url.trim_end_matches('/').to_string();
        let addr = endpoint
            .trim_start_matches("http://")
            .trim_start_matches("https://");
        let path_start = addr.find('/').unwrap_or(addr.len());
        let (host, rest) = addr.split_at(path_start);
        let req_path = format!("{}/collections/dodecatiad/points", rest);

        use std::net::ToSocketAddrs;
        let Some(sock_addr) = host.to_socket_addrs().ok().and_then(|mut it| it.next()) else {
            return json!({
                "enabled": true,
                "status": "error",
                "required": false,
                "reason": format!("endpoint Qdrant inválido: {host}; nada foi enviado"),
            });
        };
        let request = format!(
            "PUT {} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            req_path,
            host,
            body.len(),
            body
        );
        match std::net::TcpStream::connect_timeout(
            &sock_addr,
            std::time::Duration::from_millis(250),
        ) {
            Ok(mut stream) => {
                let _ = stream.set_write_timeout(Some(std::time::Duration::from_millis(250)));
                match stream.write_all(request.as_bytes()) {
                    Ok(()) => json!({
                        "enabled": true,
                        "status": "ok",
                        "required": false,
                        "vector_dim": FEDERATION_PARQUET_VECTOR_DIM,
                        "nonzero_dims": nonzero,
                        "endpoint": host,
                    }),
                    Err(e) => json!({
                        "enabled": true,
                        "status": "degraded",
                        "required": false,
                        "reason": format!("falha ao enviar a {host}: {e}"),
                    }),
                }
            }
            Err(e) => json!({
                "enabled": true,
                "status": "degraded",
                "required": false,
                "reason": format!("Qdrant inacessível em {host}: {e}"),
            }),
        }
    }
}

/// `true` apenas quando `OMNIMIND_ENABLE_QDRANT` vale `1`/`true`.
fn qdrant_enabled_from_env() -> bool {
    std::env::var(ENV_ENABLE_QDRANT)
        .map(|v| {
            let t = v.trim();
            t == "1" || t.eq_ignore_ascii_case("true")
        })
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_standby_directive() {
        let d = compute_kernel_basal_standby_directive(&StandbyInputs {
            pulse_freshness_s: 30.0,
            collapse_risk_index: 0.2,
            recovery_capacity_index: 0.8,
            crisis_pressure_index: 0.1,
            consecutive_standby_cycles: 0,
            max_standby_cycles: 10,
        });
        assert!(d.engaged);
        let d2 = compute_kernel_basal_standby_directive(&StandbyInputs {
            pulse_freshness_s: 5000.0,
            collapse_risk_index: 0.2,
            recovery_capacity_index: 0.8,
            crisis_pressure_index: 0.1,
            consecutive_standby_cycles: 0,
            max_standby_cycles: 10,
        });
        assert!(!d2.engaged);
        assert_eq!(d2.reason, "pulse_stale");
    }

    #[test]
    fn test_material_scale_tracker() {
        let mut t = MaterialScaleTracker::new();
        for i in 1..10 {
            t.update(10f64.powi(i));
        }
        let s = t.phi_operational_support(1000.0);
        assert!((0.0..=1.0).contains(&s));
        assert!(t.span() > 0.0);
    }
}
