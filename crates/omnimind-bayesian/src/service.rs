// SPDX-License-Identifier: Apache-2.0
//! Serviço de runtime das estimativas bayesianas (`omnimind-bayesian-service`).
//!
//! Implementa `docs/RUNTIME_CONTRACT.md`: processo próprio, `state.sqlite`
//! (WAL, `synchronous=NORMAL`), `metrics.json` atômico, CLI
//! `--ticks/--interval-ms/--state-dir/--once/--status`, SIGTERM/SIGINT
//! graciosos com código 0.
//!
//! Cada ciclo **calcula as estimativas de verdade** (nada de stub):
//! 1. lê 8 canais da máquina (`/proc/stat`, `/proc/meminfo`, `/proc/loadavg`,
//!    `/proc/pressure/*`), grava cada amostra em `signal_rows` e carrega a
//!    janela real de `--window` linhas completas;
//! 2. padroniza as colunas **desta** máquina e ajusta `PcaProjector` (nalgebra
//!    SVD) com `k` componentes;
//! 3. monta o modelo linear-gaussiano `x ~ N(W r + b, I/tau_x)` a partir dos
//!    loadings e calcula `compute_exact_elbo` e `compute_laplace_evidence`;
//! 4. calcula Φ* gaussiano (`compute_gaussian_phi_star`) e Φ* de Oizumi
//!    (`compute_oizumi_phi_star`, VAR(1) + MIP);
//! 5. roda Granger `VAR(p)` (`compute_granger_var_p`), Transfer Entropy
//!    (`compute_transfer_entropy_gaussian`) e cross-prediction
//!    (`compute_cross_prediction_pair`) nos pares de canais;
//! 6. decide a ação com `bayesian_risk_decide` (risco base + aversão ×
//!    incerteza epistêmica) e normaliza a embedding latente
//!    (`normalize_embedding_and_variance`);
//! 7. persiste em `bayesian_cycles` + `signal_rows` + `service_metrics`,
//!    escreve uma partição Parquet do ciclo e a relê (round-trip);
//! 8. publica `metrics.json`.
//!
//! Canal ausente vira `null` + motivo; janela curta vira `degraded` com
//! motivo explícito, nunca valor inventado.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::{
    bayesian_risk_decide, compute_cross_prediction_pair, compute_exact_elbo,
    compute_gaussian_phi_star, compute_granger_var_p, compute_laplace_evidence,
    compute_oizumi_phi_star, compute_transfer_entropy_gaussian,
    normalize_embedding_and_variance, PcaProjector,
};
use omnimind_service_cli::{ArgScanner, CommonArgs};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Value};

use crate::snapshot::{self, CycleSnapshot, LakeSummary};
use crate::telemetry::{self, CpuMeter, Telemetry, CHANNEL_COUNT, CHANNELS};

/// Nome canônico do serviço.
pub const SERVICE_NAME: &str = "omnimind-bayesian-service";
/// Diretório de estado padrão (o mesmo do `runtime/manifest.yaml`).
pub const DEFAULT_STATE_DIR: &str = "/tmp/omnimind/run/bayesian";
/// Arquivo SQLite de estado.
pub const DB_FILE: &str = "state.sqlite";
/// Arquivo de métricas.
pub const METRICS_FILE: &str = "metrics.json";
/// Schema do `metrics.json` declarado no manifesto.
pub const METRICS_SCHEMA: &str = "omnimind-runtime-metrics/v1";
/// Mínimo de linhas completas para o ciclo ser `operational`.
pub const MIN_WINDOW_ROWS: usize = 12;
/// Janela padrão de amostras.
pub const DEFAULT_WINDOW: usize = 64;
/// Componentes principais máximos.
pub const MAX_COMPONENTS: usize = 3;
/// Amostras de aquecimento antes do primeiro ciclo.
pub const DEFAULT_WARMUP_SAMPLES: u64 = 24;
/// Ridge da covariância de Φ*.
pub const PHI_RIDGE: f64 = 1e-6;
/// Prior `lambda_p` do modelo linear-gaussiano.
pub const LAMBDA_P: f64 = 1.0;
/// Ações do decisor de risco.
pub const ACTIONS: [&str; 3] = ["manter", "reduzir_amostragem", "pausar"];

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
    /// Invariante do domínio violada.
    #[error("bayes: {0}")]
    Substrate(String),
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
    /// Ticks (`0` = infinito).
    pub ticks: u64,
    /// Intervalo entre ciclos (ms).
    pub interval_ms: u64,
    /// Diretório de estado.
    pub state_dir: PathBuf,
    /// Linhas da janela.
    pub window: usize,
    /// Componentes principais.
    pub components: usize,
    /// Amostras de aquecimento.
    pub warmup_samples: u64,
    /// Intervalo entre amostras de aquecimento (ms).
    pub warmup_interval_ms: u64,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            ticks: 0,
            interval_ms: 1000,
            state_dir: PathBuf::from(DEFAULT_STATE_DIR),
            window: DEFAULT_WINDOW,
            components: MAX_COMPONENTS,
            warmup_samples: DEFAULT_WARMUP_SAMPLES,
            warmup_interval_ms: 25,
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
        if self.window < MIN_WINDOW_ROWS || self.window > 4096 {
            return Err(ServiceError::Usage(format!(
                "--window deve estar em [{MIN_WINDOW_ROWS}, 4096]"
            )));
        }
        if self.components == 0 || self.components > CHANNEL_COUNT - 1 {
            return Err(ServiceError::Usage(format!(
                "--components deve estar em [1, {}]",
                CHANNEL_COUNT - 1
            )));
        }
        if self.warmup_samples > 4096 {
            return Err(ServiceError::Usage("--warmup-samples acima de 4096".into()));
        }
        if self.warmup_interval_ms < 1 || self.warmup_interval_ms > 10_000 {
            return Err(ServiceError::Usage(
                "--warmup-interval-ms deve estar em [1, 10000]".into(),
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
    "uso: omnimind-bayesian-service [OPÇÕES]

  --ticks N               número de ciclos (0 = infinito; padrão 0)
  --interval-ms MS        intervalo entre ciclos em ms (padrão 1000)
  --state-dir PATH        diretório de estado (padrão /tmp/omnimind/run/bayesian)
  --window N              linhas completas na janela (padrão 64)
  --components K          componentes principais (padrão 3, máx 7)
  --warmup-samples N      amostras reais de aquecimento antes do 1º ciclo (padrão 24)
  --warmup-interval-ms MS intervalo entre amostras de aquecimento (padrão 25)
  --once                  roda um único ciclo e sai
  --status                imprime o status em JSON e sai, sem escrever nada
  -h, --help              mostra esta ajuda"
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
            "--window" => {
                let v = take_value("--window")?;
                cfg.window = v
                    .parse()
                    .map_err(|_| ServiceError::Usage(format!("--window inválido: {v}")))?;
                tuning_seen = true;
            }
            "--components" => {
                let v = take_value("--components")?;
                cfg.components = v
                    .parse()
                    .map_err(|_| ServiceError::Usage(format!("--components inválido: {v}")))?;
                tuning_seen = true;
            }
            "--warmup-samples" => {
                let v = take_value("--warmup-samples")?;
                cfg.warmup_samples = v
                    .parse()
                    .map_err(|_| ServiceError::Usage(format!("--warmup-samples inválido: {v}")))?;
                tuning_seen = true;
            }
            "--warmup-interval-ms" => {
                let v = take_value("--warmup-interval-ms")?;
                cfg.warmup_interval_ms = v
                    .parse()
                    .map_err(|_| ServiceError::Usage(format!("--warmup-interval-ms inválido: {v}")))?;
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

/// SHA curto do build (injetado por `build.rs`).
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
CREATE TABLE IF NOT EXISTS signal_rows (
    row_id INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id TEXT NOT NULL,
    cycle INTEGER NOT NULL,
    ts REAL NOT NULL,
    phase TEXT NOT NULL,
    values_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_signal_rows_row ON signal_rows(row_id);
CREATE TABLE IF NOT EXISTS model_state (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at REAL NOT NULL
);
CREATE TABLE IF NOT EXISTS bayesian_cycles (
    run_id TEXT NOT NULL,
    cycle INTEGER NOT NULL,
    ts REAL NOT NULL,
    status TEXT NOT NULL,
    window_rows INTEGER NOT NULL,
    channels_used INTEGER NOT NULL,
    pca_k INTEGER,
    pca_var_explained REAL,
    elbo REAL,
    neg_elbo REAL,
    expected_recon_nll REAL,
    likelihood_norm_const REAL,
    kl_to_prior REAL,
    log_evidence REAL,
    phi_star_nats REAL,
    oizumi_phi_nats REAL,
    granger_pairs_ok INTEGER,
    granger_max_log_ratio REAL,
    granger_min_p REAL,
    te_max_nats REAL,
    risk_action INTEGER,
    risk_action_name TEXT,
    risk_margin REAL,
    embedding_var REAL,
    estimates_json TEXT NOT NULL,
    duration_ms REAL NOT NULL,
    parquet_path TEXT,
    reason TEXT,
    PRIMARY KEY (run_id, cycle)
);
CREATE INDEX IF NOT EXISTS idx_bayesian_cycles_cycle ON bayesian_cycles(cycle);
";

/// Abre o SQLite do serviço com WAL e `synchronous=NORMAL`, aplicando o schema.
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

/// Abre o SQLite em modo somente leitura **sem criar `-shm`/`-wal`**.
pub fn open_read_only(path: &Path) -> Result<Connection, ServiceError> {
    use rusqlite::OpenFlags;
    let uri = format!(
        "file:{}?immutable=1",
        path.display().to_string().replace('?', "%3F").replace('#', "%23")
    );
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_URI;
    Ok(Connection::open_with_flags(uri, flags)?)
}

/// Modo de journal efetivo.
pub fn journal_mode(conn: &Connection) -> Option<String> {
    conn.query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0))
        .ok()
}

/// Inicia um run lógico.
pub fn start_run(conn: &Connection, run_id: &str, started_at: f64, build: &str) -> Result<(), ServiceError> {
    conn.execute(
        "INSERT INTO service_runs (run_id, started_at, ended_at, status, build) VALUES (?1, ?2, NULL, 'running', ?3)",
        rusqlite::params![run_id, started_at, build],
    )?;
    Ok(())
}

/// Finaliza um run lógico.
pub fn finish_run(conn: &Connection, run_id: &str, ended_at: f64, status: &str) -> Result<(), ServiceError> {
    conn.execute(
        "UPDATE service_runs SET ended_at = ?2, status = ?3 WHERE run_id = ?1",
        rusqlite::params![run_id, ended_at, status],
    )?;
    Ok(())
}

/// Grava um par chave/valor de estado do serviço.
pub fn state_put(conn: &Connection, key: &str, value: &str, ts: f64) -> Result<(), ServiceError> {
    conn.execute(
        "INSERT INTO service_state (key, value, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        rusqlite::params![key, value, ts],
    )?;
    Ok(())
}

/// Lê um par chave/valor de estado do serviço.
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

fn model_state_put(conn: &Connection, key: &str, value: &str, ts: f64) -> Result<(), ServiceError> {
    conn.execute(
        "INSERT INTO model_state (key, value, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        rusqlite::params![key, value, ts],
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
        "signal_rows",
        "model_state",
        "bayesian_cycles",
    ] {
        let n: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?;
        out.insert(table.to_string(), n);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Janela
// ---------------------------------------------------------------------------

/// Insere uma amostra (8 canais, `null` quando ausente).
fn insert_signal_row(
    conn: &Connection,
    run_id: &str,
    cycle: u64,
    ts: f64,
    phase: &str,
    values: &[Option<f64>; CHANNEL_COUNT],
) -> Result<(), ServiceError> {
    let body = serde_json::to_string(
        &values
            .iter()
            .map(|v| match v {
                Some(x) => json!(x),
                None => Value::Null,
            })
            .collect::<Vec<Value>>(),
    )?;
    conn.execute(
        "INSERT INTO signal_rows (run_id, cycle, ts, phase, values_json) VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![run_id, cycle as i64, ts, phase, body],
    )?;
    Ok(())
}

/// Carrega as últimas `window` linhas **completas**.
fn load_window(conn: &Connection, window: usize) -> Result<Vec<[f64; CHANNEL_COUNT]>, ServiceError> {
    let mut stmt = conn.prepare("SELECT values_json FROM signal_rows ORDER BY row_id DESC LIMIT ?1")?;
    let take = (window * 8).max(64) as i64;
    let rows = stmt.query_map([take], |r| r.get::<_, String>(0))?;
    let mut complete: Vec<[f64; CHANNEL_COUNT]> = Vec::new();
    for row in rows {
        let body = row?;
        let parsed: Vec<Value> = match serde_json::from_str(&body) {
            Ok(v) => v,
            Err(_) => continue,
        };
        if parsed.len() != CHANNEL_COUNT {
            continue;
        }
        let mut out = [0.0f64; CHANNEL_COUNT];
        let mut ok = true;
        for (i, v) in parsed.iter().enumerate() {
            match v.as_f64() {
                Some(x) if x.is_finite() => out[i] = x,
                _ => {
                    ok = false;
                    break;
                }
            }
        }
        if ok {
            complete.push(out);
        }
        if complete.len() >= window {
            break;
        }
    }
    complete.reverse();
    Ok(complete)
}

/// Padroniza cada coluna (média 0, sigma 1) com piso de variância.
fn standardize(window: &[[f64; CHANNEL_COUNT]]) -> (Vec<Vec<f64>>, Vec<f64>, Vec<f64>) {
    let n = window.len();
    let mut means = vec![0.0f64; CHANNEL_COUNT];
    let mut sds = vec![0.0f64; CHANNEL_COUNT];
    if n == 0 {
        return (Vec::new(), means, sds);
    }
    for row in window {
        for (i, v) in row.iter().enumerate() {
            means[i] += v;
        }
    }
    for m in &mut means {
        *m /= n as f64;
    }
    for row in window {
        for (i, v) in row.iter().enumerate() {
            let d = v - means[i];
            sds[i] += d * d;
        }
    }
    for s in &mut sds {
        *s = (*s / n as f64).sqrt().max(1e-9);
    }
    let rows = window
        .iter()
        .map(|row| {
            let mut out = vec![0.0f64; CHANNEL_COUNT];
            for i in 0..CHANNEL_COUNT {
                out[i] = ((row[i] - means[i]) / sds[i]).clamp(-12.0, 12.0);
            }
            out
        })
        .collect();
    (rows, means, sds)
}

fn covariance(rows: &[Vec<f64>], dim: usize) -> Vec<f64> {
    let n = rows.len();
    let mut cov = vec![0.0f64; dim * dim];
    if n < 2 {
        return cov;
    }
    let mut mean = vec![0.0f64; dim];
    for row in rows {
        for i in 0..dim {
            mean[i] += row[i];
        }
    }
    for m in &mut mean {
        *m /= n as f64;
    }
    for row in rows {
        for i in 0..dim {
            let di = row[i] - mean[i];
            for j in 0..dim {
                cov[i * dim + j] += di * (row[j] - mean[j]);
            }
        }
    }
    for v in &mut cov {
        *v /= (n - 1) as f64;
    }
    cov
}

fn variance(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    values
        .iter()
        .map(|v| {
            let d = v - mean;
            d * d
        })
        .sum::<f64>()
        / values.len() as f64
}

// ---------------------------------------------------------------------------
// Domínio
// ---------------------------------------------------------------------------

/// Par de canais analisado.
#[derive(Debug, Clone)]
pub struct PairResult {
    /// Canal fonte.
    pub src: &'static str,
    /// Canal alvo.
    pub dst: &'static str,
    /// `log_ratio` de Granger.
    pub log_ratio: Option<f64>,
    /// F de Granger.
    pub f_stat: Option<f64>,
    /// p-valor exato.
    pub p_value: Option<f64>,
    /// TE gaussiana (nats).
    pub te_nats: Option<f64>,
    /// TE normalizada.
    pub te_normalized: Option<f64>,
}

/// Leitura da máquina publicada no domínio.
#[derive(Debug, Clone, Default)]
pub struct MachineView {
    /// Núcleos lógicos.
    pub cores: usize,
    /// Fração de CPU ocupada.
    pub cpu_busy: Option<f64>,
    /// Fração de RAM usada.
    pub ram_used_fraction: Option<f64>,
    /// RAM total (MB).
    pub ram_total_mb: Option<f64>,
    /// Carga de 1 min.
    pub load1: Option<f64>,
    /// PSI de CPU.
    pub pressure_cpu: Option<f64>,
    /// PSI de memória.
    pub pressure_mem: Option<f64>,
    /// Utilização de GPU (%).
    pub gpu_util_pct: Option<f64>,
    /// Fração de VRAM usada.
    pub gpu_mem_fraction: Option<f64>,
    /// Temperatura da GPU (°C).
    pub gpu_temp_c: Option<f64>,
    /// Motivo da ausência de GPU.
    pub gpu_error: Option<String>,
}

/// Resultado de um ciclo bayesiano.
#[derive(Debug, Clone)]
pub struct CycleOutcome {
    /// Snapshot persistido em Parquet.
    pub snap: CycleSnapshot,
    /// Pares analisados (Granger + TE).
    pub pairs: Vec<PairResult>,
    /// Variância explicada pelo PCA.
    pub pca_var_explained: Option<f64>,
    /// Componentes retidos.
    pub pca_k: Option<usize>,
    /// R² da cross-prediction principal.
    pub cross_r2: Option<f64>,
    /// Pearson r da cross-prediction principal.
    pub cross_pearson: Option<f64>,
    /// MI normalizada da cross-prediction principal.
    pub cross_mi: Option<f64>,
    /// Componentes (loadings) em JSON.
    pub loadings: Value,
    /// Decisão de risco.
    pub risk: Option<crate::RiskDecision>,
    /// Riscos base e aversões usados.
    pub risk_inputs: (Vec<f64>, Vec<f64>),
    /// Norma da embedding latente.
    pub embedding_norm: f64,
    /// Status do ciclo.
    pub status: String,
    /// Motivo de degradação.
    pub reason: Option<String>,
    /// Invariantes.
    pub invariants_ok: bool,
    /// Partição Parquet.
    pub parquet_path: Option<PathBuf>,
    /// Round-trip Parquet verificado.
    pub parquet_verified: bool,
    /// Leitura da máquina.
    pub machine: MachineView,
    /// Linhas completas da janela.
    pub window_rows: usize,
    /// Estimativas do ciclo em JSON.
    pub estimates: Value,
}

fn run_cycle(
    cfg: &ServiceConfig,
    conn: &Connection,
    meter: &mut CpuMeter,
    run_id: &str,
    cycle: u64,
    state_dir: &Path,
) -> Result<CycleOutcome, ServiceError> {
    let t0 = std::time::Instant::now();
    let ts = now_epoch();
    let tel: Telemetry = telemetry::collect(meter);
    let values = tel.channel_values();
    insert_signal_row(conn, run_id, cycle, ts, "cycle", &values)?;

    let channels_seen = values.iter().filter(|v| v.is_some()).count();
    let window = load_window(conn, cfg.window)?;
    let window_rows = window.len();
    let (zrows, _means, _sds) = standardize(&window);

    // PCA sobre a janela padronizada.
    let pca = PcaProjector::fit(&zrows, cfg.components);
    let pca_k = pca.as_ref().map(|p| p.n_components());
    let pca_var_explained = pca
        .as_ref()
        .map(|p| p.explained_variance_ratio().iter().sum::<f64>().clamp(0.0, 1.0));
    let projections = pca.as_ref().and_then(|p| p.transform(&zrows));

    let mut elbo_breakdown = None;
    let mut evidence = None;
    let mut sigma_post: Vec<f64> = Vec::new();
    let mut loadings_json = Value::Null;
    let mut embedding_norm = 0.0;
    let mut embedding_var = None;
    let mut tau_x = None;

    if let (Some(projector), Some(proj)) = (pca.as_ref(), projections.as_ref()) {
        let k = projector.n_components();
        let d = CHANNEL_COUNT;
        let comps = projector.components();
        // W (D x K) = componentes transpostos.
        let mut w_flat = vec![0.0f64; d * k];
        for i in 0..d {
            for j in 0..k {
                w_flat[i * k + j] = comps[(j, i)];
            }
        }
        // sigma_j = erro-padrão da projeção latente na janela.
        for j in 0..k {
            let col: Vec<f64> = proj.iter().map(|row| row[j]).collect();
            sigma_post.push((variance(&col) / zrows.len() as f64).sqrt().max(1e-6));
        }
        // tau_x = 1 / variância residual média da reconstrução.
        let mut rss = 0.0;
        let mut count = 0usize;
        for (row, latent) in zrows.iter().zip(proj.iter()) {
            for i in 0..d {
                let mut pred = 0.0;
                for j in 0..k {
                    pred += w_flat[i * k + j] * latent[j];
                }
                let diff = row[i] - pred;
                rss += diff * diff;
                count += 1;
            }
        }
        let resid_var = (rss / count.max(1) as f64).max(1e-9);
        let tau = (1.0 / resid_var).clamp(1e-6, 1e6);
        tau_x = Some(tau);

        let x_last: Vec<f64> = zrows.last().cloned().unwrap_or_else(|| vec![0.0; d]);
        let b = vec![0.0f64; d];
        if sigma_post.len() == k {
            elbo_breakdown = compute_exact_elbo(
                &x_last,
                &w_flat,
                &b,
                proj.last().map(|v| v.as_slice()).unwrap_or(&[]),
                &sigma_post,
                tau,
                LAMBDA_P,
            );
            evidence = compute_laplace_evidence(&x_last, &w_flat, &b, tau, LAMBDA_P);
        }
        if let Some(latent) = proj.last() {
            let as_f32: Vec<f32> = latent.iter().map(|v| *v as f32).collect();
            let (emb, var) = normalize_embedding_and_variance(&as_f32, 16);
            embedding_norm = emb.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>().sqrt();
            embedding_var = Some(f64::from(var));
        }
        loadings_json = json!(
            (0..k)
                .map(|j| {
                    json!({
                        "component": j,
                        "explained_variance_ratio": projector.explained_variance_ratio()[j],
                        "loadings": (0..d).map(|i| json!(comps[(j, i)])).collect::<Vec<Value>>(),
                    })
                })
                .collect::<Vec<Value>>()
        );
    }

    // Φ* gaussiano da covariância padronizada.
    let phi_star = if window_rows >= 4 {
        let cov = covariance(&zrows, CHANNEL_COUNT);
        compute_gaussian_phi_star(&cov, CHANNEL_COUNT, PHI_RIDGE)
    } else {
        None
    };
    // Φ* de Oizumi sobre a série padronizada.
    let series_flat: Vec<f64> = zrows.iter().flat_map(|r| r.iter().copied()).collect();
    let oizumi = if window_rows >= 4 {
        compute_oizumi_phi_star(&series_flat, window_rows, CHANNEL_COUNT, PHI_RIDGE)
    } else {
        None
    };

    // Pares causais: (src, dst).
    let pair_idx: [(usize, usize); 5] = [(0, 5), (1, 5), (6, 0), (7, 4), (3, 0)];
    let lag = if window_rows >= 40 { 2 } else { 1 };
    let mut pairs = Vec::new();
    let mut granger_ok = 0u32;
    let mut te_ok = 0u32;
    let mut max_log_ratio: Option<f64> = None;
    let mut min_p: Option<f64> = None;
    let mut max_te: Option<f64> = None;
    for (src, dst) in pair_idx {
        let x: Vec<f64> = zrows.iter().map(|r| r[src]).collect();
        let y: Vec<f64> = zrows.iter().map(|r| r[dst]).collect();
        let g = if window_rows >= 2 * lag + 5 {
            compute_granger_var_p(&x, &y, lag)
        } else {
            None
        };
        let te = compute_transfer_entropy_gaussian(&x, &y, 1);
        if let Some(r) = g {
            granger_ok += 1;
            max_log_ratio = Some(max_log_ratio.map_or(r.log_ratio, |m: f64| m.max(r.log_ratio)));
            min_p = Some(min_p.map_or(r.p_value, |m: f64| m.min(r.p_value)));
        }
        if let Some(t) = te {
            te_ok += 1;
            max_te = Some(max_te.map_or(t.te_nats, |m: f64| m.max(t.te_nats)));
        }
        pairs.push(PairResult {
            src: CHANNELS[src].name,
            dst: CHANNELS[dst].name,
            log_ratio: g.map(|r| r.log_ratio),
            f_stat: g.map(|r| r.f_stat),
            p_value: g.map(|r| r.p_value),
            te_nats: te.map(|t| t.te_nats),
            te_normalized: te.map(|t| t.te_normalized),
        });
    }

    // Cross-prediction do par principal (CPU → carga).
    let cross = if window_rows >= 5 {
        let x: Vec<f64> = zrows.iter().map(|r| r[0]).collect();
        let y: Vec<f64> = zrows.iter().map(|r| r[5]).collect();
        compute_cross_prediction_pair(&x, &y, lag)
    } else {
        None
    };

    // Decisão de risco: risco base da máquina + aversão × incerteza.
    let pressure = tel.pressure_cpu.unwrap_or(0.0).max(tel.pressure_mem.unwrap_or(0.0));
    let cpu = tel.cpu.map(|c| c.busy).unwrap_or(0.0);
    let base_risks = vec![
        (0.6 * pressure + 0.4 * cpu).clamp(0.0, 1.0),
        (0.10 + 0.25 * pressure).clamp(0.0, 1.0),
        0.55,
    ];
    let risk_aversions = vec![0.10, 0.40, 1.20];
    // Sensibilidade por componente latente: norma L2 dos loadings, normalizada.
    let sensitivities: Vec<f64> = match pca.as_ref() {
        Some(p) => {
            let comps = p.components();
            let k = p.n_components();
            let d = CHANNEL_COUNT;
            let norms: Vec<f64> = (0..k)
                .map(|j| {
                    (0..d)
                        .map(|i| comps[(j, i)] * comps[(j, i)])
                        .sum::<f64>()
                        .sqrt()
                })
                .collect();
            let sum: f64 = norms.iter().sum::<f64>().max(1e-9);
            norms.iter().map(|v| v / sum).collect()
        }
        None => vec![1.0],
    };
    let risk = bayesian_risk_decide(
        &base_risks,
        &risk_aversions,
        &sigma_post,
        &sensitivities,
    );

    // Invariantes.
    let mut reasons: Vec<String> = Vec::new();
    if channels_seen < CHANNEL_COUNT {
        reasons.push(format!(
            "canais de máquina insuficientes ({channels_seen}/{CHANNEL_COUNT}); faltando: {}",
            tel.missing_channels().join(", ")
        ));
    }
    if window_rows < MIN_WINDOW_ROWS {
        reasons.push(format!(
            "janela insuficiente ({window_rows} linhas completas; mínimo {MIN_WINDOW_ROWS}); aquecendo"
        ));
    }
    if elbo_breakdown.is_none() {
        reasons.push("ELBO indisponível (PCA/janela insuficiente)".into());
    }
    if evidence.is_none() {
        reasons.push("evidência de Laplace indisponível (Cholesky falhou)".into());
    }
    if phi_star.is_none() {
        reasons.push("Φ* gaussiano indisponível (covariância não SPD)".into());
    }
    if granger_ok == 0 {
        reasons.push("nenhum par de Granger calculável (sem variação suficiente)".into());
    }
    if let (Some(e), Some(ev)) = (elbo_breakdown.as_ref(), evidence.as_ref()) {
        if e.elbo > ev.log_evidence_exact + 1e-6 {
            reasons.push(format!(
                "ELBO acima de log p(x) ({} > {}): violação do limite variacional",
                e.elbo, ev.log_evidence_exact
            ));
        }
    }
    if let Some(e) = elbo_breakdown.as_ref() {
        if !e.elbo.is_finite() || !e.kl_to_prior.is_finite() {
            reasons.push("ELBO/KL não finitos".into());
        }
        if e.kl_to_prior < -1e-6 {
            reasons.push(format!("KL negativo: {}", e.kl_to_prior));
        }
    }
    if let Some(p) = phi_star {
        if p < 0.0 {
            reasons.push(format!("Φ* negativo: {p}"));
        }
    }
    let reason = if reasons.is_empty() {
        None
    } else {
        Some(reasons.join("; "))
    };
    let invariants_ok = elbo_breakdown
        .as_ref()
        .zip(evidence.as_ref())
        .map(|(e, ev)| e.elbo <= ev.log_evidence_exact + 1e-6 && e.kl_to_prior >= -1e-6)
        .unwrap_or(false);
    let status = if reason.is_some() { "degraded" } else { "operational" };

    let estimates = json!({
        "window_rows": window_rows,
        "channels_seen": channels_seen,
        "pca_k": pca_k,
        "pca_var_explained": pca_var_explained,
        "loadings": loadings_json.clone(),
        "elbo": elbo_breakdown.as_ref().map(|e| json!({
            "elbo": e.elbo,
            "neg_elbo": e.neg_elbo,
            "expected_recon_nll": e.expected_recon_nll,
            "likelihood_norm_const": e.likelihood_norm_const,
            "kl_to_prior": e.kl_to_prior,
            "tau_x": tau_x,
            "lambda_p": LAMBDA_P,
            "sigma_post": sigma_post,
        })),
        "evidence": evidence.as_ref().map(|e| json!({
            "log_evidence_exact": e.log_evidence_exact,
            "log_det_c": e.log_det_c,
            "quad_form": e.quad_form,
            "mu_map": e.mu_map,
        })),
        "phi_star": { "gaussian_nats": phi_star, "oizumi_nats": oizumi, "ridge": PHI_RIDGE },
        "pairs": pairs.iter().map(|p| json!({
            "src": p.src, "dst": p.dst,
            "granger_log_ratio": p.log_ratio,
            "granger_f": p.f_stat,
            "granger_p": p.p_value,
            "te_nats": p.te_nats,
            "te_normalized": p.te_normalized,
        })).collect::<Vec<Value>>(),
        "granger_pairs_ok": granger_ok,
        "te_pairs_ok": te_ok,
        "cross_prediction": cross.map(|c| json!({
            "r_squared": c.r_squared,
            "pearson_r": c.pearson_r,
            "mi_normalized": c.mi_normalized,
        })),
        "risk": risk.as_ref().map(|r| json!({
            "best_action": r.best_action,
            "action": ACTIONS.get(r.best_action).copied(),
            "risks": r.risks,
            "margin": r.margin,
            "base_risks": base_risks,
            "risk_aversions": risk_aversions,
        })),
        "embedding": { "dim": 16, "norm": embedding_norm, "variance": embedding_var },
        "tau_x": tau_x,
    });

    let mut snap = CycleSnapshot {
        run_id: run_id.to_string(),
        cycle: cycle as u32,
        ts,
        status: status.to_string(),
        window_rows: window_rows as u32,
        channels_used: channels_seen as u32,
        pca_k: pca_k.map(|k| k as u32),
        pca_var_explained,
        elbo: elbo_breakdown.as_ref().map(|e| e.elbo),
        neg_elbo: elbo_breakdown.as_ref().map(|e| e.neg_elbo),
        expected_recon_nll: elbo_breakdown.as_ref().map(|e| e.expected_recon_nll),
        likelihood_norm_const: elbo_breakdown.as_ref().map(|e| e.likelihood_norm_const),
        kl_to_prior: elbo_breakdown.as_ref().map(|e| e.kl_to_prior),
        log_evidence: evidence.as_ref().map(|e| e.log_evidence_exact),
        phi_star_nats: phi_star,
        oizumi_phi_nats: oizumi,
        granger_pairs_ok: Some(granger_ok),
        granger_max_log_ratio: max_log_ratio,
        granger_min_p: min_p,
        te_max_nats: max_te,
        risk_action: risk.as_ref().map(|r| r.best_action as u32),
        risk_action_name: risk
            .as_ref()
            .and_then(|r| ACTIONS.get(r.best_action))
            .map(|s| s.to_string()),
        risk_margin: risk.as_ref().map(|r| r.margin),
        embedding_var,
        estimates_json: serde_json::to_string(&estimates)?,
        duration_ms: 0.0,
        reason: reason.clone(),
    };

    let mut parquet_path = None;
    let mut parquet_verified = false;
    match snapshot::write_cycle_partition(state_dir, &snap) {
        Ok(path) => {
            parquet_path = Some(path.clone());
            match snapshot::read_rows(&path) {
                Ok(read) => {
                    let exact = read.len() == 1
                        && read[0].cycle == snap.cycle
                        && read[0].window_rows == snap.window_rows
                        && read[0].pca_k == snap.pca_k
                        && read[0].risk_action == snap.risk_action
                        && (read[0].elbo.is_none() == snap.elbo.is_none());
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

    if let Some(k) = pca_k {
        model_state_put(conn, "pca_k", &k.to_string(), ts)?;
    }
    if let Some(v) = phi_star {
        model_state_put(conn, "phi_star_nats", &format!("{v:.9}"), ts)?;
    }
    if let Some(t) = tau_x {
        model_state_put(conn, "tau_x", &format!("{t:.9}"), ts)?;
    }

    let machine = MachineView {
        cores: tel.cores,
        cpu_busy: tel.cpu.map(|c| c.busy),
        ram_used_fraction: tel.mem.map(|m| m.used_fraction()),
        ram_total_mb: tel.mem.map(|m| m.total_mb),
        load1: tel.load.map(|l| l.one),
        pressure_cpu: tel.pressure_cpu,
        pressure_mem: tel.pressure_mem,
        gpu_util_pct: tel.gpu.map(|g| g.utilization_pct),
        gpu_mem_fraction: tel.gpu.map(|g| g.memory_fraction()),
        gpu_temp_c: tel.gpu.map(|g| g.temperature_c),
        gpu_error: tel.gpu_error.clone(),
    };

    Ok(CycleOutcome {
        status: snap.status.clone(),
        reason: snap.reason.clone(),
        snap,
        pairs,
        pca_var_explained,
        pca_k,
        cross_r2: cross.map(|c| c.r_squared),
        cross_pearson: cross.map(|c| c.pearson_r),
        cross_mi: cross.map(|c| c.mi_normalized),
        loadings: loadings_json,
        risk,
        risk_inputs: (base_risks, risk_aversions),
        embedding_norm,
        invariants_ok,
        parquet_path,
        parquet_verified,
        machine,
        window_rows,
        estimates,
    })
}

fn store_cycle(conn: &Connection, outcome: &CycleOutcome, ts: f64) -> Result<(), ServiceError> {
    let s = &outcome.snap;
    conn.execute(
        "INSERT INTO bayesian_cycles (
            run_id, cycle, ts, status, window_rows, channels_used, pca_k, pca_var_explained,
            elbo, neg_elbo, expected_recon_nll, likelihood_norm_const, kl_to_prior,
            log_evidence, phi_star_nats, oizumi_phi_nats, granger_pairs_ok,
            granger_max_log_ratio, granger_min_p, te_max_nats, risk_action,
            risk_action_name, risk_margin, embedding_var, estimates_json, duration_ms,
            parquet_path, reason
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
                   ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28)",
        rusqlite::params![
            s.run_id,
            s.cycle as i64,
            s.ts,
            s.status,
            s.window_rows as i64,
            s.channels_used as i64,
            s.pca_k.map(|k| k as i64),
            s.pca_var_explained,
            s.elbo,
            s.neg_elbo,
            s.expected_recon_nll,
            s.likelihood_norm_const,
            s.kl_to_prior,
            s.log_evidence,
            s.phi_star_nats,
            s.oizumi_phi_nats,
            s.granger_pairs_ok.map(|v| v as i64),
            s.granger_max_log_ratio,
            s.granger_min_p,
            s.te_max_nats,
            s.risk_action.map(|v| v as i64),
            s.risk_action_name,
            s.risk_margin,
            s.embedding_var,
            s.estimates_json,
            s.duration_ms,
            outcome.parquet_path.as_ref().map(|p| p.display().to_string()),
            s.reason,
        ],
    )?;

    let cycle = s.cycle as u64;
    let numeric: [(&str, Option<f64>); 19] = [
        ("window_rows", Some(f64::from(s.window_rows))),
        ("channels_used", Some(f64::from(s.channels_used))),
        ("pca_k", s.pca_k.map(f64::from)),
        ("pca_var_explained", s.pca_var_explained),
        ("elbo", s.elbo),
        ("neg_elbo", s.neg_elbo),
        ("expected_recon_nll", s.expected_recon_nll),
        ("likelihood_norm_const", s.likelihood_norm_const),
        ("kl_to_prior", s.kl_to_prior),
        ("log_evidence", s.log_evidence),
        ("phi_star_nats", s.phi_star_nats),
        ("oizumi_phi_nats", s.oizumi_phi_nats),
        ("granger_pairs_ok", s.granger_pairs_ok.map(f64::from)),
        ("granger_max_log_ratio", s.granger_max_log_ratio),
        ("granger_min_p", s.granger_min_p),
        ("te_max_nats", s.te_max_nats),
        ("risk_margin", s.risk_margin),
        ("embedding_var", s.embedding_var),
        ("duration_ms", Some(s.duration_ms)),
    ];
    for (key, value) in numeric {
        insert_metric(conn, ts, cycle, key, value, None)?;
    }
    if let Some(name) = &s.risk_action_name {
        insert_metric(conn, ts, cycle, "risk_action", None, Some(name))?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Métricas publicadas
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
        "window": cfg.window,
        "components": cfg.components,
        "warmup_samples": cfg.warmup_samples,
        "lambda_p": LAMBDA_P,
        "phi_ridge": PHI_RIDGE,
    })
}

fn domain_doc(
    outcome: Option<&CycleOutcome>,
    lake: &LakeSummary,
    run: Value,
    reason: Option<&str>,
    cfg: &ServiceConfig,
) -> Value {
    let no_cycle = "nenhum ciclo executado ainda";
    let degraded_reasons: Vec<String> = match outcome {
        Some(o) => o
            .reason
            .as_ref()
            .map(|r| r.split("; ").map(str::to_string).collect())
            .unwrap_or_default(),
        None => reason.map(|r| vec![r.to_string()]).unwrap_or_default(),
    };
    let pairs_json: Value = match outcome {
        Some(o) => json!(o
            .pairs
            .iter()
            .map(|p| json!({
                "src": p.src,
                "dst": p.dst,
                "granger_log_ratio": p.log_ratio,
                "granger_f": p.f_stat,
                "granger_p": p.p_value,
                "te_nats": p.te_nats,
                "te_normalized": p.te_normalized,
            }))
            .collect::<Vec<Value>>()),
        None => Value::Null,
    };

    json!({
        "window": {
            "rows": outcome.map(|o| o.window_rows),
            "requested": cfg.window,
            "channels": CHANNEL_COUNT,
            "min_rows_operational": MIN_WINDOW_ROWS,
            "warmup_samples": cfg.warmup_samples,
            "source": "signal_rows (amostras reais desta máquina)",
            "reason": if outcome.is_none() { json!(no_cycle) } else { Value::Null },
        },
        "pca": {
            "k": outcome.and_then(|o| o.pca_k),
            "var_explained": outcome.and_then(|o| o.pca_var_explained),
            "loadings": outcome.map(|o| o.loadings.clone()),
            "source": "omnimind_bayesian::PcaProjector (nalgebra SVD)",
            "reason": match outcome {
                None => json!(no_cycle),
                Some(o) if o.pca_k.is_none() => json!("janela insuficiente para SVD"),
                _ => Value::Null,
            },
        },
        "elbo": {
            "elbo": metric_or_null(outcome.and_then(|o| o.snap.elbo), "nats", "compute_exact_elbo", Some("PCA/janela insuficiente")),
            "neg_elbo": outcome.and_then(|o| o.snap.neg_elbo),
            "expected_recon_nll": outcome.and_then(|o| o.snap.expected_recon_nll),
            "likelihood_norm_const": outcome.and_then(|o| o.snap.likelihood_norm_const),
            "kl_to_prior": outcome.and_then(|o| o.snap.kl_to_prior),
            "lambda_p": LAMBDA_P,
            "source": "omnimind_bayesian::compute_exact_elbo",
            "reason": if outcome.is_none() { json!(no_cycle) } else { Value::Null },
        },
        "evidence": {
            "log_evidence_exact": metric_or_null(outcome.and_then(|o| o.snap.log_evidence), "nats", "compute_laplace_evidence (Woodbury/Cholesky)", Some("Cholesky falhou")),
            "source": "omnimind_bayesian::compute_laplace_evidence",
            "reason": if outcome.is_none() { json!(no_cycle) } else { Value::Null },
        },
        "phi_star": {
            "gaussian_nats": metric_or_null(outcome.and_then(|o| o.snap.phi_star_nats), "nats", "compute_gaussian_phi_star", Some("covariância não SPD")),
            "oizumi_nats": outcome.and_then(|o| o.snap.oizumi_phi_nats),
            "ridge": PHI_RIDGE,
            "source": "omnimind_bayesian::{compute_gaussian_phi_star, compute_oizumi_phi_star}",
            "reason": if outcome.is_none() { json!(no_cycle) } else { Value::Null },
        },
        "causality": {
            "pairs": pairs_json,
            "pairs_ok": outcome.and_then(|o| o.snap.granger_pairs_ok),
            "max_log_ratio": outcome.and_then(|o| o.snap.granger_max_log_ratio),
            "min_p_value": outcome.and_then(|o| o.snap.granger_min_p),
            "max_te_nats": outcome.and_then(|o| o.snap.te_max_nats),
            "cross_prediction": outcome.map(|o| json!({
                "r_squared": o.cross_r2,
                "pearson_r": o.cross_pearson,
                "mi_normalized": o.cross_mi,
                "pair": [CHANNELS[0].name, CHANNELS[5].name],
            })),
            "source": "omnimind_bayesian::{compute_granger_var_p, compute_transfer_entropy_gaussian, compute_cross_prediction_pair}",
            "reason": if outcome.is_none() { json!(no_cycle) } else { Value::Null },
        },
        "risk": {
            "action": outcome.and_then(|o| o.snap.risk_action),
            "action_name": outcome.and_then(|o| o.snap.risk_action_name.clone()),
            "margin": outcome.and_then(|o| o.snap.risk_margin),
            "base_risks": outcome.map(|o| o.risk_inputs.0.clone()),
            "risk_aversions": outcome.map(|o| o.risk_inputs.1.clone()),
            "risks": outcome.and_then(|o| o.risk.as_ref().map(|r| r.risks.clone())),
            "actions": ACTIONS,
            "source": "omnimind_bayesian::bayesian_risk_decide",
            "reason": match outcome {
                None => json!(no_cycle),
                Some(o) if o.risk.is_none() => json!("decisor indisponível (sigma/sensibilidade vazios)"),
                _ => Value::Null,
            },
        },
        "embedding": {
            "dim": 16,
            "norm": outcome.map(|o| o.embedding_norm),
            "variance": outcome.and_then(|o| o.snap.embedding_var),
            "source": "omnimind_bayesian::normalize_embedding_and_variance",
        },
        "machine": {
            "cores": outcome.map(|o| o.machine.cores),
            "cpu_busy_fraction": metric_or_null(
                outcome.and_then(|o| o.machine.cpu_busy),
                "fraction_0_1",
                "/proc/stat (delta busy/total)",
                Some("sem /proc/stat ou janela sem jiffies"),
            ),
            "ram_used_fraction": metric_or_null(
                outcome.and_then(|o| o.machine.ram_used_fraction),
                "fraction_0_1",
                "/proc/meminfo ((MemTotal-MemAvailable)/MemTotal)",
                Some("sem /proc/meminfo"),
            ),
            "ram_total_mb": metric_or_null(
                outcome.and_then(|o| o.machine.ram_total_mb),
                "mb",
                "/proc/meminfo:MemTotal",
                Some("sem /proc/meminfo"),
            ),
            "load1": metric_or_null(
                outcome.and_then(|o| o.machine.load1),
                "load",
                "/proc/loadavg (1 min)",
                Some("sem /proc/loadavg"),
            ),
            "pressure_cpu_some": metric_or_null(
                outcome.and_then(|o| o.machine.pressure_cpu),
                "fraction_0_1",
                "/proc/pressure/cpu some avg10/100",
                Some("PSI de CPU indisponível neste kernel"),
            ),
            "pressure_mem_some": metric_or_null(
                outcome.and_then(|o| o.machine.pressure_mem),
                "fraction_0_1",
                "/proc/pressure/memory some avg10/100",
                Some("PSI de memória indisponível neste kernel"),
            ),
            "gpu_utilization_pct": metric_or_null(
                outcome.and_then(|o| o.machine.gpu_util_pct),
                "percent_0_100",
                "nvidia-smi utilization.gpu",
                Some("GPU ausente (nvidia-smi indisponível)"),
            ),
            "gpu_memory_fraction": metric_or_null(
                outcome.and_then(|o| o.machine.gpu_mem_fraction),
                "fraction_0_1",
                "nvidia-smi memory.used/memory.total",
                Some("GPU ausente (nvidia-smi indisponível)"),
            ),
            "gpu_temperature_c": metric_or_null(
                outcome.and_then(|o| o.machine.gpu_temp_c),
                "celsius",
                "nvidia-smi temperature.gpu",
                Some("GPU ausente (nvidia-smi indisponível)"),
            ),
            "gpu_error": outcome.and_then(|o| o.machine.gpu_error.clone()),
            "gpu_required": false,
            "gpu_note": "GPU é opcional para as estimativas bayesianas; ausência não degrada o ciclo",
            "source": "omnimind_bayesian::telemetry::collect",
        },
        "invariants": {
            "ok": outcome.map(|o| o.invariants_ok),
            "elbo_le_evidence": outcome.map(|o| match (o.snap.elbo, o.snap.log_evidence) {
                (Some(e), Some(ev)) => e <= ev + 1e-6,
                _ => false,
            }),
            "source": "ELBO <= log p(x) e KL >= 0",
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
        "degraded_reasons": degraded_reasons,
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

/// Resumo da execução (retornado por [`run`]).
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
    /// Status final do run no DB.
    pub run_status: String,
    /// Status publicado no `metrics.json`.
    pub status: String,
    /// Último erro.
    pub last_error: Option<String>,
    /// DB.
    pub db_path: PathBuf,
    /// Métricas.
    pub metrics_path: PathBuf,
    /// Lake Parquet.
    pub parquet: LakeSummary,
    /// Amostras de aquecimento gravadas.
    pub warmup_rows: u64,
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
        "bayesian-{:x}-{:x}",
        (now_epoch() * 1e9) as u64,
        std::process::id()
    );
    let started_at = now_epoch();
    let pid = std::process::id();

    start_run(&conn, &run_id, started_at, build_id())?;
    state_put(&conn, "run_id", &run_id, started_at)?;
    state_put(&conn, "pid", &pid.to_string(), started_at)?;
    state_put(&conn, "journal_mode", &journal, started_at)?;

    let mut total: u64 = 0;
    let mut ok: u64 = 0;
    let mut failed: u64 = 0;
    let mut last_outcome: Option<CycleOutcome> = None;
    let mut last_error: Option<String> = None;
    let mut status = "degraded";
    let mut stopped_by_signal = false;

    println!(
        "[{SERVICE_NAME}] pid={pid} run={run_id} build={} state_dir={} channels={CHANNEL_COUNT} window={} components={} warmup={} warmup_ms={} ticks={} interval_ms={}",
        build_id(),
        cfg.state_dir.display(),
        cfg.window,
        cfg.components,
        cfg.warmup_samples,
        cfg.warmup_interval_ms,
        if cfg.ticks == 0 {
            "inf".to_string()
        } else {
            cfg.ticks.to_string()
        },
        cfg.interval_ms
    );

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
            domain_doc(
                None,
                &lake,
                run_map(&run_id, "running", cfg, 0),
                Some("nenhum ciclo executado ainda"),
                cfg,
            ),
        );
        write_metrics(&metrics_path, &doc)?;
    }

    let mut meter = CpuMeter::default();
    let _ = meter.sample();
    let mut warmup_rows = 0u64;
    for n in 0..cfg.warmup_samples {
        if shutdown_requested() {
            stopped_by_signal = true;
            break;
        }
        if n > 0 && sleep_interruptible(cfg.warmup_interval_ms) {
            stopped_by_signal = true;
            break;
        }
        let tel = telemetry::collect(&mut meter);
        let values = tel.channel_values();
        insert_signal_row(&conn, &run_id, 0, tel.ts, "warmup", &values)?;
        warmup_rows += 1;
    }
    println!("[{SERVICE_NAME}] warmup_samples={warmup_rows} (janela real desta máquina)");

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

    if !stopped_by_signal {
        loop {
            if shutdown_requested() {
                stopped_by_signal = true;
                break;
            }
            let outcome = match run_cycle(
                cfg,
                &conn,
                &mut meter,
                &run_id,
                total + 1,
                &cfg.state_dir,
            ) {
                Ok(o) => o,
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
                println!("[{SERVICE_NAME}] ciclo {} não persistido: {err}", outcome.snap.cycle);
            } else {
                lake.partitions += u64::from(outcome.parquet_path.is_some());
                lake.rows += 1;
                if let Some(p) = &outcome.parquet_path {
                    lake.last_file = Some(p.clone());
                }
            }

            let domain = domain_doc(
                Some(&outcome),
                &lake,
                run_map(&run_id, "running", cfg, total),
                outcome.reason.as_deref(),
                cfg,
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
                outcome.snap.cycle as u64,
                cycle_ok,
                last_error.as_deref(),
                domain,
            );
            // P1-1: keep the inbound integration-bus trace instead of discarding it.
            let bus_sync = omnimind_bus::sync_specialist_doc_with_outcome(
                bus_handle.as_ref(),
                SERVICE_NAME,
                "bayesian.phi",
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

            println!(
                "[{SERVICE_NAME}] cycle={} status={} window={} k={:?} elbo={} log_ev={} phi_star={} granger_ok={:?} risk={:?} parquet_ok={} dur_ms={:.3}",
                outcome.snap.cycle,
                outcome.snap.status,
                outcome.snap.window_rows,
                outcome.snap.pca_k,
                outcome.snap.elbo.map(|v| format!("{v:.3}")).unwrap_or_else(|| "null".into()),
                outcome.snap.log_evidence.map(|v| format!("{v:.3}")).unwrap_or_else(|| "null".into()),
                outcome.snap.phi_star_nats.map(|v| format!("{v:.4}")).unwrap_or_else(|| "null".into()),
                outcome.snap.granger_pairs_ok,
                outcome.snap.risk_action_name.as_deref(),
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
        map.insert("warmup_rows".into(), json!(warmup_rows));
    }
    let domain = domain_doc(
        last_outcome.as_ref(),
        &lake,
        run,
        last_error.as_deref(),
        cfg,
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
        "[{SERVICE_NAME}] run={} encerrado status={} ciclos={} ok={} falhas={} sinal={} parquet_partitions={} parquet_rows={} warmup={}",
        run_id, final_status, total, ok, failed, stopped_by_signal, lake.partitions, lake.rows, warmup_rows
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
        warmup_rows,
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
    let last: Option<(i64, f64, i64, Option<f64>, Option<f64>, Option<String>)> = conn
        .query_row(
            "SELECT cycle, ts, window_rows, elbo, phi_star_nats, risk_action_name
             FROM bayesian_cycles ORDER BY cycle DESC LIMIT 1",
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
    if let Value::Object(map) = doc {
        map.insert(
            "db".into(),
            json!({
                "journal_mode": journal,
                "tables": {
                    "service_runs": table_counts("service_runs"),
                    "service_metrics": table_counts("service_metrics"),
                    "service_state": table_counts("service_state"),
                    "signal_rows": table_counts("signal_rows"),
                    "model_state": table_counts("model_state"),
                    "bayesian_cycles": table_counts("bayesian_cycles"),
                },
                "last_cycle": last.map(|(cycle, ts, window, elbo, phi, action)| json!({
                    "cycle": cycle,
                    "ts": ts,
                    "window_rows": window,
                    "elbo": elbo,
                    "phi_star_nats": phi,
                    "risk_action": action,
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
                .query_row("SELECT COUNT(*) FROM bayesian_cycles", [], |r| r.get(0))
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
        assert!(parse_args(["--status", "--components", "2"]).is_err());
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
    fn cli_rejects_out_of_range_tuning() {
        assert!(parse_args(["--window", "2"]).is_err());
        assert!(parse_args(["--components", "0"]).is_err());
        assert!(parse_args(["--components", "99"]).is_err());
        assert!(parse_args(["--warmup-samples", "99999999"]).is_err());
        assert!(parse_args(["--nope"]).is_err());
    }

    #[test]
    fn standardize_has_zero_mean_unit_sigma() {
        let mut window = vec![[0.0f64; CHANNEL_COUNT]; 20];
        for (t, row) in window.iter_mut().enumerate() {
            for (i, v) in row.iter_mut().enumerate() {
                *v = t as f64 * (i as f64 + 1.0) * 0.01;
            }
        }
        let (z, means, sds) = standardize(&window);
        assert_eq!(z.len(), 20);
        for m in &means {
            assert!(m.is_finite());
        }
        for s in &sds {
            assert!(*s > 0.0);
        }
        for row in &z {
            for v in row {
                assert!(v.is_finite() && v.abs() <= 12.0);
            }
        }
    }

    #[test]
    fn covariance_diagonal_matches_sample_variance() {
        let rows: Vec<Vec<f64>> = (0..10)
            .map(|t| vec![t as f64, (t as f64) * 2.0])
            .collect();
        let cov = covariance(&rows, 2);
        let col: Vec<f64> = rows.iter().map(|r| r[0]).collect();
        let sample_var = variance(&col) * col.len() as f64 / (col.len() - 1) as f64;
        assert!((cov[0] - sample_var).abs() < 1e-9);
        assert!((cov[1] - cov[2]).abs() < 1e-12);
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
        let entries: Vec<_> = fs::read_dir(dir.path()).unwrap().flatten().collect();
        assert!(entries.is_empty(), "status escreveu em diretório vazio");
    }

    #[test]
    fn three_ticks_persist_db_metrics_and_parquet() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = ServiceConfig {
            ticks: 3,
            interval_ms: 30,
            state_dir: dir.path().to_path_buf(),
            warmup_samples: 24,
            warmup_interval_ms: 25,
            ..ServiceConfig::default()
        };
        let summary = run(&cfg).expect("run");
        assert_eq!(summary.cycles_total, 3);
        assert_eq!(summary.warmup_rows, 24);
        assert_eq!(summary.parquet.partitions, 3);
        assert_eq!(summary.parquet.rows, 3);

        let counts = table_counts(&summary.db_path).unwrap();
        assert_eq!(counts["bayesian_cycles"], 3);
        assert!(counts["service_metrics"] >= 3 * 19, "service_metrics: {counts:?}");
        assert_eq!(counts["service_runs"], 1);
        assert!(counts["signal_rows"] >= 24);

        let doc: Value =
            serde_json::from_str(&fs::read_to_string(&summary.metrics_path).unwrap()).unwrap();
        assert_eq!(doc["service"], SERVICE_NAME);
        assert_eq!(doc["cycles_total"], 3);
        assert_eq!(doc["last_cycle"], 3);
        assert!(doc["status"].as_str().unwrap() == "operational" || doc["status"].as_str().unwrap() == "degraded");
        assert_eq!(doc["domain"]["window"]["channels"], 8);
        assert!(doc["domain"]["pca"]["k"].as_u64().unwrap() >= 1);
        assert!(doc["domain"]["elbo"]["elbo"]["value"].is_number());
        assert!(doc["domain"]["evidence"]["log_evidence_exact"]["value"].is_number());
        assert!(doc["domain"]["phi_star"]["gaussian_nats"]["value"].is_number());
        assert!(doc["domain"]["risk"]["action_name"].is_string());
        assert_eq!(doc["domain"]["parquet"]["partitions"], 3);
        if doc["status"] == "operational" {
            assert_eq!(doc["domain"]["degraded_reasons"].as_array().unwrap().len(), 0);
            assert_eq!(doc["domain"]["invariants"]["elbo_le_evidence"], true);
        }

        let status = read_status(dir.path());
        assert_eq!(status["read_only"], true);
        assert_eq!(status["writes"], 0);
        assert_eq!(status["db"]["mode"], "not_opened_service_alive");
        assert_eq!(status["source"], "metrics.json+sqlite");
        let conn = open_read_only(&summary.db_path).unwrap();
        assert_eq!(state_get(&conn, "journal_mode").as_deref(), Some("wal"));
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM bayesian_cycles", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 3);
    }

    #[test]
    fn second_run_resumes_window() {
        let dir = tempfile::tempdir().unwrap();
        let base = ServiceConfig {
            ticks: 1,
            interval_ms: 0,
            state_dir: dir.path().to_path_buf(),
            warmup_samples: 16,
            warmup_interval_ms: 25,
            ..ServiceConfig::default()
        };
        run(&base).expect("run 1");
        let second = ServiceConfig {
            ticks: 2,
            ..base.clone()
        };
        run(&second).expect("run 2");
        let conn = open_read_only(&dir.path().join(DB_FILE)).unwrap();
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM bayesian_cycles", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 3, "ciclos acumulam entre runs");
        let runs: i64 = conn
            .query_row("SELECT COUNT(*) FROM service_runs", [], |r| r.get(0))
            .unwrap();
        assert_eq!(runs, 2);
        let rows: i64 = conn
            .query_row("SELECT COUNT(*) FROM signal_rows", [], |r| r.get(0))
            .unwrap();
        assert!(rows >= 16 + 3, "janela persiste entre runs: {rows}");
    }

    #[test]
    fn shutdown_flag_stops_infinite_loop() {
        clear_shutdown();
        assert!(!shutdown_requested());
        request_shutdown();
        assert!(shutdown_requested());
        clear_shutdown();
        assert!(!shutdown_requested());
    }
}
