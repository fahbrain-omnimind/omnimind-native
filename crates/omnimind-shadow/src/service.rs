// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Serviço de contrato do gêmeo (`omnimind-shadow-service`).
//!
//! **Não reimplementa o daemon.** Cada tick chama
//! [`SovereignGemelo54Daemon::tick_once`] — o mesmo motor de
//! `omnimind-gemelo-daemon` (observer / full-twin / auto-failover, veredito
//! ternário, contrato de persistência, frame NSH) — e o envolve no contrato de
//! runtime (`docs/RUNTIME_CONTRACT.md`): `state.sqlite` WAL, `metrics.json`
//! atômico, Parquet por tick, CLI `--ticks/--interval-ms/--state-dir/--once/
//! --status`, SIGTERM/SIGINT graciosos com código 0.
//!
//! O estado interno do gêmeo continua no **banco dele**
//! (`<state_dir>/gemelo_daemon.sqlite`, WAL) e nos artefatos dele
//! (`gemelo_state.json`, contrato, frame NSH, nutriente ancestral); este
//! serviço mantém o banco de serviço (`<state_dir>/state.sqlite`) com uma
//! linha por tick e publica a leitura da máquina (`/proc` + `/sys`) junto do
//! veredito. Nada é duplicado: o serviço é a casca de contrato, não uma cópia
//! do gêmeo.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Value};

use omnimind_ternary::Trit;

use crate::daemon::{DaemonTickKind, SovereignGemelo54Daemon};
use crate::observer::{GemeloConfig, GemeloOperatingMode};
use crate::sensors::SystemSensorsSnapshot;
use crate::snapshot::{self, LakeSummary, ShadowSnapshot};
use crate::kernel_ternary::KernelTernaryConfig;

/// Nome canônico do serviço.
pub const SERVICE_NAME: &str = "omnimind-shadow-service";
/// Diretório de estado padrão (o mesmo do `runtime/manifest.yaml`).
pub const DEFAULT_STATE_DIR: &str = "/tmp/omnimind/run/shadow";
/// Arquivo SQLite do serviço.
pub const DB_FILE: &str = "state.sqlite";
/// Arquivo de métricas.
pub const METRICS_FILE: &str = "metrics.json";
/// SQLite próprio do daemon do gêmeo (não é o banco do serviço).
pub const DAEMON_DB_FILE: &str = "gemelo_daemon.sqlite";
/// Schema do `metrics.json` declarado no manifesto.
pub const METRICS_SCHEMA: &str = "omnimind-runtime-metrics/v1";
/// Superfície NSH compartilhada padrão (a mesma do daemon).
pub const DEFAULT_NSH_PATH: &str = "/dev/shm/omnimind_gemelo_observer.bin";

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
    /// Uso incorreto da CLI.
    #[error("uso: {0}")]
    Usage(String),
    /// Tick do gêmeo falhou.
    #[error("gêmeo: {0}")]
    Twin(String),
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

/// Pede parada graciosa programaticamente.
pub fn request_shutdown() {
    SHUTDOWN.store(true, Ordering::Release);
}

/// Limpa o pedido de parada.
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

/// Modo do gêmeo na CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeArg {
    /// Observador (fallback federado): lê o primário e publica veredito.
    Observer,
    /// Gêmeo completo nativo (kernel + integration loop).
    FullTwin,
    /// Auto-failover conforme idade do primário.
    AutoFailover,
}

impl ModeArg {
    fn as_mode(self, stale_threshold_s: f64) -> GemeloOperatingMode {
        match self {
            ModeArg::Observer => GemeloOperatingMode::ObserverOnly,
            ModeArg::FullTwin => GemeloOperatingMode::NativeFullTwin,
            ModeArg::AutoFailover => GemeloOperatingMode::AutoFailover {
                primary_stale_threshold_s: stale_threshold_s,
            },
        }
    }

    fn name(self) -> &'static str {
        match self {
            ModeArg::Observer => "observer_only",
            ModeArg::FullTwin => "native_full_twin",
            ModeArg::AutoFailover => "auto_failover",
        }
    }
}

/// Configuração de execução.
#[derive(Debug, Clone)]
pub struct ServiceConfig {
    /// Ticks (`0` = infinito).
    pub ticks: u64,
    /// Intervalo entre ticks (ms).
    pub interval_ms: u64,
    /// Diretório de estado.
    pub state_dir: PathBuf,
    /// Modo do gêmeo.
    pub mode: ModeArg,
    /// Raiz do projeto (paths de estado do primário/dodecatiad).
    pub project_root: Option<PathBuf>,
    /// Superfície NSH (frame OMNIHOT1 do observador).
    pub shm_path: Option<PathBuf>,
    /// Limite de idade do primário para auto-failover (s).
    pub stale_threshold_s: f64,
    /// Habilita o bridge ternário do kernel (`/proc/omnimind`) — opt-in.
    pub kernel_ternary: bool,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            ticks: 0,
            interval_ms: 1000,
            state_dir: PathBuf::from(DEFAULT_STATE_DIR),
            mode: ModeArg::Observer,
            project_root: None,
            shm_path: None,
            stale_threshold_s: 1800.0,
            kernel_ternary: false,
        }
    }
}

impl ServiceConfig {
    /// Um tick e sai.
    pub fn once() -> Self {
        Self {
            ticks: 1,
            ..Self::default()
        }
    }

    /// Caminho do SQLite do serviço.
    pub fn db_path(&self) -> PathBuf {
        self.state_dir.join(DB_FILE)
    }

    /// Caminho do SQLite do daemon do gêmeo.
    pub fn daemon_db_path(&self) -> PathBuf {
        self.state_dir.join(DAEMON_DB_FILE)
    }

    /// Caminho do `metrics.json`.
    pub fn metrics_path(&self) -> PathBuf {
        self.state_dir.join(METRICS_FILE)
    }

    /// Superfície NSH efetiva.
    pub fn nsh_path(&self) -> PathBuf {
        self.shm_path
            .clone()
            .unwrap_or_else(|| PathBuf::from(DEFAULT_NSH_PATH))
    }

    /// Raiz do projeto efetiva (`PROJECT_ROOT` ou diretório atual).
    pub fn resolved_project_root(&self) -> PathBuf {
        self.project_root.clone().unwrap_or_else(|| {
            std::env::var("PROJECT_ROOT")
                .map(PathBuf::from)
                .ok()
                .or_else(|| std::env::current_dir().ok())
                .unwrap_or_else(|| PathBuf::from("."))
        })
    }

    /// Configuração do daemon do gêmeo com os artefatos isolados no
    /// `state_dir` (o banco do daemon é dele; o do serviço é outro).
    pub fn gemelo_config(&self) -> GemeloConfig {
        let mut cfg = GemeloConfig::for_project_root(self.resolved_project_root());
        cfg.sqlite_path = self.daemon_db_path();
        cfg.gemelo_state_path = self.state_dir.join("gemelo_state.json");
        cfg.contract_monitor_runtime_path = self.state_dir.join("gemelo_contract_monitor.json");
        cfg.nsh_shm_path = self.nsh_path();
        cfg.nutrients_dir = self.state_dir.join("ancestral_nutrients");
        cfg.tick_interval_ms = self.interval_ms.max(1);
        cfg.mode = self.mode.as_mode(self.stale_threshold_s);
        let mut kt = KernelTernaryConfig::default();
        kt.enabled = self.kernel_ternary;
        if self.kernel_ternary {
            kt = KernelTernaryConfig::from_env();
            kt.enabled = true;
        }
        cfg.kernel_ternary = kt;
        cfg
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
        if !(self.stale_threshold_s > 0.0 && self.stale_threshold_s.is_finite()) {
            return Err(ServiceError::Usage(
                "--stale-threshold-s deve ser finito e > 0".into(),
            ));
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
    /// Execução normal.
    Run(ServiceConfig),
}

/// Texto de ajuda.
pub fn usage_text() -> &'static str {
    "uso: omnimind-shadow-service [OPÇÕES]

  --ticks N                número de ticks (0 = infinito; padrão 0)
  --interval-ms MS         intervalo entre ticks em ms (padrão 1000)
  --state-dir PATH         diretório de estado (padrão /tmp/omnimind/run/shadow)
  --mode M                 observer | full-twin | auto-failover (padrão observer)
  --project-root PATH      raiz do projeto lida pelo gêmeo (primário/dodecatiad)
  --shm-path PATH          frame NSH do observador (padrão /dev/shm/omnimind_gemelo_observer.bin)
  --stale-threshold-s S    idade do primário para auto-failover (padrão 1800)
  --kernel-ternary         habilita o bridge /proc/omnimind (opt-in; ausente = off)
  --once                   roda um único tick e sai
  --status                 imprime o status em JSON e sai, sem escrever nada
  -h, --help               mostra esta ajuda"
}

/// Parse da CLI (semântica do contrato de runtime).
pub fn parse_args<I, S>(args: I) -> Result<ServiceCommand, ServiceError>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let args: Vec<String> = args.into_iter().map(Into::into).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        return Ok(ServiceCommand::Help);
    }

    let mut cfg = ServiceConfig::default();
    let mut status_mode = false;
    let mut once = false;
    let (mut ticks_seen, mut tuning_seen) = (false, false);

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        let take_value = |i: &mut usize, flag: &str| -> Result<String, ServiceError> {
            *i += 1;
            args.get(*i)
                .cloned()
                .ok_or_else(|| ServiceError::Usage(format!("{flag} exige um valor")))
        };
        match arg {
            "--ticks" => {
                let v = take_value(&mut i, "--ticks")?;
                cfg.ticks = v
                    .parse()
                    .map_err(|_| ServiceError::Usage(format!("--ticks inválido: {v}")))?;
                ticks_seen = true;
            }
            "--interval-ms" => {
                let v = take_value(&mut i, "--interval-ms")?;
                cfg.interval_ms = v
                    .parse()
                    .map_err(|_| ServiceError::Usage(format!("--interval-ms inválido: {v}")))?;
                tuning_seen = true;
            }
            "--state-dir" => {
                let v = take_value(&mut i, "--state-dir")?;
                if v.is_empty() {
                    return Err(ServiceError::Usage("--state-dir vazio".into()));
                }
                cfg.state_dir = PathBuf::from(v);
            }
            "--mode" => {
                let v = take_value(&mut i, "--mode")?;
                cfg.mode = match v.to_ascii_lowercase().as_str() {
                    "observer" | "observer-only" | "observer_only" => ModeArg::Observer,
                    "full-twin" | "full_twin" | "native" => ModeArg::FullTwin,
                    "auto-failover" | "auto_failover" | "auto" => ModeArg::AutoFailover,
                    other => {
                        return Err(ServiceError::Usage(format!(
                            "--mode inválido: {other} (observer|full-twin|auto-failover)"
                        )))
                    }
                };
                tuning_seen = true;
            }
            "--project-root" => {
                let v = take_value(&mut i, "--project-root")?;
                cfg.project_root = Some(PathBuf::from(v));
                tuning_seen = true;
            }
            "--shm-path" => {
                let v = take_value(&mut i, "--shm-path")?;
                cfg.shm_path = Some(PathBuf::from(v));
                tuning_seen = true;
            }
            "--stale-threshold-s" => {
                let v = take_value(&mut i, "--stale-threshold-s")?;
                cfg.stale_threshold_s = v.parse().map_err(|_| {
                    ServiceError::Usage(format!("--stale-threshold-s inválido: {v}"))
                })?;
                tuning_seen = true;
            }
            "--kernel-ternary" => {
                cfg.kernel_ternary = true;
                tuning_seen = true;
            }
            "--once" => once = true,
            "--status" => status_mode = true,
            other => {
                return Err(ServiceError::Usage(format!(
                    "argumento desconhecido: {other}"
                )))
            }
        }
        i += 1;
    }

    if status_mode {
        if ticks_seen || tuning_seen || once {
            return Err(ServiceError::Usage(
                "--status é somente leitura e só aceita --state-dir".into(),
            ));
        }
        return Ok(ServiceCommand::Status {
            state_dir: cfg.state_dir,
        });
    }

    if once {
        if ticks_seen {
            return Err(ServiceError::Usage(
                "--once e --ticks são mutuamente exclusivos".into(),
            ));
        }
        cfg.ticks = 1;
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

/// SHA curto do build.
pub fn build_id() -> &'static str {
    option_env!("OMNIMIND_BUILD_SHA").unwrap_or("unknown")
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

fn trit_char(t: Trit) -> char {
    match t {
        Trit::Neg => '-',
        Trit::Zero => '0',
        Trit::Pos => '+',
    }
}

/// Trit a partir do `i8` do veredito (fora de `[-1,1]` = TRMU, nunca fabricar).
fn trit_from_i8(v: i8) -> Trit {
    Trit::from_i8(v).unwrap_or(Trit::Zero)
}

// ---------------------------------------------------------------------------
// Banco do serviço
// ---------------------------------------------------------------------------

const SCHEMA_SQL: &str = "
CREATE TABLE IF NOT EXISTS service_runs (
    run_id TEXT PRIMARY KEY,
    started_at REAL NOT NULL,
    ended_at REAL,
    status TEXT NOT NULL,
    build TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS service_metrics (
    ts REAL NOT NULL,
    cycle INTEGER NOT NULL,
    key TEXT NOT NULL,
    value REAL,
    text_value TEXT
);
CREATE INDEX IF NOT EXISTS idx_service_metrics_cycle ON service_metrics(cycle);
CREATE TABLE IF NOT EXISTS service_state (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at REAL NOT NULL
);
CREATE TABLE IF NOT EXISTS shadow_ticks (
    run_id TEXT NOT NULL,
    cycle INTEGER NOT NULL,
    ts REAL NOT NULL,
    status TEXT NOT NULL,
    mode TEXT NOT NULL,
    kind TEXT NOT NULL,
    failover_engaged INTEGER NOT NULL,
    kleene INTEGER NOT NULL,
    syndrome_7 INTEGER NOT NULL,
    faulty_channel INTEGER,
    advisory_hold INTEGER NOT NULL,
    tryte INTEGER NOT NULL,
    nsh_published INTEGER NOT NULL,
    nsh_frame_bytes INTEGER NOT NULL,
    contract_fresh_enough INTEGER,
    contract_decoupled_but_linked INTEGER,
    contract_writer_visible_in_live INTEGER,
    primary_age_s REAL,
    sigma REAL,
    maat REAL,
    phi REAL,
    psi REAL,
    epsilon REAL,
    pressure_level TEXT NOT NULL,
    mem_used_pct REAL NOT NULL,
    load1 REAL NOT NULL,
    max_cpu_temp_c REAL NOT NULL,
    duration_ms REAL NOT NULL,
    parquet_path TEXT,
    reason TEXT,
    PRIMARY KEY (run_id, cycle)
);
CREATE INDEX IF NOT EXISTS idx_shadow_ticks_cycle ON shadow_ticks(cycle);
CREATE INDEX IF NOT EXISTS idx_shadow_ticks_status ON shadow_ticks(status);
";

/// Abre o SQLite do serviço com WAL + `synchronous=NORMAL` e aplica o schema.
pub fn init_db(path: &Path) -> Result<Connection, ServiceError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "busy_timeout", 5000i64)?;
    conn.execute_batch(SCHEMA_SQL)?;
    Ok(conn)
}

/// Abre o SQLite somente-leitura sem criar `-shm`/`-wal` (`immutable=1`).
pub fn open_read_only(path: &Path) -> Result<Connection, ServiceError> {
    use rusqlite::OpenFlags;
    let uri = format!(
        "file:{}?immutable=1",
        path.display()
            .to_string()
            .replace('?', "%3F")
            .replace('#', "%23")
    );
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_URI;
    Ok(Connection::open_with_flags(uri, flags)?)
}

/// Nível de `synchronous` da conexão (1 = NORMAL).
pub fn synchronous_level(conn: &Connection) -> Option<i64> {
    conn.query_row("PRAGMA synchronous", [], |r| r.get::<_, i64>(0))
        .ok()
}

/// Modo de journal efetivo.
pub fn journal_mode(conn: &Connection) -> Option<String> {
    conn.query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0))
        .ok()
}

/// Inicia um run lógico.
pub fn start_run(
    conn: &Connection,
    run_id: &str,
    started_at: f64,
    build: &str,
) -> Result<(), ServiceError> {
    conn.execute(
        "INSERT INTO service_runs (run_id, started_at, ended_at, status, build) VALUES (?1, ?2, NULL, 'running', ?3)",
        rusqlite::params![run_id, started_at, build],
    )?;
    Ok(())
}

/// Finaliza um run lógico.
pub fn finish_run(
    conn: &Connection,
    run_id: &str,
    ended_at: f64,
    status: &str,
) -> Result<(), ServiceError> {
    conn.execute(
        "UPDATE service_runs SET ended_at = ?2, status = ?3 WHERE run_id = ?1",
        rusqlite::params![run_id, ended_at, status],
    )?;
    Ok(())
}

/// Grava estado do serviço.
pub fn state_put(conn: &Connection, key: &str, value: &str, ts: f64) -> Result<(), ServiceError> {
    conn.execute(
        "INSERT INTO service_state (key, value, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        rusqlite::params![key, value, ts],
    )?;
    Ok(())
}

/// Lê estado do serviço.
pub fn state_get(conn: &Connection, key: &str) -> Option<String> {
    conn.query_row("SELECT value FROM service_state WHERE key = ?1", [key], |r| {
        r.get(0)
    })
    .optional()
    .ok()
    .flatten()
}

fn insert_metric(
    conn: &Connection,
    ts: f64,
    cycle: u64,
    key: &str,
    value: Option<f64>,
    text: Option<&str>,
) -> Result<(), ServiceError> {
    conn.execute(
        "INSERT INTO service_metrics (ts, cycle, key, value, text_value) VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![ts, cycle as i64, key, value, text],
    )?;
    Ok(())
}

/// Contagens de tabela (evidência e testes).
pub fn table_counts(path: &Path) -> Result<BTreeMap<String, i64>, ServiceError> {
    let conn = open_read_only(path)?;
    let mut out = BTreeMap::new();
    for table in [
        "service_runs",
        "service_metrics",
        "service_state",
        "shadow_ticks",
    ] {
        let n: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?;
        out.insert(table.to_string(), n);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Domínio
// ---------------------------------------------------------------------------

/// Um tick do serviço.
#[derive(Debug, Clone)]
pub struct TickOutcome {
    /// Snapshot Parquet.
    pub snap: ShadowSnapshot,
    /// Payload exportado pelo gêmeo (verdade do daemon).
    pub payload: Value,
    /// Relatório de contrato (quando emitido).
    pub contract: Option<Value>,
    /// Contagens do frame NSH.
    pub nsh_frame_bytes: usize,
    /// Modo de operação efetivo.
    pub kind: String,
    /// Motivos de degradação.
    pub reasons: Vec<String>,
    /// Parquet do tick.
    pub parquet_path: Option<PathBuf>,
    /// Round-trip Parquet verificado.
    pub parquet_verified: bool,
}

fn opt_f64(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(Value::as_f64).filter(|f| f.is_finite())
}

fn contract_doc(report: &crate::observer::GemeloContractReport) -> Value {
    let s = &report.status;
    json!({
        "decoupled_but_linked": s.decoupled_but_linked,
        "fresh_enough": s.fresh_enough,
        "writer_visible_in_live": s.writer_visible_in_live,
        "not_canonical_but_present": s.not_canonical_but_present,
        "same_snapshot_collision": s.same_snapshot_collision,
        "freshness_seconds": {
            "gemelo_state": report.freshness_seconds[0],
            "main_state": report.freshness_seconds[1],
            "dodecatiad_live": report.freshness_seconds[2],
        },
        "materialization": report.payload.get("materialization").cloned().unwrap_or(Value::Null),
        "paths": report.payload.get("paths").cloned().unwrap_or(Value::Null),
        "source": "GemeloContractReport::verify_and_write (daemon do gêmeo)",
    })
}

fn run_tick(
    daemon: &mut SovereignGemelo54Daemon,
    cfg: &ServiceConfig,
    run_id: &str,
    cycle: u32,
    state_dir: &Path,
) -> Result<TickOutcome, ServiceError> {
    let t0 = std::time::Instant::now();
    let ts = now_epoch();

    let outcome = daemon
        .tick_once()
        .map_err(|e| ServiceError::Twin(format!("tick_once: {e}")))?;
    let sensors = SystemSensorsSnapshot::collect();
    let contract = outcome.contract.as_ref().map(contract_doc);

    // Leitura da máquina publicada junto do veredito (fonte explícita).
    let mut reasons: Vec<String> = Vec::new();

    if let Some(c) = &contract {
        let main_exists = c["materialization"]["main_state_exists"]
            .as_bool()
            .unwrap_or(false);
        if !main_exists && cfg.mode != ModeArg::FullTwin {
            reasons.push(format!(
                "primário ausente ({}): o gêmeo opera como observador de fallback — estado principal não materializado",
                cfg.gemelo_config().primary_state_path.display()
            ));
        }
        if !c["fresh_enough"].as_bool().unwrap_or(false) {
            reasons.push("contrato: snapshot do gêmeo não está fresco (fresh_enough=false)".into());
        }
        if !c["decoupled_but_linked"].as_bool().unwrap_or(false) {
            reasons.push("contrato: snapshot do gêmeo não está vinculado (decoupled_but_linked=false)".into());
        }
    } else {
        reasons.push("contrato: relatório de persistência indisponível neste tick".into());
    }

    let needs_nsh = cfg.mode != ModeArg::FullTwin;
    if needs_nsh && !outcome.nsh_published {
        reasons.push(format!(
            "frame NSH não publicado em {}",
            cfg.nsh_path().display()
        ));
    }

    if matches!(cfg.mode, ModeArg::FullTwin) && outcome.loop_result.is_none() {
        reasons.push("full-twin sem resultado do integration loop".into());
    }

    if sensors.mem_total_kib == 0 {
        reasons.push("leitura da máquina indisponível (/proc/meminfo vazio)".into());
    }

    let kind = match outcome.kind {
        DaemonTickKind::Observer => "observer",
        DaemonTickKind::NativeFullTwin => "native_full_twin",
    };
    let reason = if reasons.is_empty() {
        None
    } else {
        Some(reasons.join("; "))
    };
    let status = if reasons.is_empty() {
        "operational"
    } else {
        "degraded"
    };

    let phi = outcome
        .loop_result
        .as_ref()
        .map(|lr| lr.phi_estimate)
        .or_else(|| opt_f64(&outcome.payload, "phi"));
    let psi = opt_f64(&outcome.payload, "psi");
    let epsilon = opt_f64(&outcome.payload, "epsilon");

    let mut snap = ShadowSnapshot {
        run_id: run_id.to_string(),
        cycle,
        ts,
        status: status.to_string(),
        mode: cfg.mode.name().to_string(),
        kind: kind.to_string(),
        failover_engaged: outcome.failover_engaged,
        kleene: outcome.shadow.kleene_gate.as_i8(),
        syndrome_7: u32::from(outcome.shadow.syndrome_7),
        faulty_channel: outcome.shadow.faulty_channel.map(|c| c as u32),
        advisory_hold: outcome.shadow.advisory_hold,
        tryte: i32::from(outcome.shadow.packed_tryte.to_i16()),
        nsh_published: outcome.nsh_published,
        // Bytes reais do frame no disco (o daemon publica; não inventamos).
        nsh_frame_bytes: if outcome.nsh_published {
            fs::metadata(&cfg.nsh_path())
                .map(|m| u32::try_from(m.len()).unwrap_or(u32::MAX))
                .unwrap_or(0)
        } else {
            0
        },
        contract_fresh_enough: contract
            .as_ref()
            .and_then(|c| c["fresh_enough"].as_bool())
            .map(u32::from),
        contract_decoupled_but_linked: contract
            .as_ref()
            .and_then(|c| c["decoupled_but_linked"].as_bool())
            .map(u32::from),
        contract_writer_visible_in_live: contract
            .as_ref()
            .and_then(|c| c["writer_visible_in_live"].as_bool())
            .map(u32::from),
        primary_age_s: contract
            .as_ref()
            .and_then(|c| c["freshness_seconds"]["main_state"].as_f64()),
        sigma: opt_f64(&outcome.payload, "sigma"),
        maat: opt_f64(&outcome.payload, "maat"),
        phi,
        psi,
        epsilon,
        pressure_level: sensors.pressure_level.clone(),
        mem_used_pct: sensors.mem_used_pct,
        load1: sensors.load1,
        max_cpu_temp_c: sensors.max_cpu_temp_c,
        duration_ms: 0.0,
        reason: reason.clone(),
    };

    let mut parquet_path = None;
    let mut parquet_verified = false;
    match snapshot::write_cycle_partition(state_dir, &snap) {
        Ok(path) => {
            parquet_path = Some(path.clone());
            match snapshot::read_rows(&path) {
                Ok(rows) => {
                    let exact = rows.len() == 1
                        && rows[0].cycle == snap.cycle
                        && rows[0].kleene == snap.kleene
                        && rows[0].syndrome_7 == snap.syndrome_7
                        && rows[0].tryte == snap.tryte
                        && rows[0].nsh_published == snap.nsh_published
                        && rows[0].pressure_level == snap.pressure_level;
                    parquet_verified = exact;
                    if !exact {
                        snap.reason = Some(match snap.reason.take() {
                            Some(r) => format!("{r}; parquet round-trip divergente"),
                            None => "parquet round-trip divergente".into(),
                        });
                        snap.status = "degraded".into();
                    }
                }
                Err(err) => {
                    snap.reason = Some(match snap.reason.take() {
                        Some(r) => format!("{r}; parquet leitura falhou: {err}"),
                        None => format!("parquet leitura falhou: {err}"),
                    });
                    snap.status = "degraded".into();
                }
            }
        }
        Err(err) => {
            snap.reason = Some(match snap.reason.take() {
                Some(r) => format!("{r}; parquet escrita falhou: {err}"),
                None => format!("parquet escrita falhou: {err}"),
            });
            snap.status = "degraded".into();
        }
    }
    snap.duration_ms = t0.elapsed().as_secs_f64() * 1000.0;

    Ok(TickOutcome {
        payload: outcome.payload,
        contract,
        nsh_frame_bytes: snap.nsh_frame_bytes as usize,
        kind: kind.to_string(),
        reasons,
        snap,
        parquet_path,
        parquet_verified,
    })
}

fn store_tick(conn: &Connection, outcome: &TickOutcome, ts: f64) -> Result<(), ServiceError> {
    let s = &outcome.snap;
    conn.execute(
        "INSERT INTO shadow_ticks (
            run_id, cycle, ts, status, mode, kind, failover_engaged, kleene,
            syndrome_7, faulty_channel, advisory_hold, tryte, nsh_published,
            nsh_frame_bytes, contract_fresh_enough, contract_decoupled_but_linked,
            contract_writer_visible_in_live, primary_age_s, sigma, maat, phi, psi,
            epsilon, pressure_level, mem_used_pct, load1, max_cpu_temp_c,
            duration_ms, parquet_path, reason
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                   ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26,
                   ?27, ?28, ?29, ?30)",
        rusqlite::params![
            s.run_id,
            s.cycle as i64,
            s.ts,
            s.status,
            s.mode,
            s.kind,
            i64::from(s.failover_engaged),
            i64::from(s.kleene),
            s.syndrome_7 as i64,
            s.faulty_channel.map(|c| c as i64),
            i64::from(s.advisory_hold),
            i64::from(s.tryte),
            i64::from(s.nsh_published),
            s.nsh_frame_bytes as i64,
            s.contract_fresh_enough.map(i64::from),
            s.contract_decoupled_but_linked.map(i64::from),
            s.contract_writer_visible_in_live.map(i64::from),
            s.primary_age_s,
            s.sigma,
            s.maat,
            s.phi,
            s.psi,
            s.epsilon,
            s.pressure_level,
            s.mem_used_pct,
            s.load1,
            s.max_cpu_temp_c,
            s.duration_ms,
            outcome.parquet_path.as_ref().map(|p| p.display().to_string()),
            s.reason,
        ],
    )?;

    let cycle = s.cycle as u64;
    let numeric: [(&str, Option<f64>); 15] = [
        ("kleene", Some(f64::from(s.kleene))),
        ("syndrome_7", Some(f64::from(s.syndrome_7))),
        ("faulty_channel", s.faulty_channel.map(f64::from)),
        ("advisory_hold", Some(if s.advisory_hold { 1.0 } else { 0.0 })),
        ("tryte", Some(f64::from(s.tryte))),
        ("nsh_published", Some(if s.nsh_published { 1.0 } else { 0.0 })),
        ("failover_engaged", Some(if s.failover_engaged { 1.0 } else { 0.0 })),
        ("contract_fresh_enough", s.contract_fresh_enough.map(f64::from)),
        (
            "contract_decoupled_but_linked",
            s.contract_decoupled_but_linked.map(f64::from),
        ),
        ("primary_age_s", s.primary_age_s),
        ("sigma", s.sigma),
        ("maat", s.maat),
        ("mem_used_pct", Some(s.mem_used_pct)),
        ("load1", Some(s.load1)),
        ("duration_ms", Some(s.duration_ms)),
    ];
    for (key, value) in numeric {
        insert_metric(conn, ts, cycle, key, value, None)?;
    }
    insert_metric(conn, ts, cycle, "kind", None, Some(&s.kind))?;
    insert_metric(conn, ts, cycle, "mode", None, Some(&s.mode))?;
    insert_metric(conn, ts, cycle, "pressure_level", None, Some(&s.pressure_level))?;
    insert_metric(conn, ts, cycle, "status", None, Some(&s.status))?;
    Ok(())
}

#[derive(Debug, Clone, Copy, Default)]
struct TickSummary {
    ticks: i64,
    holds: i64,
    nsh: i64,
    neg: i64,
    zero: i64,
    pos: i64,
}

fn tick_summary(conn: &Connection) -> TickSummary {
    conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(advisory_hold),0), COALESCE(SUM(nsh_published),0),
                COALESCE(SUM(CASE WHEN kleene < 0 THEN 1 ELSE 0 END),0),
                COALESCE(SUM(CASE WHEN kleene = 0 THEN 1 ELSE 0 END),0),
                COALESCE(SUM(CASE WHEN kleene > 0 THEN 1 ELSE 0 END),0)
         FROM shadow_ticks",
        [],
        |r| {
            Ok(TickSummary {
                ticks: r.get(0)?,
                holds: r.get(1)?,
                nsh: r.get(2)?,
                neg: r.get(3)?,
                zero: r.get(4)?,
                pos: r.get(5)?,
            })
        },
    )
    .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Métricas publicadas
// ---------------------------------------------------------------------------

fn run_map(run_id: &str, run_status: &str, cfg: &ServiceConfig, ticks: u64) -> Value {
    json!({
        "run_id": run_id,
        "status": run_status,
        "ticks_total": ticks,
        "ticks_requested": if cfg.ticks == 0 { Value::Null } else { json!(cfg.ticks) },
        "interval_ms": cfg.interval_ms,
        "mode": cfg.mode.name(),
        "project_root": cfg.resolved_project_root().display().to_string(),
        "shm_path": cfg.nsh_path().display().to_string(),
        "stale_threshold_s": cfg.stale_threshold_s,
        "kernel_ternary": cfg.kernel_ternary,
        "daemon_sqlite": cfg.daemon_db_path().display().to_string(),
        "service_sqlite": cfg.db_path().display().to_string(),
    })
}

/// Portas de Kleene publicadas pelo gêmeo, na ordem do tryte empacotado
/// (`pressure, thermal, il_fresh, shm_ok, kleene, syndrome`). Deriva do
/// payload de verdade; ausência vira `null`, nunca zero inventado.
fn gates_doc(payload: &Value) -> Value {
    let trits = payload
        .get("shadow_verdict")
        .and_then(|v| v.get("packed_tryte_trits"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let at = |i: usize| trits.get(i).and_then(Value::as_i64);
    let negative: Vec<&str> = [
        ("pressure", 0usize),
        ("thermal", 1),
        ("il_fresh", 2),
        ("shm_ok", 3),
    ]
    .iter()
    .filter(|(_, i)| at(*i) == Some(-1))
    .map(|(name, _)| *name)
    .collect();
    json!({
        "pressure": at(0),
        "thermal": at(1),
        "il_fresh": at(2),
        "shm_ok": at(3),
        "kleene": at(4),
        "syndrome_gate": at(5),
        "packed_tryte_trits": trits,
        "negative_gates": negative,
        "integrity": payload
            .get("shadow_verdict")
            .map(|v| json!({
                "codeword": v.get("integrity_codeword").cloned().unwrap_or(Value::Null),
                "corrected": v.get("integrity_corrected").cloned().unwrap_or(Value::Null),
            }))
            .unwrap_or(Value::Null),
        "source": "payload do gêmeo (shadow_verdict.packed_tryte_trits, ordem pressure/thermal/il_fresh/shm_ok/kleene/syndrome)",
    })
}

fn domain_doc(
    outcome: Option<&TickOutcome>,
    summary: &TickSummary,
    lake: &LakeSummary,
    cfg: &ServiceConfig,
    run: Value,
    reason: Option<&str>,
) -> Value {
    let no_tick = "nenhum tick executado ainda";
    let verdict = match outcome {
        Some(o) => json!({
            "kleene": o.snap.kleene,
            "kleene_name": match o.snap.kleene {
                -1 => "NEG",
                0 => "TRMU",
                _ => "POS",
            },
            "syndrome_7": o.snap.syndrome_7,
            "faulty_channel": o.snap.faulty_channel,
            "advisory_hold": o.snap.advisory_hold,
            "tryte": o.snap.tryte,
            "source": "omnimind_shadow::evaluate_shadow_verdict (via SovereignGemelo54Daemon::tick_once)",
            "authority": "advisory_only — nunca executa kill/restart",
        }),
        None => Value::Null,
    };
    let machine = match outcome {
        Some(o) => json!({
            "pressure_level": o.snap.pressure_level,
            "mem_used_pct": o.snap.mem_used_pct,
            "load1": o.snap.load1,
            "max_cpu_temp_c": o.snap.max_cpu_temp_c,
            "primary_age_s": o.snap.primary_age_s,
            "source": "omnimind_shadow::SystemSensorsSnapshot::collect (/proc + /sys)",
        }),
        None => json!({
            "pressure_level": Value::Null,
            "mem_used_pct": Value::Null,
            "load1": Value::Null,
            "max_cpu_temp_c": Value::Null,
            "primary_age_s": Value::Null,
            "source": "omnimind_shadow::SystemSensorsSnapshot::collect (/proc + /sys)",
            "reason": no_tick,
        }),
    };
    let daemon_db = cfg.daemon_db_path();
    let daemon_db_bytes = fs::metadata(&daemon_db).ok().map(|m| m.len());
    json!({
        "twin": {
            "mode": cfg.mode.name(),
            "kind": outcome.map(|o| o.kind.clone()),
            "failover_engaged": outcome.map(|o| o.snap.failover_engaged),
            "ticks_executed": outcome.map(|o| o.snap.cycle),
            "daemon_sqlite": daemon_db.display().to_string(),
            "daemon_sqlite_exists": daemon_db.exists(),
            "daemon_sqlite_bytes": daemon_db_bytes,
            "gemelo_state": cfg.state_dir.join("gemelo_state.json").display().to_string(),
            "source": "SovereignGemelo54Daemon::tick_once (daemon não reimplementado)",
        },
        "verdict": verdict,
        "gates": match outcome {
            Some(o) => gates_doc(&o.payload),
            None => json!({ "reason": no_tick }),
        },
        "contract": outcome.and_then(|o| o.contract.clone()).unwrap_or_else(|| json!({
            "fresh_enough": Value::Null,
            "decoupled_but_linked": Value::Null,
            "reason": reason.unwrap_or(no_tick),
        })),
        "nsh": {
            "path": cfg.nsh_path().display().to_string(),
            "published": outcome.map(|o| o.snap.nsh_published),
            "frame_bytes": outcome.map(|o| o.nsh_frame_bytes),
            "writable": fs::metadata(cfg.nsh_path().parent().unwrap_or(Path::new("/")))
                .map(|m| !m.permissions().readonly())
                .unwrap_or(false),
            "source": "write_omnihot1_frame via GemeloObserverState::publish_observer_nsh",
        },
        "machine": machine,
        "aggregate": {
            "ticks": summary.ticks,
            "advisory_holds": summary.holds,
            "nsh_published": summary.nsh,
            "kleene_histogram": { "neg": summary.neg, "trmu": summary.zero, "pos": summary.pos },
            "source": "shadow_ticks (COUNT/SUM)",
        },
        "parquet": {
            "root": lake.root.display().to_string(),
            "partitions": lake.partitions,
            "rows_total": lake.rows,
            "last_file": lake.last_file.as_ref().map(|p| p.display().to_string()),
            "verified_roundtrip": outcome.map(|o| o.parquet_verified),
            "schema_version": snapshot::SCHEMA_VERSION,
            "source": "snapshot::write_cycle_partition + read_rows",
        },
        "degraded_reasons": match outcome {
            Some(o) => o.reasons.clone(),
            None => reason.map(|r| vec![r.to_string()]).unwrap_or_default(),
        },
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
    ticks_total: u64,
    ticks_ok: u64,
    ticks_failed: u64,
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
        "cycles_total": ticks_total,
        "cycles_ok": ticks_ok,
        "cycles_failed": ticks_failed,
        "last_cycle": last_cycle,
        "last_success": last_success,
        "last_error": last_error,
        "domain": domain,
        "schema_version": METRICS_SCHEMA,
    })
}

fn write_metrics(path: &Path, doc: &Value) -> Result<(), ServiceError> {
    atomic_write(path, &serde_json::to_string_pretty(doc)?)
}

/// Resumo da execução.
#[derive(Debug, Clone)]
pub struct RunSummary {
    /// Run lógico.
    pub run_id: String,
    /// Ticks executados.
    pub ticks_total: u64,
    /// Ticks operacionais.
    pub ticks_ok: u64,
    /// Ticks degradados/falhos.
    pub ticks_failed: u64,
    /// Parada por sinal.
    pub stopped_by_signal: bool,
    /// Status final no DB.
    pub run_status: String,
    /// Status publicado.
    pub status: String,
    /// Último erro.
    pub last_error: Option<String>,
    /// Último veredito (porta de Kleene).
    pub last_kleene: Option<i8>,
    /// Nutriente ancestral gravado no encerramento.
    pub nutrient: Option<String>,
    /// DB.
    pub db_path: PathBuf,
    /// Métricas.
    pub metrics_path: PathBuf,
    /// Lake.
    pub parquet: LakeSummary,
}

/// Roda o serviço até `ticks` ticks, parada por sinal ou erro fatal.
pub fn run(cfg: &ServiceConfig) -> Result<RunSummary, ServiceError> {
    cfg.validate()?;
    clear_shutdown();
    install_signal_handlers()?;

    fs::create_dir_all(&cfg.state_dir)?;
    let db_path = cfg.db_path();
    let metrics_path = cfg.metrics_path();
    let conn = init_db(&db_path)?;
    let journal = journal_mode(&conn).unwrap_or_else(|| "unknown".into());
    let mut lake = snapshot::scan(&cfg.state_dir);

    let gemelo_config = cfg.gemelo_config();
    let mut daemon = SovereignGemelo54Daemon::new(gemelo_config);

    let run_id = format!(
        "shadow-{:x}-{:x}",
        (now_epoch() * 1e9) as u64,
        std::process::id()
    );
    let started_at = now_epoch();
    let pid = std::process::id();

    start_run(&conn, &run_id, started_at, build_id())?;
    state_put(&conn, "run_id", &run_id, started_at)?;
    state_put(&conn, "pid", &pid.to_string(), started_at)?;
    state_put(&conn, "journal_mode", &journal, started_at)?;
    state_put(
        &conn,
        "synchronous",
        &synchronous_level(&conn).unwrap_or(-1).to_string(),
        started_at,
    )?;
    state_put(&conn, "mode", cfg.mode.name(), started_at)?;
    state_put(&conn, "daemon_sqlite", &cfg.daemon_db_path().display().to_string(), started_at)?;

    let mut total: u64 = 0;
    let mut ok: u64 = 0;
    let mut failed: u64 = 0;
    let mut last_outcome: Option<TickOutcome> = None;
    let mut last_error: Option<String> = None;
    let mut status = "degraded";
    let mut stopped_by_signal = false;

    println!(
        "[{SERVICE_NAME}] pid={pid} run={run_id} build={} state_dir={} mode={} interval_ms={} shm={} daemon_db={} kernel_ternary={} ticks={}",
        build_id(),
        cfg.state_dir.display(),
        cfg.mode.name(),
        cfg.interval_ms,
        cfg.nsh_path().display(),
        cfg.daemon_db_path().display(),
        cfg.kernel_ternary,
        if cfg.ticks == 0 {
            "inf".to_string()
        } else {
            cfg.ticks.to_string()
        }
    );

    {
        let summary = tick_summary(&conn);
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
            Some("starting: nenhum tick executado ainda"),
            domain_doc(
                None,
                &summary,
                &lake,
                cfg,
                run_map(&run_id, "running", cfg, 0),
                Some("nenhum tick executado ainda"),
            ),
        );
        write_metrics(&metrics_path, &doc)?;
    }

    loop {
        if shutdown_requested() {
            stopped_by_signal = true;
            break;
        }
        let outcome = match run_tick(&mut daemon, cfg, &run_id, (total + 1) as u32, &cfg.state_dir) {
            Ok(o) => o,
            Err(err) => {
                total += 1;
                failed += 1;
                last_error = Some(format!("tick falhou: {err}"));
                status = "degraded";
                println!("[{SERVICE_NAME}] tick {total} falhou: {err}");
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
        let tick_ok = outcome.snap.status == "operational";
        if tick_ok {
            ok += 1;
        } else {
            failed += 1;
        }
        last_error = outcome.snap.reason.clone();
        status = if tick_ok { "operational" } else { "degraded" };

        if let Err(err) = store_tick(&conn, &outcome, now_epoch()) {
            failed += 1;
            last_error = Some(format!("persistência falhou: {err}"));
            status = "degraded";
            println!(
                "[{SERVICE_NAME}] tick {} não persistido: {err}",
                outcome.snap.cycle
            );
        } else {
            lake.partitions += u64::from(outcome.parquet_path.is_some());
            lake.rows += 1;
            if let Some(p) = &outcome.parquet_path {
                lake.last_file = Some(p.clone());
            }
        }

        let summary = tick_summary(&conn);
        let domain = domain_doc(
            Some(&outcome),
            &summary,
            &lake,
            cfg,
            run_map(&run_id, "running", cfg, total),
            outcome.snap.reason.as_deref(),
        );
        let doc = metrics_document(
            cfg,
            pid,
            started_at,
            now_epoch(),
            status,
            total,
            ok,
            failed,
            u64::from(outcome.snap.cycle),
            tick_ok,
            last_error.as_deref(),
            domain,
        );
        write_metrics(&metrics_path, &doc)?;

        let ts = now_epoch();
        state_put(&conn, "ticks_total", &total.to_string(), ts)?;
        state_put(&conn, "last_status", status, ts)?;
        state_put(&conn, "last_cycle", &outcome.snap.cycle.to_string(), ts)?;
        state_put(&conn, "last_kleene", &outcome.snap.kleene.to_string(), ts)?;

        println!(
            "[{SERVICE_NAME}] tick={} mode={} kind={} status={} kleene={} syndrome={} hold={} nsh={} tryte={} pressure={} parquet_ok={} dur_ms={:.2}",
            outcome.snap.cycle,
            outcome.snap.mode,
            outcome.snap.kind,
            outcome.snap.status,
            trit_char(trit_from_i8(outcome.snap.kleene)),
            outcome.snap.syndrome_7,
            outcome.snap.advisory_hold,
            outcome.snap.nsh_published,
            outcome.snap.tryte,
            outcome.snap.pressure_level,
            outcome.parquet_verified,
            outcome.snap.duration_ms
        );

        last_outcome = Some(outcome);

        if cfg.ticks != 0 && total >= cfg.ticks {
            break;
        }
        if sleep_interruptible(cfg.interval_ms) {
            stopped_by_signal = true;
            break;
        }
    }

    // Rito de deglutição do daemon (nutriente ancestral preservado).
    let nutrient = match daemon.shutdown_and_deglutition() {
        Ok(n) => {
            println!(
                "[{SERVICE_NAME}] deglutição concluída — nutriente {} preservado em {}",
                n.file_name(),
                cfg.state_dir.join("ancestral_nutrients").display()
            );
            Some(n.file_name())
        }
        Err(err) => {
            println!("[{SERVICE_NAME}] deglutição falhou: {err}");
            last_error = Some(match last_error.take() {
                Some(r) => format!("{r}; deglutição falhou: {err}"),
                None => format!("deglutição falhou: {err}"),
            });
            None
        }
    };

    let ended_at = now_epoch();
    let final_status = if stopped_by_signal {
        "stopped"
    } else if failed == 0 {
        "operational"
    } else {
        "degraded"
    };
    finish_run(&conn, &run_id, ended_at, final_status)?;
    state_put(&conn, "run_status", final_status, ended_at)?;

    let mut run = run_map(&run_id, final_status, cfg, total);
    if let Value::Object(map) = &mut run {
        map.insert("stopped_by_signal".into(), json!(stopped_by_signal));
        map.insert("ended_at".into(), json!(ended_at));
        map.insert("nutrient".into(), json!(nutrient));
    }
    let summary = tick_summary(&conn);
    let domain = domain_doc(
        last_outcome.as_ref(),
        &summary,
        &lake,
        cfg,
        run,
        last_error.as_deref(),
    );
    let last_cycle = last_outcome
        .as_ref()
        .map(|o| u64::from(o.snap.cycle))
        .unwrap_or(0);
    let doc = metrics_document(
        cfg,
        pid,
        started_at,
        now_epoch(),
        status,
        total,
        ok,
        failed,
        last_cycle,
        last_outcome
            .as_ref()
            .map(|o| o.snap.status == "operational")
            .unwrap_or(false),
        last_error.as_deref(),
        domain,
    );
    write_metrics(&metrics_path, &doc)?;

    println!(
        "[{SERVICE_NAME}] run={} encerrado status={} ticks={} ok={} falhas={} sinal={} parquet_partitions={} parquet_rows={}",
        run_id, final_status, total, ok, failed, stopped_by_signal, lake.partitions, lake.rows
    );

    Ok(RunSummary {
        run_id,
        ticks_total: total,
        ticks_ok: ok,
        ticks_failed: failed,
        stopped_by_signal,
        run_status: final_status.to_string(),
        status: status.to_string(),
        last_error,
        last_kleene: last_outcome.as_ref().map(|o| o.snap.kleene),
        nutrient,
        db_path,
        metrics_path,
        parquet: lake,
    })
}

// ---------------------------------------------------------------------------
// --status (somente leitura)
// ---------------------------------------------------------------------------

fn file_state(path: &Path) -> Value {
    match fs::metadata(path) {
        Ok(m) => json!({
            "path": path.display().to_string(),
            "exists": true,
            "bytes": m.len(),
            "modified_at": m.modified().ok().and_then(|t| {
                t.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs_f64())
            }),
        }),
        Err(_) => json!({
            "path": path.display().to_string(),
            "exists": false,
            "bytes": Value::Null,
            "modified_at": Value::Null,
        }),
    }
}

fn enrich_status_from_db(conn: &Connection, doc: &mut Value, state_dir: &Path) {
    let table_counts = |name: &str| -> Option<i64> {
        conn.query_row(&format!("SELECT COUNT(*) FROM {name}"), [], |r| r.get(0))
            .ok()
    };
    let last: Option<(i64, f64, String, i64, i64, i64, String)> = conn
        .query_row(
            "SELECT cycle, ts, status, kleene, syndrome_7, advisory_hold, pressure_level
             FROM shadow_ticks ORDER BY cycle DESC LIMIT 1",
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
    let journal = state_get(conn, "journal_mode").or_else(|| journal_mode(conn));
    let synchronous = state_get(conn, "synchronous");
    let summary = tick_summary(conn);
    if let Value::Object(map) = doc {
        map.insert(
            "db".into(),
            json!({
                "journal_mode": journal,
                "synchronous": synchronous,
                "tables": {
                    "service_runs": table_counts("service_runs"),
                    "service_metrics": table_counts("service_metrics"),
                    "service_state": table_counts("service_state"),
                    "shadow_ticks": table_counts("shadow_ticks"),
                },
                "aggregate": {
                    "ticks": summary.ticks,
                    "advisory_holds": summary.holds,
                    "nsh_published": summary.nsh,
                    "kleene_histogram": { "neg": summary.neg, "trmu": summary.zero, "pos": summary.pos },
                },
                "last_tick": last.map(|(cycle, ts, status, kleene, syndrome, hold, pressure)| json!({
                    "cycle": cycle,
                    "ts": ts,
                    "status": status,
                    "kleene": kleene,
                    "syndrome_7": syndrome,
                    "advisory_hold": hold,
                    "pressure_level": pressure,
                })),
                "last_run": run.map(|(run_id, status, ended_at)| json!({
                    "run_id": run_id,
                    "status": status,
                    "ended_at": ended_at,
                })),
            }),
        );
        map.insert(
            "daemon_store".into(),
            json!({
                "sqlite": file_state(&state_dir.join(DAEMON_DB_FILE)),
                "gemelo_state": file_state(&state_dir.join("gemelo_state.json")),
                "contract_monitor": file_state(&state_dir.join("gemelo_contract_monitor.json")),
                "note": "estado próprio do daemon do gêmeo; o serviço não o reimplementa",
            }),
        );
    }
}

fn pid_alive(pid: Option<u64>) -> bool {
    match pid {
        Some(pid) => Path::new(&format!("/proc/{pid}")).exists(),
        None => false,
    }
}

/// Lê o status **sem escrever nada** (`metrics.json` + SQLite `mode=ro`).
pub fn read_status(state_dir: &Path) -> Value {
    let db_path = state_dir.join(DB_FILE);
    let metrics_path = state_dir.join(METRICS_FILE);
    let parsed = fs::read_to_string(&metrics_path)
        .ok()
        .and_then(|body| serde_json::from_str::<Value>(&body).ok())
        .filter(|v| v.get("service").and_then(Value::as_str) == Some(SERVICE_NAME));
    let lake = snapshot::scan(state_dir);

    if let Some(mut doc) = parsed {
        let service_alive = pid_alive(doc.get("pid").and_then(Value::as_u64));
        if db_path.exists() && !service_alive {
            if let Ok(conn) = open_read_only(&db_path) {
                enrich_status_from_db(&conn, &mut doc, state_dir);
            }
        }
        if let Value::Object(map) = &mut doc {
            if service_alive {
                map.insert(
                    "db".into(),
                    json!({
                        "path": db_path.display().to_string(),
                        "mode": "not_opened_service_alive",
                        "note": "metrics.json é a fonte fresca enquanto o processo publica",
                    }),
                );
                map.insert(
                    "daemon_store".into(),
                    json!({
                        "sqlite": file_state(&state_dir.join(DAEMON_DB_FILE)),
                        "gemelo_state": file_state(&state_dir.join("gemelo_state.json")),
                        "note": "somente metadados; o DB do daemon não é aberto",
                    }),
                );
            }
            map.insert("read_only".into(), json!(true));
            map.insert("writes".into(), json!(0));
            map.insert(
                "source".into(),
                json!(if db_path.exists() {
                    "metrics.json+sqlite"
                } else {
                    "metrics.json"
                }),
            );
            map.insert("db_path".into(), json!(db_path.display().to_string()));
            map.insert("checked_at".into(), json!(now_epoch()));
            map.entry("parquet".to_string()).or_insert_with(|| {
                json!({
                    "root": lake.root.display().to_string(),
                    "partitions": lake.partitions,
                    "rows_total": lake.rows,
                    "last_file": lake.last_file.as_ref().map(|p| p.display().to_string()),
                })
            });
        }
        return doc;
    }

    status_from_db(state_dir, db_path, metrics_path, lake)
}

fn status_from_db(
    state_dir: &Path,
    db_path: PathBuf,
    metrics_path: PathBuf,
    lake: LakeSummary,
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
            "twin": {
                "daemon_sqlite": state_dir.join(DAEMON_DB_FILE).display().to_string(),
                "daemon_sqlite_exists": state_dir.join(DAEMON_DB_FILE).exists(),
            },
            "verdict": Value::Null,
            "degraded_reasons": json!(["serviço nunca executou neste state_dir"]),
            "source": "status_from_db",
        },
        "read_only": true,
        "writes": 0,
        "source": "absent",
        "schema_version": METRICS_SCHEMA,
        "parquet": {
            "root": lake.root.display().to_string(),
            "partitions": lake.partitions,
            "rows_total": lake.rows,
            "last_file": lake.last_file.as_ref().map(|p| p.display().to_string()),
        },
    });
    if db_path.exists() {
        if let Ok(conn) = open_read_only(&db_path) {
            enrich_status_from_db(&conn, &mut doc, state_dir);
            let ticks: Option<i64> = conn
                .query_row("SELECT COUNT(*) FROM shadow_ticks", [], |r| r.get(0))
                .ok();
            if let Value::Object(map) = &mut doc {
                map.insert("status".into(), json!("stopped"));
                map.insert("cycles_total".into(), json!(ticks));
                map.insert("source".into(), json!("sqlite"));
                map.insert(
                    "last_error".into(),
                    json!("serviço não está publicando metrics.json; estado lido do SQLite"),
                );
            }
        }
    }
    doc
}

#[cfg(test)]
mod tests {
    use super::*;

    fn isolated_cfg(dir: &Path) -> ServiceConfig {
        ServiceConfig {
            ticks: 3,
            interval_ms: 20,
            state_dir: dir.to_path_buf(),
            mode: ModeArg::Observer,
            project_root: Some(dir.to_path_buf()),
            shm_path: Some(dir.join("gemelo_nsh.bin")),
            stale_threshold_s: 1800.0,
            kernel_ternary: false,
        }
    }

    #[test]
    fn cli_parses_contract_flags() {
        match parse_args(["--ticks", "3", "--interval-ms", "50", "--state-dir", "/tmp/x"]).unwrap()
        {
            ServiceCommand::Run(cfg) => {
                assert_eq!(cfg.ticks, 3);
                assert_eq!(cfg.interval_ms, 50);
                assert_eq!(cfg.state_dir, PathBuf::from("/tmp/x"));
                assert_eq!(cfg.mode, ModeArg::Observer);
            }
            other => panic!("esperado Run, veio {other:?}"),
        }
    }

    #[test]
    fn cli_status_read_only_and_once_conflict() {
        assert!(matches!(
            parse_args(["--status", "--state-dir", "/tmp/x"]).unwrap(),
            ServiceCommand::Status { .. }
        ));
        assert!(parse_args(["--status", "--mode", "full-twin"]).is_err());
        assert!(parse_args(["--once", "--ticks", "2"]).is_err());
        assert!(parse_args(["--mode", "zzz"]).is_err());
        assert!(parse_args(["--stale-threshold-s", "0"]).is_err());
    }

    #[test]
    fn cli_accepts_modes_and_paths() {
        match parse_args([
            "--mode",
            "full-twin",
            "--project-root",
            "/tmp/p",
            "--shm-path",
            "/tmp/s.bin",
            "--kernel-ternary",
        ])
        .unwrap()
        {
            ServiceCommand::Run(cfg) => {
                assert_eq!(cfg.mode, ModeArg::FullTwin);
                assert_eq!(cfg.project_root, Some(PathBuf::from("/tmp/p")));
                assert_eq!(cfg.nsh_path(), PathBuf::from("/tmp/s.bin"));
                assert!(cfg.kernel_ternary);
            }
            other => panic!("esperado Run, veio {other:?}"),
        }
    }

    #[test]
    fn status_on_empty_dir_is_absent_and_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let doc = read_status(dir.path());
        assert_eq!(doc["service"], SERVICE_NAME);
        assert_eq!(doc["status"], "absent");
        assert_eq!(doc["read_only"], true);
        assert_eq!(doc["writes"], 0);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn three_ticks_wrap_the_real_daemon_with_db_metrics_and_parquet() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = isolated_cfg(dir.path());
        let summary = run(&cfg).expect("run");
        assert_eq!(summary.ticks_total, 3);
        assert_eq!(summary.parquet.partitions, 3);
        assert_eq!(summary.parquet.rows, 3);
        assert!(summary.nutrient.is_some(), "deglutição deve preservar nutriente");

        let counts = table_counts(&summary.db_path).unwrap();
        assert_eq!(counts["shadow_ticks"], 3);
        assert_eq!(counts["service_runs"], 1);
        assert!(counts["service_metrics"] >= 3 * 15, "metrics: {counts:?}");

        // O daemon tem o banco dele, separado do banco do serviço.
        let daemon_db = cfg.daemon_db_path();
        assert!(daemon_db.exists());
        assert_ne!(daemon_db, summary.db_path);
        let dconn = open_read_only(&daemon_db).unwrap();
        let daemon_rows: i64 = dconn
            .query_row("SELECT COUNT(*) FROM shadow_telemetry", [], |r| r.get(0))
            .unwrap_or(0);
        assert!(daemon_rows >= 3, "daemon store: {daemon_rows}");

        let doc: Value =
            serde_json::from_str(&fs::read_to_string(&summary.metrics_path).unwrap()).unwrap();
        assert_eq!(doc["service"], SERVICE_NAME);
        assert_eq!(doc["cycles_total"], 3);
        assert_eq!(doc["last_cycle"], 3);
        assert_eq!(doc["domain"]["twin"]["kind"], "observer");
        assert_eq!(doc["domain"]["twin"]["daemon_sqlite_exists"], true);
        let verdict = &doc["domain"]["verdict"];
        assert!(verdict["kleene"].as_i64().is_some());
        assert!(verdict["syndrome_7"].is_u64());
        assert!(verdict["advisory_hold"].is_boolean());
        assert!(verdict["tryte"].is_i64());
        let gates = &doc["domain"]["gates"];
        assert_eq!(
            gates["packed_tryte_trits"].as_array().unwrap().len(),
            6,
            "tryte do gêmeo deve ter 6 trits: {gates}"
        );
        assert!(gates["negative_gates"].is_array());
        assert!(doc["domain"]["machine"]["pressure_level"].is_string());
        assert!(doc["domain"]["parquet"]["verified_roundtrip"]
            .as_bool()
            .unwrap());
        assert_eq!(doc["domain"]["parquet"]["partitions"], 3);
        assert!(doc["domain"]["run"]["nutrient"].is_string());

        let status = read_status(dir.path());
        assert_eq!(status["read_only"], true);
        assert_eq!(status["writes"], 0);
        assert_eq!(status["cycles_total"], 3);
        assert_eq!(status["daemon_store"]["sqlite"]["exists"], true);
    }
}
