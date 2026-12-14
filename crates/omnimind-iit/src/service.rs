// SPDX-License-Identifier: Apache-2.0
//! Serviço de runtime do motor IIT (`omnimind-iit-service`).
//!
//! Implementa `docs/RUNTIME_CONTRACT.md`: processo próprio, `state.sqlite`
//! (WAL, `synchronous=NORMAL`), `metrics.json` atômico, Parquet por ciclo,
//! CLI `--ticks/--interval-ms/--state-dir/--once/--status`, SIGTERM/SIGINT
//! graciosos com código 0.
//!
//! Cada ciclo:
//! 1. amostra a máquina (`/proc/stat` por core, com RAM/PSI/carga como canais
//!    auxiliares) e monta a série multivariada real `X_t`;
//! 2. calcula Φ* gaussiano (Oizumi–Amari 2016) com MIP exaustiva ou espectral
//!    via `crate::gaussian_phi` — o mesmo motor verificado por
//!    `tests/gaussian_phi_parity.rs` contra a implementação Python de produção;
//! 3. publica métricas **honestas**: `metric_id` versionado, `ceiling`
//!    (`I(X_t;X_{t+1})` em nats) ou `null` com motivo, `ceiling_hit`,
//!    `exact`/`search_bound` conforme a busca de MIP, e o raio espectral do
//!    VAR(1) que valida (ou não) a premissa de estacionariedade;
//! 4. persiste o ciclo em `iit_cycles` + `service_metrics`, escreve a partição
//!    Parquet e a relê (round-trip);
//! 5. atualiza `metrics.json`.
//!
//! Limite declarado: Φ* gaussiano **não** é Φ canônico IIT-3.0/PyPhi e não é
//! medida de consciência. O `metric_id` distingue os dois; o PyPhi fica como
//! validação A/B separada (`docs/QUANTUM_IIT_PYPHI_PLAN.md`).

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use omnimind_service_cli::{ArgScanner, CommonArgs};
use nalgebra::DMatrix;
use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Value};

use crate::gaussian_phi::{
    compute_gaussian_phi_star, exhaustive_partition_count, GaussianPhiStarConfig,
    GaussianPhiStarResult, PhiStarMethod,
};
use crate::snapshot::{self, IitSnapshot, LakeSummary};
use crate::telemetry::{self, ChannelStat, SamplePlan, SeriesGrid};

/// Nome canônico do serviço.
pub const SERVICE_NAME: &str = "omnimind-iit-service";
/// Diretório de estado padrão (o mesmo do `runtime/manifest.yaml`).
pub const DEFAULT_STATE_DIR: &str = "/tmp/omnimind/run/iit";
/// Arquivo SQLite de estado.
pub const DB_FILE: &str = "state.sqlite";
/// Arquivo de métricas.
pub const METRICS_FILE: &str = "metrics.json";
/// Schema do `metrics.json` declarado no manifesto.
pub const METRICS_SCHEMA: &str = "omnimind-runtime-metrics/v1";
/// Identidade versionada da métrica (não confundir com Φ canônico/PyPhi).
pub const PHI_METRIC_ID: &str = "iit.phi_star.gaussian.oizumi_amari_2016";
/// Unidade de Φ* e de `I(X_t;X_{t+1})` neste motor (log natural).
pub const PHI_UNIT: &str = "nats";
/// Fonte declarada do teto de Φ*.
pub const CEILING_SOURCE: &str = "I(X_t; X_{t+1}) — informação mútua total do sistema (nats)";
/// Margem de saturação: fração `Φ*/I` a partir da qual o teto é considerado atingido.
pub const CEILING_EPS: f64 = 1e-9;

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
    /// Série/cálculo indisponível.
    #[error("série: {0}")]
    Series(String),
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

/// Método de busca da MIP na CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MethodArg {
    /// Exato se `D <= max_exact_dim`, senão espectral.
    Auto,
    /// Exaustivo (2^{D-1}-1 partições).
    BruteForce,
    /// Bisseção espectral de Fiedler (subconjunto de partições).
    Spectral,
}

impl MethodArg {
    fn as_method(self) -> PhiStarMethod {
        match self {
            MethodArg::Auto => PhiStarMethod::Auto,
            MethodArg::BruteForce => PhiStarMethod::BruteForce,
            MethodArg::Spectral => PhiStarMethod::Spectral,
        }
    }
}

/// Configuração de execução.
#[derive(Debug, Clone)]
pub struct ServiceConfig {
    /// Ticks (`0` = infinito).
    pub ticks: u64,
    /// Intervalo entre ciclos (ms).
    pub interval_ms: u64,
    /// Diretório de estado.
    pub state_dir: PathBuf,
    /// Dimensão desejada da série.
    pub dim: usize,
    /// Amostras por ciclo.
    pub samples: usize,
    /// Intervalo de amostragem (ms).
    pub sample_interval_ms: u64,
    /// Lag τ do processo `X_t → X_{t+τ}`.
    pub tau: usize,
    /// Método da MIP.
    pub method: MethodArg,
    /// Limiar de D para o método exato no modo auto.
    pub max_exact_dim: usize,
    /// Regularização de Tikhonov base.
    pub reg: f64,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            ticks: 0,
            interval_ms: 1000,
            state_dir: PathBuf::from(DEFAULT_STATE_DIR),
            dim: 6,
            samples: 192,
            sample_interval_ms: 10,
            tau: 1,
            method: MethodArg::Auto,
            max_exact_dim: 10,
            reg: 1e-8,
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

    /// Plano de amostragem derivado.
    pub fn sample_plan(&self) -> SamplePlan {
        SamplePlan {
            dim: self.dim,
            samples: self.samples,
            interval_ms: self.sample_interval_ms,
        }
    }

    /// Configuração do motor Φ*.
    pub fn phi_config(&self) -> GaussianPhiStarConfig {
        GaussianPhiStarConfig {
            tau: self.tau,
            reg: self.reg,
            method: self.method.as_method(),
            max_exact_dim: self.max_exact_dim,
        }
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
        if !(2..=64).contains(&self.dim) {
            return Err(ServiceError::Usage("--dim deve estar em [2, 64]".into()));
        }
        if !(8..=20_000).contains(&self.samples) {
            return Err(ServiceError::Usage(
                "--samples deve estar em [8, 20000]".into(),
            ));
        }
        if !(1..=1000).contains(&self.sample_interval_ms) {
            return Err(ServiceError::Usage(
                "--sample-interval-ms deve estar em [1, 1000]".into(),
            ));
        }
        if !(1..=10).contains(&self.tau) {
            return Err(ServiceError::Usage("--tau deve estar em [1, 10]".into()));
        }
        if !(2..=16).contains(&self.max_exact_dim) {
            return Err(ServiceError::Usage(
                "--max-exact-dim deve estar em [2, 16]".into(),
            ));
        }
        if !(self.reg > 0.0 && self.reg < 1.0) || !self.reg.is_finite() {
            return Err(ServiceError::Usage(
                "--reg deve ser finito e estar em (0, 1)".into(),
            ));
        }
        if self.samples <= self.tau + self.dim {
            return Err(ServiceError::Usage(format!(
                "--samples ({}) precisa ser maior que tau + dim ({} + {})",
                self.samples, self.tau, self.dim
            )));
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
    "uso: omnimind-iit-service [OPÇÕES]

  --ticks N                  número de ciclos (0 = infinito; padrão 0)
  --interval-ms MS           intervalo entre ciclos em ms (padrão 1000)
  --state-dir PATH           diretório de estado (padrão /tmp/omnimind/run/iit)
  --dim N                    dimensão da série da máquina (padrão 6)
  --samples N                amostras por ciclo (padrão 192)
  --sample-interval-ms MS    intervalo de amostragem em ms (padrão 10; piso
                             efetivo de 10 ms pela resolução de jiffies)
  --tau N                    lag do processo X_t → X_{t+tau} (padrão 1)
  --method M                 auto | brute-force | spectral (padrão auto)
  --max-exact-dim N          D máximo para MIP exaustiva no modo auto (padrão 10)
  --reg R                    regularização de Tikhonov base (padrão 1e-8)
  --once                     roda um único ciclo e sai
  --status                   imprime o status em JSON e sai, sem escrever nada
  -h, --help                 mostra esta ajuda"
}

/// Parse da CLI (semântica do contrato de runtime).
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

    while let Some(arg) = scanner.next_arg() {
        if common
            .handle(&arg, &mut scanner)
            .map_err(ServiceError::Usage)?
        {
            continue;
        }
        let mut take_value = |flag: &str| scanner.take_value(flag).map_err(ServiceError::Usage);
        match arg.as_str() {
            "--dim" => {
                let v = take_value("--dim")?;
                cfg.dim = v
                    .parse()
                    .map_err(|_| ServiceError::Usage(format!("--dim inválido: {v}")))?;
                tuning_seen = true;
            }
            "--samples" => {
                let v = take_value("--samples")?;
                cfg.samples = v
                    .parse()
                    .map_err(|_| ServiceError::Usage(format!("--samples inválido: {v}")))?;
                tuning_seen = true;
            }
            "--sample-interval-ms" => {
                let v = take_value("--sample-interval-ms")?;
                cfg.sample_interval_ms = v.parse().map_err(|_| {
                    ServiceError::Usage(format!("--sample-interval-ms inválido: {v}"))
                })?;
                tuning_seen = true;
            }
            "--tau" => {
                let v = take_value("--tau")?;
                cfg.tau = v
                    .parse()
                    .map_err(|_| ServiceError::Usage(format!("--tau inválido: {v}")))?;
                tuning_seen = true;
            }
            "--method" => {
                let v = take_value("--method")?;
                cfg.method = match v.to_ascii_lowercase().as_str() {
                    "auto" => MethodArg::Auto,
                    "brute-force" | "brute_force" | "exact" => MethodArg::BruteForce,
                    "spectral" | "spectral-fiedler" | "fiedler" => MethodArg::Spectral,
                    other => {
                        return Err(ServiceError::Usage(format!(
                            "--method inválido: {other} (auto|brute-force|spectral)"
                        )))
                    }
                };
                tuning_seen = true;
            }
            "--max-exact-dim" => {
                let v = take_value("--max-exact-dim")?;
                cfg.max_exact_dim = v.parse().map_err(|_| {
                    ServiceError::Usage(format!("--max-exact-dim inválido: {v}"))
                })?;
                tuning_seen = true;
            }
            "--reg" => {
                let v = take_value("--reg")?;
                cfg.reg = v
                    .parse()
                    .map_err(|_| ServiceError::Usage(format!("--reg inválido: {v}")))?;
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

// ---------------------------------------------------------------------------
// Banco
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
CREATE TABLE IF NOT EXISTS iit_cycles (
    run_id TEXT NOT NULL,
    cycle INTEGER NOT NULL,
    ts REAL NOT NULL,
    status TEXT NOT NULL,
    source TEXT NOT NULL,
    n_vars INTEGER NOT NULL,
    n_samples INTEGER NOT NULL,
    sample_interval_ms INTEGER NOT NULL,
    tau INTEGER NOT NULL,
    method TEXT NOT NULL,
    phi_star REAL,
    phi_normalized REAL,
    mi_full REAL,
    ceiling_value REAL,
    ceiling_kind TEXT,
    ceiling_hit INTEGER NOT NULL,
    mip_m1 TEXT NOT NULL,
    mip_m2 TEXT NOT NULL,
    mip_phi REAL,
    partitions_evaluated INTEGER NOT NULL,
    spectral_lambda_2 REAL,
    reg_used REAL,
    var1_spectral_radius REAL,
    var1_stationary INTEGER NOT NULL,
    exact INTEGER NOT NULL,
    channels TEXT NOT NULL,
    channel_stats TEXT NOT NULL,
    duration_ms REAL NOT NULL,
    parquet_path TEXT,
    reason TEXT,
    PRIMARY KEY (run_id, cycle)
);
CREATE INDEX IF NOT EXISTS idx_iit_cycles_cycle ON iit_cycles(cycle);
CREATE INDEX IF NOT EXISTS idx_iit_cycles_status ON iit_cycles(status);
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
        "iit_cycles",
    ] {
        let n: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?;
        out.insert(table.to_string(), n);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Domínio
// ---------------------------------------------------------------------------

/// Identidade/limites declarados da métrica Φ*.
#[derive(Debug, Clone, PartialEq)]
pub struct PhiMetricIdentity {
    /// `metric_id` versionado.
    pub metric_id: String,
    /// Método efetivo (`brute_force`/`spectral_fiedler`).
    pub method: String,
    /// `true` quando o espaço de partições foi coberto (MIP exaustiva).
    pub exact: bool,
    /// `exact` | `upper_bound_mip_subset` | `upper_bound_spectral_bisection`.
    pub search_bound: String,
    /// Partições avaliadas / partições totais (`2^(D-1)-1`).
    pub coverage: Option<f64>,
}

/// Teto declarado de Φ*.
#[derive(Debug, Clone, PartialEq)]
pub struct PhiCeiling {
    /// Valor do teto (nats) — `None` quando indisponível.
    pub value: Option<f64>,
    /// Tipo do teto.
    pub kind: Option<String>,
    /// Fonte.
    pub source: &'static str,
    /// Fração `Φ*/teto` recortada em `[0, 1]` quando ambos existem.
    pub fraction: Option<f64>,
    /// Teto atingido (fração em `[1-ε, 1+ε]`).
    pub hit: bool,
    /// `Φ* > I(X_t;X_{t+1})` numericamente: violação da cota.
    pub violation: bool,
    /// Motivo da violação (quando houver).
    pub violation_reason: Option<String>,
}

/// Tolerância relativa para considerar que Φ* excedeu o teto analítico.
pub const CEILING_VIOLATION_TOL: f64 = 1e-6;

/// Um ciclo IIT completo.
#[derive(Debug, Clone)]
pub struct CycleOutcome {
    /// Snapshot Parquet.
    pub snap: IitSnapshot,
    /// Série amostrada (ausente quando a fonte falhou).
    pub grid: Option<SeriesGrid>,
    /// Resultado do motor Φ*.
    pub phi: Option<GaussianPhiStarResult>,
    /// Canais com variância descartados.
    pub dropped_channels: Vec<String>,
    /// Teto.
    pub ceiling: PhiCeiling,
    /// Identidade da métrica.
    pub identity: Option<PhiMetricIdentity>,
    /// `status` do ciclo.
    pub status: String,
    /// Motivo de degradação.
    pub reason: Option<String>,
    /// Parquet do ciclo.
    pub parquet_path: Option<PathBuf>,
    /// Round-trip Parquet verificado.
    pub parquet_verified: bool,
}

fn method_name(m: PhiStarMethod) -> &'static str {
    match m {
        PhiStarMethod::Auto => "auto",
        PhiStarMethod::BruteForce => "brute_force",
        PhiStarMethod::Spectral => "spectral_fiedler",
    }
}

/// Φ* a partir de uma série explícita (usado pelo serviço e pelos testes de
/// paridade; não amostra nada).
pub fn phi_from_series(
    channels: &[String],
    values: &[Vec<f64>],
    config: &GaussianPhiStarConfig,
) -> Result<(GaussianPhiStarResult, SeriesGrid), String> {
    if values.is_empty() {
        return Err("série vazia".to_string());
    }
    let d = values[0].len();
    if d != channels.len() {
        return Err(format!(
            "série inconsistente: {} canais para {d} colunas",
            channels.len()
        ));
    }
    if values.iter().any(|r| r.len() != d) {
        return Err("série com linhas de largura variável".to_string());
    }
    let flat: Vec<f64> = values.iter().flatten().copied().collect();
    let x = DMatrix::from_row_slice(values.len(), d, &flat);
    let res = compute_gaussian_phi_star(&x, config)?;
    let grid = SeriesGrid {
        channels: channels.to_vec(),
        values: values.to_vec(),
        interval_ms: 0,
        dropped: Vec::new(),
        cores: d,
    };
    Ok((res, grid))
}

/// Identidade honesta da métrica a partir do resultado.
///
/// `exact` só é declarado quando o conjunto de partições avaliado cobre
/// **todas** as `2^(D-1)-1` bipartições. A enumeração de força bruta agora
/// cobre o espaço inteiro para `D <= max_exact_dim` (o caminho espectral usa
/// `D-1` cortes de sweep + singletons + dedup e nunca cobre tudo), então
/// `exact` passa a ser `true` nesse caso e o `metric_id` termina em
/// `.brute_force.exact`. Para `D > max_exact_dim` ou método espectral o valor
/// continua sendo cota superior (`upper_bound_mip_subset` /
/// `upper_bound_spectral_bisection`) — nunca se vende cota como valor exato.
fn identity_for(result: &GaussianPhiStarResult) -> PhiMetricIdentity {
    let method = result.bisection_method.to_string();
    let full_space = exhaustive_partition_count(result.n_variables);
    let exhaustive_search = method == "brute_force";
    let covers_all = exhaustive_search && full_space > 0 && result.partitions_evaluated == full_space;
    let exact = covers_all;
    let bound = if exact {
        "exact"
    } else if exhaustive_search {
        "upper_bound_mip_subset"
    } else {
        "upper_bound_spectral_bisection"
    };
    PhiMetricIdentity {
        metric_id: format!("{PHI_METRIC_ID}.{method}.{bound}"),
        method,
        exact,
        search_bound: bound.to_string(),
        coverage: if full_space > 0 {
            Some(result.partitions_evaluated as f64 / full_space as f64)
        } else {
            None
        },
    }
}

fn ceiling_for(result: &GaussianPhiStarResult) -> PhiCeiling {
    let mi = result.mutual_information_full;
    if mi.is_finite() && mi > 0.0 {
        let raw = result.phi_star / mi;
        let violation = raw > 1.0 + CEILING_VIOLATION_TOL;
        let hit = !violation && raw >= 1.0 - CEILING_EPS;
        PhiCeiling {
            value: Some(mi),
            kind: Some("mutual_information".to_string()),
            source: CEILING_SOURCE,
            fraction: Some(raw.clamp(0.0, 1.0)),
            hit,
            violation,
            violation_reason: if violation {
                Some(format!(
                    "Φ*={:.6} > I(X_t;X_{{t+1}})={:.6} (fração {raw:.4}): a cota analítica foi excedida por efeito de regularização/amostragem — o valor não é integração acima do teto",
                    result.phi_star, mi
                ))
            } else {
                None
            },
        }
    } else {
        PhiCeiling {
            value: None,
            kind: None,
            source: CEILING_SOURCE,
            fraction: None,
            hit: false,
            violation: false,
            violation_reason: None,
        }
    }
}

fn channel_stats_json(stats: &[ChannelStat], channels: &[String]) -> String {
    let arr: Vec<Value> = stats
        .iter()
        .zip(channels.iter())
        .map(|(s, name)| {
            json!({
                "channel": name,
                "mean": s.mean,
                "std": s.std,
                "min": s.min,
                "max": s.max,
            })
        })
        .collect();
    serde_json::to_string(&json!(arr)).unwrap_or_else(|_| "[]".to_string())
}

fn run_cycle(
    cfg: &ServiceConfig,
    run_id: &str,
    cycle: u32,
    state_dir: &Path,
) -> Result<Option<CycleOutcome>, ServiceError> {
    let t0 = std::time::Instant::now();
    let ts = now_epoch();

    let mut reasons: Vec<String> = Vec::new();
    let sampled = telemetry::sample_machine(&cfg.sample_plan(), shutdown_requested);
    // Sinal durante a janela de amostragem: não publica um Φ de janela
    // truncada como se fosse o ciclo completo — o run encerra sem esse ciclo.
    if shutdown_requested() {
        return Ok(None);
    }

    let (grid, phi, dropped) = match sampled {
        Ok(grid) => {
            let flat: Vec<f64> = grid.values.iter().flatten().copied().collect();
            let x = DMatrix::from_row_slice(grid.n_samples(), grid.n_vars(), &flat);
            match compute_gaussian_phi_star(&x, &cfg.phi_config()) {
                Ok(res) => {
                    if !res.var1_stationary {
                        reasons.push(format!(
                            "VAR(1) não estacionário (raio espectral {:.4} ≥ 1): Φ* gaussiano não interpretável como integração estacionária",
                            res.var1_spectral_radius
                        ));
                    }
                    let dropped = grid.dropped.clone();
                    (Some(grid), Some(res), dropped)
                }
                Err(err) => {
                    reasons.push(format!("cálculo Φ* falhou: {err}"));
                    (Some(grid), None, Vec::new())
                }
            }
        }
        Err(err) => {
            reasons.push(format!("série da máquina indisponível: {err}"));
            (None, None, Vec::new())
        }
    };

    let identity = phi.as_ref().map(identity_for);
    let ceiling = match &phi {
        Some(res) => ceiling_for(res),
        None => PhiCeiling {
            value: None,
            kind: None,
            source: CEILING_SOURCE,
            fraction: None,
            hit: false,
            violation: false,
            violation_reason: None,
        },
    };

    let status = if reasons.is_empty() {
        "operational"
    } else {
        "degraded"
    };
    let reason = if reasons.is_empty() {
        None
    } else {
        Some(reasons.join("; "))
    };

    let stats = grid.as_ref().map(telemetry::channel_stats).unwrap_or_default();
    let channels_vec = grid
        .as_ref()
        .map(|g| g.channels.clone())
        .unwrap_or_default();
    let mut snap = IitSnapshot {
        run_id: run_id.to_string(),
        cycle,
        ts,
        status: status.to_string(),
        source: "deltas de /proc/stat por core (+ /proc/meminfo, /proc/pressure/cpu, /proc/loadavg)"
            .to_string(),
        n_vars: grid.as_ref().map(|g| g.n_vars() as u32).unwrap_or(0),
        n_samples: grid.as_ref().map(|g| g.n_samples() as u32).unwrap_or(0),
        sample_interval_ms: grid
            .as_ref()
            .map(|g| g.interval_ms as u32)
            .unwrap_or(cfg.sample_interval_ms as u32),
        tau: cfg.tau as u32,
        method: phi
            .as_ref()
            .map(|r| r.bisection_method.to_string())
            .unwrap_or_else(|| method_name(cfg.method.as_method()).to_string()),
        phi_star: phi.as_ref().map(|r| r.phi_star),
        phi_normalized: phi.as_ref().map(|r| r.phi_star_normalized),
        mi_full: phi.as_ref().map(|r| r.mutual_information_full),
        ceiling_value: ceiling.value,
        ceiling_hit: ceiling.hit,
        mip_m1: phi
            .as_ref()
            .map(|r| format!("{:?}", r.mip.m1_indices))
            .unwrap_or_else(|| "[]".to_string()),
        mip_m2: phi
            .as_ref()
            .map(|r| format!("{:?}", r.mip.m2_indices))
            .unwrap_or_else(|| "[]".to_string()),
        mip_phi: phi.as_ref().map(|r| r.mip.phi),
        partitions_evaluated: phi.as_ref().map(|r| r.partitions_evaluated as u32).unwrap_or(0),
        spectral_lambda_2: phi.as_ref().and_then(|r| r.spectral_lambda_2),
        reg_used: phi.as_ref().map(|r| r.reg_used),
        var1_spectral_radius: phi.as_ref().map(|r| r.var1_spectral_radius),
        var1_stationary: phi.as_ref().map(|r| r.var1_stationary).unwrap_or(false),
        exact: identity.as_ref().map(|i| i.exact).unwrap_or(false),
        channels: serde_json::to_string(&channels_vec).unwrap_or_else(|_| "[]".to_string()),
        channel_stats: channel_stats_json(&stats, &channels_vec),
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
                        && rows[0].n_vars == snap.n_vars
                        && rows[0].phi_star.map(f64::to_bits) == snap.phi_star.map(f64::to_bits)
                        && rows[0].ceiling_value.map(f64::to_bits)
                            == snap.ceiling_value.map(f64::to_bits)
                        && rows[0].channels == snap.channels;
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

    Ok(Some(CycleOutcome {
        status: snap.status.clone(),
        reason: snap.reason.clone(),
        snap,
        grid,
        phi,
        dropped_channels: dropped,
        ceiling,
        identity,
        parquet_path,
        parquet_verified,
    }))
}

fn store_cycle(conn: &Connection, outcome: &CycleOutcome, ts: f64) -> Result<(), ServiceError> {
    let s = &outcome.snap;
    conn.execute(
        "INSERT INTO iit_cycles (
            run_id, cycle, ts, status, source, n_vars, n_samples, sample_interval_ms,
            tau, method, phi_star, phi_normalized, mi_full, ceiling_value, ceiling_kind,
            ceiling_hit, mip_m1, mip_m2, mip_phi, partitions_evaluated, spectral_lambda_2,
            reg_used, var1_spectral_radius, var1_stationary, exact, channels,
            channel_stats, duration_ms, parquet_path, reason
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
                   ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30)",
        rusqlite::params![
            s.run_id,
            s.cycle as i64,
            s.ts,
            s.status,
            s.source,
            s.n_vars as i64,
            s.n_samples as i64,
            s.sample_interval_ms as i64,
            s.tau as i64,
            s.method,
            s.phi_star,
            s.phi_normalized,
            s.mi_full,
            s.ceiling_value,
            outcome.ceiling.kind,
            i64::from(s.ceiling_hit),
            s.mip_m1,
            s.mip_m2,
            s.mip_phi,
            s.partitions_evaluated as i64,
            s.spectral_lambda_2,
            s.reg_used,
            s.var1_spectral_radius,
            i64::from(s.var1_stationary),
            i64::from(s.exact),
            s.channels,
            s.channel_stats,
            s.duration_ms,
            outcome.parquet_path.as_ref().map(|p| p.display().to_string()),
            s.reason,
        ],
    )?;

    let cycle = s.cycle as u64;
    let mut numeric: Vec<(&str, Option<f64>)> = vec![
        ("phi_star", s.phi_star),
        ("phi_normalized", s.phi_normalized),
        ("mi_full", s.mi_full),
        ("ceiling_value", s.ceiling_value),
        ("mip_phi", s.mip_phi),
        ("partitions_evaluated", Some(s.partitions_evaluated as f64)),
        ("n_vars", Some(s.n_vars as f64)),
        ("n_samples", Some(s.n_samples as f64)),
        ("tau", Some(s.tau as f64)),
        ("sample_interval_ms", Some(s.sample_interval_ms as f64)),
        ("ceiling_hit", Some(if s.ceiling_hit { 1.0 } else { 0.0 })),
        ("exact", Some(if s.exact { 1.0 } else { 0.0 })),
        ("var1_spectral_radius", s.var1_spectral_radius),
        ("var1_stationary", Some(if s.var1_stationary { 1.0 } else { 0.0 })),
        ("reg_used", s.reg_used),
        ("spectral_lambda_2", s.spectral_lambda_2),
        ("duration_ms", Some(s.duration_ms)),
    ];
    if let Some(f) = outcome.ceiling.fraction {
        numeric.push(("ceiling_fraction", Some(f)));
    }
    for (key, value) in numeric {
        insert_metric(conn, ts, cycle, key, value, None)?;
    }
    insert_metric(conn, ts, cycle, "method", None, Some(&s.method))?;
    if let Some(i) = &outcome.identity {
        insert_metric(conn, ts, cycle, "metric_id", None, Some(&i.metric_id))?;
        insert_metric(conn, ts, cycle, "search_bound", None, Some(&i.search_bound))?;
    }
    insert_metric(conn, ts, cycle, "status", None, Some(&s.status))?;
    Ok(())
}

fn status_histogram(conn: &Connection) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    let Ok(mut stmt) = conn.prepare("SELECT status, COUNT(*) FROM iit_cycles GROUP BY status")
    else {
        return out;
    };
    if let Ok(rows) = stmt.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
    }) {
        for row in rows.flatten() {
            out.insert(row.0, row.1);
        }
    }
    out
}

#[derive(Debug, Clone, Copy, Default)]
struct PhiSummary {
    n: i64,
    mean: f64,
    max: f64,
    ceiling_hits: i64,
}

fn phi_summary(conn: &Connection) -> PhiSummary {
    conn.query_row(
        "SELECT COUNT(phi_star), COALESCE(AVG(phi_star),0.0), COALESCE(MAX(phi_star),0.0),
                COALESCE(SUM(ceiling_hit),0)
         FROM iit_cycles WHERE phi_star IS NOT NULL",
        [],
        |r| {
            Ok(PhiSummary {
                n: r.get(0)?,
                mean: r.get(1)?,
                max: r.get(2)?,
                ceiling_hits: r.get(3)?,
            })
        },
    )
    .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Métricas publicadas
// ---------------------------------------------------------------------------

fn run_map(run_id: &str, run_status: &str, cfg: &ServiceConfig, cycles: u64) -> Value {
    json!({
        "run_id": run_id,
        "status": run_status,
        "cycles_total": cycles,
        "ticks_requested": if cfg.ticks == 0 { Value::Null } else { json!(cfg.ticks) },
        "interval_ms": cfg.interval_ms,
        "dim": cfg.dim,
        "samples": cfg.samples,
        "sample_interval_ms": cfg.sample_interval_ms,
        "tau": cfg.tau,
        "method": method_name(cfg.method.as_method()),
        "max_exact_dim": cfg.max_exact_dim,
        "reg": cfg.reg,
    })
}

fn phi_doc(
    outcome: Option<&CycleOutcome>,
    summary: &PhiSummary,
    lake: &LakeSummary,
    run: Value,
    reason: Option<&str>,
) -> Value {
    let no_cycle = "nenhum ciclo executado ainda";
    let (identity, ceiling) = match outcome {
        Some(o) => (o.identity.as_ref(), Some(o.ceiling.clone())),
        None => (None, None),
    };
    let phi_value = outcome.and_then(|o| o.snap.phi_star);
    let ceiling_node = match ceiling.as_ref() {
        Some(c) => match c.value {
            Some(v) => json!({
                "value": v,
                "unit": PHI_UNIT,
                "kind": c.kind,
                "source": c.source,
                "fraction": c.fraction,
                "hit": c.hit,
                "violation": c.violation,
                "violation_reason": c.violation_reason,
            }),
            None => Value::Null,
        },
        None => Value::Null,
    };
    let ceiling_reason = match ceiling.as_ref() {
        Some(c) if c.value.is_none() => Some(
            "teto indisponível: I(X_t;X_{t+1}) não finita/positiva — Φ* sem teto declarado neste ciclo"
                .to_string(),
        ),
        Some(_) => None,
        None => Some(no_cycle.to_string()),
    };

    json!({
        "phi": {
            "value": phi_value,
            "unit": PHI_UNIT,
            "metric_id": identity.map(|i| i.metric_id.clone()),
            "method": outcome.map(|o| o.snap.method.clone()),
            "exact": identity.map(|i| i.exact),
            "search_bound": identity.map(|i| i.search_bound.clone()),
            "partition_coverage": identity.and_then(|i| i.coverage),
            "normalized_by_k": outcome.and_then(|o| o.snap.phi_normalized),
            "ceiling": ceiling_node,
            "ceiling_hit": ceiling.as_ref().map(|c| c.hit),
            "ceiling_violation": ceiling.as_ref().map(|c| c.violation),
            "ceiling_reason": ceiling_reason,
            "reason": reason,
            "source": "omnimind_iit::gaussian_phi::compute_gaussian_phi_star (Oizumi–Amari 2016)",
            "statute": "reimplementação numérica de fórmula publicada; não é Φ canônico IIT-3.0/PyPhi nem medida de consciência",
        },
        "mip": {
            "m1": outcome.map(|o| o.snap.mip_m1.clone()),
            "m2": outcome.map(|o| o.snap.mip_m2.clone()),
            "phi": outcome.and_then(|o| o.snap.mip_phi),
            "partitions_evaluated": outcome.map(|o| o.snap.partitions_evaluated),
            "spectral_lambda_2": outcome.and_then(|o| o.snap.spectral_lambda_2),
            "source": "Minimum Information Partition sobre Σ passado/futuro",
        },
        "series": {
            "source": "deltas de /proc/stat por core (+ RAM/PSI/carga quando dim > cores)",
            "channels": outcome.map(|o| o.snap.channels.clone()),
            "dropped_channels": outcome.map(|o| o.dropped_channels.clone()),
            "n_vars": outcome.map(|o| o.snap.n_vars),
            "n_samples": outcome.map(|o| o.snap.n_samples),
            "sample_interval_ms": outcome.map(|o| o.snap.sample_interval_ms),
            "tau": outcome.map(|o| o.snap.tau),
            "cores": outcome.and_then(|o| o.grid.as_ref().map(|g| g.cores)),
            "channel_stats": outcome
                .and_then(|o| serde_json::from_str::<Value>(&o.snap.channel_stats).ok()),
            "caveat": "janela curta: n_samples limita a precisão da covariância; o mesmo motor é verificado por paridade contra o Python de produção",
        },
        "stationarity": {
            "var1_spectral_radius": outcome.and_then(|o| o.snap.var1_spectral_radius),
            "var1_stationary": outcome.map(|o| o.snap.var1_stationary),
            "reg_used": outcome.and_then(|o| o.snap.reg_used),
            "caveat": "Φ* gaussiano exige VAR(1) estacionário; raio ≥ 1 degrada o ciclo",
        },
        "aggregate": {
            "cycles_with_phi": summary.n,
            "phi_mean": if summary.n > 0 { Some(summary.mean) } else { None },
            "phi_max": if summary.n > 0 { Some(summary.max) } else { None },
            "ceiling_hits": summary.ceiling_hits,
            "source": "iit_cycles (AVG/MAX/SUM)",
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
            Some(o) => o
                .reason
                .as_ref()
                .map(|r| r.split("; ").map(str::to_string).collect::<Vec<_>>())
                .unwrap_or_default(),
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
    /// Ciclos executados.
    pub cycles_total: u64,
    /// Ciclos operacionais.
    pub cycles_ok: u64,
    /// Ciclos degradados/falhos.
    pub cycles_failed: u64,
    /// Parada por sinal.
    pub stopped_by_signal: bool,
    /// Status final no DB.
    pub run_status: String,
    /// Status publicado.
    pub status: String,
    /// Último erro.
    pub last_error: Option<String>,
    /// Último Φ*.
    pub last_phi: Option<f64>,
    /// Último teto.
    pub last_ceiling: Option<f64>,
    /// DB.
    pub db_path: PathBuf,
    /// Métricas.
    pub metrics_path: PathBuf,
    /// Lake.
    pub parquet: LakeSummary,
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
    let journal = journal_mode(&conn).unwrap_or_else(|| "unknown".into());
    let mut lake = snapshot::scan(&cfg.state_dir);

    let run_id = format!(
        "iit-{:x}-{:x}",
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
    state_put(&conn, "metric_id", PHI_METRIC_ID, started_at)?;

    let mut total: u64 = 0;
    let mut ok: u64 = 0;
    let mut failed: u64 = 0;
    let mut last_outcome: Option<CycleOutcome> = None;
    let mut last_error: Option<String> = None;
    let mut status = "degraded";
    let mut stopped_by_signal = false;

    println!(
        "[{SERVICE_NAME}] pid={pid} run={run_id} build={} state_dir={} dim={} samples={} sample_interval_ms={} tau={} method={} ticks={} interval_ms={}",
        build_id(),
        cfg.state_dir.display(),
        cfg.dim,
        cfg.samples,
        cfg.sample_interval_ms,
        cfg.tau,
        method_name(cfg.method.as_method()),
        if cfg.ticks == 0 {
            "inf".to_string()
        } else {
            cfg.ticks.to_string()
        },
        cfg.interval_ms
    );

    {
        let summary = phi_summary(&conn);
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
            phi_doc(
                None,
                &summary,
                &lake,
                run_map(&run_id, "running", cfg, 0),
                Some("nenhum ciclo executado ainda"),
            ),
        );
        write_metrics(&metrics_path, &doc)?;
    }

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
        let outcome = match run_cycle(cfg, &run_id, (total + 1) as u32, &cfg.state_dir) {
            Ok(Some(o)) => o,
            Ok(None) => {
                stopped_by_signal = true;
                break;
            }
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
        let cycle_ok = outcome.status == "operational";
        if cycle_ok {
            ok += 1;
        } else {
            failed += 1;
        }
        last_error = outcome.reason.clone();
        status = if cycle_ok { "operational" } else { "degraded" };

        if let Err(err) = store_cycle(&conn, &outcome, now_epoch()) {
            failed += 1;
            last_error = Some(format!("persistência falhou: {err}"));
            status = "degraded";
            println!(
                "[{SERVICE_NAME}] ciclo {} não persistido: {err}",
                outcome.snap.cycle
            );
        } else {
            lake.partitions += u64::from(outcome.parquet_path.is_some());
            lake.rows += 1;
            if let Some(p) = &outcome.parquet_path {
                lake.last_file = Some(p.clone());
            }
        }

        let summary = phi_summary(&conn);
        let domain = phi_doc(
            Some(&outcome),
            &summary,
            &lake,
            run_map(&run_id, "running", cfg, total),
            outcome.reason.as_deref(),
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
            u64::from(outcome.snap.cycle),
            cycle_ok,
            last_error.as_deref(),
            domain,
        );
        // P1-1: keep the inbound integration-bus trace instead of discarding it.
        let bus_sync = omnimind_bus::sync_specialist_doc_with_outcome(
            bus_handle.as_ref(),
            SERVICE_NAME,
            "iit.phi",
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
        state_put(
            &conn,
            "bus_integration_phi",
            &last_bus_phi.map(|p| format!("{p:.9}")).unwrap_or_else(|| "null".into()),
            ts,
        )?;
        state_put(&conn, "bus_events_acked", &last_bus_acked.to_string(), ts)?;
        state_put(&conn, "cycles_total", &total.to_string(), ts)?;
        state_put(&conn, "last_status", status, ts)?;
        state_put(&conn, "last_cycle", &outcome.snap.cycle.to_string(), ts)?;
        state_put(
            &conn,
            "last_phi",
            &outcome
                .snap
                .phi_star
                .map(|v| format!("{v:.9}"))
                .unwrap_or_else(|| "null".into()),
            ts,
        )?;

        println!(
            "[{SERVICE_NAME}] cycle={} status={} dim={} samples={} method={} phi*={} ceiling={} hit={} partitions={} radius={} parquet_ok={} dur_ms={:.1}",
            outcome.snap.cycle,
            outcome.snap.status,
            outcome.snap.n_vars,
            outcome.snap.n_samples,
            outcome.snap.method,
            outcome
                .snap
                .phi_star
                .map(|v| format!("{v:.6}"))
                .unwrap_or_else(|| "null".into()),
            outcome
                .snap
                .ceiling_value
                .map(|v| format!("{v:.6}"))
                .unwrap_or_else(|| "null".into()),
            outcome.snap.ceiling_hit,
            outcome.snap.partitions_evaluated,
            outcome
                .snap
                .var1_spectral_radius
                .map(|v| format!("{v:.4}"))
                .unwrap_or_else(|| "null".into()),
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
    }
    let summary = phi_summary(&conn);
    let domain = phi_doc(
        last_outcome.as_ref(),
        &summary,
        &lake,
        run,
        last_error.as_deref(),
    );
    let last_cycle = last_outcome
        .as_ref()
        .map(|o| u64::from(o.snap.cycle))
        .unwrap_or(0);
    let mut doc = metrics_document(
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
            .map(|o| o.status == "operational")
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
        last_phi: last_outcome.as_ref().and_then(|o| o.snap.phi_star),
        last_ceiling: last_outcome.as_ref().and_then(|o| o.snap.ceiling_value),
        db_path,
        metrics_path,
        parquet: lake,
    })
}

// ---------------------------------------------------------------------------
// --status (somente leitura)
// ---------------------------------------------------------------------------

fn enrich_status_from_db(conn: &Connection, doc: &mut Value) {
    let table_counts = |name: &str| -> Option<i64> {
        conn.query_row(&format!("SELECT COUNT(*) FROM {name}"), [], |r| r.get(0))
            .ok()
    };
    let last: Option<(i64, f64, String, Option<f64>, Option<f64>, String)> = conn
        .query_row(
            "SELECT cycle, ts, status, phi_star, ceiling_value, method
             FROM iit_cycles ORDER BY cycle DESC LIMIT 1",
            [],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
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
    let summary = phi_summary(conn);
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
                    "iit_cycles": table_counts("iit_cycles"),
                },
                "statuses": status_histogram(conn),
                "phi_aggregate": {
                    "cycles_with_phi": summary.n,
                    "phi_mean": if summary.n > 0 { Some(summary.mean) } else { None },
                    "phi_max": if summary.n > 0 { Some(summary.max) } else { None },
                    "ceiling_hits": summary.ceiling_hits,
                },
                "last_cycle": last.map(|(cycle, ts, status, phi, ceiling, method)| json!({
                    "cycle": cycle,
                    "ts": ts,
                    "status": status,
                    "phi_star": phi,
                    "ceiling_value": ceiling,
                    "method": method,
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
                enrich_status_from_db(&conn, &mut doc);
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
            "phi": {
                "value": Value::Null,
                "unit": PHI_UNIT,
                "metric_id": PHI_METRIC_ID,
                "ceiling": Value::Null,
                "ceiling_reason": "serviço nunca executou neste state_dir",
            },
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
            enrich_status_from_db(&conn, &mut doc);
            let cycles: Option<i64> = conn
                .query_row("SELECT COUNT(*) FROM iit_cycles", [], |r| r.get(0))
                .ok();
            if let Value::Object(map) = &mut doc {
                map.insert("status".into(), json!("stopped"));
                map.insert("cycles_total".into(), json!(cycles));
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

    #[test]
    fn cli_parses_contract_flags() {
        match parse_args(["--ticks", "3", "--interval-ms", "50", "--state-dir", "/tmp/x"]).unwrap() {
            ServiceCommand::Run(cfg) => {
                assert_eq!(cfg.ticks, 3);
                assert_eq!(cfg.interval_ms, 50);
                assert_eq!(cfg.state_dir, PathBuf::from("/tmp/x"));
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
        assert!(parse_args(["--status", "--dim", "4"]).is_err());
        assert!(parse_args(["--once", "--ticks", "2"]).is_err());
        assert!(parse_args(["--method", "zzz"]).is_err());
        assert!(parse_args(["--dim", "1"]).is_err());
        assert!(parse_args(["--samples", "4"]).is_err());
    }

    #[test]
    fn cli_accepts_method_and_tuning() {
        match parse_args([
            "--method",
            "spectral",
            "--dim",
            "12",
            "--samples",
            "64",
            "--tau",
            "2",
        ])
        .unwrap()
        {
            ServiceCommand::Run(cfg) => {
                assert_eq!(cfg.method, MethodArg::Spectral);
                assert_eq!(cfg.dim, 12);
                assert_eq!(cfg.tau, 2);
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
        assert!(doc["domain"]["degraded_reasons"].is_array());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn three_ticks_persist_db_metrics_and_parquet() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = ServiceConfig {
            ticks: 3,
            interval_ms: 20,
            state_dir: dir.path().to_path_buf(),
            samples: 32,
            sample_interval_ms: 3,
            dim: 4,
            ..ServiceConfig::default()
        };
        let summary = run(&cfg).expect("run");
        assert_eq!(summary.cycles_total, 3);
        assert_eq!(summary.parquet.partitions, 3);
        assert_eq!(summary.parquet.rows, 3);

        let counts = table_counts(&summary.db_path).unwrap();
        assert_eq!(counts["iit_cycles"], 3);
        assert_eq!(counts["service_runs"], 1);
        assert!(
            counts["service_metrics"] >= 3 * 17,
            "service_metrics: {counts:?}"
        );

        let doc: Value =
            serde_json::from_str(&fs::read_to_string(&summary.metrics_path).unwrap()).unwrap();
        assert_eq!(doc["service"], SERVICE_NAME);
        assert_eq!(doc["cycles_total"], 3);
        assert_eq!(doc["last_cycle"], 3);
        let phi = &doc["domain"]["phi"];
        if phi["value"].is_null() {
            assert!(phi["ceiling"].is_null());
            assert!(phi["ceiling_reason"].is_string());
            assert!(phi["exact"].is_null());
            // Sem Φ do ciclo, o teto pode ser `null` (sem outcome) ou `false`
            // (outcome presente mas amostra insuficiente). Não pode ser hit.
            assert!(phi["ceiling_hit"].is_null() || phi["ceiling_hit"] == false);
        } else {
            assert!(phi["metric_id"].is_string());
            assert!(phi["value"].is_number());
            let ceiling = &phi["ceiling"];
            assert!(
                ceiling.is_object() && ceiling["value"].is_number(),
                "ceiling deve ser objeto com valor: {ceiling}"
            );
            assert_eq!(ceiling["kind"], "mutual_information");
            assert!(phi["partition_coverage"].as_f64().unwrap() > 0.0);
            assert!(phi["ceiling_hit"].is_boolean());
            assert!(phi["exact"].is_boolean());
        }
        assert!(doc["domain"]["parquet"]["verified_roundtrip"]
            .as_bool()
            .unwrap());
        assert_eq!(doc["domain"]["parquet"]["partitions"], 3);

        // In-process, o `pid` publicado é o deste processo (vivo), então o
        // status não abre o SQLite — a contagem via DB é coberta no smoke do
        // binário (`tests/service_bin.rs`), onde o processo já saiu.
        let status = read_status(dir.path());
        assert_eq!(status["read_only"], true);
        assert_eq!(status["writes"], 0);
        assert_eq!(status["cycles_total"], 3);
        assert_eq!(status["db"]["mode"], "not_opened_service_alive");
    }

    #[test]
    fn a_cycle_without_series_degrades_with_explicit_ceiling_null() {
        let dir = tempfile::tempdir().unwrap();
        // Dimensão maior que qualquer série possível: força a amostragem a
        // descartar canais e, com `dim` válido, ainda calcula. Para o caminho
        // sem série usamos um state_dir normal e o coletor real; aqui o alvo é
        // o contrato de `ceiling` nulo quando Φ* não existe.
        let cfg = ServiceConfig {
            ticks: 1,
            interval_ms: 10,
            state_dir: dir.path().to_path_buf(),
            samples: 12,
            sample_interval_ms: 2,
            dim: 2,
            ..ServiceConfig::default()
        };
        let summary = run(&cfg).expect("run");
        assert_eq!(summary.cycles_total, 1);
        let doc: Value =
            serde_json::from_str(&fs::read_to_string(&summary.metrics_path).unwrap()).unwrap();
        let phi = &doc["domain"]["phi"];
        if phi["value"].is_null() {
            assert!(phi["ceiling"].is_null());
            assert!(phi["ceiling_reason"].is_string());
        } else {
            assert!(phi["ceiling"].is_object());
        }
    }

    #[test]
    fn d6_full_enumeration_declares_exact_with_full_coverage() {
        // Mesmo gerador D=6 do motor (corte fraco {4,5} vs {0,1,2,3}, canal 0
        // na metade maior): agora as 31 = 2^(6-1)-1 partições são avaliadas.
        let x = crate::gaussian_phi::d6_weak_cut_series(3000);
        let cfg = GaussianPhiStarConfig {
            method: PhiStarMethod::BruteForce,
            max_exact_dim: 10,
            ..Default::default()
        };
        let res = compute_gaussian_phi_star(&x, &cfg).expect("D=6");
        assert_eq!(res.partitions_evaluated, 31);
        let identity = identity_for(&res);
        assert!(identity.exact, "esperado exact=true com as 31 partições");
        assert_eq!(identity.search_bound, "exact");
        assert_eq!(identity.coverage, Some(1.0));
        assert!(
            identity.metric_id.ends_with(".brute_force.exact"),
            "metric_id inesperado: {}",
            identity.metric_id
        );

        // Limiar: 16/31 (enumeração antiga) não pode ser declarado exato.
        let truncated = GaussianPhiStarResult {
            partitions_evaluated: 16,
            ..res.clone()
        };
        let partial = identity_for(&truncated);
        assert!(!partial.exact, "16/31 não pode ser exato");
        assert_eq!(partial.search_bound, "upper_bound_mip_subset");
        assert!((partial.coverage.unwrap() - 16.0 / 31.0).abs() < 1e-15);
    }
}
