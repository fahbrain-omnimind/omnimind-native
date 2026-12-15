// SPDX-License-Identifier: Apache-2.0
//! `omnimind-kernel-engines-service` — runtime de engines reais do `omnimind-kernel-core`.
//!
//! Um ciclo executa, em ordem e com dados reais:
//!
//! 1. [`TranscendentKernel::compute_physics`] — loop físico completo
//!    (Φ/Ψ/σ/Ω/ε/maat, topologia, fase, multi-lattice, quantum bridge,
//!    bion, freire, sutura R-S-I). Origem: sensores `/proc` + `/sys` do host.
//! 2. [`DodecatiadDefender`] — 12+1 casas atualizadas a partir do
//!    `SystemState` do ciclo (`update_from_system_state`), CSI/GNS/sinthoma/
//!    QEC/CCI lidos do próprio engine.
//! 3. [`Freud10DApparatus`] — percepção 10D construída com os escalares
//!    reais do `SystemState` do ciclo (`build_perception`) e forward tanh.
//! 4. [`DesireEngine`] — ε de desejo calculado a partir do Φ do ciclo.
//! 5. Quantum bridge e multi-lattice — lidos das decisões que o kernel
//!    acabou de tomar (`last_quantum_decision`, `last_multi_lattice`).
//!
//! Persistência: `state.sqlite` (WAL, `synchronous=NORMAL`) com
//! `service_runs`, `service_metrics`, `engine_metrics` e `engine_cycles`;
//! `metrics.json` atômico (`.tmp` + `rename`) no schema do
//! `docs/RUNTIME_CONTRACT.md`.
//!
//! Regra dura: nenhum valor é inventado. Métrica indisponível é gravada como
//! `NULL` + `reason`, e o engine correspondente vira `degraded` com motivo.
//! Fontes ausentes (ex.: multi-lattice em QEMU) são rotuladas `simulated`
//! quando o próprio engine declara a procedência.

use crate::bio_neuro::BioNeuroTelemetry;
use crate::desire::DesireEngine;
use crate::dodecatiad::DodecatiadDefender;
use crate::freud10d::{
    build_perception, Freud10DApparatus, DIM_NAMES, N_NEURONS_DEFAULT,
};
use crate::kernel::TranscendentKernel;
use crate::state::SystemState;
use crate::tensor_sketch::{TensorSketcher8192, SKETCH_DIM};
use parking_lot::RwLock;
use rusqlite::{params, Connection, OpenFlags};
use serde_json::{json, Map, Value};
use std::fs;
use std::io::Write;
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Raiz padrão de estado por serviço, sem hardcode de `/tmp`:
/// `$OMNIMIND_RUN_ROOT` quando definido e não vazio, senão
/// `~/.local/share/omnimind/run`.
///
/// Mantém a convenção do kernel `OMNIMIND_STATE_ROOT` → `<root>/<run_id>`
/// quando ela já foi setada (compatibilidade com
/// `engines_service::default_state_dir`).
pub fn default_run_root() -> PathBuf {
    if let Ok(v) = std::env::var("OMNIMIND_RUN_ROOT") {
        let v = v.trim();
        if !v.is_empty() {
            return PathBuf::from(v);
        }
    }
    if let Ok(v) = std::env::var("OMNIMIND_STATE_ROOT") {
        let v = v.trim();
        if !v.is_empty() {
            return PathBuf::from(v);
        }
    }
    crate::runtime_root::default_run_root()
}

/// Raiz padrão do run de um serviço: `default_run_root()` concat com
/// `<run_id>`.
pub fn default_service_state_dir(run_id: &str) -> PathBuf {
    default_run_root().join(run_id)
}

/// Nome canônico do serviço (schema de `metrics.json`).
pub const SERVICE_NAME: &str = "omnimind-kernel-engines-service";
/// Raiz padrão de estado por serviço (`$OMNIMIND_RUN_ROOT`, senão
/// `~/.local/share/omnimind/run`); veja [`default_run_root`].
pub const DEFAULT_RUN_ROOT: &str = "default";
/// `run_id` / diretório padrão (compatível com `runtime/manifest.yaml`).
pub const DEFAULT_RUN_ID: &str = "kernel-core";
/// Arquivo SQLite de estado.
pub const DB_FILE: &str = "state.sqlite";
/// Métricas publicadas atomicamente.
pub const METRICS_FILE: &str = "metrics.json";
/// Intervalo padrão entre ciclos (ms).
pub const DEFAULT_INTERVAL_MS: u64 = 1_000;
/// Neurônios do aparato freudiano (default do crate).
pub const FREUD_N_NEURONS: usize = N_NEURONS_DEFAULT;
/// Chaves canônicas de `service_metrics` (contrato do runtime).
pub const CORE_METRIC_KEYS: [&str; 5] = ["phi", "psi", "sigma", "maat", "epsilon"];

/// Flag de parada disparada por SIGTERM/SIGINT (async-signal-safe).
static STOP: AtomicBool = AtomicBool::new(false);

// ============================================================================
// Configuração / CLI
// ============================================================================

/// Configuração de execução do serviço.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceConfig {
    /// 0 = infinito.
    pub ticks: u64,
    pub interval_ms: u64,
    pub state_dir: PathBuf,
    /// `--once`: um ciclo, sem espera de intervalo.
    pub once: bool,
}

impl ServiceConfig {
    pub fn new<P: Into<PathBuf>>(state_dir: P) -> Self {
        Self {
            ticks: 0,
            interval_ms: DEFAULT_INTERVAL_MS,
            state_dir: state_dir.into(),
            once: false,
        }
    }

    /// `~/.local/share/omnimind/run/kernel-core` (ou
    /// `$OMNIMIND_RUN_ROOT/<run_id>` / `$OMNIMIND_STATE_ROOT/<run_id>`).
    pub fn default_state_dir() -> PathBuf {
        default_service_state_dir(DEFAULT_RUN_ID)
    }
}

/// Ação pedida na linha de comando.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliAction {
    Run(ServiceConfig),
    Status { state_dir: PathBuf },
    Help,
    Version,
}

pub const USAGE: &str = "\
omnimind-kernel-engines-service — engines reais do omnimind-kernel-core

USO:
  omnimind-kernel-engines-service [OPÇÕES]

OPÇÕES:
  --ticks N          número de ciclos (0 = infinito; padrão 0)
  --interval-ms MS   espera entre ciclos (padrão 1000)
  --state-dir PATH   diretório de estado (padrão /tmp/omnimind/run/kernel-core)
  --once             executa um ciclo e sai
  --status           imprime JSON de status e sai (somente leitura)
  -h, --help         esta ajuda
  -V, --version      versão do crate

SAÍDA: 0 em sucesso/SIGTERM, 1 em erro fatal, 2 em uso inválido.
";

/// Parse puro de argumentos (sem tocar o sistema), testável.
pub fn parse_cli(args: &[String]) -> Result<CliAction, String> {
    let mut cfg = ServiceConfig::new(ServiceConfig::default_state_dir());
    let mut want_status = false;
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--ticks" => {
                let v = args.get(i + 1).ok_or("--ticks requer um valor")?;
                cfg.ticks = v
                    .parse::<u64>()
                    .map_err(|_| format!("--ticks inválido: {v}"))?;
                i += 2;
            }
            "--interval-ms" => {
                let v = args.get(i + 1).ok_or("--interval-ms requer um valor")?;
                cfg.interval_ms = v
                    .parse::<u64>()
                    .map_err(|_| format!("--interval-ms inválido: {v}"))?;
                i += 2;
            }
            "--state-dir" => {
                let v = args.get(i + 1).ok_or("--state-dir requer um valor")?;
                if v.trim().is_empty() {
                    return Err("--state-dir vazio".to_string());
                }
                cfg.state_dir = PathBuf::from(v);
                i += 2;
            }
            "--once" => {
                cfg.once = true;
                cfg.ticks = 1;
                i += 1;
            }
            "--status" => {
                want_status = true;
                i += 1;
            }
            "-h" | "--help" => return Ok(CliAction::Help),
            "-V" | "--version" => return Ok(CliAction::Version),
            other => return Err(format!("argumento desconhecido: {other}")),
        }
    }
    if want_status {
        // --status nunca escreve: só o diretório importa.
        return Ok(CliAction::Status {
            state_dir: cfg.state_dir,
        });
    }
    Ok(CliAction::Run(cfg))
}

// ============================================================================
// Amostras / relatórios
// ============================================================================

/// Status de um engine dentro do ciclo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineStatus {
    /// Rodou com dados reais e finitos.
    Operational,
    /// Rodou, mas falta dependência/fonte (motivo obrigatório).
    Degraded,
    /// Rodou sobre substrato explicitamente emulado (rótulo obrigatório).
    Simulated,
    /// Falhou (pânico/erro) neste ciclo.
    Failed,
}

impl EngineStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Operational => "operational",
            Self::Degraded => "degraded",
            Self::Simulated => "simulated",
            Self::Failed => "failed",
        }
    }
}

/// Uma métrica com unidade e origem declaradas.
#[derive(Debug, Clone, PartialEq)]
pub struct MetricSample {
    pub key: String,
    pub value: Option<f64>,
    pub text: Option<String>,
    pub unit: &'static str,
    pub origin: String,
    pub reason: Option<String>,
}

impl MetricSample {
    /// Métrica numérica. Valores não finitos viram `None` + `reason`.
    pub fn number(
        key: impl Into<String>,
        value: f64,
        unit: &'static str,
        origin: impl Into<String>,
    ) -> Self {
        let (value, reason) = if value.is_finite() {
            (Some(value), None)
        } else {
            (None, Some("non_finite_value".to_string()))
        };
        Self {
            key: key.into(),
            value,
            text: None,
            unit,
            origin: origin.into(),
            reason,
        }
    }

    /// Métrica textual (ex.: volição, nível sector-5).
    pub fn text(
        key: impl Into<String>,
        value: impl Into<String>,
        unit: &'static str,
        origin: impl Into<String>,
    ) -> Self {
        Self {
            key: key.into(),
            value: None,
            text: Some(value.into()),
            unit,
            origin: origin.into(),
            reason: None,
        }
    }

    /// Métrica indisponível: `NULL` + motivo explícito (nunca inventar valor).
    pub fn unavailable(
        key: impl Into<String>,
        unit: &'static str,
        origin: impl Into<String>,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            key: key.into(),
            value: None,
            text: None,
            unit,
            origin: origin.into(),
            reason: Some(reason.into()),
        }
    }
}

/// Relatório de um engine no ciclo.
#[derive(Debug, Clone)]
pub struct EngineReport {
    pub engine: String,
    pub status: EngineStatus,
    pub reason: Option<String>,
    pub metrics: Vec<MetricSample>,
}

impl EngineReport {
    fn new(engine: &str, status: EngineStatus, reason: Option<String>) -> Self {
        Self {
            engine: engine.to_string(),
            status,
            reason,
            metrics: Vec::new(),
        }
    }
}

/// Resultado de um ciclo completo.
#[derive(Debug, Clone)]
pub struct CycleOutcome {
    pub cycle: u64,
    pub ok: bool,
    pub status: String,
    pub duration_ms: f64,
    pub engines: Vec<EngineReport>,
}

// ============================================================================
// Erros
// ============================================================================

#[derive(Debug)]
pub enum ServiceError {
    Io(std::io::Error),
    Db(rusqlite::Error),
    Json(serde_json::Error),
}

impl std::fmt::Display for ServiceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "io: {e}"),
            Self::Db(e) => write!(f, "sqlite: {e}"),
            Self::Json(e) => write!(f, "json: {e}"),
        }
    }
}

impl std::error::Error for ServiceError {}

impl From<std::io::Error> for ServiceError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<rusqlite::Error> for ServiceError {
    fn from(value: rusqlite::Error) -> Self {
        Self::Db(value)
    }
}

impl From<serde_json::Error> for ServiceError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json(value)
    }
}

/// Caminhos derivados do `state_dir`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServicePaths {
    pub state_dir: PathBuf,
    pub db_path: PathBuf,
    pub metrics_path: PathBuf,
}

impl ServicePaths {
    pub fn from_state_dir<P: Into<PathBuf>>(state_dir: P) -> Self {
        let state_dir = state_dir.into();
        Self {
            db_path: state_dir.join(DB_FILE),
            metrics_path: state_dir.join(METRICS_FILE),
            state_dir,
        }
    }
}

// ============================================================================
// Helpers de tempo / IO / build
// ============================================================================

/// Epoch atual em segundos (f64).
pub fn epoch_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Escrita atômica: `.tmp.<pid>` + `fsync` + `rename`.
pub fn atomic_write_json(path: &Path, value: &Value) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    let payload = serde_json::to_vec_pretty(value)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(&payload)?;
        file.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

/// Identificador de build: `$OMNIMIND_BUILD_SHA` → `git rev-parse` → `pkg:<versão>`.
pub fn detect_build_id() -> String {
    if let Ok(sha) = std::env::var("OMNIMIND_BUILD_SHA") {
        let sha = sha.trim().to_string();
        if !sha.is_empty() {
            return sha;
        }
    }
    if let Ok(out) = std::process::Command::new("git")
        .args(["rev-parse", "--short=12", "HEAD"])
        .output()
    {
        if out.status.success() {
            let sha = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !sha.is_empty() {
                return sha;
            }
        }
    }
    format!("pkg:{}", env!("CARGO_PKG_VERSION"))
}

/// Dorme em fatias de 25 ms, acordando cedo quando `stop` é sinalizado.
/// (SIGTERM com `SA_RESTART` não interrompe `sleep`, então fatiar é obrigatório.)
pub fn sleep_interruptible(stop: &AtomicBool, total_ms: u64) {
    let deadline = Instant::now() + Duration::from_millis(total_ms);
    while !stop.load(Ordering::Relaxed) {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        std::thread::sleep((deadline - now).min(Duration::from_millis(25)));
    }
}

/// Instala handlers de SIGTERM/SIGINT que apenas levantam [`STOP`].
pub fn install_signal_handlers() -> Result<(), String> {
    extern "C" fn handle(_sig: libc::c_int) {
        STOP.store(true, Ordering::SeqCst);
    }
    // SAFETY: `signal` com um handler que só grava um AtomicBool é
    // async-signal-safe; não alocamos nem travamos nada no handler.
    unsafe {
        if libc::signal(libc::SIGTERM, handle as *const () as libc::sighandler_t) == libc::SIG_ERR {
            return Err("não foi possível instalar handler de SIGTERM".to_string());
        }
        if libc::signal(libc::SIGINT, handle as *const () as libc::sighandler_t) == libc::SIG_ERR {
            return Err("não foi possível instalar handler de SIGINT".to_string());
        }
    }
    Ok(())
}

// ============================================================================
// Serviço
// ============================================================================

/// Serviço de engines: mantém os engines vivos entre ciclos e persiste tudo.
pub struct EnginesService {
    cfg: ServiceConfig,
    paths: ServicePaths,
    conn: Connection,
    run_id: String,
    build: String,
    pid: u32,
    started_at: f64,
    updated_at: f64,
    kernel: TranscendentKernel,
    freud: Freud10DApparatus,
    sketcher: TensorSketcher8192,
    desire: DesireEngine,
    /// Defender compartilhado com o kernel (instância privada do serviço).
    defender: Arc<RwLock<DodecatiadDefender>>,
    cycles_total: u64,
    cycles_ok: u64,
    cycles_failed: u64,
    last_success: bool,
    last_error: Option<String>,
    last_status: String,
    last_domain: Value,
    last_coupling_id: i64,
}

impl EnginesService {
    /// Abre (ou cria) o estado, inicializa engines reais e registra o run.
    pub fn open(cfg: ServiceConfig) -> Result<Self, ServiceError> {
        let paths = ServicePaths::from_state_dir(cfg.state_dir.clone());
        fs::create_dir_all(&paths.state_dir)?;
        let conn = Connection::open(&paths.db_path)?;
        // WAL + synchronous=NORMAL (contrato).
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.busy_timeout(Duration::from_millis(5_000))?;
        Self::migrate(&conn)?;
        // Evidência dos pragmas na conexão efetiva do serviço (`synchronous`
        // é por conexão; 1 = NORMAL).
        let journal_mode: String = conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap_or_else(|_| "unknown".to_string());
        let synchronous: i64 = conn
            .query_row("PRAGMA synchronous", [], |r| r.get(0))
            .unwrap_or(-1);
        println!(
            "[kernel-engines] sqlite journal_mode={} synchronous={} (1=NORMAL)",
            journal_mode, synchronous
        );

        let started_at = epoch_now();
        let pid = std::process::id();
        let run_id = format!("{}-{}-{}", DEFAULT_RUN_ID, (started_at * 1000.0) as i64, pid);
        let build = detect_build_id();

        // O kernel recebe um DodecatiadDefender PRIVADO (não mexe no singleton
        // global do crate) com todas as trilhas de persistência dentro do
        // state_dir: nada é escrito em `data/consciousness/` relativo ao CWD.
        let defender = Arc::new(RwLock::new(DodecatiadDefender::with_paths(
            paths.state_dir.join("dodecatiad").join("ci_baseline.json"),
            paths
                .state_dir
                .join("dodecatiad")
                .join("hot")
                .join("ci_baseline.json"),
            paths
                .state_dir
                .join("dodecatiad")
                .join("dodecatiad_audit.jsonl"),
        )));

        let kernel = TranscendentKernel::new_with_runtime_dir(
            true,
            paths.state_dir.join("multilattice"),
        )
        .with_defender(defender.clone());

        let service = Self {
            cfg,
            paths,
            conn,
            run_id,
            build,
            pid,
            started_at,
            updated_at: started_at,
            kernel,
            freud: Freud10DApparatus::new(FREUD_N_NEURONS),
            sketcher: TensorSketcher8192::default(),
            desire: DesireEngine::default(),
            defender,
            cycles_total: 0,
            cycles_ok: 0,
            cycles_failed: 0,
            last_success: false,
            last_error: Some("no_cycle_completed".to_string()),
            last_status: "degraded".to_string(),
            last_domain: json!({"engines": {}, "core": {}}),
            last_coupling_id: 0,
        };
        service.conn.execute(
            "INSERT INTO service_runs (run_id, started_at, ended_at, status, build)
             VALUES (?1, ?2, NULL, 'running', ?3)",
            params![service.run_id, service.started_at, service.build],
        )?;
        service.write_metrics()?;
        Ok(service)
    }

    /// Migrações idempotentes.
    fn migrate(conn: &Connection) -> Result<(), rusqlite::Error> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS service_runs (
                run_id TEXT PRIMARY KEY,
                started_at REAL NOT NULL,
                ended_at REAL,
                status TEXT NOT NULL,
                build TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS service_metrics (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                ts REAL NOT NULL,
                cycle INTEGER NOT NULL,
                key TEXT NOT NULL,
                value REAL,
                text_value TEXT,
                unit TEXT,
                origin TEXT,
                reason TEXT,
                run_id TEXT
             );
             CREATE INDEX IF NOT EXISTS idx_service_metrics_cycle
                ON service_metrics(cycle);
             CREATE TABLE IF NOT EXISTS engine_metrics (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                ts REAL NOT NULL,
                cycle INTEGER NOT NULL,
                engine TEXT NOT NULL,
                metric TEXT NOT NULL,
                value REAL,
                text_value TEXT,
                unit TEXT,
                origin TEXT,
                status TEXT NOT NULL,
                reason TEXT,
                run_id TEXT
             );
             CREATE INDEX IF NOT EXISTS idx_engine_metrics_engine_cycle
                ON engine_metrics(engine, cycle);
             CREATE TABLE IF NOT EXISTS engine_cycles (
                cycle INTEGER PRIMARY KEY,
                ts REAL NOT NULL,
                duration_ms REAL NOT NULL,
                status TEXT NOT NULL,
                engines_ok INTEGER NOT NULL,
                engines_degraded INTEGER NOT NULL,
                detail_json TEXT NOT NULL,
                run_id TEXT
             );",
        )
    }

    pub fn config(&self) -> &ServiceConfig {
        &self.cfg
    }

    pub fn paths(&self) -> &ServicePaths {
        &self.paths
    }

    pub fn cycles_total(&self) -> u64 {
        self.cycles_total
    }

    /// Executa um ciclo completo (engines reais → DB → metrics.json).
    pub fn run_cycle(&mut self) -> CycleOutcome {
        let cycle = self.cycles_total + 1;
        let started = Instant::now();
        let ts = epoch_now();

        let mut engines: Vec<EngineReport> = Vec::with_capacity(6);

        // ── 0. Sync lagged LLM coupling telemetry (fail-open) ─────────────
        self.sync_llm_coupling();

        // ── 1. Kernel ────────────────────────────────────────────────────
        let kernel_result = {
            let kernel = &mut self.kernel;
            std::panic::catch_unwind(AssertUnwindSafe(|| kernel.compute_physics(None)))
        };
        let mut kernel_panic: Option<String> = None;
        let state: Option<SystemState> = match kernel_result {
            Ok(state) => Some(state),
            Err(_) => {
                kernel_panic = Some("kernel panic during compute_physics".to_string());
                None
            }
        };

        engines.push(Self::kernel_report(state.as_ref(), kernel_panic.as_deref()));

        // ── 2. Dodecatiad (12+1) ─────────────────────────────────────────
        engines.push(self.dodecatiad_report(state.as_ref()));

        // ── 3. Freud 10D ─────────────────────────────────────────────────
        engines.push(self.freud_report(state.as_ref()));

        // ── 4. Desire / ε ────────────────────────────────────────────────
        engines.push(self.desire_report(state.as_ref()));

        // ── 5. Quantum bridge ────────────────────────────────────────────
        engines.push(self.quantum_report(state.as_ref()));

        // ── 6. Multi-lattice ─────────────────────────────────────────────
        engines.push(self.multilattice_report(state.as_ref()));

        // ── 7. Bio-Neuro & Dendritic coupling ────────────────────────────
        engines.push(self.bio_neuro_report());

        let duration_ms = started.elapsed().as_secs_f64() * 1000.0;
        let status = aggregate_status(&engines).to_string();
        let ok = !engines.iter().any(|e| e.status == EngineStatus::Failed);

        if let Err(err) = self.persist_cycle(cycle, ts, duration_ms, &status, &engines) {
            // Falha de persistência é fatal para o ciclo: registra e segue.
            self.last_error = Some(format!("persist_cycle: {err}"));
        }

        self.cycles_total = cycle;
        self.updated_at = ts;
        self.last_success = ok;
        self.last_status = status.clone();
        if ok {
            self.cycles_ok += 1;
            self.last_error = None;
        } else {
            self.cycles_failed += 1;
            self.last_error = kernel_panic
                .clone()
                .or_else(|| Some("engine_failed".to_string()));
        }
        self.last_domain = domain_json(&engines, duration_ms);
        let _ = self.write_metrics();

        CycleOutcome {
            cycle,
            ok,
            status,
            duration_ms,
            engines,
        }
    }

    fn kernel_report(state: Option<&SystemState>, panic_reason: Option<&str>) -> EngineReport {
        let origin_state = "TranscendentKernel::compute_physics -> SystemState";
        let Some(state) = state else {
            let reason = panic_reason.unwrap_or("kernel_state_unavailable");
            let mut report = EngineReport::new(
                "kernel",
                EngineStatus::Failed,
                Some(reason.to_string()),
            );
            for key in CORE_METRIC_KEYS {
                report.metrics.push(MetricSample::unavailable(
                    key,
                    core_unit(key),
                    origin_state,
                    reason,
                ));
            }
            return report;
        };

        let (status, reason) = if state.intent_valid {
            (EngineStatus::Operational, None)
        } else {
            (
                EngineStatus::Degraded,
                Some("duality_intent_blocked (Axioma da Dualidade)".to_string()),
            )
        };
        let mut report = EngineReport::new("kernel", status, reason);
        let m = &mut report.metrics;

        m.push(MetricSample::number(
            "phi",
            state.phi,
            "nats",
            origin_state,
        ));
        m.push(MetricSample::number(
            "phi_sovereign",
            state.phi_sovereign,
            "index",
            origin_state,
        ));
        m.push(MetricSample::number(
            "psi",
            state.psi,
            "dimensionless",
            origin_state,
        ));
        m.push(MetricSample::number(
            "sigma",
            state.sigma,
            "dimensionless",
            origin_state,
        ));
        m.push(MetricSample::number(
            "omega",
            state.omega,
            "dimensionless",
            origin_state,
        ));
        m.push(MetricSample::number(
            "maat",
            state.maat,
            "dimensionless",
            origin_state,
        ));
        m.push(MetricSample::number(
            "epsilon",
            state.epsilon,
            "dimensionless",
            origin_state,
        ));
        m.push(MetricSample::number(
            "free_energy",
            state.free_energy,
            "squared_error",
            origin_state,
        ));
        m.push(MetricSample::number(
            "entropy",
            state.entropy,
            "normalized_0_1",
            origin_state,
        ));
        m.push(MetricSample::number(
            "complexity",
            state.complexity,
            "nats",
            origin_state,
        ));
        m.push(MetricSample::number(
            "alpha_capacity",
            state.alpha_capacity,
            "ratio",
            "BionIntegrationWrapper (bion.rs) -> SystemState",
        ));
        m.push(MetricSample::number(
            "praxis_boost",
            state.praxis_boost,
            "ratio",
            "PedagogicalRefusalEngine (freire.rs) -> SystemState",
        ));
        m.push(MetricSample::number(
            "structural_gain",
            state.structural_gain,
            "index",
            "Lacanian R-S-I suture (kernel.rs::_apply_suture)",
        ));
        m.push(MetricSample::number(
            "phase_lock",
            state.phase_lock,
            "index",
            origin_state,
        ));
        m.push(MetricSample::number(
            "closeness_index",
            state.closeness_index,
            "index",
            "DodecatiadDefender::get_ci_with_continuity -> SystemState",
        ));
        m.push(MetricSample::number(
            "availability_p_mu_nu",
            state.availability_p_mu_nu,
            "index",
            origin_state,
        ));
        m.push(MetricSample::number(
            "lattice_cohesion",
            state.lattice_cohesion,
            "index",
            "SomaticSensor::sense_soma (thermal.rs)",
        ));
        m.push(MetricSample::number(
            "shear_tension",
            state.shear_tension,
            "dimensionless",
            origin_state,
        ));
        m.push(MetricSample::number(
            "betti_0",
            state.betti_0 as f64,
            "count",
            "HybridTopologicalEngine (topological.rs)",
        ));
        m.push(MetricSample::number(
            "betti_1",
            state.betti_1 as f64,
            "count",
            "HybridTopologicalEngine (topological.rs)",
        ));
        m.push(MetricSample::number(
            "thermodynamic_cost",
            state.thermodynamic_cost_joules,
            "joules",
            origin_state,
        ));
        m.push(MetricSample::number(
            "intent_valid",
            if state.intent_valid { 1.0 } else { 0.0 },
            "bool",
            "SovereignDuality::evaluate_intent (sovereign.rs)",
        ));
        m.push(MetricSample::text(
            "volition",
            state.volition.clone(),
            "enum",
            "AutonomousSovereignEngine::decide_action (kernel.rs)",
        ));
        report
    }

    fn dodecatiad_report(&mut self, state: Option<&SystemState>) -> EngineReport {
        let origin = "DodecatiadDefender::update_from_system_state + telemetry_snapshot";
        let Some(state) = state else {
            let mut report = EngineReport::new(
                "dodecatiad",
                EngineStatus::Degraded,
                Some("upstream_kernel_state_unavailable".to_string()),
            );
            report.metrics.push(MetricSample::unavailable(
                "csi",
                "index",
                origin,
                "upstream kernel cycle failed",
            ));
            return report;
        };

        // O kernel já chamou `update_from_system_state` no defender compartilhado
        // dentro de `compute_physics`; aqui apenas lemos o engine.
        let (tel, full, houses) = {
            let mut guard = self.defender.write();
            let tel = guard.telemetry_snapshot();
            let full = guard.get_full_sovereign_status();
            let houses = sorted_house_iter(&guard.dodecatiad_houses);
            (tel, full, houses)
        };

        let mut status = EngineStatus::Operational;
        let mut reason = None;
        if tel.houses_count != 13 {
            status = EngineStatus::Degraded;
            reason = Some(format!(
                "houses_count={} (esperado 13)",
                tel.houses_count
            ));
        } else if !tel.csi.is_finite() || !tel.gns.is_finite() {
            status = EngineStatus::Degraded;
            reason = Some("csi/gns não finitos".to_string());
        }

        let mut report = EngineReport::new("dodecatiad", status, reason);
        let m = &mut report.metrics;
        m.push(MetricSample::number("csi", tel.csi, "index", origin));
        m.push(MetricSample::number("gns", tel.gns, "score", origin));
        m.push(MetricSample::number(
            "sinthoma",
            tel.sinthoma,
            "index",
            origin,
        ));
        m.push(MetricSample::number(
            "qec_coherence",
            tel.qec_coherence,
            "index",
            origin,
        ));
        m.push(MetricSample::number(
            "houses_count",
            tel.houses_count as f64,
            "count",
            origin,
        ));
        m.push(MetricSample::number(
            "atlas_count",
            tel.atlas_count as f64,
            "count",
            "DodecatiadDefender::integrate_3i_atlas_89",
        ));
        m.push(MetricSample::number(
            "kilombo_count",
            tel.kilombo_count as f64,
            "count",
            origin,
        ));
        m.push(MetricSample::number(
            "total_centers",
            tel.total_centers as f64,
            "count",
            origin,
        ));
        m.push(MetricSample::number(
            "invariants_dynamic",
            if tel.invariants_dynamic { 1.0 } else { 0.0 },
            "bool",
            "DodecatiadDefender::update_invariants_from_triad",
        ));
        m.push(MetricSample::number(
            "cci",
            full.coupling.cci,
            "index",
            "CoupledCognitionModel::assess_from_houses (dodecatiad.rs)",
        ));
        m.push(MetricSample::number(
            "memory_integrity",
            full.dna_memory.memory_integrity,
            "index",
            "DnaHashMemory::memory_integrity (dodecatiad.rs)",
        ));
        m.push(MetricSample::number(
            "decay_rate",
            full.decay.decay_rate,
            "gns_per_hour",
            "HavengaCognitiveDecayModel::update_from_metrics",
        ));
        m.push(MetricSample::text(
            "alert_level",
            full.decay.alert_level.clone(),
            "enum",
            "HavengaCognitiveDecayModel::update_from_metrics",
        ));
        m.push(MetricSample::text(
            "sovereignty",
            full.interpretations.sovereignty.clone(),
            "enum",
            "DodecatiadDefender::get_full_sovereign_status",
        ));

        for (house, value) in houses {
            m.push(MetricSample::number(
                format!("house_{house}"),
                value,
                "potential",
                "DodecatiadDefender::dodecatiad_houses",
            ));
        }
        m.push(MetricSample::number(
            "quads_count",
            state
                .dodecatiad
                .as_ref()
                .map(|q| q.len() as f64)
                .unwrap_or(0.0),
            "count",
            "SystemState.dodecatiad (NeutrosophicQuadruple)",
        ));
        report
    }

    fn freud_report(&mut self, state: Option<&SystemState>) -> EngineReport {
        let origin_perception = "build_perception(SystemState{phi,psi,sigma,epsilon,omega})";
        let origin_forward = "Freud10DApparatus::forward (5 iters tanh(Wᵀ·s))";
        let Some(state) = state else {
            let mut report = EngineReport::new(
                "freud10d",
                EngineStatus::Degraded,
                Some("upstream_kernel_state_unavailable".to_string()),
            );
            report.metrics.push(MetricSample::unavailable(
                "omega",
                "dimensionless",
                origin_forward,
                "upstream kernel cycle failed",
            ));
            return report;
        };

        // A percepção usa apenas escalares reais do SystemState deste ciclo.
        // `epsilon_effective` não existe como canal separado no SystemState,
        // então é o próprio ε (declarado na origem).
        let payload = json!({
            "phi": state.phi,
            "psi": state.psi,
            "sigma": state.sigma,
            "epsilon": state.epsilon,
            "epsilon_effective": state.epsilon,
            "omega": state.omega,
        });
        let (perception, meta) = build_perception(&payload, FREUD_N_NEURONS);
        let (omega_out, state_vec) = self.freud.forward(&perception);

        let mut status = EngineStatus::Operational;
        let mut reason = None;
        if perception.len() != FREUD_N_NEURONS {
            status = EngineStatus::Degraded;
            reason = Some(format!(
                "perception_len={} (esperado {FREUD_N_NEURONS})",
                perception.len()
            ));
        } else if !omega_out.is_finite() {
            status = EngineStatus::Degraded;
            reason = Some("omega não finito".to_string());
        }

        let mut report = EngineReport::new("freud10d", status, reason);
        let m = &mut report.metrics;
        for (idx, name) in DIM_NAMES.iter().enumerate() {
            m.push(MetricSample::number(
                (*name).to_string(),
                state_vec[idx] as f64,
                "dimensionless",
                origin_forward,
            ));
        }
        m.push(MetricSample::number(
            "consciousness_omega",
            omega_out as f64,
            "dimensionless",
            origin_forward,
        ));
        m.push(MetricSample::number(
            "tension",
            self.freud
                .tension_history
                .last()
                .copied()
                .map(f64::from)
                .unwrap_or(f64::NAN),
            "dimensionless",
            "Freud10DApparatus::tension_history (Σ|state|)",
        ));
        match self.freud.pleasure_history.last().copied() {
            Some(p) => m.push(MetricSample::number(
                "pleasure",
                p as f64,
                "dimensionless",
                "Freud10DApparatus::pleasure_history (−Δtension)",
            )),
            None => m.push(MetricSample::unavailable(
                "pleasure",
                "dimensionless",
                "Freud10DApparatus::pleasure_history (−Δtension)",
                "no_prior_tension_in_history",
            )),
        }
        m.push(MetricSample::number(
            "n_neurons",
            self.freud.n_neurons as f64,
            "count",
            "Freud10DApparatus::n_neurons",
        ));
        m.push(MetricSample::text(
            "perception_mode",
            meta.mode.clone(),
            "enum",
            origin_perception,
        ));

        // 8192D Holographic TensorSketch (d13 × d15 × d27 × q19 via pure-Rust FFT).
        let (d13, d15) = {
            let mut guard = self.defender.write();
            let tel = guard.telemetry_snapshot();
            let houses: Vec<f32> = sorted_house_iter(&guard.dodecatiad_houses)
                .into_iter()
                .map(|(_, v)| v as f32)
                .collect();
            let mut d15_vec = houses.clone();
            d15_vec.push(tel.csi as f32);
            d15_vec.push(tel.gns as f32);
            (houses, d15_vec)
        };
        let d27: Option<Vec<f32>> = state.dodecatiad.as_ref().map(|quads| {
            let mut keys: Vec<&String> = quads.keys().collect();
            keys.sort();
            keys.into_iter()
                .flat_map(|k| {
                    let q = &quads[k];
                    [q.truth as f32, q.indeterminacy as f32, q.falsity as f32]
                })
                .take(27)
                .collect()
        });
        let q19 = vec![
            state.free_energy as f32,
            state.phi as f32,
            state.entropy as f32,
            state.complexity as f32,
            state.sigma as f32,
            state.omega as f32,
            state.psi as f32,
            state.epsilon as f32,
            state.lambda_res as f32,
            state.resonance as f32,
            state.axe as f32,
            state.c_plit as f32,
            state.aleph as f32,
            state.maat as f32,
            state.gamma as f32,
            state.zeta as f32,
            state.shear_tension as f32,
            state.phase_lock as f32,
            state.phi_sovereign as f32,
        ];
        let sketch_8192 = self.sketcher.compress_dodecatiad(
            Some(&d13),
            Some(&d15),
            d27.as_deref(),
            Some(&q19),
        );
        let sketch_summary = TensorSketcher8192::summarize(
            &sketch_8192,
            Some(&d13),
            Some(&d15),
            d27.as_deref(),
            Some(&q19),
        );
        let origin_sketch = "TensorSketcher8192::compress_dodecatiad (FFT circular conv)";
        m.push(MetricSample::number(
            "sketch_8192_dim",
            SKETCH_DIM as f64,
            "count",
            origin_sketch,
        ));
        m.push(MetricSample::number(
            "sketch_8192_l2",
            sketch_summary.l2_norm,
            "dimensionless",
            origin_sketch,
        ));
        m.push(MetricSample::number(
            "sketch_8192_ipr",
            sketch_summary.ipr,
            "ratio",
            origin_sketch,
        ));
        m.push(MetricSample::number(
            "sketch_8192_abs_max",
            sketch_summary.abs_max,
            "dimensionless",
            origin_sketch,
        ));
        m.push(MetricSample::number(
            "sketch_8192_active_scales",
            sketch_summary.active_scales as f64,
            "count",
            origin_sketch,
        ));
        m.push(MetricSample::text(
            "perception_source",
            format!(
                "kernel_core::SystemState(cycle={}, debug_terms={})",
                self.kernel.cycle_count, meta.epsilon_debug_terms_used_n
            ),
            "provenance",
            origin_perception,
        ));
        report
    }

    fn desire_report(&mut self, state: Option<&SystemState>) -> EngineReport {
        let origin = "DesireEngine::calculate_epsilon_desire(phi, 10, 100)";
        let Some(state) = state else {
            let mut report = EngineReport::new(
                "desire",
                EngineStatus::Degraded,
                Some("upstream_kernel_state_unavailable".to_string()),
            );
            report.metrics.push(MetricSample::unavailable(
                "epsilon_desire",
                "dimensionless",
                origin,
                "upstream kernel cycle failed",
            ));
            return report;
        };

        let eps = self.desire.calculate_epsilon_desire(state.phi, 10, 100);
        let status = if eps.is_finite() {
            EngineStatus::Operational
        } else {
            EngineStatus::Degraded
        };
        let reason = if eps.is_finite() {
            None
        } else {
            Some("epsilon_desire não finito".to_string())
        };
        let mut report = EngineReport::new("desire", status, reason);
        let m = &mut report.metrics;
        m.push(MetricSample::number(
            "epsilon_desire",
            eps,
            "dimensionless",
            origin,
        ));
        m.push(MetricSample::number(
            "lack_of_being",
            self.desire.lack_of_being,
            "dimensionless",
            "DesireEngine::lack_of_being",
        ));
        m.push(MetricSample::number(
            "phi_input",
            state.phi,
            "nats",
            "SystemState.phi",
        ));
        m.push(MetricSample::number(
            "max_phi_theoretical",
            self.desire.max_phi(),
            "nats",
            "DesireEngine::max_phi (PHI_STARK_TARGET)",
        ));
        report
    }

    /// Reads lagged LLM coupling telemetry from `OMNI_GEMELO_DB` (fail-open)
    /// and updates `DesireEngine` / `BioNeuroWeightResolver` with Banach <= 0.85.
    fn sync_llm_coupling(&mut self) {
        let Some(db_env) = std::env::var_os("OMNI_GEMELO_DB") else {
            return;
        };
        let db_path = PathBuf::from(db_env);
        if !db_path.exists() {
            return;
        }
        let Ok(conn) = Connection::open_with_flags(
            &db_path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        ) else {
            return;
        };
        let row: Result<(i64, Option<f64>, Option<f64>, Option<f64>), _> = conn.query_row(
            "SELECT id, chi_eff_mean, contract_drift, fidelity_chi4
             FROM llm_coupling_events ORDER BY id DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        );
        let Ok((cid, chi_eff, drift, fid_chi4)) = row else {
            return;
        };
        if cid <= self.last_coupling_id {
            return;
        }
        self.last_coupling_id = cid;
        let tel = BioNeuroTelemetry {
            eff_dim_ratio_mean: chi_eff.map(|c| (c / 64.0).clamp(0.0, 1.0)),
            contract_drift: drift,
            morphology_score: fid_chi4,
            ..Default::default()
        };
        self.desire.attach_dendritic_telemetry(Some(tel), None);
    }

    fn bio_neuro_report(&self) -> EngineReport {
        let snap = self.desire.lack_graph.resolver.snapshot();
        let gain = self
            .desire
            .lack_graph
            .resolver
            .dendritic_coincidence_gain(self.desire.bio_telemetry.as_ref());
        let mut report = EngineReport::new("bio_neuro", EngineStatus::Operational, None);
        let m = &mut report.metrics;
        m.push(MetricSample::number(
            "banach_contractive",
            if snap.banach_contractive { 1.0 } else { 0.0 },
            "flag",
            "BioNeuroWeightResolver::banach_contractive (||W||_2 <= 0.85)",
        ));
        m.push(MetricSample::number(
            "structural_depth",
            snap.structural_depth,
            "hops",
            "BioNeuroWeightResolver::structural_depth",
        ));
        m.push(MetricSample::number(
            "structural_morphology_score",
            snap.structural_morphology_score,
            "dimensionless",
            "BioNeuroWeightResolver::structural_morphology_score",
        ));
        m.push(MetricSample::number(
            "empirical_updates",
            snap.empirical_updates as f64,
            "count",
            "BioNeuroWeightResolver::empirical_updates",
        ));
        m.push(MetricSample::number(
            "coincidence_gain",
            gain,
            "multiplier",
            "DesireEngine::dendritic_coincidence_gain",
        ));
        m.push(MetricSample::number(
            "last_llm_coupling_id",
            self.last_coupling_id as f64,
            "id",
            "OMNI_GEMELO_DB::llm_coupling_events",
        ));
        report
    }

    fn quantum_report(&mut self, state: Option<&SystemState>) -> EngineReport {
        let origin = "PulsatileQuantumAllocator::evaluate_with_headroom -> kernel.last_quantum_decision";
        if state.is_none() {
            return EngineReport::new(
                "quantum_bridge",
                EngineStatus::Degraded,
                Some("upstream_kernel_state_unavailable".to_string()),
            );
        }
        let Some(decision) = self.kernel.last_quantum_decision.as_ref() else {
            let mut report = EngineReport::new(
                "quantum_bridge",
                EngineStatus::Degraded,
                Some("no_allocation_decision_this_cycle".to_string()),
            );
            report.metrics.push(MetricSample::unavailable(
                "allocated_qubits",
                "count",
                origin,
                "kernel não produziu decisão de alocação",
            ));
            return report;
        };

        let mut report = EngineReport::new("quantum_bridge", EngineStatus::Operational, None);
        let m = &mut report.metrics;
        m.push(MetricSample::number(
            "allocated_qubits",
            decision.desired_allocated_qubits as f64,
            "count",
            origin,
        ));
        m.push(MetricSample::number(
            "previous_allocated_qubits",
            decision.current_allocated_qubits as f64,
            "count",
            origin,
        ));
        m.push(MetricSample::number(
            "allocation_pressure",
            decision.allocation_pressure,
            "dimensionless",
            origin,
        ));
        m.push(MetricSample::number(
            "rsi_level",
            decision.rsi_level as f64,
            "level",
            "SeptenaryControl (3 RSI × 4 thermal)",
        ));
        m.push(MetricSample::number(
            "thermo_level",
            decision.thermo_level as f64,
            "level",
            "SeptenaryControl (3 RSI × 4 thermal)",
        ));
        m.push(MetricSample::text(
            "allocation_mode",
            decision.allocation_mode.clone(),
            "enum",
            origin,
        ));
        m.push(MetricSample::text(
            "reason",
            decision.reason.clone(),
            "provenance",
            origin,
        ));
        report
    }

    fn multilattice_report(&mut self, state: Option<&SystemState>) -> EngineReport {
        let origin = "MultiLatticeOrchestrator::collect_once_with_cycle -> kernel.last_multi_lattice";
        if state.is_none() {
            return EngineReport::new(
                "multilattice",
                EngineStatus::Degraded,
                Some("upstream_kernel_state_unavailable".to_string()),
            );
        }
        let Some(record) = self.kernel.last_multi_lattice.as_ref() else {
            let mut report = EngineReport::new(
                "multilattice",
                EngineStatus::Degraded,
                Some("no_multilattice_record_this_cycle".to_string()),
            );
            report.metrics.push(MetricSample::unavailable(
                "l_multilattice_var",
                "dimensionless",
                origin,
                "kernel não produziu registro multi-lattice",
            ));
            return report;
        };

        // Procedência declarada pelo próprio engine: nunca reportar /proc
        // emulado como silício físico.
        let env = record.telemetry_environment;
        let status = if record.is_qemu_simulated || env.is_qemu_simulated() {
            EngineStatus::Simulated
        } else {
            EngineStatus::Operational
        };
        let reason = if status == EngineStatus::Simulated {
            Some(format!(
                "telemetry_environment={} (substrato emulado declarado)",
                env.provenance_label()
            ))
        } else {
            None
        };

        let mut report = EngineReport::new("multilattice", status, reason);
        let m = &mut report.metrics;
        m.push(MetricSample::number(
            "l_multilattice_var",
            record.multilattice.l_multilattice_var,
            "dimensionless_variance",
            origin,
        ));
        m.push(MetricSample::number(
            "thermal_hysteresis_h_t",
            record.thermal_hysteresis_h_t,
            "dimensionless",
            origin,
        ));
        m.push(MetricSample::number(
            "cpu_headroom",
            record.vm_telemetry.cpu_headroom,
            "ratio",
            "VmFullTelemetrySnapshot::capture (/proc/loadavg)",
        ));
        m.push(MetricSample::number(
            "record_duration",
            record.duration_ms as f64,
            "ms",
            origin,
        ));
        m.push(MetricSample::number(
            "is_qemu_simulated",
            if record.is_qemu_simulated { 1.0 } else { 0.0 },
            "bool",
            origin,
        ));
        m.push(MetricSample::text(
            "sector5_level",
            record.sector5.level.as_str(),
            "enum",
            "classify_sector5 (multilattice.rs)",
        ));
        m.push(MetricSample::text(
            "telemetry_environment",
            env.provenance_label(),
            "provenance",
            "detect_telemetry_environment (thermal.rs)",
        ));
        m.push(MetricSample::text(
            "provenance_label",
            record.provenance_label.clone(),
            "provenance",
            origin,
        ));
        m.push(MetricSample::text(
            "volition_policy",
            format!("{:?}", record.volition_policy),
            "enum",
            "volition_policy_for(Sector5Level)",
        ));
        report
    }

    /// Grava um ciclo: `engine_cycles` + `engine_metrics` + `service_metrics`.
    fn persist_cycle(
        &mut self,
        cycle: u64,
        ts: f64,
        duration_ms: f64,
        status: &str,
        engines: &[EngineReport],
    ) -> Result<(), ServiceError> {
        let ok_count = engines
            .iter()
            .filter(|e| e.status == EngineStatus::Operational)
            .count();
        let degraded_count = engines
            .iter()
            .filter(|e| e.status != EngineStatus::Operational)
            .count();
        let detail = json!({
            "engines": engines
                .iter()
                .map(|e| {
                    json!({
                        "status": e.status.as_str(),
                        "reason": e.reason,
                        "metrics": e.metrics.len(),
                    })
                })
                .collect::<Vec<_>>(),
        });

        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO engine_cycles
                (cycle, ts, duration_ms, status, engines_ok, engines_degraded, detail_json, run_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                cycle as i64,
                ts,
                duration_ms,
                status,
                ok_count as i64,
                degraded_count as i64,
                detail.to_string(),
                self.run_id,
            ],
        )?;

        {
            let mut stmt = tx.prepare(
                "INSERT INTO engine_metrics
                    (ts, cycle, engine, metric, value, text_value, unit, origin, status, reason, run_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            )?;
            for engine in engines {
                for metric in &engine.metrics {
                    stmt.execute(params![
                        ts,
                        cycle as i64,
                        engine.engine,
                        metric.key,
                        metric.value,
                        metric.text,
                        metric.unit,
                        metric.origin,
                        engine.status.as_str(),
                        metric.reason,
                        self.run_id,
                    ])?;
                }
            }
        }

        {
            let kernel = engines.iter().find(|e| e.engine == "kernel");
            let mut stmt = tx.prepare(
                "INSERT INTO service_metrics
                    (ts, cycle, key, value, text_value, unit, origin, reason, run_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )?;
            for key in CORE_METRIC_KEYS {
                let sample = kernel.and_then(|k| k.metrics.iter().find(|m| m.key == key));
                match sample {
                    Some(m) => stmt.execute(params![
                        ts,
                        cycle as i64,
                        key,
                        m.value,
                        m.text,
                        m.unit,
                        m.origin,
                        m.reason,
                        self.run_id,
                    ])?,
                    None => stmt.execute(params![
                        ts,
                        cycle as i64,
                        key,
                        Option::<f64>::None,
                        Option::<String>::None,
                        core_unit(key),
                        "kernel report missing",
                        "metric_not_reported",
                        self.run_id,
                    ])?,
                };
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Documento `metrics.json` no schema do contrato.
    fn metrics_document(&self) -> Value {
        json!({
            "service": SERVICE_NAME,
            "status": self.last_status,
            "pid": self.pid,
            "started_at": self.started_at,
            "updated_at": self.updated_at,
            "build": self.build,
            "state_dir": self.paths.state_dir.display().to_string(),
            "db_path": self.paths.db_path.display().to_string(),
            "cycles_total": self.cycles_total,
            "cycles_ok": self.cycles_ok,
            "cycles_failed": self.cycles_failed,
            "last_cycle": self.cycles_total,
            "last_success": self.last_success,
            "last_error": self.last_error,
            "domain": self.last_domain,
        })
    }

    fn write_metrics(&self) -> Result<(), ServiceError> {
        atomic_write_json(&self.paths.metrics_path, &self.metrics_document())?;
        Ok(())
    }

    /// Fecha o run (status `completed`/`stopped`) e grava métricas finais.
    pub fn finish(mut self, run_status: &str) -> Result<RunSummary, ServiceError> {
        let ended_at = epoch_now();
        self.updated_at = ended_at;
        self.conn.execute(
            "UPDATE service_runs SET ended_at = ?1, status = ?2 WHERE run_id = ?3",
            params![ended_at, run_status, self.run_id],
        )?;
        self.write_metrics()?;
        Ok(self.summary(false))
    }

    /// Resumo em memória (também usado por [`finish`]).
    pub fn summary(&self, stopped_by_signal: bool) -> RunSummary {
        RunSummary {
            cycles_total: self.cycles_total,
            cycles_ok: self.cycles_ok,
            cycles_failed: self.cycles_failed,
            stopped_by_signal,
            status: self.last_status.clone(),
            state_dir: self.paths.state_dir.display().to_string(),
            db_path: self.paths.db_path.display().to_string(),
            metrics_path: self.paths.metrics_path.display().to_string(),
        }
    }
}

/// Regras de status agregado do serviço.
pub fn aggregate_status(engines: &[EngineReport]) -> &'static str {
    if engines.is_empty() {
        return "degraded";
    }
    if engines
        .iter()
        .any(|e| matches!(e.status, EngineStatus::Failed | EngineStatus::Degraded))
    {
        return "degraded";
    }
    if engines
        .iter()
        .all(|e| e.status == EngineStatus::Simulated)
    {
        return "simulated";
    }
    "operational"
}

fn core_unit(key: &str) -> &'static str {
    match key {
        "phi" => "nats",
        _ => "dimensionless",
    }
}

fn sorted_house_iter(houses: &std::collections::HashMap<String, f64>) -> Vec<(String, f64)> {
    let mut entries: Vec<(String, f64)> = houses.iter().map(|(k, v)| (k.clone(), *v)).collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    entries
}

/// `domain` do `metrics.json`: métricas por engine com unidade e origem.
pub fn domain_json(engines: &[EngineReport], duration_ms: f64) -> Value {
    let mut engines_map = Map::new();
    for engine in engines {
        let mut status = Map::new();
        status.insert("status".to_string(), json!(engine.status.as_str()));
        status.insert(
            "reason".to_string(),
            match &engine.reason {
                Some(r) => json!(r),
                None => Value::Null,
            },
        );
        let mut metrics = Map::new();
        for sample in &engine.metrics {
            metrics.insert(sample.key.clone(), metric_json(sample));
        }
        status.insert("metrics".to_string(), Value::Object(metrics));
        engines_map.insert(engine.engine.clone(), Value::Object(status));
    }

    let mut core = Map::new();
    if let Some(kernel) = engines.iter().find(|e| e.engine == "kernel") {
        for key in CORE_METRIC_KEYS {
            if let Some(sample) = kernel.metrics.iter().find(|m| m.key == key) {
                core.insert(key.to_string(), metric_json(sample));
            }
        }
    }

    json!({
        "engines": Value::Object(engines_map),
        "core": Value::Object(core),
        "cycle_duration_ms": {
            "value": duration_ms,
            "unit": "ms",
            "origin": "EnginesService::run_cycle",
        },
    })
}

fn metric_json(sample: &MetricSample) -> Value {
    let mut map = Map::new();
    map.insert(
        "value".to_string(),
        match sample.value {
            Some(v) => json!(v),
            None => Value::Null,
        },
    );
    map.insert("unit".to_string(), json!(sample.unit));
    map.insert("origin".to_string(), json!(sample.origin));
    if let Some(text) = &sample.text {
        map.insert("text".to_string(), json!(text));
    }
    if let Some(reason) = &sample.reason {
        map.insert("reason".to_string(), json!(reason));
    }
    Value::Object(map)
}

// ============================================================================
// Loop principal
// ============================================================================

/// Resumo devolvido ao encerrar.
#[derive(Debug, Clone, serde::Serialize)]
pub struct RunSummary {
    pub cycles_total: u64,
    pub cycles_ok: u64,
    pub cycles_failed: u64,
    pub stopped_by_signal: bool,
    pub status: String,
    pub state_dir: String,
    pub db_path: String,
    pub metrics_path: String,
}

/// Executa o serviço até `--ticks` ou até `stop` virar `true`.
pub fn run(cfg: &ServiceConfig, stop: &AtomicBool) -> Result<RunSummary, ServiceError> {
    let mut service = EnginesService::open(cfg.clone())?;
    println!(
        "[kernel-engines] start pid={} service={} ticks={} interval_ms={} state_dir={} build={}",
        std::process::id(),
        SERVICE_NAME,
        cfg.ticks,
        cfg.interval_ms,
        service.paths().state_dir.display(),
        service.build
    );

    let mut stopped_by_signal = false;
    loop {
        if stop.load(Ordering::SeqCst) {
            stopped_by_signal = true;
            break;
        }
        if cfg.ticks > 0 && service.cycles_total >= cfg.ticks {
            break;
        }

        let outcome = service.run_cycle();
        println!(
            "[kernel-engines] cycle={} ok={} status={} duration_ms={:.2} engines={}",
            outcome.cycle,
            outcome.ok,
            outcome.status,
            outcome.duration_ms,
            outcome
                .engines
                .iter()
                .map(|e| format!("{}:{}", e.engine, e.status.as_str()))
                .collect::<Vec<_>>()
                .join(",")
        );

        if cfg.ticks > 0 && service.cycles_total >= cfg.ticks {
            break;
        }
        if stop.load(Ordering::SeqCst) {
            stopped_by_signal = true;
            break;
        }
        if cfg.interval_ms > 0 && !cfg.once {
            sleep_interruptible(stop, cfg.interval_ms);
        }
    }

    let run_status = if stopped_by_signal { "stopped" } else { "completed" };
    let mut summary = service.finish(run_status)?;
    summary.stopped_by_signal = stopped_by_signal;
    println!(
        "[kernel-engines] exit status={} cycles_total={} ok={} failed={} signal={}",
        summary.status,
        summary.cycles_total,
        summary.cycles_ok,
        summary.cycles_failed,
        summary.stopped_by_signal
    );
    Ok(summary)
}

// ============================================================================
// --status (somente leitura)
// ============================================================================

/// Abre o SQLite em modo somente leitura sem jamais criar `-wal`/`-shm`.
///
/// - Se o `-shm` já existe (há writer ativo ou shutdown sujo), abre read-only
///   normal: leitura de WAL funciona sem criar nada.
/// - Caso contrário, abre com `immutable=1`, que lê apenas o arquivo principal
///   e não toca no diretório.
fn open_read_only(path: &Path) -> Option<Connection> {
    if !path.exists() {
        return None;
    }
    let shm = PathBuf::from(format!("{}-shm", path.display()));
    let base = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    if shm.exists() {
        if let Ok(conn) = Connection::open_with_flags(path, base) {
            let _ = conn.busy_timeout(Duration::from_millis(2_000));
            return Some(conn);
        }
    }
    let uri = format!("file:{}?immutable=1", path.display());
    let conn = Connection::open_with_flags(
        uri,
        base | OpenFlags::SQLITE_OPEN_URI,
    )
    .ok()?;
    let _ = conn.busy_timeout(Duration::from_millis(2_000));
    Some(conn)
}

fn count_rows(conn: &Connection, table: &str) -> Option<i64> {
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .ok()
}

/// Lê o estado publicado sem escrever nada (não abre DB de escrita,
/// não cria arquivos, não altera mtime).
pub fn status_snapshot(state_dir: &Path) -> Value {
    let paths = ServicePaths::from_state_dir(state_dir);
    let metrics: Option<Value> = fs::read_to_string(&paths.metrics_path)
        .ok()
        .and_then(|txt| serde_json::from_str(&txt).ok());

    let db = open_read_only(&paths.db_path);
    let mut rows = Map::new();
    let mut last_cycle_row: Value = Value::Null;
    let mut db_cycles: Option<i64> = None;
    let mut max_cycle: Option<i64> = None;

    if let Some(conn) = db.as_ref() {
        for table in ["service_runs", "service_metrics", "engine_metrics", "engine_cycles"] {
            rows.insert(
                table.to_string(),
                match count_rows(conn, table) {
                    Some(n) => json!(n),
                    None => Value::Null,
                },
            );
        }
        db_cycles = count_rows(conn, "engine_cycles");
        max_cycle = conn
            .query_row(
                "SELECT MAX(cycle) FROM engine_cycles",
                [],
                |r| r.get::<_, Option<i64>>(0),
            )
            .ok()
            .flatten();
        if let Ok(row) = conn.query_row(
            "SELECT cycle, ts, duration_ms, status, engines_ok, engines_degraded
               FROM engine_cycles ORDER BY cycle DESC LIMIT 1",
            [],
            |r| {
                Ok(json!({
                    "cycle": r.get::<_, i64>(0)?,
                    "ts": r.get::<_, f64>(1)?,
                    "duration_ms": r.get::<_, f64>(2)?,
                    "status": r.get::<_, String>(3)?,
                    "engines_ok": r.get::<_, i64>(4)?,
                    "engines_degraded": r.get::<_, i64>(5)?,
                }))
            },
        ) {
            last_cycle_row = row;
        }
    }

    let status = metrics
        .as_ref()
        .and_then(|m| m.get("status"))
        .and_then(|s| s.as_str())
        .unwrap_or(if paths.db_path.exists() {
            "degraded"
        } else {
            "absent"
        })
        .to_string();

    json!({
        "service": SERVICE_NAME,
        "mode": "status_read_only",
        "status": status,
        "state_dir": paths.state_dir.display().to_string(),
        "db_path": paths.db_path.display().to_string(),
        "db_present": paths.db_path.exists(),
        "metrics_path": paths.metrics_path.display().to_string(),
        "metrics_present": paths.metrics_path.exists(),
        "cycles_total": metrics
            .as_ref()
            .and_then(|m| m.get("cycles_total"))
            .and_then(|v| v.as_u64())
            .or(max_cycle.map(|v| v as u64))
            .unwrap_or(0),
        "db_cycles": db_cycles,
        "rows": Value::Object(rows),
        "last_engine_cycle": last_cycle_row,
        "metrics": match metrics {
            Some(m) => m,
            None => Value::Null,
        },
    })
}

/// Entry-point compartilhado pelos binários: devolve o exit code.
pub fn main_with_args(args: &[String]) -> i32 {
    match parse_cli(args) {
        Ok(CliAction::Help) => {
            print!("{USAGE}");
            0
        }
        Ok(CliAction::Version) => {
            println!("{SERVICE_NAME} {}", env!("CARGO_PKG_VERSION"));
            0
        }
        Ok(CliAction::Status { state_dir }) => {
            let snapshot = status_snapshot(&state_dir);
            match serde_json::to_string_pretty(&snapshot) {
                Ok(text) => {
                    println!("{text}");
                    0
                }
                Err(err) => {
                    eprintln!("[kernel-engines] erro ao serializar status: {err}");
                    1
                }
            }
        }
        Ok(CliAction::Run(cfg)) => {
            if let Err(err) = install_signal_handlers() {
                eprintln!("[kernel-engines] erro ao instalar sinais: {err}");
                return 1;
            }
            match run(&cfg, &STOP) {
                Ok(_) => 0,
                Err(err) => {
                    eprintln!("[kernel-engines] erro fatal: {err}");
                    1
                }
            }
        }
        Err(err) => {
            eprintln!("[kernel-engines] {err}\n\n{USAGE}");
            2
        }
    }
}

/// Mutex para serializar testes que usam estado global (env/singleton).
#[cfg(test)]
static TEST_LOCK: parking_lot::Mutex<()> = parking_lot::Mutex::new(());

// ============================================================================
// Testes
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(tag: &str) -> Self {
            let nonce = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let path = std::env::temp_dir().join(format!(
                "omnimind_kernel_engines_{}_{}_{}",
                tag,
                std::process::id(),
                nonce
            ));
            fs::create_dir_all(&path).expect("criar temp dir");
            Self { path }
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn lock() -> parking_lot::MutexGuard<'static, ()> {
        TEST_LOCK.lock()
    }

    fn read_metrics(dir: &Path) -> Value {
        let text = fs::read_to_string(dir.join(METRICS_FILE)).expect("metrics.json");
        serde_json::from_str(&text).expect("metrics.json válido")
    }

    fn query_i64(conn: &Connection, sql: &str) -> i64 {
        conn.query_row(sql, [], |r| r.get(0)).expect("query")
    }

    #[test]
    fn test_parse_cli_full_and_defaults() {
        let cfg = ServiceConfig::new("/tmp/x");
        assert_eq!(cfg.ticks, 0);
        assert_eq!(cfg.interval_ms, DEFAULT_INTERVAL_MS);

        let args: Vec<String> = ["--ticks", "3", "--interval-ms", "50", "--state-dir", "/tmp/y"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        match parse_cli(&args).unwrap() {
            CliAction::Run(cfg) => {
                assert_eq!(cfg.ticks, 3);
                assert_eq!(cfg.interval_ms, 50);
                assert_eq!(cfg.state_dir, PathBuf::from("/tmp/y"));
                assert!(!cfg.once);
            }
            other => panic!("esperado Run, veio {other:?}"),
        }

        let once: Vec<String> = ["--once"].iter().map(|s| s.to_string()).collect();
        match parse_cli(&once).unwrap() {
            CliAction::Run(cfg) => {
                assert!(cfg.once);
                assert_eq!(cfg.ticks, 1);
            }
            other => panic!("esperado Run, veio {other:?}"),
        }

        let status: Vec<String> = ["--status", "--state-dir", "/tmp/z"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(
            parse_cli(&status).unwrap(),
            CliAction::Status {
                state_dir: PathBuf::from("/tmp/z")
            }
        );

        let bad: Vec<String> = ["--ticks", "abc"].iter().map(|s| s.to_string()).collect();
        assert!(parse_cli(&bad).is_err());
        let unknown: Vec<String> = ["--nope"].iter().map(|s| s.to_string()).collect();
        assert!(parse_cli(&unknown).is_err());
    }

    #[test]
    fn test_metric_sample_null_and_reason() {
        let nan = MetricSample::number("x", f64::NAN, "index", "test");
        assert!(nan.value.is_none());
        assert_eq!(nan.reason.as_deref(), Some("non_finite_value"));
        let json = metric_json(&nan);
        assert!(json["value"].is_null());
        assert_eq!(json["reason"], "non_finite_value");
        assert_eq!(json["unit"], "index");
        assert_eq!(json["origin"], "test");

        let unavailable = MetricSample::unavailable("y", "count", "src", "sem fonte");
        let json = metric_json(&unavailable);
        assert!(json["value"].is_null());
        assert_eq!(json["reason"], "sem fonte");
    }

    #[test]
    fn test_aggregate_status_rules() {
        let ok = EngineReport::new("a", EngineStatus::Operational, None);
        let degraded = EngineReport::new("b", EngineStatus::Degraded, Some("x".into()));
        let failed = EngineReport::new("c", EngineStatus::Failed, Some("y".into()));
        let simulated = EngineReport::new("d", EngineStatus::Simulated, Some("z".into()));

        assert_eq!(aggregate_status(&[]), "degraded");
        assert_eq!(aggregate_status(&[ok.clone()]), "operational");
        assert_eq!(aggregate_status(&[ok.clone(), simulated.clone()]), "operational");
        assert_eq!(aggregate_status(&[simulated.clone()]), "simulated");
        assert_eq!(aggregate_status(&[ok.clone(), degraded]), "degraded");
        assert_eq!(aggregate_status(&[ok, failed]), "degraded");
    }

    #[test]
    fn test_service_two_cycles_persist_db_and_metrics() {
        let _guard = lock();
        let dir = TempDir::new("cycles");
        let mut cfg = ServiceConfig::new(&dir.path);
        cfg.interval_ms = 0;
        let mut service = EnginesService::open(cfg).expect("open");

        // Estado inicial publicado antes do primeiro ciclo.
        let initial = read_metrics(&dir.path);
        assert_eq!(initial["service"], SERVICE_NAME);
        assert_eq!(initial["cycles_total"], 0);
        assert_eq!(initial["status"], "degraded");
        assert_eq!(initial["last_error"], "no_cycle_completed");
        assert!(dir.path.join(DB_FILE).exists());

        let first = service.run_cycle();
        assert_eq!(first.cycle, 1);
        assert!(first.engines.len() >= 6, "engines: {}", first.engines.len());
        assert!(first.duration_ms > 0.0);

        let second = service.run_cycle();
        assert_eq!(second.cycle, 2);
        // Engine kernel deve ser operational em condições normais do host.
        let kernel = second
            .engines
            .iter()
            .find(|e| e.engine == "kernel")
            .expect("kernel report");
        assert!(
            matches!(kernel.status, EngineStatus::Operational | EngineStatus::Degraded),
            "kernel status inesperado: {:?}",
            kernel.status
        );

        let cycles_total = service.cycles_total();
        assert_eq!(cycles_total, 2);
        let summary = service.finish("completed").expect("finish");
        assert_eq!(summary.cycles_total, 2);

        let metrics = read_metrics(&dir.path);
        assert_eq!(metrics["cycles_total"], 2);
        assert_eq!(metrics["last_cycle"], 2);
        assert_eq!(metrics["cycles_ok"], 2);
        assert_eq!(metrics["cycles_failed"], 0);
        assert_eq!(metrics["last_success"], true);
        assert!(metrics["last_error"].is_null());
        assert_eq!(metrics["state_dir"], dir.path.display().to_string());
        assert_eq!(metrics["db_path"], dir.path.join(DB_FILE).display().to_string());

        // Domain: engines + core com unidade/origem.
        let domain = &metrics["domain"];
        let engines = domain["engines"].as_object().expect("domain.engines");
        for name in ["kernel", "dodecatiad", "freud10d", "desire", "quantum_bridge", "multilattice", "bio_neuro"] {
            assert!(engines.contains_key(name), "engine {name} ausente no domain");
        }
        for key in CORE_METRIC_KEYS {
            let sample = &domain["core"][key];
            assert!(sample["unit"].is_string(), "core.{key}.unit");
            assert!(sample["origin"].is_string(), "core.{key}.origin");
            assert!(sample["value"].is_number(), "core.{key}.value real");
        }
        let phi = domain["engines"]["kernel"]["metrics"]["phi"]["value"]
            .as_f64()
            .expect("phi real");
        assert!(phi.is_finite() && phi >= 0.0);
        let freud_omega = domain["engines"]["freud10d"]["metrics"]["omega"]["value"]
            .as_f64()
            .expect("freud omega real");
        assert!(freud_omega.is_finite());
        assert_eq!(
            domain["engines"]["freud10d"]["metrics"]["perception_source"]["text"]
                .as_str()
                .map(|s| s.contains("SystemState")),
            Some(true)
        );

        // DB: linhas reais por ciclo e por engine.
        let conn = Connection::open(dir.path.join(DB_FILE)).expect("db");
        assert_eq!(query_i64(&conn, "SELECT COUNT(*) FROM engine_cycles"), 2);
        assert_eq!(
            query_i64(&conn, "SELECT COUNT(*) FROM service_metrics"),
            2 * CORE_METRIC_KEYS.len() as i64
        );
        let engine_metric_rows = query_i64(&conn, "SELECT COUNT(*) FROM engine_metrics");
        assert!(
            engine_metric_rows > 100,
            "engine_metrics rows = {engine_metric_rows}"
        );
        assert_eq!(
            query_i64(&conn, "SELECT COUNT(*) FROM engine_metrics WHERE engine='freud10d'"),
            2 * 21
        );
        assert_eq!(query_i64(&conn, "SELECT COUNT(*) FROM service_runs"), 1);
        assert_eq!(
            query_i64(
                &conn,
                "SELECT COUNT(*) FROM service_runs WHERE ended_at IS NOT NULL AND status='completed'"
            ),
            1
        );
        // Nenhuma métrica numérica não-finita pode ter sido gravada como valor.
        assert_eq!(
            query_i64(
                &conn,
                "SELECT COUNT(*) FROM engine_metrics WHERE value IS NOT NULL AND (value != value)"
            ),
            0
        );
        // Prazer no ciclo 1 é indisponível (sem tensão anterior) e traz motivo.
        assert_eq!(
            query_i64(
                &conn,
                "SELECT COUNT(*) FROM engine_metrics
                  WHERE metric='pleasure' AND cycle=1 AND value IS NULL AND reason IS NOT NULL"
            ),
            1
        );
        // Prazer no ciclo 2 já é real.
        assert_eq!(
            query_i64(
                &conn,
                "SELECT COUNT(*) FROM engine_metrics
                  WHERE metric='pleasure' AND cycle=2 AND value IS NOT NULL"
            ),
            1
        );
        // WAL ativo.
        let mode: String = conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .expect("journal_mode");
        assert_eq!(mode.to_lowercase(), "wal");
    }

    #[test]
    fn test_status_snapshot_is_read_only() {
        let _guard = lock();
        let dir = TempDir::new("status");
        let mut cfg = ServiceConfig::new(&dir.path);
        cfg.interval_ms = 0;
        let mut service = EnginesService::open(cfg).expect("open");
        service.run_cycle();
        service.finish("completed").expect("finish");

        let db_path = dir.path.join(DB_FILE);
        let metrics_path = dir.path.join(METRICS_FILE);
        let before_db = fs::metadata(&db_path).expect("db meta");
        let before_metrics = fs::metadata(&metrics_path).expect("metrics meta");
        let before_list: Vec<String> = {
            let mut names: Vec<String> = fs::read_dir(&dir.path)
                .unwrap()
                .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().to_string()))
                .collect();
            names.sort();
            names
        };
        let before_rows = {
            let conn = Connection::open(&db_path).unwrap();
            (
                query_i64(&conn, "SELECT COUNT(*) FROM engine_cycles"),
                query_i64(&conn, "SELECT COUNT(*) FROM engine_metrics"),
                query_i64(&conn, "SELECT COUNT(*) FROM service_metrics"),
            )
        };

        let snapshot = status_snapshot(&dir.path);
        assert_eq!(snapshot["mode"], "status_read_only");
        let metrics_status = read_metrics(&dir.path)["status"].clone();
        assert_eq!(snapshot["status"], metrics_status);
        assert_eq!(snapshot["cycles_total"], 1);
        assert_eq!(snapshot["db_cycles"], 1);
        assert_eq!(snapshot["rows"]["engine_cycles"], 1);
        assert_eq!(snapshot["last_engine_cycle"]["cycle"], 1);
        assert!(snapshot["metrics"]["domain"]["core"]["phi"]["value"].is_number());

        // Prova de não-escrita: arquivos, mtimes e contagens idênticos.
        let after_list: Vec<String> = {
            let mut names: Vec<String> = fs::read_dir(&dir.path)
                .unwrap()
                .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().to_string()))
                .collect();
            names.sort();
            names
        };
        assert_eq!(before_list, after_list, "status não pode criar/remover arquivos");
        let after_db = fs::metadata(&db_path).expect("db meta");
        let after_metrics = fs::metadata(&metrics_path).expect("metrics meta");
        assert_eq!(before_db.len(), after_db.len(), "status não pode alterar o DB");
        assert_eq!(
            before_db.modified().unwrap(),
            after_db.modified().unwrap(),
            "status não pode alterar mtime do DB"
        );
        assert_eq!(
            before_metrics.modified().unwrap(),
            after_metrics.modified().unwrap(),
            "status não pode alterar mtime do metrics.json"
        );
        let after_rows = {
            let conn = Connection::open(&db_path).unwrap();
            (
                query_i64(&conn, "SELECT COUNT(*) FROM engine_cycles"),
                query_i64(&conn, "SELECT COUNT(*) FROM engine_metrics"),
                query_i64(&conn, "SELECT COUNT(*) FROM service_metrics"),
            )
        };
        assert_eq!(before_rows, after_rows);
    }

    #[test]
    fn test_status_snapshot_absent_state_is_empty_and_readonly() {
        let _guard = lock();
        let dir = TempDir::new("absent");
        let snapshot = status_snapshot(&dir.path);
        assert_eq!(snapshot["status"], "absent");
        assert_eq!(snapshot["db_present"], false);
        assert_eq!(snapshot["metrics_present"], false);
        assert_eq!(snapshot["cycles_total"], 0);
        // Não pode ter criado nada.
        let entries: Vec<_> = fs::read_dir(&dir.path).unwrap().filter_map(|e| e.ok()).collect();
        assert!(entries.is_empty(), "status não pode criar arquivos: {entries:?}");
    }

    #[test]
    fn test_run_honours_stop_flag() {
        let _guard = lock();
        let dir = TempDir::new("stop");
        let mut cfg = ServiceConfig::new(&dir.path);
        cfg.ticks = 0; // infinito
        cfg.interval_ms = 50;

        let stop = AtomicBool::new(false);
        let dir_path = dir.path.clone();
        let flag = &stop;
        let handle = std::thread::scope(|scope| {
            let worker = scope.spawn(|| run(&cfg, flag));
            // A inicialização do kernel é pesada; espera o 1º ciclo persistido
            // antes de sinalizar parada (SIGTERM real só chega com o loop vivo).
            let metrics_path = dir_path.join(METRICS_FILE);
            let deadline = Instant::now() + Duration::from_secs(60);
            loop {
                let cycles = fs::read_to_string(&metrics_path)
                    .ok()
                    .and_then(|txt| serde_json::from_str::<Value>(&txt).ok())
                    .and_then(|v| v.get("cycles_total").and_then(|c| c.as_u64()))
                    .unwrap_or(0);
                if cycles >= 1 || Instant::now() > deadline {
                    break;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            stop.store(true, Ordering::SeqCst);
            worker.join().expect("thread")
        });

        let summary = handle.expect("run");
        assert!(summary.stopped_by_signal, "deve registrar parada por sinal");
        assert!(summary.cycles_total >= 1, "deve ter rodado ao menos 1 ciclo");
        let metrics = read_metrics(&dir_path);
        assert_eq!(metrics["cycles_total"], summary.cycles_total);
        let conn = Connection::open(dir_path.join(DB_FILE)).unwrap();
        assert_eq!(
            query_i64(&conn, "SELECT COUNT(*) FROM engine_cycles"),
            summary.cycles_total as i64
        );
        assert_eq!(
            query_i64(&conn, "SELECT COUNT(*) FROM service_runs WHERE status='stopped'"),
            1
        );
    }

    #[test]
    fn test_sleep_interruptible_wakes_early() {
        let stop = AtomicBool::new(false);
        let started = Instant::now();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(60));
                stop.store(true, Ordering::SeqCst);
            });
            sleep_interruptible(&stop, 2_000);
        });
        assert!(
            started.elapsed() < Duration::from_millis(600),
            "sleep deveria acordar cedo, levou {:?}",
            started.elapsed()
        );
    }
}
