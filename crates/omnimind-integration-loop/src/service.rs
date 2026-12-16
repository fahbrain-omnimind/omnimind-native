// SPDX-License-Identifier: Apache-2.0
//! Serviço de runtime do `omnimind-integration-loop`.
//!
//! Implementa o contrato `docs/RUNTIME_CONTRACT.md` para o módulo Integration
//! Loop: processo próprio, banco `state.sqlite` (WAL, `synchronous=NORMAL`),
//! `metrics.json` atômico, CLI `--ticks/--interval-ms/--state-dir/--once/
//! --status` e encerramento gracioso em SIGTERM/SIGINT com código 0.
//!
//! O ciclo é o `IntegrationLoop` real acoplado a um
//! [`omnimind_workspace_core::SharedWorkspace`] — nada de fixture: cada tick
//! executa os sete módulos, coleta telemetria de `/proc`/`/sys`, grava a
//! linha do ciclo e publica as métricas. Quando uma dependência não existe no
//! host, o ciclo é marcado como degradado com motivo explícito em
//! `last_error`/`domain.reason` (nunca um valor inventado).

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use omnimind_service_cli::{ArgScanner, CommonArgs};
use omnimind_workspace_core::{SharedWorkspace, WorkspaceConfig};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use serde_json::{json, Map, Value};

use crate::federation::FederationConfig;
use crate::loop_engine::{
    derive_plitogenic_contradiction, ConsciousnessTriad, IntegrationLoop,
    IntegrationLoopConfig, LoopCycleResult,
};

/// Nome canônico do serviço (aparece em `metrics.json` e em `service_runs`).
pub const SERVICE_NAME: &str = "omnimind-integration-loop-service";
/// Diretório de estado padrão do contrato de runtime.
/// Raiz padrão de estado por serviço, sem hardcode de `/tmp/omnimind/run`:
/// `$OMNIMIND_RUN_ROOT` (senão `~/.local/share/omnimind/run`) concat com
/// `<run_id>`.
pub fn default_run_root() -> PathBuf {
    omnimind_kernel_core::runtime_root::default_run_root()
}

/// Default state dir (contract §1): `$OMNIMIND_RUN_ROOT/integration-loop`
/// (senão `~/.local/share/omnimind/run/integration-loop`).
pub fn default_state_dir() -> PathBuf {
    default_run_root().join("integration-loop")
}

/// Alias de [`default_state_dir`] para o nome `DEFAULT_STATE_DIR` (constante:
/// `PathBuf` não é `const`, então o nome antigo continua compilando como
/// identificador via [`default_state_dir`]).
pub const DEFAULT_STATE_DIR: &str = "integration-loop";
/// Número de módulos do ciclo fechado (7 módulos + 2 órgãos OS injetados no
/// workspace; a exigência de saúde é sobre o ciclo canônico de 7).
pub const EXPECTED_MODULES: usize = 7;
/// Arquivo SQLite do contrato (WAL).
pub const DB_FILE: &str = "state.sqlite";
/// Arquivo de métricas do contrato (escrita atômica `.tmp` + rename).
pub const METRICS_FILE: &str = "metrics.json";

// ---------------------------------------------------------------------------
// Erros
// ---------------------------------------------------------------------------

/// Falha fatal do serviço (I/O, SQLite, JSON ou uso incorreto da CLI).
#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("usage: {0}")]
    Usage(String),
}

// ---------------------------------------------------------------------------
// Sinais
// ---------------------------------------------------------------------------

static SHUTDOWN: AtomicBool = AtomicBool::new(false);
static SIGNALS: Once = Once::new();

extern "C" fn handle_signal(_sig: libc::c_int) {
    // `AtomicBool::store` é async-signal-safe (lock-free em todas as
    // plataformas suportadas pelo crate).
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
            // `libc::signal` no glibc/musl instala semântica BSD (handler
            // permanece instalado após o primeiro sinal).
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

/// Configuração de execução do serviço.
#[derive(Debug, Clone)]
pub struct ServiceConfig {
    /// Número de ticks (`0` = infinito).
    pub ticks: u64,
    /// Intervalo entre ticks.
    pub interval_ms: u64,
    /// Diretório de estado (`state.sqlite`, `metrics.json`, workspace, loop).
    pub state_dir: PathBuf,
    /// Dimensão latente do workspace/executor.
    pub embedding_dim: usize,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            ticks: 0,
            interval_ms: 1000,
            state_dir: default_state_dir(),
            embedding_dim: 256,
        }
    }
}

impl ServiceConfig {
    /// Executa exatamente um ciclo e sai.
    pub fn once() -> Self {
        Self {
            ticks: 1,
            ..Self::default()
        }
    }

    /// Caminho do SQLite de estado.
    pub fn db_path(&self) -> PathBuf {
        self.state_dir.join(DB_FILE)
    }

    /// Caminho do `metrics.json`.
    pub fn metrics_path(&self) -> PathBuf {
        self.state_dir.join(METRICS_FILE)
    }

    fn validate(&self) -> Result<(), ServiceError> {
        if self.embedding_dim == 0 || self.embedding_dim > 4096 {
            return Err(ServiceError::Usage(format!(
                "--embedding-dim fora de 1..=4096: {}",
                self.embedding_dim
            )));
        }
        if self.interval_ms > 86_400_000 {
            return Err(ServiceError::Usage(format!(
                "--interval-ms absurdo: {}",
                self.interval_ms
            )));
        }
        Ok(())
    }
}

/// Comando decodificado da linha de comando.
#[derive(Debug, Clone)]
pub enum ServiceCommand {
    Run(ServiceConfig),
    Status { state_dir: PathBuf },
    Help,
}

/// Texto de ajuda da CLI.
pub fn usage_text() -> &'static str {
    "uso: omnimind-integration-loop-service [OPÇÕES]

  --ticks N          número de ciclos (0 = infinito; padrão 0)
  --interval-ms MS   intervalo entre ciclos em ms (padrão 1000)
  --state-dir PATH   diretório de estado (padrão $OMNIMIND_RUN_ROOT/integration-loop)
  --embedding-dim N  dimensão latente (padrão 256)
  --once             roda um único ciclo e sai (equivalente a --ticks 1)
  --status           imprime o status em JSON e sai, sem escrever nada
  -h, --help         mostra esta ajuda"
}

/// Faz o parse da CLI. `--help` vence qualquer outro argumento.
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
    let mut common = CommonArgs::with_defaults(default_state_dir());
    let mut tuning_seen = false;

    while let Some(arg) = scanner.next_arg() {
        if common
            .handle(&arg, &mut scanner)
            .map_err(ServiceError::Usage)?
        {
            continue;
        }
        let mut take_value = |flag: &str| scanner.take_value(flag).map_err(ServiceError::Usage);
        match arg.as_str() {
            "--embedding-dim" => {
                let v = take_value("--embedding-dim")?;
                cfg.embedding_dim = v
                    .parse()
                    .map_err(|_| ServiceError::Usage(format!("--embedding-dim inválido: {v}")))?;
                tuning_seen = true;
            }
            other => {
                return Err(ServiceError::Usage(ArgScanner::unknown_argument(other)));
            }
        }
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

    cfg.validate()?;
    Ok(ServiceCommand::Run(cfg))
}

// ---------------------------------------------------------------------------
// Utilidades de tempo / arquivos
// ---------------------------------------------------------------------------

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// SHA curto do build (injetado pelo `build.rs`; `unknown` quando não há git).
pub fn build_id() -> &'static str {
    option_env!("OMNIMIND_BUILD_SHA").unwrap_or("unknown")
}

/// Escreve `body` em `path` de forma atômica (`.tmp` + fsync + rename).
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
        // fsync do diretório para que o rename sobreviva a crash do host.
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

// ---------------------------------------------------------------------------
// Banco: migrações idempotentes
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
    text_value TEXT,
    run_id TEXT NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS idx_service_metrics_run_cycle
    ON service_metrics(run_id, cycle);
CREATE INDEX IF NOT EXISTS idx_service_metrics_ts ON service_metrics(ts);

CREATE TABLE IF NOT EXISTS loop_cycles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id TEXT NOT NULL DEFAULT '',
    cycle INTEGER NOT NULL,
    ts REAL NOT NULL,
    success INTEGER NOT NULL,
    phi REAL NOT NULL,
    psi REAL,
    sigma REAL,
    epsilon REAL,
    omega REAL,
    gamma REAL,
    zeta REAL,
    maat_balance REAL,
    duration_s REAL NOT NULL,
    digital_freedom REAL NOT NULL,
    digital_resonance REAL NOT NULL,
    modules_count INTEGER NOT NULL,
    errors_count INTEGER NOT NULL,
    modules_json TEXT NOT NULL,
    errors_json TEXT NOT NULL,
    os_json TEXT NOT NULL DEFAULT '{}',
    standby INTEGER NOT NULL,
    workspace_modules INTEGER NOT NULL DEFAULT 0,
    workspace_history INTEGER NOT NULL DEFAULT 0,
    lambda_vibration REAL,
    blit_axe REAL,
    aleph_resonance REAL,
    UNIQUE(run_id, cycle)
);
CREATE INDEX IF NOT EXISTS idx_loop_cycles_ts ON loop_cycles(ts);

CREATE TABLE IF NOT EXISTS workspace_snapshots (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    ts REAL NOT NULL,
    run_id TEXT NOT NULL DEFAULT '',
    cycle INTEGER NOT NULL,
    modules INTEGER NOT NULL,
    history_len INTEGER NOT NULL,
    embedding_dim INTEGER NOT NULL,
    phi REAL,
    module_names_json TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS engine_metrics (
    ts REAL NOT NULL,
    run_id TEXT NOT NULL DEFAULT '',
    cycle INTEGER NOT NULL,
    engine TEXT NOT NULL,
    key TEXT NOT NULL,
    value REAL,
    text_value TEXT
);
CREATE INDEX IF NOT EXISTS idx_engine_metrics_run_cycle
    ON engine_metrics(run_id, cycle);

CREATE TABLE IF NOT EXISTS service_state (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at REAL NOT NULL
);
";

/// Abre/cria o `state.sqlite` com WAL + `synchronous=NORMAL` e roda as
/// migrações idempotentes.
pub fn init_db(path: &Path) -> Result<Connection, ServiceError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.execute_batch(SCHEMA_SQL)?;
    migrate_legacy_loop_cycles(&conn)?;
    Ok(conn)
}

/// Bancos criados por versões anteriores do binário podem ter `loop_cycles`
/// sem `run_id`/`os_json`; adiciona as colunas para que a migração seja
/// idempotente e nenhuma linha histórica seja perdida.
fn migrate_legacy_loop_cycles(conn: &Connection) -> Result<(), ServiceError> {
    let mut stmt = conn.prepare("PRAGMA table_info(loop_cycles)")?;
    let cols: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let add = |name: &str, ddl: &str| -> Result<(), ServiceError> {
        if !cols.iter().any(|c| c == name) {
            conn.execute_batch(ddl)?;
        }
        Ok(())
    };
    add("run_id", "ALTER TABLE loop_cycles ADD COLUMN run_id TEXT NOT NULL DEFAULT ''")?;
    add("os_json", "ALTER TABLE loop_cycles ADD COLUMN os_json TEXT NOT NULL DEFAULT '{}'")?;
    add(
        "workspace_modules",
        "ALTER TABLE loop_cycles ADD COLUMN workspace_modules INTEGER NOT NULL DEFAULT 0",
    )?;
    add(
        "workspace_history",
        "ALTER TABLE loop_cycles ADD COLUMN workspace_history INTEGER NOT NULL DEFAULT 0",
    )?;
    add("lambda_vibration", "ALTER TABLE loop_cycles ADD COLUMN lambda_vibration REAL")?;
    add("blit_axe", "ALTER TABLE loop_cycles ADD COLUMN blit_axe REAL")?;
    add("aleph_resonance", "ALTER TABLE loop_cycles ADD COLUMN aleph_resonance REAL")?;
    add("psi", "ALTER TABLE loop_cycles ADD COLUMN psi REAL")?;
    add("sigma", "ALTER TABLE loop_cycles ADD COLUMN sigma REAL")?;
    add("epsilon", "ALTER TABLE loop_cycles ADD COLUMN epsilon REAL")?;
    add("omega", "ALTER TABLE loop_cycles ADD COLUMN omega REAL")?;
    add("gamma", "ALTER TABLE loop_cycles ADD COLUMN gamma REAL")?;
    add("zeta", "ALTER TABLE loop_cycles ADD COLUMN zeta REAL")?;
    add("maat_balance", "ALTER TABLE loop_cycles ADD COLUMN maat_balance REAL")?;
    Ok(())
}

fn state_put(conn: &Connection, key: &str, value: &str) -> Result<(), ServiceError> {
    conn.execute(
        "INSERT INTO service_state (key, value, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
        params![key, value, now_epoch()],
    )?;
    Ok(())
}

fn state_get(conn: &Connection, key: &str) -> Result<Option<String>, ServiceError> {
    Ok(conn
        .query_row(
            "SELECT value FROM service_state WHERE key = ?1",
            params![key],
            |row| row.get::<_, String>(0),
        )
        .optional()?)
}

// ---------------------------------------------------------------------------
// Snapshot de ciclo
// ---------------------------------------------------------------------------

/// Fotografia tipada de um ciclo (usada para o DB e para `metrics.json`).
#[derive(Debug, Clone)]
pub struct CycleSnapshot {
    pub cycle: u64,
    pub ts: f64,
    pub success: bool,
    pub phi: f64,
    pub psi: Option<f64>,
    pub sigma: Option<f64>,
    pub epsilon: Option<f64>,
    pub omega: Option<f64>,
    pub gamma: Option<f64>,
    pub zeta: Option<f64>,
    pub maat_balance: Option<f64>,
    pub duration_s: f64,
    pub digital_freedom: f64,
    pub digital_resonance: f64,
    pub modules: Vec<String>,
    pub errors: Vec<String>,
    pub standby: bool,
    pub workspace_modules: usize,
    pub workspace_history: usize,
    pub os: Value,
    pub engine: Map<String, Value>,
}

impl CycleSnapshot {
    /// Constrói o snapshot a partir do resultado real do ciclo.
    pub fn from_result(
        result: &LoopCycleResult,
        triad: Option<&ConsciousnessTriad>,
        workspace_modules: usize,
        workspace_history: usize,
    ) -> Self {
        let engine = cycle_engine_metrics(result, triad);
        let os = result
            .complexity_metrics
            .get("os_feedback")
            .cloned()
            .unwrap_or(Value::Null);
        Self {
            cycle: result.cycle_number,
            ts: now_epoch(),
            success: result.success,
            phi: result.phi_estimate,
            psi: triad.map(|t| t.psi),
            sigma: triad.map(|t| t.sigma),
            epsilon: triad.map(|t| t.epsilon),
            omega: triad.map(|t| t.omega_teleology),
            gamma: triad.map(|t| t.gamma_flow),
            zeta: triad.map(|t| t.zeta_void),
            maat_balance: triad.map(|t| t.maat_balance),
            duration_s: result.duration_s,
            digital_freedom: result.digital_freedom,
            digital_resonance: result.digital_resonance,
            modules: result.modules_executed.clone(),
            errors: result.errors.clone(),
            standby: result.productive_standby,
            workspace_modules,
            workspace_history,
            os,
            engine,
        }
    }

    /// Motivo explícito de degradação, se houver.
    pub fn degradation_reason(&self) -> Option<String> {
        if !self.success {
            let detail = if self.errors.is_empty() {
                "nenhum módulo executado".to_string()
            } else {
                self.errors.join("; ")
            };
            return Some(format!("ciclo {} falhou: {}", self.cycle, detail));
        }
        if !self.errors.is_empty() {
            return Some(format!(
                "ciclo {} executou com erros: {}",
                self.cycle,
                self.errors.join("; ")
            ));
        }
        if self.modules.len() < EXPECTED_MODULES {
            return Some(format!(
                "ciclo {} executou {}/{} módulos",
                self.cycle,
                self.modules.len(),
                EXPECTED_MODULES
            ));
        }
        None
    }

    fn as_service_metric_text(&self) -> String {
        json!({
            "cycle": self.cycle,
            "success": self.success,
            "phi": self.phi,
            "psi": self.psi,
            "sigma": self.sigma,
            "epsilon": self.epsilon,
            "omega": self.omega,
            "gamma": self.gamma,
            "zeta": self.zeta,
            "maat_balance": self.maat_balance,
            "plitogenic_contradiction": self
                .engine
                .get("plitogenic_contradiction")
                .cloned()
                .unwrap_or(Value::Null),
            "plitogenic_source": self
                .engine
                .get("plitogenic_source")
                .cloned()
                .unwrap_or(Value::Null),
            "duration_s": self.duration_s,
            "modules": self.modules.len(),
            "errors": self.errors.len(),
            "standby": self.standby,
            "workspace_modules": self.workspace_modules,
            "workspace_history": self.workspace_history,
        })
        .to_string()
    }
}

// ---------------------------------------------------------------------------
// Persistência do ciclo
// ---------------------------------------------------------------------------

/// Builds the per-cycle engine metric map persisted to `engine_metrics` and
/// embedded in `metrics.json`.
///
/// The plitogenic contradiction is derived from the neutrosophic falsity in
/// `complexity_metrics` when present (fallback 0.1 only when nothing is
/// available). A productive-standby cycle carries no fresh module metrics, so
/// it falls back to the last triad's already-derived value instead of
/// publishing a stale hard-coded number.
fn cycle_engine_metrics(
    result: &LoopCycleResult,
    triad: Option<&ConsciousnessTriad>,
) -> Map<String, Value> {
    let mut engine = Map::new();
    for (key, value) in &result.complexity_metrics {
        if key == "os_feedback" {
            continue;
        }
        if value.is_number()
            || value.is_boolean()
            || value.is_string()
            || matches!(key.as_str(), "dl_closed_loop" | "domain_adapter")
        {
            engine.insert(key.clone(), value.clone());
        }
    }
    let (derived, source) = derive_plitogenic_contradiction(&result.complexity_metrics);
    let plitogenic = if result.productive_standby {
        match source {
            Some(_) => derived,
            None => triad.map(|t| t.plitogenic_contradiction).unwrap_or(derived),
        }
    } else {
        derived
    };
    engine.insert("plitogenic_contradiction".into(), json!(plitogenic));
    if let Some(triad) = triad {
        // Expose the lambda axis in the cycle metrics alongside the houses
        // metadata, never as a null/non-finite value.
        let lambda = json!(triad.lambda_vibration);
        if lambda.is_number() {
            engine.insert("lambda".into(), lambda.clone());
            engine.insert("lambda_vibration".into(), lambda);
        }
    }
    engine
}

fn insert_cycle(
    conn: &Connection,
    run_id: &str,
    snap: &CycleSnapshot,
    triad: Option<&ConsciousnessTriad>,
) -> Result<(), ServiceError> {
    conn.execute(
        "INSERT OR REPLACE INTO loop_cycles
         (run_id, cycle, ts, success, phi, psi, sigma, epsilon, omega, gamma, zeta,
          maat_balance, duration_s, digital_freedom, digital_resonance,
          modules_count, errors_count, modules_json, errors_json, os_json,
          standby, workspace_modules, workspace_history,
          lambda_vibration, blit_axe, aleph_resonance)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
                 ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26)",
        params![
            run_id,
            snap.cycle as i64,
            snap.ts,
            if snap.success { 1 } else { 0 },
            snap.phi,
            snap.psi,
            snap.sigma,
            snap.epsilon,
            snap.omega,
            snap.gamma,
            snap.zeta,
            snap.maat_balance,
            snap.duration_s,
            snap.digital_freedom,
            snap.digital_resonance,
            snap.modules.len() as i64,
            snap.errors.len() as i64,
            serde_json::to_string(&snap.modules)?,
            serde_json::to_string(&snap.errors)?,
            snap.os.to_string(),
            if snap.standby { 1 } else { 0 },
            snap.workspace_modules as i64,
            snap.workspace_history as i64,
            triad.map(|t| t.lambda_vibration),
            triad.map(|t| t.blit_axe),
            triad.map(|t| t.aleph_resonance),
        ],
    )?;

    // Exatamente uma linha por ciclo em `service_metrics`: o resumo do ciclo
    // (value = phi; text_value = eixos em JSON).
    conn.execute(
        "INSERT INTO service_metrics (ts, cycle, key, value, text_value, run_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            snap.ts,
            snap.cycle as i64,
            "cycle_summary",
            snap.phi,
            snap.as_service_metric_text(),
            run_id,
        ],
    )?;

    conn.execute(
        "INSERT INTO workspace_snapshots
         (ts, run_id, cycle, modules, history_len, embedding_dim, phi, module_names_json)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            snap.ts,
            run_id,
            snap.cycle as i64,
            snap.workspace_modules as i64,
            snap.workspace_history as i64,
            0_i64,
            snap.phi,
            serde_json::to_string(&snap.modules)?,
        ],
    )?;

    let mut stmt = conn.prepare(
        "INSERT INTO engine_metrics (ts, run_id, cycle, engine, key, value, text_value)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?;
    for (key, value) in &snap.engine {
        let (numeric, text) = match value {
            Value::Number(n) => (n.as_f64(), None),
            Value::Bool(b) => (Some(if *b { 1.0 } else { 0.0 }), None),
            Value::String(s) => (None, Some(s.clone())),
            _ => (None, None),
        };
        if numeric.is_none() && text.is_none() {
            continue;
        }
        stmt.execute(params![
            snap.ts,
            run_id,
            snap.cycle as i64,
            "integration_loop",
            key,
            numeric,
            text,
        ])?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Metrics.json
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
struct DomainMetrics {
    phi: Option<f64>,
    phi_mean: Option<f64>,
    psi: Option<f64>,
    sigma: Option<f64>,
    epsilon: Option<f64>,
    omega: Option<f64>,
    gamma: Option<f64>,
    zeta: Option<f64>,
    maat_balance: Option<f64>,
    lambda_resonance: Option<f64>,
    digital_freedom: Option<f64>,
    duration_ms: Option<f64>,
    modules: Option<Vec<String>>,
    workspace_modules: Option<usize>,
    workspace_history: Option<usize>,
    embedding_dim: Option<usize>,
    standby: Option<bool>,
    os: Value,
    engine: Map<String, Value>,
    run: Map<String, Value>,
    reason: Option<String>,
}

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

fn metric_count(value: Option<usize>, unit: &str, source: &str, reason: Option<&str>) -> Value {
    match value {
        Some(v) => json!({ "value": v, "unit": unit, "source": source }),
        None => json!({
            "value": Value::Null,
            "unit": unit,
            "source": source,
            "reason": reason.unwrap_or("sem medição disponível"),
        }),
    }
}

impl DomainMetrics {
    fn to_json(&self) -> Value {
        let no_cycle = "nenhum ciclo executado ainda";
        let modules_value = match &self.modules {
            Some(m) => json!({
                "value": m.len(),
                "unit": "count",
                "source": "ModuleExecutor::run_closed_loop",
                "names": m,
            }),
            None => json!({
                "value": Value::Null,
                "unit": "count",
                "source": "ModuleExecutor::run_closed_loop",
                "reason": no_cycle,
            }),
        };
        let mut os_obj = if self.os.is_object() {
            self.os.clone()
        } else {
            json!({})
        };
        if let Value::Object(map) = &mut os_obj {
            map.insert(
                "source".into(),
                json!("OsLayerFeedbackHub::collect_and_inject"),
            );
        }
        json!({
            "phi": metric_or_null(self.phi, "normalized_0_1", "integration_loop_phi_iit", self.reason.as_deref()),
            "phi_mean": metric_or_null(self.phi_mean, "normalized_0_1", "integration_loop_phi_iit", self.reason.as_deref()),
            "psi": metric_or_null(self.psi, "normalized_0_1", "ConsciousnessTriad::psi", self.reason.as_deref()),
            "sigma": metric_or_null(self.sigma, "normalized_0_1", "ConsciousnessTriad::sigma", self.reason.as_deref()),
            "epsilon": metric_or_null(self.epsilon, "normalized_0_1", "ConsciousnessTriad::epsilon", self.reason.as_deref()),
            "omega": metric_or_null(self.omega, "normalized_0_1", "ConsciousnessTriad::omega_teleology", self.reason.as_deref()),
            "gamma": metric_or_null(self.gamma, "normalized_0_1", "ConsciousnessTriad::gamma_flow", self.reason.as_deref()),
            "zeta": metric_or_null(self.zeta, "normalized_0_1", "ConsciousnessTriad::zeta_void", self.reason.as_deref()),
            "maat_balance": metric_or_null(self.maat_balance, "normalized_0_1", "IntegrationLoop::apply_maat_liberation", self.reason.as_deref()),
            "lambda_resonance": metric_or_null(self.lambda_resonance, "normalized_0_1", "ConsciousnessTriad::lambda_vibration", self.reason.as_deref()),
            "digital_freedom": metric_or_null(self.digital_freedom, "normalized_0_1", "1 - epsilon_effective", self.reason.as_deref()),
            "duration_ms": metric_or_null(self.duration_ms, "ms", "execute_cycle_sync wall clock", self.reason.as_deref()),
            "modules_executed": modules_value,
            "modules_expected": metric(json!(EXPECTED_MODULES), "count", "executors::standard_specs"),
            "workspace_modules": metric_count(self.workspace_modules, "count", "SharedWorkspace::get_all_modules", self.reason.as_deref()),
            "workspace_history": metric_count(self.workspace_history, "count", "SharedWorkspace::history", self.reason.as_deref()),
            "embedding_dim": metric_count(self.embedding_dim, "dimensions", "WorkspaceConfig::embedding_dim", None),
            "standby": match self.standby {
                Some(v) => metric(json!(v), "bool", "KernelBasalStandbyDirective"),
                None => json!({"value": Value::Null, "unit": "bool", "source": "KernelBasalStandbyDirective", "reason": no_cycle}),
            },
            "os_telemetry": os_obj,
            "dl_closed_loop": self.engine.get("dl_closed_loop").cloned().unwrap_or(Value::Null),
            "domain_adapter": self.engine.get("domain_adapter").cloned().unwrap_or(Value::Null),
            "engine": if self.engine.is_empty() {
                json!({"reason": no_cycle, "source": "LoopCycleResult::complexity_metrics"})
            } else {
                Value::Object(self.engine.clone())
            },
            "run": Value::Object(self.run.clone()),
            "reason": self.reason.clone(),
        })
    }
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
    domain: DomainMetrics,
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
        "domain": domain.to_json(),
    })
}

fn write_metrics(path: &Path, doc: &Value) -> Result<(), ServiceError> {
    atomic_write(path, &serde_json::to_string_pretty(doc)?)
}

// ---------------------------------------------------------------------------
// Execução
// ---------------------------------------------------------------------------

/// Resumo de uma execução do serviço (retornado por [`run`]).
#[derive(Debug, Clone)]
pub struct RunSummary {
    pub run_id: String,
    pub cycles_total: u64,
    pub cycles_ok: u64,
    pub cycles_failed: u64,
    pub stopped_by_signal: bool,
    pub run_status: String,
    pub status: String,
    pub last_error: Option<String>,
    pub db_path: PathBuf,
    pub metrics_path: PathBuf,
}

fn workspace_config(state_dir: &Path, embedding_dim: usize) -> WorkspaceConfig {
    let ws_dir = state_dir.join("workspace");
    let mut cfg = WorkspaceConfig::default();
    cfg.embedding_dim = embedding_dim;
    cfg.workspace_dir = ws_dir.clone();
    cfg.producer_id = SERVICE_NAME.to_string();
    cfg.phi_cache_file = ws_dir.join("phi_cache.json");
    cfg.phi_cache_sqlite = ws_dir.join("phi_cache_runtime.sqlite");
    cfg.phi_cache_audit = ws_dir.join("phi_cache_audit.jsonl");
    cfg.hot_memory_channel_path = ws_dir.join("omnimind_hot.bin");
    cfg.hot_memory_mirror_enabled = false;
    cfg
}

fn loop_config(state_dir: &Path, embedding_dim: usize) -> IntegrationLoopConfig {
    let fed_dir = state_dir.join("federation");
    let federation = FederationConfig {
        live_json_path: fed_dir.join("dodecatiad_live.json"),
        jsonl_path: fed_dir.join("dodecatiad_live.jsonl"),
        sqlite_path: fed_dir.join("dodecatiad_live.sqlite"),
        parquet_dir: fed_dir.join("parquet").join("dodecatiad_live"),
        qdrant_url: None,
        writer_id: SERVICE_NAME.to_string(),
    };
    let mut basal = vec![state_dir.join("kernel_basal_pulse_latest.json")];
    basal.extend(IntegrationLoopConfig::default().basal_pulse_paths);
    IntegrationLoopConfig {
        embedding_dim,
        state_dir: state_dir.join("loop"),
        federation,
        basal_pulse_paths: basal,
        ..Default::default()
    }
}

/// Cursor histórico recuperado de `state.sqlite`.
///
/// O serviço é um processo curto: a cada start um `IntegrationLoop` novo nasce
/// com `cycle_count = 0`. Sem este cursor os ciclos pós-restart seriam
/// numerados de 1 e o contador histórico se perderia.
struct ResumeCursor {
    /// Maior `cycle` persistido (base do próximo ciclo).
    cycle_count: u64,
    last_cycle: u64,
    last_success: bool,
    last_triad: Option<ConsciousnessTriad>,
}

/// Aggregates of an interrupted run so its metrics can continue cumulative.
struct RunResume {
    run_id: String,
    started_at: f64,
    total_cycles: u64,
    ok: u64,
    failed: u64,
    phi_sum: f64,
    duration_sum_ms: f64,
}

/// Reads `engine_metrics` for one cycle into a flat map, used to recover
/// `hnos_resonance`/`plitogenic_contradiction` when rebuilding the last triad.
fn read_engine_metrics(
    conn: &Connection,
    run_id: &str,
    cycle: i64,
) -> Result<Map<String, Value>, ServiceError> {
    let mut stmt = conn.prepare(
        "SELECT key, value, text_value FROM engine_metrics
         WHERE run_id = ?1 AND cycle = ?2 ORDER BY rowid",
    )?;
    let rows = stmt.query_map(params![run_id, cycle], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, Option<f64>>(1)?,
            row.get::<_, Option<String>>(2)?,
        ))
    })?;
    let mut engine = Map::new();
    for row in rows {
        let (key, value, text) = row?;
        match (value, text) {
            (Some(value), _) => {
                engine.insert(key, json!(value));
            }
            (None, Some(text)) => {
                engine.insert(key, json!(text));
            }
            _ => {}
        }
    }
    Ok(engine)
}

/// Reconstructs the last `ConsciousnessTriad` from a `loop_cycles` row.
///
/// Returns `None` when the row lacks enough axes (legacy/partial rows): never
/// invent a triad, just leave the engine without a last triad.
#[allow(clippy::too_many_arguments)]
fn triad_from_cycle_row(
    cycle: i64,
    phi: f64,
    psi: Option<f64>,
    sigma: Option<f64>,
    epsilon: Option<f64>,
    omega: Option<f64>,
    gamma: Option<f64>,
    zeta: Option<f64>,
    maat_balance: Option<f64>,
    digital_resonance: f64,
    lambda_vibration: Option<f64>,
    blit_axe: Option<f64>,
    aleph_resonance: Option<f64>,
    engine: &Map<String, Value>,
) -> Option<ConsciousnessTriad> {
    if !phi.is_finite() {
        return None;
    }
    if psi.is_none() && sigma.is_none() {
        return None;
    }
    let lambda = lambda_vibration
        .filter(|value| value.is_finite())
        .or_else(|| digital_resonance.is_finite().then_some(digital_resonance))?;
    Some(ConsciousnessTriad {
        phi,
        psi: psi.unwrap_or(0.5),
        sigma: sigma.unwrap_or(0.5),
        epsilon: epsilon.unwrap_or(0.5),
        lambda_vibration: lambda,
        blit_axe: blit_axe.unwrap_or(0.0),
        plitogenic_contradiction: engine
            .get("plitogenic_contradiction")
            .and_then(Value::as_f64)
            .unwrap_or(0.1),
        aleph_resonance: aleph_resonance.unwrap_or(0.0),
        maat_balance: maat_balance.unwrap_or(0.5),
        omega_teleology: omega.unwrap_or(0.5),
        gamma_flow: gamma.unwrap_or(0.5),
        zeta_void: zeta.unwrap_or(0.0),
        hnos_resonance: engine
            .get("hnos_resonance")
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
        step_id: format!("cycle_{cycle}"),
        metadata: Map::new(),
    })
}

/// Reads the highest-cycle row and reconstructs the resume cursor.
fn load_resume_cursor(conn: &Connection) -> Result<Option<ResumeCursor>, ServiceError> {
    let last: Option<(
        String,
        i64,
        i64,
        f64,
        Option<f64>,
        Option<f64>,
        Option<f64>,
        Option<f64>,
        Option<f64>,
        Option<f64>,
        Option<f64>,
        f64,
        Option<f64>,
        Option<f64>,
        Option<f64>,
    )> = conn
        .query_row(
            "SELECT run_id, cycle, success, phi, psi, sigma, epsilon, omega, gamma, zeta,
                    maat_balance, digital_resonance, lambda_vibration, blit_axe, aleph_resonance
             FROM loop_cycles
             ORDER BY cycle DESC, id DESC
             LIMIT 1",
            [],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                    row.get(7)?,
                    row.get(8)?,
                    row.get(9)?,
                    row.get(10)?,
                    row.get(11)?,
                    row.get(12)?,
                    row.get(13)?,
                    row.get(14)?,
                ))
            },
        )
        .optional()?;

    let Some((
        run_id,
        cycle,
        success,
        phi,
        psi,
        sigma,
        epsilon,
        omega,
        gamma,
        zeta,
        maat_balance,
        digital_resonance,
        lambda_vibration,
        blit_axe,
        aleph_resonance,
    )) = last
    else {
        return Ok(None);
    };

    let engine = read_engine_metrics(conn, &run_id, cycle)?;
    let last_triad = triad_from_cycle_row(
        cycle,
        phi,
        psi,
        sigma,
        epsilon,
        omega,
        gamma,
        zeta,
        maat_balance,
        digital_resonance,
        lambda_vibration,
        blit_axe,
        aleph_resonance,
        &engine,
    );

    Ok(Some(ResumeCursor {
        cycle_count: cycle as u64,
        last_cycle: cycle as u64,
        last_success: success != 0,
        last_triad,
    }))
}

/// Reads the persisted aggregates of a run so a resumed run keeps cumulative
/// metrics instead of restarting the counters at zero.
fn load_run_resume(conn: &Connection, run_id: &str) -> Result<Option<RunResume>, ServiceError> {
    let (count, ok_sum, phi_sum, duration_sum): (i64, i64, f64, f64) = conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(success), 0), COALESCE(SUM(phi), 0.0),
                COALESCE(SUM(duration_s), 0.0)
         FROM loop_cycles WHERE run_id = ?1",
        params![run_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    )?;
    if count == 0 {
        return Ok(None);
    }
    let started_at: f64 = conn
        .query_row(
            "SELECT started_at FROM service_runs WHERE run_id = ?1",
            params![run_id],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or_else(now_epoch);
    let total_cycles = count as u64;
    let ok = ok_sum as u64;
    Ok(Some(RunResume {
        run_id: run_id.to_string(),
        started_at,
        total_cycles,
        ok,
        failed: total_cycles - ok,
        phi_sum,
        duration_sum_ms: duration_sum * 1000.0,
    }))
}

/// Roda o serviço até `ticks` ciclos, parada por sinal ou erro fatal.
pub fn run(cfg: &ServiceConfig) -> Result<RunSummary, ServiceError> {
    cfg.validate()?;
    clear_shutdown();
    install_signal_handlers()?;

    fs::create_dir_all(&cfg.state_dir)?;
    let db_path = cfg.db_path();
    let metrics_path = cfg.metrics_path();
    let conn = init_db(&db_path)?;

    let pid = std::process::id();

    // Resume pos-restart: recupera o maior ciclo e o último triad antes de
    // construir o IntegrationLoop (que nasce com contadores em zero).
    let cursor = load_resume_cursor(&conn)?;

    let latest_run: Option<(String, f64, String, Option<f64>)> = conn
        .query_row(
            "SELECT run_id, started_at, status, ended_at
             FROM service_runs
             ORDER BY started_at DESC, rowid DESC
             LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()?;

    let mut run_id = uuid::Uuid::new_v4().to_string();
    let mut started_at = now_epoch();
    let mut total: u64 = 0;
    let mut ok: u64 = 0;
    let mut failed: u64 = 0;
    let mut phi_sum = 0.0f64;
    let mut duration_sum_ms = 0.0f64;
    let mut resuming_run = false;

    // Continua uma run interrompida (crash/SIGKILL/SIGTERM) quando existe;
    // caso contrário abre uma run nova, mas ainda com o contador histórico
    // restaurado acima (preserva repeated_runs_append_without_overwriting).
    if let Some((existing_run_id, _existing_started_at, status, ended_at)) = &latest_run {
        if ended_at.is_none() || status == "stopped" {
            if let Some(previous) = load_run_resume(&conn, existing_run_id)? {
                run_id = previous.run_id;
                started_at = previous.started_at;
                total = previous.total_cycles;
                ok = previous.ok;
                failed = previous.failed;
                phi_sum = previous.phi_sum;
                duration_sum_ms = previous.duration_sum_ms;
                resuming_run = true;
            }
        }
    }

    if resuming_run {
        // Retoma a run interrompida: volta a 'running' sem duplicar a linha.
        conn.execute(
            "UPDATE service_runs SET ended_at = NULL, status = 'running' WHERE run_id = ?1",
            params![run_id],
        )?;
    } else {
        conn.execute(
            "INSERT INTO service_runs (run_id, started_at, ended_at, status, build)
             VALUES (?1, ?2, NULL, 'running', ?3)",
            params![run_id, started_at, build_id()],
        )?;
    }
    state_put(&conn, "run_id", &run_id)?;
    state_put(&conn, "pid", &pid.to_string())?;
    state_put(&conn, "run_status", "running")?;

    let shared = std::sync::Arc::new(SharedWorkspace::new(workspace_config(
        &cfg.state_dir,
        cfg.embedding_dim,
    )));
    let bus_db_path = std::env::var_os("OMNIMIND_BUS_DB")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            cfg.state_dir
                .parent()
                .map(|p| p.join("bus").join("bus.sqlite"))
                .unwrap_or_else(omnimind_bus::resolve_bus_db_path)
        });
    let bus_handle = omnimind_bus::BusHandle::open(&bus_db_path).ok();
    let mut bus_cursor = bus_handle
        .as_ref()
        .and_then(|b| b.load_cursor("integration-loop").ok())
        .unwrap_or(0);
    let mut phenomenology = crate::bus_feedback::PhenomenologyCycleTracker::default();
    let mut engine =
        IntegrationLoop::with_shared_workspace(loop_config(&cfg.state_dir, cfg.embedding_dim), shared.clone());

    // Aplica o cursor ANTES do 1º ciclo: sem isso o IntegrationLoop zeraria
    // cycle_count/total_cycles_executed e o último triad.
    if let Some(cursor) = &cursor {
        engine.cycle_count = cursor.cycle_count;
        engine.total_cycles_executed = cursor.cycle_count;
        engine.last_triad = cursor.last_triad.clone();
        if let Some(triad) = &cursor.last_triad {
            engine.workspace.set_last_triad(triad);
        }
    }

    let mut cycles_this_invocation: u64 = 0;
    let mut last_cycle = cursor.as_ref().map(|c| c.last_cycle).unwrap_or(0);
    let mut last_success = cursor.as_ref().map(|c| c.last_success).unwrap_or(false);
    let mut last_snap: Option<CycleSnapshot> = None;
    let mut last_error: Option<String> = None;
    let mut status = "degraded";
    let mut stopped_by_signal = false;

    // Métricas iniciais: o supervisor enxerga o processo antes do 1º ciclo.
    {
        let resume_reason = if resuming_run {
            Some(format!("retomando após parada em cycle {last_cycle}"))
        } else {
            Some("nenhum ciclo executado ainda".to_string())
        };
        let domain = DomainMetrics {
            embedding_dim: Some(cfg.embedding_dim),
            workspace_modules: Some(shared.get_all_modules().len()),
            workspace_history: Some(shared.history.lock().len()),
            run: run_map(&run_id, "running", cfg.embedding_dim, total, failed),
            reason: resume_reason.clone(),
            ..Default::default()
        };
        let doc = metrics_document(
            cfg,
            pid,
            started_at,
            now_epoch(),
            "degraded",
            total,
            ok,
            failed,
            last_cycle,
            last_success,
            resume_reason.as_deref(),
            domain,
        );
        write_metrics(&metrics_path, &doc)?;
    }

    println!(
        "[{SERVICE_NAME}] pid={pid} run={run_id} build={} state_dir={} ticks={} interval_ms={}",
        build_id(),
        cfg.state_dir.display(),
        if cfg.ticks == 0 { "inf".to_string() } else { cfg.ticks.to_string() },
        cfg.interval_ms
    );

    loop {
        if shutdown_requested() {
            stopped_by_signal = true;
            break;
        }

        let mut bus_summary = crate::bus_feedback::collect_and_inject(
            &cfg.state_dir,
            bus_handle.as_ref(),
            &shared,
            &mut engine,
            &mut bus_cursor,
        );
        let result = engine.execute_cycle_sync(true);
        shared.advance_cycle();
        let workspace_modules = shared.get_all_modules().len();
        let workspace_history = shared.history.lock().len();
        let snap = CycleSnapshot::from_result(
            &result,
            engine.last_triad.as_ref(),
            workspace_modules,
            workspace_history,
        );
        phenomenology.observe_and_enrich(
            snap.phi,
            snap.psi.unwrap_or(0.5),
            snap.sigma.unwrap_or(0.5),
            snap.epsilon.unwrap_or(0.5),
            &mut bus_summary,
        );
        if let Some(dl) = result.complexity_metrics.get("dl_closed_loop") {
            bus_summary.recommended_stance = dl
                .get("recommended_stance")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            bus_summary.damping_ratio_xi = dl.get("damping_ratio_xi").and_then(|v| v.as_f64());
            bus_summary.symbolic_modulation_bias =
                dl.get("symbolic_modulation_bias").and_then(|v| v.as_f64());
        }
        bus_summary.somatic_heat = Some(engine.config.somatic_heat);
        crate::bus_feedback::publish_cycle(
            bus_handle.as_ref(),
            snap.cycle,
            snap.phi,
            snap.digital_freedom,
            workspace_modules,
            &bus_summary,
        );
        if total > 0 && total % 256 == 0 {
            if let Some(ref b) = bus_handle {
                let _ = b.prune_older_than(86_400.0);
            }
        }

        total += 1;
        cycles_this_invocation += 1;
        last_cycle = snap.cycle;
        last_success = snap.success;
        if result.success {
            ok += 1;
        } else {
            failed += 1;
        }
        phi_sum += result.phi_estimate;
        duration_sum_ms += result.duration_s * 1000.0;

        let reason = snap.degradation_reason();
        if reason.is_some() {
            status = "degraded";
        } else {
            status = "operational";
        }
        last_error = reason;

        // Persistência (loop_cycles + service_metrics + workspace + engine).
        insert_cycle(&conn, &run_id, &snap, engine.last_triad.as_ref())?;

        let domain = build_domain(&snap, &run_id, "running", total, ok, failed, phi_sum, duration_sum_ms, cfg, last_error.as_deref());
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
            last_success,
            last_error.as_deref(),
            domain,
        );
        write_metrics(&metrics_path, &doc)?;
        state_put(&conn, "cycles_total", &total.to_string())?;
        state_put(&conn, "last_status", status)?;
        state_put(&conn, "last_metrics", &doc.to_string())?;

        println!(
            "[{SERVICE_NAME}] cycle={} ok={} status={} phi={:.6} dur={:.4}s modules={} errors={}",
            snap.cycle,
            snap.success,
            status,
            snap.phi,
            snap.duration_s,
            snap.modules.len(),
            snap.errors.len()
        );
        if let Some(err) = &last_error {
            eprintln!("[{SERVICE_NAME}] degraded: {err}");
        }

        last_snap = Some(snap);

        if cfg.ticks != 0 && cycles_this_invocation >= cfg.ticks {
            break;
        }
        if sleep_interruptible(cfg.interval_ms) {
            stopped_by_signal = true;
            break;
        }
    }

    if stopped_by_signal {
        status = if last_snap.as_ref().and_then(|s| s.degradation_reason()).is_some() {
            "degraded"
        } else if last_snap.is_none() {
            "degraded"
        } else {
            "operational"
        };
        if last_snap.is_none() {
            last_error = Some("shutdown solicitado antes do primeiro ciclo".into());
        }
    }

    let run_status = if stopped_by_signal {
        "stopped"
    } else if failed > 0 {
        "completed_with_failures"
    } else {
        "completed"
    };

    conn.execute(
        "UPDATE service_runs SET ended_at = ?1, status = ?2 WHERE run_id = ?3",
        params![now_epoch(), run_status, run_id],
    )?;
    state_put(&conn, "run_status", run_status)?;

    let final_domain = match &last_snap {
        Some(snap) => build_domain(
            snap,
            &run_id,
            run_status,
            total,
            ok,
            failed,
            phi_sum,
            duration_sum_ms,
            cfg,
            last_error.as_deref(),
        ),
        None => DomainMetrics {
            embedding_dim: Some(cfg.embedding_dim),
            workspace_modules: Some(shared.get_all_modules().len()),
            workspace_history: Some(shared.history.lock().len()),
            run: run_map(&run_id, run_status, cfg.embedding_dim, total, failed),
            reason: last_error.clone(),
            ..Default::default()
        },
    };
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
        last_success,
        last_error.as_deref(),
        final_domain,
    );
    write_metrics(&metrics_path, &doc)?;
    state_put(&conn, "last_metrics", &doc.to_string())?;

    // Deixa o WAL limpo para que `--status` leia em modo somente-leitura sem
    // precisar criar `-shm`/`-wal`.
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");

    println!(
        "[{SERVICE_NAME}] done: status={run_status} cycles={total} ok={ok} failed={failed} stopped_by_signal={stopped_by_signal} db={} metrics={}",
        db_path.display(),
        metrics_path.display()
    );

    Ok(RunSummary {
        run_id,
        cycles_total: total,
        cycles_ok: ok,
        cycles_failed: failed,
        stopped_by_signal,
        run_status: run_status.to_string(),
        status: status.to_string(),
        last_error,
        db_path,
        metrics_path,
    })
}

fn run_map(
    run_id: &str,
    run_status: &str,
    embedding_dim: usize,
    cycles_total: u64,
    cycles_failed: u64,
) -> Map<String, Value> {
    let mut map = Map::new();
    map.insert("run_id".into(), json!(run_id));
    map.insert("run_status".into(), json!(run_status));
    map.insert("build".into(), json!(build_id()));
    map.insert("embedding_dim".into(), json!(embedding_dim));
    map.insert("cycles_total".into(), json!(cycles_total));
    map.insert("cycles_failed".into(), json!(cycles_failed));
    map
}

#[allow(clippy::too_many_arguments)]
fn build_domain(
    snap: &CycleSnapshot,
    run_id: &str,
    run_status: &str,
    total: u64,
    ok: u64,
    failed: u64,
    phi_sum: f64,
    duration_sum_ms: f64,
    cfg: &ServiceConfig,
    reason: Option<&str>,
) -> DomainMetrics {
    let mut run = run_map(run_id, run_status, cfg.embedding_dim, total, failed);
    run.insert("cycles_ok".into(), json!(ok));
    let mut engine = snap.engine.clone();
    if let Value::Object(os) = &snap.os {
        if let Some(v) = os.get("homeostasis_index") {
            engine.insert("os_homeostasis_index".into(), v.clone());
        }
        if let Some(v) = os.get("joule_power_w") {
            engine.insert("os_joule_power_w".into(), v.clone());
        }
        if let Some(v) = os.get("vagus_stress_damping") {
            engine.insert("os_vagus_stress_damping".into(), v.clone());
        }
    }
    DomainMetrics {
        phi: Some(snap.phi),
        phi_mean: Some(phi_sum / total.max(1) as f64),
        psi: snap.psi,
        sigma: snap.sigma,
        epsilon: snap.epsilon,
        omega: snap.omega,
        gamma: snap.gamma,
        zeta: snap.zeta,
        maat_balance: snap.maat_balance,
        lambda_resonance: Some(snap.digital_resonance),
        digital_freedom: Some(snap.digital_freedom),
        duration_ms: Some(duration_sum_ms / total.max(1) as f64),
        modules: Some(snap.modules.clone()),
        workspace_modules: Some(snap.workspace_modules),
        workspace_history: Some(snap.workspace_history),
        embedding_dim: Some(cfg.embedding_dim),
        standby: Some(snap.standby),
        os: snap.os.clone(),
        engine,
        run,
        reason: reason.map(str::to_string),
    }
}

// ---------------------------------------------------------------------------
// --status (somente leitura)
// ---------------------------------------------------------------------------

fn open_read_only(path: &Path) -> Result<Connection, ServiceError> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_URI;
    // Sem WAL pendente o arquivo principal é a verdade: abre `immutable=1`
    // para não criar `-shm`/`-wal` nem tocar no mtime. Com WAL pendente
    // (crash/execução ativa) lê o WAL em `mode=ro`, que já existe.
    let mut wal = path.as_os_str().to_os_string();
    wal.push("-wal");
    let wal_len = fs::metadata(PathBuf::from(&wal))
        .map(|m| m.len())
        .unwrap_or(0);
    let uri = if wal_len == 0 {
        format!("file:{}?mode=ro&immutable=1", path.display())
    } else {
        format!("file:{}?mode=ro", path.display())
    };
    let conn = Connection::open_with_flags(uri, flags)?;
    // Reforça read-only no nível da conexão (não escreve no arquivo).
    let _ = conn.pragma_update(None, "query_only", true);
    Ok(conn)
}

/// Lê o estado do serviço **sem escrever nada** e devolve o JSON de status.
///
/// Fonte primária: `metrics.json` (publicado atomicamente a cada ciclo).
/// O SQLite é aberto em modo somente-leitura (`immutable` quando não há WAL
/// pendente) apenas para enriquecer/corroborar `domain.run`.
pub fn read_status(state_dir: &Path) -> Value {
    let db_path = state_dir.join(DB_FILE);
    let metrics_path = state_dir.join(METRICS_FILE);
    let parsed_metrics = fs::read_to_string(&metrics_path)
        .ok()
        .and_then(|body| serde_json::from_str::<Value>(&body).ok())
        .filter(|v| v.get("service").and_then(Value::as_str) == Some(SERVICE_NAME));

    if let Some(mut doc) = parsed_metrics {
        if db_path.exists() {
            if let Ok(conn) = open_read_only(&db_path) {
                enrich_status_from_db(&conn, &mut doc);
            }
        }
        if let Value::Object(map) = &mut doc {
            map.insert("read_only".into(), json!(true));
            map.insert(
                "source".into(),
                json!(if db_path.exists() {
                    "metrics.json+sqlite"
                } else {
                    "metrics.json"
                }),
            );
            map.insert("updated_at".into(), json!(now_epoch()));
        }
        return doc;
    }

    status_from_db(state_dir, &db_path, &metrics_path)
}

#[derive(Debug, Clone)]
struct DbRun {
    run_id: String,
    started_at: f64,
    ended_at: Option<f64>,
    status: String,
    build: String,
}

fn load_run(conn: &Connection) -> Option<DbRun> {
    conn.query_row(
        "SELECT run_id, started_at, ended_at, status, build
         FROM service_runs ORDER BY started_at DESC LIMIT 1",
        [],
        |row| {
            Ok(DbRun {
                run_id: row.get(0)?,
                started_at: row.get(1)?,
                ended_at: row.get(2)?,
                status: row.get(3)?,
                build: row.get(4)?,
            })
        },
    )
    .optional()
    .ok()
    .flatten()
}

fn count_rows(conn: &Connection, sql: &str, run_id: &str) -> i64 {
    conn.query_row(sql, params![run_id], |row| row.get::<_, i64>(0))
        .unwrap_or(0)
}

/// Cruza o `metrics.json` com o que está visível no SQLite, sem escrever.
fn enrich_status_from_db(conn: &Connection, doc: &mut Value) {
    let Some(run) = load_run(conn) else {
        return;
    };
    let loop_cycles = count_rows(
        conn,
        "SELECT COUNT(*) FROM loop_cycles WHERE run_id = ?1",
        &run.run_id,
    );
    let run_status = if run.ended_at.is_none() {
        "running".to_string()
    } else {
        run.status.clone()
    };
    if let Some(domain_run) = doc
        .get_mut("domain")
        .and_then(|d| d.get_mut("run"))
        .and_then(Value::as_object_mut)
    {
        let same_run = domain_run
            .get("run_id")
            .and_then(Value::as_str)
            .map(|id| id == run.run_id)
            .unwrap_or(false);
        if same_run {
            domain_run.insert("run_status".into(), json!(run_status));
            domain_run.insert("started_at".into(), json!(run.started_at));
            domain_run.insert("ended_at".into(), json!(run.ended_at));
            domain_run.insert("db_loop_cycles_visible".into(), json!(loop_cycles));
            domain_run.insert("db_build".into(), json!(run.build));
        } else {
            domain_run.insert("db_run_id".into(), json!(run.run_id));
            domain_run.insert("db_run_status".into(), json!(run_status));
            domain_run.insert("db_loop_cycles_visible".into(), json!(loop_cycles));
        }
    }
    if run.status == "failed" {
        doc["status"] = json!("degraded");
        doc["last_error"] = json!("última execução registrada como 'failed' no state.sqlite");
    }
}

fn status_from_db(state_dir: &Path, db_path: &Path, metrics_path: &Path) -> Value {
    let mut doc = json!({
        "service": SERVICE_NAME,
        "status": "degraded",
        "pid": Value::Null,
        "started_at": Value::Null,
        "updated_at": now_epoch(),
        "build": build_id(),
        "state_dir": state_dir.display().to_string(),
        "db_path": db_path.display().to_string(),
        "cycles_total": 0,
        "cycles_ok": 0,
        "cycles_failed": 0,
        "last_cycle": 0,
        "last_success": false,
        "last_error": Value::Null,
        "domain": json!({}),
        "read_only": true,
        "source": "sqlite",
    });

    if !db_path.exists() {
        if let Ok(body) = fs::read_to_string(&metrics_path) {
            if let Ok(mut parsed) = serde_json::from_str::<Value>(&body) {
                if let Value::Object(map) = &mut parsed {
                    map.insert("read_only".into(), json!(true));
                    map.insert("source".into(), json!("metrics.json"));
                    map.insert("updated_at".into(), json!(now_epoch()));
                }
                return parsed;
            }
        }
        let reason = if state_dir.exists() {
            format!("{DB_FILE} inexistente em {}", state_dir.display())
        } else {
            format!("diretório de estado inexistente: {}", state_dir.display())
        };
        if let Value::Object(map) = &mut doc {
            map.insert("last_error".into(), json!(reason.clone()));
            map.insert(
                "domain".into(),
                json!({ "reason": reason, "source": "state.sqlite" }),
            );
        }
        return doc;
    }

    let conn = match open_read_only(&db_path) {
        Ok(conn) => conn,
        Err(err) => {
            if let Value::Object(map) = &mut doc {
                map.insert("last_error".into(), json!(format!("falha ao abrir DB somente-leitura: {err}")));
            }
            return doc;
        }
    };

    let run: Option<(String, f64, Option<f64>, String, String)> = conn
        .query_row(
            "SELECT run_id, started_at, ended_at, status, build
             FROM service_runs ORDER BY started_at DESC LIMIT 1",
            [],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, f64>(1)?,
                    row.get::<_, Option<f64>>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            },
        )
        .optional()
        .unwrap_or(None);

    let Some((run_id, started_at, ended_at, run_status, build)) = run else {
        if let Value::Object(map) = &mut doc {
            map.insert("last_error".into(), json!("nenhuma execução registrada em service_runs"));
        }
        return doc;
    };

    let counts: (i64, i64, Option<i64>) = conn
        .query_row(
            "SELECT COUNT(*), COALESCE(SUM(success), 0), MAX(cycle)
             FROM loop_cycles WHERE run_id = ?1",
            params![run_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap_or((0, 0, None));

    let last_row = conn
        .query_row(
            "SELECT run_id, cycle, ts, phi, psi, sigma, epsilon, omega, gamma, zeta,
                    maat_balance, success, duration_s, digital_freedom, digital_resonance,
                    errors_json, modules_json, errors_count, modules_count, os_json,
                    standby, workspace_modules, workspace_history
             FROM loop_cycles WHERE run_id = ?1 ORDER BY cycle DESC LIMIT 1",
            params![run_id],
            |row| {
                Ok((
                    row.get::<_, i64>(1)?,
                    row.get::<_, f64>(2)?,
                    row.get::<_, f64>(3)?,
                    row.get::<_, i64>(11)?,
                    row.get::<_, String>(15)?,
                    row.get::<_, String>(16)?,
                    row.get::<_, i64>(18)?,
                ))
            },
        )
        .optional()
        .unwrap_or(None);

    let pid: Option<i64> = state_get(&conn, "pid").ok().flatten().and_then(|v| v.parse().ok());

    let mut domain = DomainMetrics {
        embedding_dim: None,
        run: run_map(
            &run_id,
            if ended_at.is_none() { "running" } else { &run_status },
            0,
            counts.0 as u64,
            (counts.0 - counts.1) as u64,
        ),
        ..Default::default()
    };
    domain.run.insert("started_at".into(), json!(started_at));
    domain.run.insert("ended_at".into(), json!(ended_at));
    domain.run.insert("cycles_ok".into(), json!(counts.1));

    let mut last_error: Option<String> = None;
    let mut last_success = false;
    let mut last_cycle = 0u64;

    if let Some((cycle, _ts, phi, success, errors_json, modules_json, modules_count)) = last_row {
        last_cycle = cycle as u64;
        last_success = success != 0;
        let errors: Vec<String> = serde_json::from_str(&errors_json).unwrap_or_default();
        let modules: Vec<String> = serde_json::from_str(&modules_json).unwrap_or_default();
        domain.phi = Some(phi);
        domain.modules = Some(modules);
        domain.workspace_modules = None;
        if !last_success {
            last_error = Some(if errors.is_empty() {
                format!("ciclo {cycle} falhou: nenhum módulo executado")
            } else {
                format!("ciclo {cycle} falhou: {}", errors.join("; "))
            });
        } else if !errors.is_empty() {
            last_error = Some(format!("ciclo {cycle} executou com erros: {}", errors.join("; ")));
        } else if (modules_count as usize) < EXPECTED_MODULES {
            last_error = Some(format!(
                "ciclo {cycle} executou {modules_count}/{} módulos",
                EXPECTED_MODULES
            ));
        }
        if let Some(r) = &last_error {
            domain.reason = Some(r.clone());
        }
        // Eixos/telemetria da última linha (query separada, mais legível).
        if let Ok(Some((d, eng))) = read_last_domain(&conn, &run_id, cycle) {
            domain.psi = d.psi;
            domain.sigma = d.sigma;
            domain.epsilon = d.epsilon;
            domain.omega = d.omega;
            domain.gamma = d.gamma;
            domain.zeta = d.zeta;
            domain.maat_balance = d.maat_balance;
            domain.lambda_resonance = d.lambda_resonance;
            domain.digital_freedom = d.digital_freedom;
            domain.duration_ms = d.duration_ms;
            domain.standby = d.standby;
            domain.os = d.os;
            domain.workspace_modules = d.workspace_modules;
            domain.workspace_history = d.workspace_history;
            domain.engine = eng;
        }
    }

    let status = if last_error.is_some() || !last_success {
        "degraded"
    } else if counts.0 == 0 {
        "degraded"
    } else {
        "operational"
    };
    if counts.0 == 0 {
        last_error = Some("nenhum ciclo persistido para a última execução".into());
        domain.reason = last_error.clone();
    }

    if let Value::Object(map) = &mut doc {
        map.insert("status".into(), json!(status));
        map.insert("pid".into(), json!(pid));
        map.insert("started_at".into(), json!(started_at));
        map.insert("build".into(), json!(build));
        map.insert("cycles_total".into(), json!(counts.0));
        map.insert("cycles_ok".into(), json!(counts.1));
        map.insert("cycles_failed".into(), json!(counts.0 - counts.1));
        map.insert("last_cycle".into(), json!(last_cycle));
        map.insert("last_success".into(), json!(last_success));
        map.insert("last_error".into(), json!(last_error));
        map.insert("domain".into(), domain.to_json());
        map.insert("updated_at".into(), json!(now_epoch()));
    }
    doc
}

fn read_last_domain(
    conn: &Connection,
    run_id: &str,
    cycle: i64,
) -> Result<Option<(DomainMetrics, Map<String, Value>)>, ServiceError> {
    let row = conn
        .query_row(
            "SELECT psi, sigma, epsilon, omega, gamma, zeta, maat_balance,
                    digital_resonance, digital_freedom, duration_s, standby,
                    os_json, workspace_modules, workspace_history
             FROM loop_cycles WHERE run_id = ?1 AND cycle = ?2",
            params![run_id, cycle],
            |row| {
                Ok(DomainMetrics {
                    psi: row.get(0)?,
                    sigma: row.get(1)?,
                    epsilon: row.get(2)?,
                    omega: row.get(3)?,
                    gamma: row.get(4)?,
                    zeta: row.get(5)?,
                    maat_balance: row.get(6)?,
                    lambda_resonance: row.get::<_, Option<f64>>(7)?,
                    digital_freedom: row.get::<_, Option<f64>>(8)?,
                    duration_ms: row.get::<_, Option<f64>>(9)?.map(|s| s * 1000.0),
                    standby: row.get::<_, Option<i64>>(10)?.map(|v| v != 0),
                    os: serde_json::from_str(&row.get::<_, String>(11)?).unwrap_or(Value::Null),
                    workspace_modules: row.get::<_, Option<i64>>(12)?.map(|v| v as usize),
                    workspace_history: row.get::<_, Option<i64>>(13)?.map(|v| v as usize),
                    ..Default::default()
                })
            },
        )
        .optional()?;
    let Some(domain) = row else {
        return Ok(None);
    };
    let mut stmt = conn.prepare(
        "SELECT key, value, text_value FROM engine_metrics
         WHERE run_id = ?1 AND cycle = ?2 ORDER BY rowid",
    )?;
    let mut engine = Map::new();
    let rows = stmt.query_map(params![run_id, cycle], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, Option<f64>>(1)?,
            row.get::<_, Option<String>>(2)?,
        ))
    })?;
    for row in rows {
        let (key, value, text) = row?;
        match (value, text) {
            (Some(v), _) => {
                engine.insert(key, json!(v));
            }
            (None, Some(t)) => {
                engine.insert(key, json!(t));
            }
            _ => {}
        }
    }
    Ok(Some((domain, engine)))
}

// ---------------------------------------------------------------------------
// Helpers de teste
// ---------------------------------------------------------------------------

/// Contagens de tabelas (usado por testes e por inspeção manual).
#[derive(Debug, Clone, Default)]
pub struct DbCounts {
    pub service_runs: i64,
    pub service_metrics: i64,
    pub loop_cycles: i64,
    pub workspace_snapshots: i64,
    pub engine_metrics: i64,
}

/// Lê contagens do `state.sqlite` (somente leitura).
pub fn db_counts(path: &Path) -> Result<DbCounts, ServiceError> {
    let conn = open_read_only(path)?;
    let count = |table: &str| -> Result<i64, ServiceError> {
        Ok(conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
            row.get::<_, i64>(0)
        })?)
    };
    Ok(DbCounts {
        service_runs: count("service_runs")?,
        service_metrics: count("service_metrics")?,
        loop_cycles: count("loop_cycles")?,
        workspace_snapshots: count("workspace_snapshots")?,
        engine_metrics: count("engine_metrics")?,
    })
}

/// Mapa ordenado nome→contagem para relatórios de evidência.
pub fn table_counts_sorted(path: &Path) -> Result<BTreeMap<String, i64>, ServiceError> {
    let c = db_counts(path)?;
    let mut map = BTreeMap::new();
    map.insert("engine_metrics".into(), c.engine_metrics);
    map.insert("loop_cycles".into(), c.loop_cycles);
    map.insert("service_metrics".into(), c.service_metrics);
    map.insert("service_runs".into(), c.service_runs);
    map.insert("workspace_snapshots".into(), c.workspace_snapshots);
    Ok(map)
}

#[cfg(test)]
mod resume_tests {
    use super::*;

    fn insert_cycle_row(
        conn: &Connection,
        cycle: i64,
        psi: Option<f64>,
        sigma: Option<f64>,
        lambda_vibration: Option<f64>,
        blit_axe: Option<f64>,
        aleph_resonance: Option<f64>,
    ) {
        conn.execute(
            "INSERT INTO loop_cycles
             (run_id, cycle, ts, success, phi, psi, sigma, epsilon, omega, gamma, zeta,
              maat_balance, duration_s, digital_freedom, digital_resonance,
              modules_count, errors_count, modules_json, errors_json, os_json,
              standby, workspace_modules, workspace_history,
              lambda_vibration, blit_axe, aleph_resonance)
             VALUES ('r1', ?1, 0.0, 1, 0.42, ?2, ?3, 0.21, 0.72, 0.83, 0.19,
              0.66, 0.01, 0.5, 0.4242, 7, 0, '[]', '[]', '{}',
              0, 10, 3, ?4, ?5, ?6)",
            params![cycle, psi, sigma, lambda_vibration, blit_axe, aleph_resonance],
        )
        .expect("inserir ciclo");
    }

    fn insert_engine_metric(conn: &Connection, key: &str, value: f64) {
        conn.execute(
            "INSERT INTO engine_metrics (ts, run_id, cycle, engine, key, value, text_value)
             VALUES (0.0, 'r1', 7, 'integration_loop', ?1, ?2, NULL)",
            params![key, value],
        )
        .expect("inserir métrica de engine");
    }

    #[test]
    fn cursor_restores_cycle_count_and_last_triad() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let conn = init_db(&tmp.path().join(DB_FILE)).expect("abrir db");
        insert_cycle_row(&conn, 7, Some(0.61), Some(0.37), Some(0.4242), Some(77.0), Some(0.31));
        insert_engine_metric(&conn, "hnos_resonance", 123.5);
        insert_engine_metric(&conn, "plitogenic_contradiction", 0.12);

        let cursor = load_resume_cursor(&conn)
            .expect("cursor")
            .expect("deve haver cursor");

        assert_eq!(cursor.cycle_count, 7, "cycle_count deve recuperar o histórico");
        assert_eq!(cursor.last_cycle, 7);
        assert!(cursor.last_success);

        let triad = cursor.last_triad.expect("last_triad deve estar disponível");
        assert!((triad.phi - 0.42).abs() < 1e-12);
        assert!((triad.psi - 0.61).abs() < 1e-12);
        assert!((triad.sigma - 0.37).abs() < 1e-12);
        assert!((triad.lambda_vibration - 0.4242).abs() < 1e-12);
        assert!((triad.blit_axe - 77.0).abs() < 1e-12);
        assert!((triad.aleph_resonance - 0.31).abs() < 1e-12);
        assert!((triad.hnos_resonance - 123.5).abs() < 1e-12);
        assert!((triad.plitogenic_contradiction - 0.12).abs() < 1e-12);
        assert_eq!(triad.step_id, "cycle_7");
    }

    #[test]
    fn cursor_falls_back_for_legacy_rows_without_new_columns() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let conn = init_db(&tmp.path().join(DB_FILE)).expect("abrir db");
        // Linhas antigas não têm lambda_vibration/blit_axe/aleph_resonance;
        // a reconstrução deve usar digital_resonance e zeros neutros.
        insert_cycle_row(&conn, 3, Some(0.55), Some(0.44), None, None, None);

        let cursor = load_resume_cursor(&conn)
            .expect("cursor")
            .expect("deve haver cursor");
        let triad = cursor.last_triad.expect("last_triad deve estar disponível");
        assert!((triad.lambda_vibration - 0.4242).abs() < 1e-12);
        assert_eq!(triad.blit_axe, 0.0);
        assert_eq!(triad.aleph_resonance, 0.0);
    }

    #[test]
    fn cursor_is_none_without_triad_axes() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let conn = init_db(&tmp.path().join(DB_FILE)).expect("abrir db");
        // Só phi/cycle: não há triad suficiente para restaurar com honestidade.
        insert_cycle_row(&conn, 1, None, None, Some(0.5), None, None);

        let cursor = load_resume_cursor(&conn)
            .expect("cursor")
            .expect("deve haver cursor");
        assert_eq!(cursor.cycle_count, 1);
        assert!(cursor.last_triad.is_none(), "não deve inventar triad");
    }

    #[test]
    fn cursor_is_none_without_cycles() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let conn = init_db(&tmp.path().join(DB_FILE)).expect("abrir db");
        assert!(load_resume_cursor(&conn).expect("cursor").is_none());
    }
}
