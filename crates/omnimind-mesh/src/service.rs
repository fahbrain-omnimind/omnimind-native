// SPDX-License-Identifier: Apache-2.0
//! Serviço de runtime da malha 464D (`omnimind-mesh-service`).
//!
//! Implementa `docs/RUNTIME_CONTRACT.md`: processo próprio, `state.sqlite`
//! (WAL, `synchronous=NORMAL`), `metrics.json` atômico, CLI
//! `--ticks/--interval-ms/--state-dir/--once/--status`, encerramento gracioso
//! em SIGTERM/SIGINT com código 0.
//!
//! Cada ciclo:
//! 1. coleta telemetria real da máquina (`/proc/stat`, `/proc/meminfo`,
//!    `/proc/loadavg`, `nvidia-smi`);
//! 2. aplica o operador INRC do ciclo (rotação R, N, C, I) sobre o estado
//!    estruturado do kilombo (15 sub-redes, 464 = 368 + 96) e evolui a
//!    dinâmica limitada dirigida por essa telemetria;
//! 3. compõe `z_t` (464), mede contratos de bloco (`N²`, `R²`, `C` basal/
//!    Lipschitz) e contratos lineares (`res_N2`/`res_RC`/`w_orth`), além da
//!    projeção 464↔64;
//! 4. calcula o contrato de loss/falso self do ciclo ([`crate::loss`]):
//!    `loss_local`/`loss_max`/`loss_normalized ∈ [0,1]`, dominância clampada,
//!    regime, confiança operacional e warnings;
//! 5. persiste o ciclo em `mesh_cycles` + `service_metrics` e numa partição
//!    Parquet (com verificação de round-trip da própria partição);
//! 6. publica `metrics.json` (incluindo `domain.loss`).
//!
//! Sem telemetria real o ciclo é `degraded` com motivo explícito; contrato
//! algébrico violado é falha de ciclo (nunca silenciada).

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use omnimind_service_cli::{ArgScanner, CommonArgs};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Map, Value};

use crate::algebra;
use crate::loss::{self, LossReport};
use crate::mesh::{Mesh464, MeshMetrics, DIM, PROJ_DIM, RESIDUAL_ATOL, SEED_W};
use crate::parquet_lake::{self, LakeSummary};
use crate::store::{self, CycleRecord};
use crate::structure::{
    blocks as mesh_blocks, BlockClass, BlockContracts, CycleDrive, Geometry, StructuredMesh,
    StructuredState, CLINICAL_DIM, N_BLOCKS, REGULATORY_DIM, TOTAL_DIM,
};
use crate::telemetry::{self, CpuMeter, Telemetry};
use crate::vector::{self, MachineId, VectorContracts, VectorPayload};

/// Nome canônico do serviço.
pub const SERVICE_NAME: &str = "omnimind-mesh-service";
/// Diretório de estado padrão do contrato de runtime.
pub const DEFAULT_STATE_DIR: &str = "/tmp/omnimind/run/mesh";
/// Arquivo SQLite de estado.
pub const DB_FILE: &str = "state.sqlite";
/// Arquivo de métricas.
pub const METRICS_FILE: &str = "metrics.json";

/// Erros do serviço.
#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    /// I/O.
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    /// SQLite.
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// JSON.
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    /// Lake Parquet.
    #[error("parquet: {0}")]
    Lake(#[from] parquet_lake::LakeError),
    /// Malha.
    #[error("malha: {0}")]
    Mesh(#[from] crate::mesh::MeshError),
    /// Banco de estado.
    #[error("store: {0}")]
    Store(#[from] store::StoreError),
    /// Artefato do vetor 464D.
    #[error("vetor: {0}")]
    Vector(#[from] vector::VectorError),
    /// Uso incorreto da CLI.
    #[error("uso: {0}")]
    Usage(String),
    /// Contrato da malha violado (fatal).
    #[error("malha: {0}")]
    Malha(String),
}

// ---------------------------------------------------------------------------
// Sinais
// ---------------------------------------------------------------------------

static SHUTDOWN: AtomicBool = AtomicBool::new(false);
static SIGNALS: Once = Once::new();

extern "C" fn handle_signal(_sig: libc::c_int) {
    SHUTDOWN.store(true, Ordering::Release);
}

/// `true` quando SIGTERM/SIGINT (ou [`request_shutdown`]) pediu parada.
pub fn shutdown_requested() -> bool {
    SHUTDOWN.load(Ordering::Acquire)
}

/// Pede parada graciosa programaticamente (mesma via do sinal).
pub fn request_shutdown() {
    SHUTDOWN.store(true, Ordering::Release);
}

/// Limpa o pedido de parada (usado por testes in-process).
pub fn clear_shutdown() {
    SHUTDOWN.store(false, Ordering::Release);
}

/// Instala handlers de SIGTERM/SIGINT (idempotente).
pub fn install_signal_handlers() -> Result<(), ServiceError> {
    let mut result = Ok(());
    SIGNALS.call_once(|| {
        for sig in [libc::SIGTERM, libc::SIGINT] {
            let previous = unsafe {
                libc::signal(
                    sig,
                    handle_signal as extern "C" fn(libc::c_int) as usize as libc::sighandler_t,
                )
            };
            if previous == libc::SIG_ERR {
                result = Err(ServiceError::Usage(format!(
                    "não foi possível instalar handler para o sinal {sig}"
                )));
            }
        }
    });
    result
}

// ---------------------------------------------------------------------------
// Configuração / CLI
// ---------------------------------------------------------------------------

/// Configuração de execução.
#[derive(Debug, Clone)]
pub struct ServiceConfig {
    /// Número de ticks (`0` = infinito).
    pub ticks: u64,
    /// Intervalo entre ticks (ms).
    pub interval_ms: u64,
    /// Diretório de estado.
    pub state_dir: PathBuf,
    /// Semente de `W`.
    pub seed_w: u64,
    /// SQLite de âncora local (opcional).
    pub anchor_db: Option<PathBuf>,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            ticks: 0,
            interval_ms: 1000,
            state_dir: PathBuf::from(DEFAULT_STATE_DIR),
            seed_w: SEED_W,
            anchor_db: None,
        }
    }
}

impl ServiceConfig {
    /// Um ciclo e sai.
    pub fn once() -> Self {
        Self {
            ticks: 1,
            ..Self::default()
        }
    }

    /// Caminho do SQLite.
    pub fn db_path(&self) -> PathBuf {
        self.state_dir.join(DB_FILE)
    }

    /// Caminho do `metrics.json`.
    pub fn metrics_path(&self) -> PathBuf {
        self.state_dir.join(METRICS_FILE)
    }

    fn validate(&self) -> Result<(), ServiceError> {
        if self.interval_ms > 3_600_000 {
            return Err(ServiceError::Usage(
                "--interval-ms acima de 3600000 ms não é aceito".into(),
            ));
        }
        if self.state_dir.as_os_str().is_empty() {
            return Err(ServiceError::Usage("--state-dir vazio".into()));
        }
        Ok(())
    }
}

/// Comando parseado da CLI.
#[derive(Debug, Clone)]
pub enum ServiceCommand {
    /// Ajuda.
    Help,
    /// Status somente-leitura.
    Status {
        /// Diretório de estado.
        state_dir: PathBuf,
    },
    /// Hash de um artefato `z_464` (somente leitura, não escreve nada).
    VectorHash {
        /// Caminho do JSON (`mesh_z_464.json` ou equivalente).
        path: PathBuf,
    },
    /// Execução normal.
    Run(ServiceConfig),
}

/// Texto de ajuda.
pub fn usage_text() -> &'static str {
    "uso: omnimind-mesh-service [OPÇÕES]

  --ticks N          número de ciclos (0 = infinito; padrão 0)
  --interval-ms MS   intervalo entre ciclos em ms (padrão 1000)
  --state-dir PATH   diretório de estado (padrão /tmp/omnimind/run/mesh)
  --seed N           semente hexadecimal ou decimal de W (padrão 0x20261102)
  --anchor-db PATH   SQLite de âncora LOCAL desta máquina (opcional, fail-open)
  --once             roda um único ciclo e sai
  --status           imprime o status em JSON e sai, sem escrever nada
  --vector-sha PATH  imprime dimensão/ciclo/sha256 de um mesh_z_464.json (sem escrever)
  -h, --help         mostra esta ajuda

Cada ciclo publica z_464 em <state-dir>/mesh_z_464.json (atômico), em
mesh_vectors (SQLite), na coluna vector da partição Parquet e em
metrics.json → domain.vector."
}

fn parse_u64_any(v: &str) -> Option<u64> {
    let s = v.trim();
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).ok()
    } else {
        s.parse::<u64>().ok()
    }
}

/// Parse da CLI (idêntico em semântica ao contrato de runtime).
pub fn parse_args<I, S>(args: I) -> Result<ServiceCommand, ServiceError>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut scanner = ArgScanner::new(args);
    if scanner.is_help_requested() {
        return Ok(ServiceCommand::Help);
    }

    let mut cfg = ServiceConfig::default();
    let mut common = CommonArgs::with_defaults(DEFAULT_STATE_DIR);
    let mut tuning_seen = false;
    let mut vector_sha: Option<PathBuf> = None;

    while let Some(arg) = scanner.next_arg() {
        if common
            .handle(&arg, &mut scanner)
            .map_err(ServiceError::Usage)?
        {
            continue;
        }
        let mut take_value = |flag: &str| scanner.take_value(flag).map_err(ServiceError::Usage);
        match arg.as_str() {
            "--seed" => {
                let v = take_value("--seed")?;
                cfg.seed_w = parse_u64_any(&v)
                    .ok_or_else(|| ServiceError::Usage(format!("--seed inválido: {v}")))?;
                tuning_seen = true;
            }
            "--anchor-db" => {
                let v = take_value("--anchor-db")?;
                if v.is_empty() {
                    return Err(ServiceError::Usage("--anchor-db vazio".into()));
                }
                cfg.anchor_db = Some(PathBuf::from(v));
                tuning_seen = true;
            }
            "--vector-sha" => {
                let v = take_value("--vector-sha")?;
                if v.is_empty() {
                    return Err(ServiceError::Usage("--vector-sha vazio".into()));
                }
                vector_sha = Some(PathBuf::from(v));
            }
            other => {
                return Err(ServiceError::Usage(ArgScanner::unknown_argument(other)));
            }
        }
    }

    if let Some(path) = vector_sha {
        if common.ticks_seen()
            || common.interval_seen()
            || tuning_seen
            || common.once()
            || common.status_mode()
        {
            return Err(ServiceError::Usage(
                "--vector-sha é somente leitura e não combina com \
                 --ticks/--interval-ms/--seed/--anchor-db/--once/--status"
                    .into(),
            ));
        }
        return Ok(ServiceCommand::VectorHash { path });
    }

    if common.status_mode() {
        common
            .check_status_exclusivity(tuning_seen)
            .map_err(ServiceError::Usage)?;
        return Ok(ServiceCommand::Status {
            state_dir: common.state_dir().to_path_buf(),
        });
    }

    common.resolve_once().map_err(ServiceError::Usage)?;
    cfg.ticks = common.ticks();
    cfg.interval_ms = common.interval_ms();
    cfg.state_dir = common.state_dir().to_path_buf();

    // Fail-open auto-discovery of sibling `mesh_anchor.sqlite` when `--anchor-db` is omitted.
    if cfg.anchor_db.is_none() {
        if let Some(candidate) = cfg.state_dir.parent().map(|p| p.join("mesh_anchor.sqlite")) {
            if candidate.is_file() {
                cfg.anchor_db = Some(candidate);
            }
        }
    }

    cfg.validate()?;
    Ok(ServiceCommand::Run(cfg))
}

// ---------------------------------------------------------------------------
// Utilidades
// ---------------------------------------------------------------------------

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// SHA curto do build (injetado por `build.rs`; `unknown` sem git).
pub fn build_id() -> &'static str {
    option_env!("OMNIMIND_BUILD_SHA").unwrap_or("unknown")
}

/// Lê um artefato `mesh_z_464.json` e devolve dimensão, ciclo e SHA-256
/// recalculado — caminho do `--vector-sha` (somente leitura, `writes=0`).
pub fn read_vector_hash(path: &Path) -> Result<Value, ServiceError> {
    let published = vector::PublishedVector::read(path)?;
    published.verify()?;
    Ok(json!({
        "path": path.display().to_string(),
        "schema": published.schema,
        "dim": published.vector.len(),
        "cycle": published.cycle,
        "cycle_id": published.cycle_id,
        "run_id": published.run_id,
        "ts": published.ts,
        "machine_id": published.machine_id,
        "operator": published.operator,
        "sha256": {
            "vector": published.recomputed_sha256_vector(),
            "payload": published.recomputed_sha256_payload(),
            "published_vector": published.sha256_vector,
            "published_payload": published.sha256_payload,
            "from_le_hex": published.sha256_from_le_hex(),
            "hex_matches_values": published.hex_matches_values(),
            "matches": published.sha256_vector.is_some(),
        },
        "blocks": published.block_norms.len(),
        "contracts_ok": published.contracts.map(|c| c.ok),
        "loss": published.loss.clone(),
        "verified": true,
        "read_only": true,
        "writes": 0,
    }))
}

/// Escrita atômica (`.tmp` + fsync + rename + fsync do diretório).
pub fn atomic_write(path: &Path, body: &str) -> Result<(), ServiceError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = PathBuf::from(format!("{}.tmp", path.display()));
    {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(body.as_bytes())?;
        file.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    if let Some(parent) = path.parent() {
        if let Ok(dir) = fs::File::open(parent) {
            let _ = dir.sync_all();
        }
    }
    Ok(())
}

fn sleep_interruptible(total_ms: u64) -> bool {
    let mut remaining = total_ms;
    while remaining > 0 {
        if shutdown_requested() {
            return true;
        }
        let slice = remaining.min(20);
        std::thread::sleep(Duration::from_millis(slice));
        remaining -= slice;
    }
    shutdown_requested()
}

/// Métricas publicadas de um ciclo (começa `None` antes do 1º ciclo).
struct CycleView {
    record: CycleRecord,
    contracts: MeshMetrics,
    block_contracts: BlockContracts,
    parquet_verified: bool,
    telemetry_missing: Vec<&'static str>,
    /// `z_464` do ciclo (artefato + `mesh_vectors` + Parquet).
    vector: VectorPayload,
    /// Contrato de loss/falso self do ciclo.
    loss: LossReport,
    /// `true` somente depois da publicação atômica do artefato.
    vector_published: bool,
    /// Motivo quando a publicação do artefato falhou.
    vector_reason: Option<String>,
}

impl CycleView {
    /// Bloco `domain.vector` do `metrics.json`.
    fn vector_metrics(&self) -> Value {
        let p = &self.vector;
        let path = p
            .artifact_path
            .as_ref()
            .map(|x| x.display().to_string())
            .unwrap_or_default();
        let artifact_bytes = p
            .artifact_path
            .as_ref()
            .and_then(|x| fs::metadata(x).ok())
            .map(|m| m.len());
        json!({
            "published": self.vector_published,
            "path": if path.is_empty() { Value::Null } else { json!(path) },
            "file": vector::VECTOR_FILE,
            "schema": vector::VECTOR_SCHEMA,
            "cycle": p.cycle,
            "cycle_id": p.cycle_id,
            "run_id": p.run_id,
            "ts": p.ts,
            "published_at": p.published_at,
            "dim": p.vector.len(),
            "clinical_dim": vector::CLINICAL_DIM,
            "regulatory_dim": vector::REGULATORY_DIM,
            "bytes": {
                "vector_f64_le": vector::VECTOR_DIM * 8,
                "artifact": artifact_bytes,
            },
            "machine_id": p.machine_id,
            "machine_id_source": p.machine_source,
            "operator": p.operator,
            "sha256": {
                "vector": p.sha256_vector(),
                "payload": p.sha256_payload(),
                "blocks": p.sha256_blocks(),
            },
            "norms": {
                "l2": p.l2_norm(),
                "clinical": p.clinical_norm,
                "regulatory": p.regulatory_norm,
            },
            "block_norms": p.block_norms,
            "contracts": p.contracts.to_json(),
            "surfaces": {
                "json": vector::VECTOR_FILE,
                "sqlite": "mesh_vectors.vector_json",
                "parquet": "mesh_cycles.vector (fixed_size_list<f64,464>)",
                "metrics": "domain.vector",
            },
            "reason": self.vector_reason,
            "units": {"vector": "z_464", "sha256": "hex"},
        })
    }
}

/// Bloco `domain.vector` sem ciclo (publicação inicial/ausente).
fn empty_vector_metrics(reason: &str) -> Value {
    json!({
        "published": false,
        "path": Value::Null,
        "file": vector::VECTOR_FILE,
        "schema": vector::VECTOR_SCHEMA,
        "cycle": Value::Null,
        "cycle_id": Value::Null,
        "dim": vector::VECTOR_DIM,
        "clinical_dim": vector::CLINICAL_DIM,
        "regulatory_dim": vector::REGULATORY_DIM,
        "machine_id": Value::Null,
        "sha256": {"vector": Value::Null, "payload": Value::Null, "blocks": Value::Null},
        "norms": Value::Null,
        "block_norms": {},
        "contracts": Value::Null,
        "reason": reason,
        "units": {"vector": "z_464", "sha256": "hex"},
    })
}

/// Bloco `domain.loss` sem ciclo (nenhuma medição ainda).
fn empty_loss_metrics(reason: &str) -> Value {
    let mut doc = loss::neutral().to_json();
    if let Value::Object(map) = &mut doc {
        map.insert("reason".into(), json!(reason));
    }
    doc
}

/// Resumo da execução (retornado por [`run`]).
#[derive(Debug, Clone)]
pub struct RunSummary {
    /// Run lógico.
    pub run_id: String,
    /// Ciclos executados.
    pub cycles_total: u64,
    /// Ciclos com contratos ok.
    pub cycles_ok: u64,
    /// Ciclos degradados/falhos.
    pub cycles_failed: u64,
    /// Parada por sinal.
    pub stopped_by_signal: bool,
    /// Status final do run.
    pub run_status: String,
    /// Status publicado.
    pub status: String,
    /// Último erro.
    pub last_error: Option<String>,
    /// DB.
    pub db_path: PathBuf,
    /// Métricas.
    pub metrics_path: PathBuf,
    /// Lake.
    pub parquet: LakeSummary,
}

// ---------------------------------------------------------------------------
// Domínio
// ---------------------------------------------------------------------------

fn metric(value: Value, unit: &str, source: &str) -> Value {
    json!({ "value": value, "unit": unit, "source": source })
}

fn metric_or_null(value: Option<f64>, unit: &str, source: &str, reason: Option<&str>) -> Value {
    match value {
        Some(v) if v.is_finite() => metric(json!(v), unit, source),
        _ => json!({
            "value": Value::Null,
            "unit": unit,
            "source": source,
            "reason": reason.unwrap_or("sem medição disponível"),
        }),
    }
}

fn run_map(run_id: &str, run_status: &str, cfg: &ServiceConfig, cycles: u64) -> Value {
    json!({
        "run_id": run_id,
        "status": run_status,
        "cycles_total": cycles,
        "ticks_requested": if cfg.ticks == 0 { Value::Null } else { json!(cfg.ticks) },
        "interval_ms": cfg.interval_ms,
        "seed_w": format!("0x{:08x}", cfg.seed_w),
        "dim": DIM,
        "proj_dim": PROJ_DIM,
    })
}

fn build_domain(
    view: Option<&CycleView>,
    lake: &LakeSummary,
    run: Value,
    reason: Option<&str>,
    vector_doc: &Value,
) -> Value {
    let no_cycle = "nenhum ciclo executado ainda";
    let rec = view.map(|v| &v.record);
    let contracts = view.map(|v| v.contracts);

    let anchor_reason = view
        .map(|v| v.telemetry_missing.clone())
        .unwrap_or_default();

    let loss_doc = match view {
        Some(v) => v.loss.to_json(),
        None => empty_loss_metrics(reason.unwrap_or(no_cycle)),
    };

    let mut telemetry_obj = Map::new();
    telemetry_obj.insert(
        "cpu_busy_fraction".into(),
        metric_or_null(
            rec.and_then(|r| r.cpu_busy),
            "fraction_0_1",
            "/proc/stat (delta entre ciclos)",
            Some("primeira amostra não tem intervalo"),
        ),
    );
    telemetry_obj.insert(
        "ram_used_fraction".into(),
        metric_or_null(
            rec.and_then(|r| r.ram_used_fraction),
            "fraction_0_1",
            "/proc/meminfo (MemTotal-MemAvailable)",
            Some("sem /proc/meminfo"),
        ),
    );
    telemetry_obj.insert(
        "ram_total_mb".into(),
        metric_or_null(
            rec.and_then(|r| r.ram_total_mb),
            "mb",
            "/proc/meminfo:MemTotal",
            Some("sem /proc/meminfo"),
        ),
    );
    telemetry_obj.insert(
        "gpu_utilization_pct".into(),
        metric_or_null(
            rec.and_then(|r| r.gpu_util_pct),
            "percent_0_100",
            "nvidia-smi utilization.gpu",
            Some("GPU ausente (nvidia-smi indisponível)"),
        ),
    );
    telemetry_obj.insert(
        "gpu_memory_used_mb".into(),
        metric_or_null(
            rec.and_then(|r| r.gpu_mem_used_mb),
            "mb",
            "nvidia-smi memory.used",
            Some("GPU ausente (nvidia-smi indisponível)"),
        ),
    );
    telemetry_obj.insert(
        "gpu_memory_total_mb".into(),
        metric_or_null(
            rec.and_then(|r| r.gpu_mem_total_mb),
            "mb",
            "nvidia-smi memory.total",
            Some("GPU ausente (nvidia-smi indisponível)"),
        ),
    );
    telemetry_obj.insert(
        "gpu_temperature_c".into(),
        metric_or_null(
            rec.and_then(|r| r.gpu_temp_c),
            "celsius",
            "nvidia-smi temperature.gpu",
            Some("GPU ausente (nvidia-smi indisponível)"),
        ),
    );
    if !anchor_reason.is_empty() {
        telemetry_obj.insert(
            "missing_fields".into(),
            json!(anchor_reason.iter().map(|s| s.to_string()).collect::<Vec<_>>()),
        );
    }
    telemetry_obj.insert("state_source".into(), json!("machine_telemetry"));

    let (per_block, map_10d) = match rec {
        Some(r) => (
            serde_json::from_str::<Value>(&r.blocks_json).unwrap_or(Value::Null),
            serde_json::from_str::<Value>(&r.map10d_json).unwrap_or(Value::Null),
        ),
        None => (Value::Null, Value::Null),
    };

    json!({
        "structure": {
            "blocks_count": N_BLOCKS,
            "clinical_dim": CLINICAL_DIM,
            "regulatory_dim": REGULATORY_DIM,
            "clinical_norm": metric_or_null(rec.map(|r| r.clinical_norm), "l2_norm", "StructuredState::class_norm(Clinical)", reason),
            "regulatory_norm": metric_or_null(rec.map(|r| r.regulatory_norm), "l2_norm", "StructuredState::class_norm(Regulatory)", reason),
            "operator": match rec {
                Some(r) => json!({"value": r.operator, "source": "INRC rotation (R,N,C,I)"}),
                None => json!({"value": Value::Null, "source": "INRC rotation (R,N,C,I)", "reason": no_cycle}),
            },
            "n2_dev": metric_or_null(rec.map(|r| r.n2_dev), "max_abs", "StructuredMesh::contracts (N^2=I por bloco)", reason),
            "r2_dev": metric_or_null(rec.map(|r| r.r2_dev), "max_abs", "StructuredMesh::contracts (R^2=I por bloco)", reason),
            "c_fixed_point": metric_or_null(rec.map(|r| r.c_fixed_point), "max_abs", "StructuredMesh::contracts (C(basal)=basal)", reason),
            "c_lipschitz": metric_or_null(rec.map(|r| r.c_lipschitz), "ratio", "StructuredMesh::contracts (Lip(C)<=0.7)", reason),
            "contracts_ok": view.map(|v| v.block_contracts.ok()),
            "per_block": per_block,
            "map_10d": map_10d,
            "source": "SovereignPsychoanalyticMesh (kilombo) block layout",
            "reason": if view.is_none() { json!(no_cycle) } else { Value::Null },
        },

        "dim": metric(json!(DIM), "dimensions", "Mesh464::DIM"),
        "proj_dim": metric(json!(PROJ_DIM), "dimensions", "Mesh464::PROJ_DIM"),
        "norm_s": metric_or_null(rec.map(|r| r.norm_s), "l2_norm", "Mesh464::I(state)", reason),
        "norm_R": metric_or_null(rec.map(|r| r.norm_r), "l2_norm", "Mesh464::R(state)", reason),
        "norm_C": metric_or_null(rec.map(|r| r.norm_c), "l2_norm", "Mesh464::C(state)", reason),
        "norm_proj64": metric_or_null(rec.map(|r| r.norm_proj64), "l2_norm", "Mesh464::project_64", reason),
        "norm_lift": metric_or_null(rec.map(|r| r.norm_lift), "l2_norm", "Mesh464::project_464(project_64)", reason),
        "projection_residual": metric_or_null(rec.map(|r| r.projection_residual), "max_abs", "max|s - X64^T X64 s|", reason),
        "res_N2": metric_or_null(contracts.map(|c| c.res_n2), "max_abs", "Mesh464::contracts_for", reason),
        "res_RC": metric_or_null(contracts.map(|c| c.res_rc), "max_abs", "Mesh464::contracts_for", reason),
        "w_orth": metric_or_null(contracts.map(|c| c.w_orth), "max_abs", "max|W^T W - I|", reason),
        "norm_ratio": metric_or_null(contracts.map(|c| c.norm_ratio), "ratio", "||R(s)||/||s||", reason),
        "contracts": {
            "ok": contracts.map(|c| c.contracts_ok()),
            "atol": RESIDUAL_ATOL,
            "keys": ["res_N2", "res_RC", "w_orth", "norm_ratio"],
            "source": "Mesh464::contracts_for",
            "reason": if view.is_none() { json!(no_cycle) } else { Value::Null },
        },
        "anchor_source": match rec {
            Some(r) => json!({
                "value": r.anchor_source,
                "state_source": r.state_source,
                "anchor_norm": r.anchor_norm,
                "anchor_nodes": r.anchor_nodes,
                "source": "MeshAnchor::read_anchor (SQLite local)",
                "reason": if r.anchor_source == "none" { json!("nenhum anchor DB local configurado (fail-open)") } else { Value::Null },
            }),
            None => json!({
                "value": Value::Null,
                "source": "MeshAnchor::read_anchor (SQLite local)",
                "reason": no_cycle,
            }),
        },
        "telemetry": Value::Object(telemetry_obj),
        "parquet": {
            "root": lake.root.display().to_string(),
            "partitions": lake.partitions,
            "rows_total": lake.rows,
            "last_file": lake.last_file.as_ref().map(|p| p.display().to_string()),
            "verified_roundtrip": view.map(|v| v.parquet_verified),
            "schema_version": parquet_lake::SCHEMA_VERSION,
            "source": "parquet_lake::write_cycle_partition + read_rows",
        },
        "vector": vector_doc,
        "loss": loss_doc,
        "run": run,
        "reason": reason,
    })
}

fn metrics_document(
    cfg: &ServiceConfig,
    pid: u32,
    started_at: f64,
    updated_at: f64,
    status: &str,
    cycles_total: u64,
    cycles_ok: u64,
    cycles_failed: u64,
    last_cycle: u64,
    last_success: bool,
    last_error: Option<&str>,
    domain: Value,
) -> Value {
    json!({
        "service": SERVICE_NAME,
        "status": status,
        "pid": pid,
        "started_at": started_at,
        "updated_at": updated_at,
        "build": build_id(),
        "state_dir": cfg.state_dir.display().to_string(),
        "db_path": cfg.db_path().display().to_string(),
        "cycles_total": cycles_total,
        "cycles_ok": cycles_ok,
        "cycles_failed": cycles_failed,
        "last_cycle": last_cycle,
        "last_success": last_success,
        "last_error": last_error,
        "domain": domain,
    })
}

fn write_metrics(path: &Path, doc: &Value) -> Result<(), ServiceError> {
    atomic_write(path, &serde_json::to_string_pretty(doc)?)
}

// ---------------------------------------------------------------------------
// Execução
// ---------------------------------------------------------------------------

/// Constrói o drive do ciclo a partir da telemetria real da máquina.
fn drive_from_telemetry(tel: &Telemetry, code64: &[f64], missing: &[&'static str]) -> CycleDrive {
    let cpu = tel.cpu_busy_fraction.unwrap_or(0.0);
    let ram_used = tel.ram_used_fraction.unwrap_or(0.5);
    let ram_free = 1.0 - ram_used;
    let gpu = tel.gpu.map(|g| (g.utilization_pct / 100.0).clamp(0.0, 1.0)).unwrap_or(0.0);
    let load = tel
        .loadavg_1
        .map(|l| (l / tel.cpu_cores.max(1) as f64).min(2.0) / 2.0)
        .unwrap_or(0.0);
    let missing_frac = missing.len() as f64 / 11.0;
    let holding = (0.55 + 0.45 * ram_free - 0.2 * missing_frac).clamp(0.0, 1.0);
    let trauma = (0.5 * cpu + 0.3 * gpu + 0.2 * load).clamp(0.0, 1.0);
    let mut excitation = vec![0.0; 64];
    for (i, v) in code64.iter().enumerate().take(64) {
        excitation[i] = *v;
    }
    let spontaneity: Vec<f64> = (0..32).map(|i| 0.5 * excitation[i % 64] + 0.05).collect();
    let injury_somatic: Vec<f64> = (0..32).map(|i| 0.02 * excitation[i % 8]).collect();
    let injury_psychic: Vec<f64> = (0..32).map(|i| 0.01 * excitation[(i + 3) % 8]).collect();
    let drive_input: Vec<f64> = (0..32).map(|i| 0.03 * excitation[(i + 5) % 8]).collect();
    CycleDrive {
        excitation,
        trauma,
        aggression: (0.6 * cpu + 0.4 * load).clamp(0.0, 1.0),
        holding,
        handling: (holding * 0.9).clamp(0.0, 1.0),
        spontaneity,
        castration: (0.3 + 0.4 * (1.0 - ram_free)).clamp(0.0, 1.0),
        triangulation: (0.5 + load).clamp(0.0, 1.0),
        lack: (0.2 + 0.3 * missing_frac).clamp(0.0, 1.0),
        injury_somatic,
        injury_psychic,
        drive_input,
        meta: [
            (0.2 + missing_frac).min(1.0),           // incerteza epistêmica
            cpu,                                      // conflito de objetivos
            load,                                     // fadiga operacional
            ram_free,                                 // alívio/recuperação
            missing_frac.min(1.0),                    // alarme de confabulação
            if tel.gpu.is_some() { 0.9 } else { 0.4 }, // validação social
        ],
    }
}

/// Operador INRC do ciclo: R, N, C, I em rotação (todos exercitados).
fn cycle_operator(cycle: u32) -> crate::mesh::Operator {
    use crate::mesh::Operator;
    match (cycle.saturating_sub(1)) % 4 {
        0 => Operator::R,
        1 => Operator::N,
        2 => Operator::C,
        _ => Operator::I,
    }
}

/// Norma L2 de cada um dos 15 blocos canônicos, na ordem do kilombo.
fn block_norms(state: &StructuredState, alpha: f64) -> BTreeMap<String, f64> {
    let mut map = BTreeMap::new();
    for (idx, spec) in mesh_blocks().iter().enumerate() {
        let norm = if spec.geometry == Geometry::Pair {
            algebra::norm(&state.winnicott_blend(alpha))
        } else {
            algebra::norm(state.segment(idx))
        };
        map.insert(spec.name.to_string(), norm);
    }
    map
}

fn blocks_json(state: &StructuredState, alpha: f64) -> String {
    serde_json::to_string(&block_norms(state, alpha)).unwrap_or_else(|_| "{}".to_string())
}

/// Executa um ciclo completo da malha.
#[allow(clippy::too_many_arguments)]
fn run_cycle(
    mesh: &Mesh464,
    structured_mesh: &StructuredMesh,
    structured_state: &mut StructuredState,
    meter: &mut CpuMeter,
    anchor_source: &str,
    anchor_norm: Option<f64>,
    anchor_nodes: Option<u32>,
    state_source: &str,
    machine: &MachineId,
    run_id: &str,
    cycle: u32,
    state_dir: &Path,
) -> Result<CycleView, ServiceError> {
    let t0 = Instant::now();
    let ts = now_epoch();

    // 1. Telemetria real da máquina.
    let tel: Telemetry = telemetry::collect(meter);
    let (code64, missing) = tel.code64();

    // 2. Operador INRC do ciclo + álgebra estruturada do kilombo.
    let operator = cycle_operator(cycle);
    let drive = drive_from_telemetry(&tel, &code64, &missing);
    let evolved = structured_mesh.evolve(structured_state, &drive, operator);
    let alpha = drive.holding;
    let z = evolved.compose(alpha);
    debug_assert_eq!(z.len(), TOTAL_DIM);

    // 3. Contratos de bloco (kilombo) e contratos algébricos (camada linear).
    let block_contracts: BlockContracts = structured_mesh.contracts(&evolved);
    // 3b. Contrato de loss/falso self do ciclo (porte do kilombo).
    let loss_report = loss::compute(&evolved, alpha, &block_contracts, cycle);
    let clinical_norm = evolved.class_norm(BlockClass::Clinical, alpha);
    let regulatory_norm = evolved.class_norm(BlockClass::Regulatory, alpha);

    // 4. Normas, projeção 464↔64 e contratos lineares sobre z_t.
    let norm_s = algebra::norm(&z);
    let norm_r = algebra::norm(&mesh.r(&z)?);
    let norm_c = algebra::norm(&mesh.c(&z)?);
    let proj = mesh.project_64(&z)?;
    let norm_proj64 = algebra::norm(&proj);
    let lift = mesh
        .project_464(&proj)
        .ok_or_else(|| ServiceError::Usage("projeção inválida".into()))?;
    let norm_lift = algebra::norm(&lift);
    let projection_residual = algebra::max_abs_diff(&z, &lift);
    let contracts = mesh.contracts_for(&z)?;
    let map10d = structured_mesh.map_10d(&evolved, alpha);
    let map10d_json = json!(map10d).to_string();

    // 5. Vetor interno z_464 do ciclo (publicado em JSON/SQLite/Parquet).
    let norms_by_block = block_norms(&evolved, alpha);
    let vector = VectorPayload::new(
        cycle,
        run_id,
        ts,
        machine,
        operator.name(),
        z.clone(),
        norms_by_block,
        clinical_norm,
        regulatory_norm,
        VectorContracts::from_metrics(&contracts, &block_contracts),
        loss_report.clone(),
        state_dir,
    )?;
    let vector_sha256 = vector.sha256_vector();
    let vector_path = vector
        .artifact_path
        .as_ref()
        .map(|p| p.display().to_string());

    // 5. Degradação honesta.
    let mut reasons: Vec<String> = Vec::new();
    if !contracts.contracts_ok() {
        reasons.push(format!(
            "contrato linear violado (res_N2={:.3e}, res_RC={:.3e}, w_orth={:.3e}, norm_ratio={:.17})",
            contracts.res_n2, contracts.res_rc, contracts.w_orth, contracts.norm_ratio
        ));
    }
    if !block_contracts.ok() {
        reasons.push(format!(
            "contrato de bloco violado (N²={:.3e}, R²={:.3e}, C_fixed={:.3e}, C_lip={:.6})",
            block_contracts.max_n2,
            block_contracts.max_r2,
            block_contracts.max_c_fixed_point,
            block_contracts.max_c_lipschitz
        ));
    }
    if !tel.has_machine_data() {
        reasons.push(format!("sem telemetria da máquina (faltando: {})", missing.join(", ")));
    } else if tel.gpu.is_none() {
        let why = tel.gpu_error.clone().unwrap_or_else(|| "nvidia-smi indisponível".into());
        reasons.push(format!("GPU ausente: {why}"));
    }
    let reason = if reasons.is_empty() {
        None
    } else {
        Some(reasons.join("; "))
    };
    let status = if reason.is_some() { "degraded" } else { "operational" };

    let mut rec = CycleRecord {
        run_id: run_id.to_string(),
        cycle,
        ts,
        status: status.to_string(),
        dim: DIM as u32,
        proj_dim: PROJ_DIM as u32,
        norm_s,
        norm_r,
        norm_c,
        norm_proj64,
        norm_lift,
        projection_residual,
        res_n2: contracts.res_n2,
        res_rc: contracts.res_rc,
        w_orth: contracts.w_orth,
        norm_ratio: contracts.norm_ratio,
        operator: operator.name().to_string(),
        clinical_norm,
        regulatory_norm,
        n2_dev: block_contracts.max_n2,
        r2_dev: block_contracts.max_r2,
        c_fixed_point: block_contracts.max_c_fixed_point,
        c_lipschitz: block_contracts.max_c_lipschitz,
        loss_local: loss_report.loss_local,
        loss_max: loss_report.loss_max,
        loss_normalized: loss_report.loss_normalized,
        loss_total: loss_report.loss_total,
        loss_val: loss_report.loss_val,
        loss_inv: loss_report.loss_inv,
        false_self_dominance: loss_report.false_self.dominance,
        false_self_alpha: loss_report.false_self.alpha,
        false_self_beta: loss_report.false_self.beta,
        loss_regime: loss_report.regime.clone(),
        operational_confidence: loss_report.operational_confidence,
        loss_components_json: loss_report.components_json(),
        loss_warnings_json: loss_report.warnings_json(),
        blocks_json: blocks_json(&evolved, alpha),
        map10d_json,
        anchor_source: anchor_source.to_string(),
        state_source: state_source.to_string(),
        anchor_norm,
        anchor_nodes,
        cpu_busy: tel.cpu_busy_fraction,
        ram_used_fraction: tel.ram_used_fraction,
        ram_total_mb: tel.ram_total_mb,
        gpu_util_pct: tel.gpu.map(|g| g.utilization_pct),
        gpu_mem_used_mb: tel.gpu.map(|g| g.memory_used_mb),
        gpu_mem_total_mb: tel.gpu.map(|g| g.memory_total_mb),
        gpu_temp_c: tel.gpu.map(|g| g.temperature_c),
        duration_ms: 0.0,
        contracts_ok: contracts.contracts_ok() && block_contracts.ok(),
        parquet_path: None,
        vector: Some(z.clone()),
        vector_sha256: Some(vector_sha256),
        vector_path,
        reason: reason.clone(),
    };

    // 5. Parquet: escreve e lê de volta (round-trip do próprio ciclo).
    let mut parquet_verified = false;
    let mut lake_reason: Option<String> = None;
    match parquet_lake::write_cycle_partition(state_dir, &rec) {
        Ok(path) => {
            rec.parquet_path = Some(path.display().to_string());
            match parquet_lake::read_rows(&path) {
                Ok(rows) => {
                    let exact = rows.len() == 1
                        && rows[0].cycle == rec.cycle
                        && rows[0].res_n2.to_bits() == rec.res_n2.to_bits()
                        && rows[0].dim == rec.dim
                        && rows[0].proj_dim == rec.proj_dim
                        && rows[0].contracts_ok == rec.contracts_ok
                        && rows[0].anchor_source == rec.anchor_source;
                    parquet_verified = exact;
                    if !exact {
                        lake_reason = Some("parquet round-trip divergente".into());
                    }
                }
                Err(err) => lake_reason = Some(format!("parquet leitura falhou: {err}")),
            }
        }
        Err(err) => lake_reason = Some(format!("parquet escrita falhou: {err}")),
    }
    if let Some(why) = lake_reason {
        let merged = match rec.reason.take() {
            Some(existing) => format!("{existing}; {why}"),
            None => why,
        };
        rec.reason = Some(merged);
        rec.status = "degraded".to_string();
    }
    rec.duration_ms = t0.elapsed().as_secs_f64() * 1000.0;

    *structured_state = evolved;
    Ok(CycleView {
        record: rec,
        contracts,
        block_contracts,
        parquet_verified,
        telemetry_missing: missing,
        vector,
        loss: loss_report,
        vector_published: false,
        vector_reason: None,
    })
}

/// Roda o serviço até `ticks` ciclos, parada por sinal ou erro fatal.
pub fn run(cfg: &ServiceConfig) -> Result<RunSummary, ServiceError> {
    cfg.validate()?;
    clear_shutdown();
    install_signal_handlers()?;

    fs::create_dir_all(&cfg.state_dir)?;
    let db_path = cfg.db_path();
    let metrics_path = cfg.metrics_path();
    let conn = store::init_db(&db_path)?;

    // Contratos algébricos são pré-requisito do serviço: falha aqui é fatal.
    let mesh = Mesh464::new(cfg.seed_w)?;
    let startup_contracts = mesh.assert_contracts()?;
    let structured_mesh = StructuredMesh::new();
    let machine = vector::machine_identity();
    let startup_blocks = structured_mesh.contracts(&StructuredState::basal());
    if !startup_blocks.ok() {
        return Err(ServiceError::Malha(format!(
            "contratos de bloco violados no startup: {:?}",
            startup_blocks
        )));
    }

    // Âncora local (fail-open). Sem caminho/DB ⇒ estado zero estruturado.
    let anchor = mesh.read_anchor(cfg.anchor_db.as_deref());
    let (mut structured_state, state_source, anchor_source, anchor_norm, anchor_nodes) =
        match &anchor {
            Some(a) => (
                StructuredState::from_composed(&a.vector).unwrap_or_default(),
                "local_anchor_db".to_string(),
                a.source.clone(),
                Some(algebra::norm(&a.vector)),
                Some(a.n_nodes_sampled as u32),
            ),
            None => (
                StructuredState::zeros(),
                "structured_kilombo".to_string(),
                "none".to_string(),
                None,
                None,
            ),
        };

    let mut lake = parquet_lake::scan(&cfg.state_dir)?;
    let run_id = format!("mesh-{:x}-{:x}", (now_epoch() * 1e9) as u64, std::process::id());
    let started_at = now_epoch();
    let pid = std::process::id();

    store::start_run(&conn, &run_id, started_at, build_id())?;
    let journal = store::journal_mode(&conn).unwrap_or_else(|| "unknown".into());
    store::state_put(&conn, "run_id", &run_id, started_at)?;
    store::state_put(&conn, "pid", &pid.to_string(), started_at)?;
    store::state_put(&conn, "journal_mode", &journal, started_at)?;
    store::state_put(&conn, "anchor_source", &anchor_source, started_at)?;

    let mut total: u64 = 0;
    let mut ok: u64 = 0;
    let mut failed: u64 = 0;
    let mut last_view: Option<CycleView> = None;
    let mut last_error: Option<String> = None;
    let mut status = "degraded";
    let mut stopped_by_signal = false;

    println!(
        "[{SERVICE_NAME}] pid={pid} run={run_id} build={} state_dir={} dim={DIM} proj={PROJ_DIM} seed_w=0x{:08x} anchor={anchor_source} ticks={} interval_ms={}",
        build_id(),
        cfg.state_dir.display(),
        cfg.seed_w,
        if cfg.ticks == 0 { "inf".to_string() } else { cfg.ticks.to_string() },
        cfg.interval_ms
    );
    println!(
        "[{SERVICE_NAME}] contratos de startup: res_N2={:.3e} res_RC={:.3e} w_orth={:.3e} norm_ratio={:.17}",
        startup_contracts.res_n2,
        startup_contracts.res_rc,
        startup_contracts.w_orth,
        startup_contracts.norm_ratio
    );
    println!(
        "[{SERVICE_NAME}] vetor z_464: {} (machine_id={} source={})",
        vector::vector_path(&cfg.state_dir).display(),
        machine.id,
        machine.source
    );

    // Publicação inicial para o supervisor enxergar o processo antes do 1º ciclo.
    {
        let doc = metrics_document(
            cfg,
            pid,
            started_at,
            now_epoch(),
            "degraded",
            0,
            0,
            0,
            0,
            false,
            Some("starting: nenhum ciclo executado ainda"),
            build_domain(
                None,
                &lake,
                run_map(&run_id, "running", cfg, 0),
                Some("nenhum ciclo executado ainda"),
                &empty_vector_metrics("nenhum ciclo executado ainda"),
            ),
        );
        write_metrics(&metrics_path, &doc)?;
    }

    let mut meter = CpuMeter::default();
    // Aquece a amostra de CPU: o primeiro delta vem no primeiro ciclo.
    let _ = meter.sample();
    let bus_handle = omnimind_bus::open_for_state_dir(&cfg.state_dir);
    let mut bus_cursor = bus_handle
        .as_ref()
        .and_then(|b| b.load_cursor(SERVICE_NAME).ok())
        .unwrap_or(0);

    /// P1-1: load the persisted inbound bus trace (phi + cumulative acks) so
    /// metrics.json and the daemon state survive a restart. The bus cursor is
    /// always durable in `bus.sqlite`; missing keys yield (None, 0).
    fn load_bus_trace(conn: &rusqlite::Connection) -> (Option<f64>, usize) {
        let phi = conn
            .query_row(
                "SELECT value FROM service_state WHERE key = 'bus_integration_phi'",
                [],
                |r| r.get::<_, String>(0),
            )
            .ok()
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| v.is_finite());
        let acked: usize = conn
            .query_row(
                "SELECT value FROM service_state WHERE key = 'bus_events_acked'",
                [],
                |r| r.get::<_, String>(0),
            )
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0);
        (phi, acked)
    }

    let (mut last_bus_phi, mut last_bus_acked) = load_bus_trace(&conn);
    let mut last_bus_cursor = bus_cursor;

    /// P1-1: record the inbound integration-bus trace in a metrics document.
    /// `phi` is the newest inbound phi seen (None if none), `events_acked` is
    /// the cumulative ack count (persisted across restarts), and `cursor` is
    /// the bus cursor after the last sync. Values are observations only and
    /// never override the daemon's own phi.
    fn enrich_bus_trace(doc: &mut Value, phi: Option<f64>, events_acked: usize, cursor: i64) {
        if let Some(obj) = doc.as_object_mut() {
            obj.insert(
                "bus_integration_phi".into(),
                phi.map(|p| json!(p)).unwrap_or(Value::Null),
            );
            obj.insert("bus_events_acked".into(), json!(events_acked));
            obj.insert("bus_cursor".into(), json!(cursor));
        }
    }

    loop {
        if shutdown_requested() {
            stopped_by_signal = true;
            break;
        }
        let mut view = match run_cycle(
            &mesh,
            &structured_mesh,
            &mut structured_state,
            &mut meter,
            &anchor_source,
            anchor_norm,
            anchor_nodes,
            &state_source,
            &machine,
            &run_id,
            (total + 1) as u32,
            &cfg.state_dir,
        ) {
            Ok(view) => view,
            Err(err) => {
                total += 1;
                failed += 1;
                last_error = Some(format!("ciclo falhou: {err}"));
                status = "degraded";
                println!("[{SERVICE_NAME}] ciclo {total} falhou: {err}");
                if cfg.ticks != 0 && total >= cfg.ticks {
                    break;
                }
                if sleep_interruptible(cfg.interval_ms) {
                    stopped_by_signal = true;
                    break;
                }
                continue;
            }
        };

        total += 1;
        // Persistência SQLite + service_metrics + mesh_vectors e publicação
        // atômica do artefato z_464 do ciclo.
        let mut persisted = true;
        match store::insert_cycle(&conn, &view.record, Some(&view.vector)) {
            Ok(cycle_id) => {
                view.vector.cycle_id = Some(cycle_id);
                view.vector.published_at = Some(now_epoch());
                match view.vector.write(&cfg.state_dir) {
                    Ok(path) => {
                        view.vector.artifact_path = Some(path);
                        view.vector_published = true;
                    }
                    Err(err) => {
                        let reason = format!("publicação do vetor z_464 falhou: {err}");
                        view.record.status = "degraded".to_string();
                        view.record.reason = Some(match view.record.reason.take() {
                            Some(existing) => format!("{existing}; {reason}"),
                            None => reason.clone(),
                        });
                        // Banco e metrics.json têm de contar a mesma história.
                        match store::degrade_cycle(
                            &conn,
                            &view.record.run_id,
                            view.record.cycle,
                            &reason,
                        ) {
                            Ok(()) => view.vector_reason = Some(reason),
                            Err(persist_err) => {
                                view.vector_reason =
                                    Some(format!("{reason}; degradação não persistida: {persist_err}"))
                            }
                        }
                        println!(
                            "[{SERVICE_NAME}] ciclo {} sem artefato z_464: {}",
                            view.record.cycle, err
                        );
                    }
                }
                lake.partitions += 1;
                lake.rows += 1;
                if let Some(p) = &view.record.parquet_path {
                    lake.last_file = Some(PathBuf::from(p));
                }
            }
            Err(err) => {
                persisted = false;
                last_error = Some(format!("persistência falhou: {err}"));
                println!(
                    "[{SERVICE_NAME}] ciclo {} não persistido: {err}",
                    view.record.cycle
                );
            }
        }

        let cycle_ok = persisted
            && view.vector_published
            && view.record.contracts_ok
            && view.record.status == "operational";
        if cycle_ok {
            ok += 1;
        } else {
            failed += 1;
        }
        if view.record.reason.is_some() {
            last_error = view.record.reason.clone();
        }
        status = if cycle_ok { "operational" } else { "degraded" };

        let domain = build_domain(
            Some(&view),
            &lake,
            run_map(&run_id, "running", cfg, total),
            view.record.reason.as_deref(),
            &view.vector_metrics(),
        );
        let mut doc = metrics_document(
            cfg,
            pid,
            started_at,
            now_epoch(),
            status,
            total,
            ok,
            failed,
            u64::from(view.record.cycle),
            cycle_ok,
            last_error.as_deref(),
            domain,
        );
        // P1-1: keep the inbound integration-bus trace instead of discarding it.
        let bus_sync = omnimind_bus::sync_specialist_doc_with_outcome(
            bus_handle.as_ref(),
            SERVICE_NAME,
            "mesh.464d",
            &doc,
            &mut bus_cursor,
        );
        // Bounded feedback: `bus_integration_phi` is the phi of the newest
        // `integration.cycle` event, clamped to the documented IIT [0,1] range,
        // and is an observation only — it never overrides the daemon's own phi.
        let inbound_phi = bus_sync.integration_phi.map(|p| p.clamp(0.0, 1.0));
        if inbound_phi.is_some() {
            last_bus_phi = inbound_phi;
        }
        last_bus_acked += bus_sync.events_acked;
        last_bus_cursor = bus_sync.cursor;
        enrich_bus_trace(&mut doc, last_bus_phi, last_bus_acked, last_bus_cursor);
        write_metrics(&metrics_path, &doc)?;

        let ts = now_epoch();
        store::state_put(
            &conn,
            "bus_integration_phi",
            &last_bus_phi.map(|p| format!("{p:.9}")).unwrap_or_else(|| "null".into()),
            ts,
        )?;
        store::state_put(&conn, "bus_events_acked", &last_bus_acked.to_string(), ts)?;
        store::state_put(&conn, "cycles_total", &total.to_string(), ts)?;
        store::state_put(&conn, "last_status", status, ts)?;
        store::state_put(&conn, "last_cycle", &view.record.cycle.to_string(), ts)?;

        println!(
            "[{SERVICE_NAME}] cycle={} status={} norm_s={:.6} norm_R={:.6} norm_proj64={:.6} proj_res={:.6} res_N2={:.3e} res_RC={:.3e} w_orth={:.3e} anchor={} parquet_ok={} vector_ok={} z464_sha={} dur_ms={:.3}",
            view.record.cycle,
            view.record.status,
            view.record.norm_s,
            view.record.norm_r,
            view.record.norm_proj64,
            view.record.projection_residual,
            view.record.res_n2,
            view.record.res_rc,
            view.record.w_orth,
            view.record.anchor_source,
            view.parquet_verified,
            view.vector_published,
            view.vector.sha256_vector(),
            view.record.duration_ms
        );

        last_view = Some(view);

        if cfg.ticks != 0 && total >= cfg.ticks {
            break;
        }
        if sleep_interruptible(cfg.interval_ms) {
            stopped_by_signal = true;
            break;
        }
    }

    let ended_at = now_epoch();
    let final_status = if stopped_by_signal {
        "stopped"
    } else if failed == 0 {
        "operational"
    } else {
        "degraded"
    };
    store::finish_run(&conn, &run_id, ended_at, final_status)?;
    store::state_put(&conn, "run_status", final_status, ended_at)?;

    let mut run = run_map(&run_id, final_status, cfg, total);
    if let Value::Object(map) = &mut run {
        map.insert("stopped_by_signal".into(), json!(stopped_by_signal));
        map.insert("ended_at".into(), json!(ended_at));
    }
    let domain = build_domain(
        last_view.as_ref(),
        &lake,
        run,
        last_error.as_deref(),
        &last_view
            .as_ref()
            .map(|v| v.vector_metrics())
            .unwrap_or_else(|| empty_vector_metrics("nenhum ciclo executado ainda")),
    );
    let mut doc = metrics_document(
        cfg,
        pid,
        started_at,
        now_epoch(),
        status,
        total,
        ok,
        failed,
        last_view.as_ref().map(|v| u64::from(v.record.cycle)).unwrap_or(0),
        last_view
            .as_ref()
            .map(|v| v.record.contracts_ok && v.record.status == "operational")
            .unwrap_or(false),
        last_error.as_deref(),
        domain,
    );
    enrich_bus_trace(&mut doc, last_bus_phi, last_bus_acked, last_bus_cursor);
    write_metrics(&metrics_path, &doc)?;

    println!(
        "[{SERVICE_NAME}] run={} encerrado status={} ciclos={} ok={} falhas={} sinal={} parquet_partitions={} parquet_rows={}",
        run_id, final_status, total, ok, failed, stopped_by_signal, lake.partitions, lake.rows
    );

    Ok(RunSummary {
        run_id,
        cycles_total: total,
        cycles_ok: ok,
        cycles_failed: failed,
        stopped_by_signal,
        run_status: final_status.to_string(),
        status: status.to_string(),
        last_error,
        db_path,
        metrics_path,
        parquet: lake,
    })
}

// ---------------------------------------------------------------------------
// --status (somente leitura)
// ---------------------------------------------------------------------------

fn open_state_read_only(path: &Path) -> Result<Connection, ServiceError> {
    Ok(store::open_read_only(path)?)
}

/// Bloco `vector` do `--status`: artefato publicado × linha `mesh_vectors` ×
/// último ciclo do banco. Somente leitura (nenhum arquivo é criado).
fn vector_status_document(state_dir: &Path, conn: Option<&Connection>) -> Value {
    let path = vector::vector_path(state_dir);
    let exists = path.is_file();
    let artifact = if exists {
        vector::PublishedVector::read(&path).ok()
    } else {
        None
    };
    let stored = match conn {
        Some(c) => store::latest_vector(c).ok().flatten(),
        None => None,
    };
    let db_cycle: Option<u64> = conn.and_then(|c| {
        c.query_row(
            "SELECT cycle FROM mesh_cycles ORDER BY id DESC LIMIT 1",
            [],
            |r| r.get::<_, i64>(0),
        )
        .ok()
        .map(|v| v as u64)
    });

    let artifact_sha = artifact
        .as_ref()
        .map(|a| a.recomputed_sha256_vector())
        .or_else(|| stored.as_ref().map(|s| s.sha256.clone()));
    let artifact_cycle = artifact.as_ref().map(|a| a.cycle);
    let artifact_verified = artifact
        .as_ref()
        .map(|a| a.verify().is_ok())
        .unwrap_or(false);
    let db_matches_artifact = match (&stored, &artifact) {
        (Some(s), Some(a)) => s.sha256 == a.recomputed_sha256_vector() && s.cycle as u64 == a.cycle,
        _ => false,
    };
    let artifact_matches_cycle = match (artifact_cycle, db_cycle) {
        (Some(a), Some(c)) => a == c,
        _ => false,
    };
    let stored_sha_matches = stored.as_ref().map(|s| s.sha_matches());
    let published = exists && artifact_verified && stored.is_some() && db_matches_artifact;
    let reason = if published {
        Value::Null
    } else if !exists {
        json!(format!(
            "artefato {} ausente (publicação por ciclo ainda não ocorreu)",
            path.display()
        ))
    } else if artifact.is_none() {
        json!("artefato z_464 ilegível/inválido")
    } else if stored.is_none() {
        json!("sem linha em mesh_vectors (banco anterior à publicação do vetor)")
    } else if !db_matches_artifact {
        json!("artefato e mesh_vectors divergem (sha256/ciclo)")
    } else {
        json!("verificação do artefato falhou")
    };

    json!({
        "published": published,
        "path": path.display().to_string(),
        "file": vector::VECTOR_FILE,
        "exists": exists,
        "dim": artifact.as_ref().map(|a| a.vector.len()).or_else(|| stored.as_ref().map(|s| s.vector.len())),
        "cycle": stored.as_ref().map(|s| s.cycle).or(artifact_cycle.map(|c| c as u32)),
        "cycle_id": stored.as_ref().map(|s| s.cycle_id),
        "run_id": stored.as_ref().map(|s| s.run_id.clone()),
        "machine_id": stored.as_ref().map(|s| s.machine_id.clone()).or_else(|| artifact.as_ref().and_then(|a| a.machine_id.clone())),
        "sha256": {
            "artifact": artifact_sha,
            "db": stored.as_ref().map(|s| s.sha256.clone()),
            "payload": stored.as_ref().map(|s| s.payload_sha256.clone()),
            "artifact_self_verified": artifact_verified,
            "db_matches_artifact": db_matches_artifact,
        },
        "db_sha_matches_vector": stored_sha_matches,
        "cycles": {"db_last": db_cycle, "artifact": artifact_cycle, "artifact_matches_db": artifact_matches_cycle},
        "blocks": stored.as_ref().map(|s| s.blocks.len()).or_else(|| artifact.as_ref().map(|a| a.block_norms.len())),
        "contracts_ok": stored.as_ref().and_then(|s| s.contracts.get("ok")).and_then(Value::as_bool),
        "loss": artifact.as_ref().and_then(|a| a.loss.clone()),
        "reason": reason,
        "read_only": true,
        "db_open_mode": if conn.is_some() { "read_only" } else { "unavailable" },
    })
}

fn enrich_status_from_db(conn: &Connection, doc: &mut Value) {
    let table_counts = |name: &str| -> Option<i64> {
        conn.query_row(&format!("SELECT COUNT(*) FROM {name}"), [], |r| r.get(0))
            .ok()
    };
    let last_cycle: Option<(i64, f64, f64, f64, f64, String, String, f64, f64, f64, String, f64, f64)> = conn
        .query_row(
            "SELECT cycle, ts, norm_s, res_n2, w_orth, anchor_source, operator,
                    n2_dev, clinical_norm, loss_normalized, loss_regime,
                    false_self_dominance, operational_confidence
             FROM mesh_cycles ORDER BY cycle DESC LIMIT 1",
            [],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                    r.get(10)?,
                    r.get(11)?,
                    r.get(12)?,
                ))
            },
        )
        .optional()
        .ok()
        .flatten();
    let run: Option<(String, String, Option<f64>)> = conn
        .query_row(
            "SELECT run_id, status, ended_at FROM service_runs ORDER BY started_at DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .ok()
        .flatten();
    let journal = store::state_get(conn, "journal_mode")
        .ok()
        .flatten()
        .or_else(|| store::journal_mode(conn));
    if let Value::Object(map) = doc {
        map.insert(
            "db".into(),
            json!({
                "path": Value::Null,
                "journal_mode": journal,
                "tables": {
                    "service_runs": table_counts("service_runs"),
                    "service_metrics": table_counts("service_metrics"),
                    "mesh_cycles": table_counts("mesh_cycles"),
                    "mesh_vectors": table_counts("mesh_vectors"),
                    "service_state": table_counts("service_state"),
                },
                "last_cycle": last_cycle.map(|(cycle, ts, norm_s, res_n2, w_orth, anchor, operator, n2_dev, clinical_norm, loss_normalized, loss_regime, false_self_dominance, operational_confidence)| json!({
                    "cycle": cycle,
                    "ts": ts,
                    "norm_s": norm_s,
                    "res_N2": res_n2,
                    "w_orth": w_orth,
                    "anchor_source": anchor,
                    "operator": operator,
                    "n2_dev": n2_dev,
                    "clinical_norm": clinical_norm,
                    "loss_normalized": loss_normalized,
                    "loss_regime": loss_regime,
                    "false_self_dominance": false_self_dominance,
                    "operational_confidence": operational_confidence,
                })),
                "last_run": run.map(|(run_id, status, ended_at)| json!({
                    "run_id": run_id,
                    "status": status,
                    "ended_at": ended_at,
                })),
            }),
        );
    }
}

/// Lê o status **sem escrever nada** (metrics.json + SQLite `mode=ro`).
pub fn read_status(state_dir: &Path) -> Value {
    let db_path = state_dir.join(DB_FILE);
    let metrics_path = state_dir.join(METRICS_FILE);
    let parsed = fs::read_to_string(&metrics_path)
        .ok()
        .and_then(|body| serde_json::from_str::<Value>(&body).ok())
        .filter(|v| v.get("service").and_then(Value::as_str) == Some(SERVICE_NAME));

    let lake = parquet_lake::scan(state_dir).ok();

    if let Some(mut doc) = parsed {
        let mut ro_conn: Option<Connection> = None;
        if db_path.exists() {
            if let Ok(conn) = open_state_read_only(&db_path) {
                enrich_status_from_db(&conn, &mut doc);
                ro_conn = Some(conn);
            }
        }
        if let Value::Object(map) = &mut doc {
            map.insert("read_only".into(), json!(true));
            map.insert("writes".into(), json!(0));
            map.insert(
                "source".into(),
                json!(if db_path.exists() { "metrics.json+sqlite" } else { "metrics.json" }),
            );
            map.insert("db_path".into(), json!(db_path.display().to_string()));
            map.insert("updated_at".into(), json!(now_epoch()));
            map.insert(
                "vector".into(),
                vector_status_document(state_dir, ro_conn.as_ref()),
            );
            if let Some(db) = map.get_mut("db").and_then(Value::as_object_mut) {
                db.insert("path".into(), json!(db_path.display().to_string()));
            }
            if let Some(l) = &lake {
                map.insert(
                    "parquet".into(),
                    json!({
                        "root": l.root.display().to_string(),
                        "partitions": l.partitions,
                        "rows_total": l.rows,
                        "last_file": l.last_file.as_ref().map(|p| p.display().to_string()),
                    }),
                );
            }
        }
        return doc;
    }

    status_from_db(state_dir, db_path, metrics_path, lake)
}

fn status_from_db(
    state_dir: &Path,
    db_path: PathBuf,
    metrics_path: PathBuf,
    lake: Option<LakeSummary>,
) -> Value {
    let mut doc = json!({
        "service": SERVICE_NAME,
        "status": "absent",
        "pid": Value::Null,
        "started_at": Value::Null,
        "updated_at": now_epoch(),
        "build": build_id(),
        "state_dir": state_dir.display().to_string(),
        "db_path": db_path.display().to_string(),
        "metrics_path": metrics_path.display().to_string(),
        "cycles_total": Value::Null,
        "cycles_ok": Value::Null,
        "cycles_failed": Value::Null,
        "last_cycle": Value::Null,
        "last_success": Value::Null,
        "last_error": json!("sem metrics.json e sem state.sqlite: serviço nunca executou neste state_dir"),
        "domain": {
            "reason": Value::Null,
            "source": "status_from_db",
        },
        "read_only": true,
        "writes": 0,
        "source": "absent",
    });
    if db_path.exists() {
        if let Ok(conn) = open_state_read_only(&db_path) {
            enrich_status_from_db(&conn, &mut doc);
            let cycles: Option<i64> = conn
                .query_row("SELECT COUNT(*) FROM mesh_cycles", [], |r| r.get(0))
                .ok();
            if let Value::Object(map) = &mut doc {
                map.insert("status".into(), json!("stopped"));
                map.insert("cycles_total".into(), json!(cycles));
                map.insert("source".into(), json!("sqlite"));
                map.insert(
                    "last_error".into(),
                    json!("serviço não está publicando metrics.json; estado lido do SQLite"),
                );
                map.insert(
                    "vector".into(),
                    vector_status_document(state_dir, Some(&conn)),
                );
            }
        }
    } else if let Value::Object(map) = &mut doc {
        map.insert("vector".into(), vector_status_document(state_dir, None));
    }
    if let Some(l) = lake {
        if let Value::Object(map) = &mut doc {
            map.insert(
                "parquet".into(),
                json!({
                    "root": l.root.display().to_string(),
                    "partitions": l.partitions,
                    "rows_total": l.rows,
                    "last_file": l.last_file.as_ref().map(|p| p.display().to_string()),
                }),
            );
        }
    }
    doc
}

/// Contagens de tabela para evidência/testes.
pub fn db_table_counts(path: &Path) -> Result<BTreeMap<String, i64>, ServiceError> {
    let rows = store::table_counts(path)?;
    Ok(rows.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_parses_contract_flags() {
        let cmd = parse_args(["--ticks", "3", "--interval-ms", "50", "--state-dir", "/tmp/x"]).unwrap();
        match cmd {
            ServiceCommand::Run(cfg) => {
                assert_eq!(cfg.ticks, 3);
                assert_eq!(cfg.interval_ms, 50);
                assert_eq!(cfg.state_dir, PathBuf::from("/tmp/x"));
            }
            other => panic!("esperado Run, veio {other:?}"),
        }
    }

    #[test]
    fn cli_status_is_read_only_and_rejects_extras() {
        let cmd = parse_args(["--status", "--state-dir", "/tmp/x"]).unwrap();
        assert!(matches!(cmd, ServiceCommand::Status { .. }));
        assert!(parse_args(["--status", "--ticks", "2"]).is_err());
        assert!(parse_args(["--status", "--once"]).is_err());
    }

    #[test]
    fn cli_once_and_ticks_conflict() {
        assert!(parse_args(["--once", "--ticks", "2"]).is_err());
        match parse_args(["--once"]).unwrap() {
            ServiceCommand::Run(cfg) => assert_eq!(cfg.ticks, 1),
            other => panic!("esperado Run, veio {other:?}"),
        }
    }

    #[test]
    fn cli_seed_accepts_hex_and_decimal() {
        match parse_args(["--seed", "0x20261102"]).unwrap() {
            ServiceCommand::Run(cfg) => assert_eq!(cfg.seed_w, SEED_W),
            _ => unreachable!(),
        }
        match parse_args(["--seed", "464"]).unwrap() {
            ServiceCommand::Run(cfg) => assert_eq!(cfg.seed_w, 464),
            _ => unreachable!(),
        }
        assert!(parse_args(["--seed", "zzz"]).is_err());
    }

    #[test]
    fn cli_help_and_unknown() {
        assert!(matches!(parse_args(["--help"]).unwrap(), ServiceCommand::Help));
        assert!(matches!(parse_args(["-h"]).unwrap(), ServiceCommand::Help));
        assert!(parse_args(["--nope"]).is_err());
    }

    #[test]
    fn cli_vector_sha_is_read_only_and_exclusive() {
        match parse_args(["--vector-sha", "/tmp/mesh_z_464.json"]).unwrap() {
            ServiceCommand::VectorHash { path } => {
                assert_eq!(path, PathBuf::from("/tmp/mesh_z_464.json"))
            }
            other => panic!("esperado VectorHash, veio {other:?}"),
        }
        assert!(parse_args(["--vector-sha", "/tmp/x", "--ticks", "1"]).is_err());
        assert!(parse_args(["--vector-sha", "/tmp/x", "--status"]).is_err());
        assert!(parse_args(["--vector-sha"]).is_err());
    }

    #[test]
    fn status_on_empty_dir_is_absent_and_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let doc = read_status(dir.path());
        assert_eq!(doc["service"], SERVICE_NAME);
        assert_eq!(doc["status"], "absent");
        assert_eq!(doc["read_only"], true);
        assert_eq!(doc["writes"], 0);
        let entries: Vec<_> = fs::read_dir(dir.path()).unwrap().flatten().collect();
        assert!(entries.is_empty(), "status escreveu em diretório vazio");
    }
}
