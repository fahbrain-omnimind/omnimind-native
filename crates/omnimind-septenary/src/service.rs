// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Serviço de runtime do navegador septenário (`omnimind-septenary-service`).
//!
//! Implementa `docs/RUNTIME_CONTRACT.md`: processo próprio, `state.sqlite`
//! (WAL, `synchronous=NORMAL`), `metrics.json` atômico, CLI
//! `--ticks/--interval-ms/--state-dir/--once/--status`, SIGTERM/SIGINT
//! graciosos com código 0.
//!
//! Cada ciclo roda o cálculo real do crate `omnimind-septenary`:
//! 1. lê a máquina (`/proc/stat`, `/proc/meminfo`, `/proc/loadavg`,
//!    `/proc/pressure/*`, `nvidia-smi` opcional) e compõe a ativação;
//! 2. modula o sinal de entrada pelo desvio da ativação contra a **EMA local
//!    desta máquina** (persistida em `drive_baseline`; nenhum baseline do i5);
//! 3. executa o ciclo de 7 passos (`SeptenaryNavigator::run_cycle`): RSI 3
//!    níveis + ququart térmico 4 níveis, projeção simbólica, rotação
//!    imaginária, acoplamento RSI→Thermo, seleção de política por Born,
//!    atualização de desejo e dissipação;
//! 4. roda um batch `ParallelSeptenaryNavigator` com sinais derivados de
//!    canais reais da máquina;
//! 5. mede entropias, probabilidades de Born, sombra ternária
//!    (`to_ternary_shadow`) e membranas (`float32` e ternária), verificando os
//!    invariantes de normalização a cada ciclo;
//! 6. persiste o ciclo em `septenary_cycles` + `service_metrics`, escreve uma
//!    partição Parquet do snapshot e a relê (round-trip);
//! 7. publica `metrics.json`.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Map, Value};

use omnimind_ternary::Trit;

use crate::snapshot::{self, CycleSnapshot, LakeSummary};
use crate::telemetry::{self, CpuMeter, Telemetry};
use crate::{
    CycleType, ParallelSeptenaryNavigator, SeptenaryAction, SeptenaryCycleResult,
    SeptenaryNavigator,
};

/// Nome canônico do serviço.
pub const SERVICE_NAME: &str = "omnimind-septenary-service";
/// Diretório de estado padrão (o mesmo do `runtime/manifest.yaml`).
pub const DEFAULT_STATE_DIR: &str = "/tmp/omnimind/run/septenary";
/// Arquivo SQLite de estado.
pub const DB_FILE: &str = "state.sqlite";
/// Arquivo de métricas.
pub const METRICS_FILE: &str = "metrics.json";
/// Schema do `metrics.json` declarado no manifesto.
pub const METRICS_SCHEMA: &str = "omnimind-runtime-metrics/v1";
/// Semente padrão (a mesma do `SeptenaryNavigator::default`).
pub const DEFAULT_SEED: u64 = 0x5E97_E4A2_1337_CAFE;
/// Batch paralelo padrão.
pub const DEFAULT_BATCH: usize = 4;
/// Deadzone da sombra ternária (mesma semântica de `to_ternary_shadow`).
pub const DEFAULT_SHADOW_DEADZONE: f64 = 0.1;
/// Dimensão da membrana.
pub const DEFAULT_EMBEDDING_DIM: usize = 64;
/// Alfa da EMA da ativação.
pub const DEFAULT_EMA_ALPHA: f64 = 0.2;
/// Tolerância dos invariantes de normalização.
pub const NORM_ATOL: f64 = 1e-9;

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
    /// Invariante do navegador violada.
    #[error("septenário: {0}")]
    Navigator(String),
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

/// Configuração de execução.
#[derive(Debug, Clone)]
pub struct ServiceConfig {
    /// Ticks (`0` = infinito).
    pub ticks: u64,
    /// Intervalo (ms).
    pub interval_ms: u64,
    /// Diretório de estado.
    pub state_dir: PathBuf,
    /// Semente do navegador.
    pub seed: u64,
    /// Unidades do batch paralelo.
    pub batch_size: usize,
    /// Deadzone da sombra ternária.
    pub shadow_deadzone: f64,
    /// Dimensão da membrana.
    pub embedding_dim: usize,
    /// Alfa da EMA.
    pub ema_alpha: f64,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            ticks: 0,
            interval_ms: 1000,
            state_dir: PathBuf::from(DEFAULT_STATE_DIR),
            seed: DEFAULT_SEED,
            batch_size: DEFAULT_BATCH,
            shadow_deadzone: DEFAULT_SHADOW_DEADZONE,
            embedding_dim: DEFAULT_EMBEDDING_DIM,
            ema_alpha: DEFAULT_EMA_ALPHA,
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
        if !(1..=64).contains(&self.batch_size) {
            return Err(ServiceError::Usage(
                "--batch-size deve estar em [1, 64]".into(),
            ));
        }
        if !(0.0..=2.0).contains(&self.shadow_deadzone) || !self.shadow_deadzone.is_finite() {
            return Err(ServiceError::Usage(
                "--shadow-deadzone deve estar em [0, 2]".into(),
            ));
        }
        if self.embedding_dim == 0 || self.embedding_dim > 4096 {
            return Err(ServiceError::Usage(
                "--embedding-dim deve estar em [1, 4096]".into(),
            ));
        }
        if !(0.01..=1.0).contains(&self.ema_alpha) {
            return Err(ServiceError::Usage(
                "--ema-alpha deve estar em [0.01, 1.0]".into(),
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
    "uso: omnimind-septenary-service [OPÇÕES]

  --ticks N            número de ciclos (0 = infinito; padrão 0)
  --interval-ms MS     intervalo entre ciclos em ms (padrão 1000)
  --state-dir PATH     diretório de estado (padrão /tmp/omnimind/run/septenary)
  --seed N             semente decimal ou hex do navegador
  --batch-size N       unidades do ParallelSeptenaryNavigator (padrão 4)
  --shadow-deadzone D  deadzone da sombra ternária (padrão 0.1)
  --embedding-dim N    dimensão da membrana (padrão 64)
  --ema-alpha A        alfa da EMA da ativação da máquina (padrão 0.2)
  --once               roda um único ciclo e sai
  --status             imprime o status em JSON e sai, sem escrever nada
  -h, --help           mostra esta ajuda"
}

fn parse_u64_any(v: &str) -> Option<u64> {
    let s = v.trim();
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).ok()
    } else {
        s.parse::<u64>().ok()
    }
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
    let (mut ticks_seen, mut interval_seen, mut tuning_seen) = (false, false, false);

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
                interval_seen = true;
            }
            "--state-dir" => {
                let v = take_value(&mut i, "--state-dir")?;
                if v.is_empty() {
                    return Err(ServiceError::Usage("--state-dir vazio".into()));
                }
                cfg.state_dir = PathBuf::from(v);
            }
            "--seed" => {
                let v = take_value(&mut i, "--seed")?;
                cfg.seed = parse_u64_any(&v)
                    .ok_or_else(|| ServiceError::Usage(format!("--seed inválido: {v}")))?;
                tuning_seen = true;
            }
            "--batch-size" => {
                let v = take_value(&mut i, "--batch-size")?;
                cfg.batch_size = v
                    .parse()
                    .map_err(|_| ServiceError::Usage(format!("--batch-size inválido: {v}")))?;
                tuning_seen = true;
            }
            "--shadow-deadzone" => {
                let v = take_value(&mut i, "--shadow-deadzone")?;
                cfg.shadow_deadzone = v
                    .parse()
                    .map_err(|_| {
                        ServiceError::Usage(format!("--shadow-deadzone inválido: {v}"))
                    })?;
                tuning_seen = true;
            }
            "--embedding-dim" => {
                let v = take_value(&mut i, "--embedding-dim")?;
                cfg.embedding_dim = v
                    .parse()
                    .map_err(|_| ServiceError::Usage(format!("--embedding-dim inválido: {v}")))?;
                tuning_seen = true;
            }
            "--ema-alpha" => {
                let v = take_value(&mut i, "--ema-alpha")?;
                cfg.ema_alpha = v
                    .parse()
                    .map_err(|_| ServiceError::Usage(format!("--ema-alpha inválido: {v}")))?;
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
        if ticks_seen || interval_seen || tuning_seen || once {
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
CREATE TABLE IF NOT EXISTS drive_baseline (
    metric TEXT PRIMARY KEY,
    ema REAL NOT NULL,
    var REAL NOT NULL,
    samples INTEGER NOT NULL,
    updated_at REAL NOT NULL
);
CREATE TABLE IF NOT EXISTS septenary_cycles (
    run_id TEXT NOT NULL,
    cycle INTEGER NOT NULL,
    ts REAL NOT NULL,
    status TEXT NOT NULL,
    input_signal REAL NOT NULL,
    action TEXT NOT NULL,
    cycle_type TEXT NOT NULL,
    rsi_0 REAL NOT NULL,
    rsi_1 REAL NOT NULL,
    rsi_2 REAL NOT NULL,
    thermo_0 REAL NOT NULL,
    thermo_1 REAL NOT NULL,
    thermo_2 REAL NOT NULL,
    thermo_3 REAL NOT NULL,
    rsi_entropy_bits REAL NOT NULL,
    thermo_entropy_bits REAL NOT NULL,
    born_max REAL NOT NULL,
    shadow TEXT NOT NULL,
    membrane_norm REAL NOT NULL,
    ternary_membrane_norm REAL NOT NULL,
    batch_actions TEXT NOT NULL,
    invariants_ok INTEGER NOT NULL,
    duration_ms REAL NOT NULL,
    parquet_path TEXT,
    reason TEXT,
    PRIMARY KEY (run_id, cycle)
);
CREATE INDEX IF NOT EXISTS idx_septenary_cycles_cycle ON septenary_cycles(cycle);
CREATE INDEX IF NOT EXISTS idx_septenary_cycles_action ON septenary_cycles(action);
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
        "drive_baseline",
        "septenary_cycles",
    ] {
        let n: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?;
        out.insert(table.to_string(), n);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Baseline local da ativação
// ---------------------------------------------------------------------------

/// Baseline exponencial da ativação da máquina.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DriveBaseline {
    /// Média exponencial.
    pub ema: f64,
    /// Variância exponencial.
    pub var: f64,
    /// Amostras.
    pub samples: u64,
}

impl DriveBaseline {
    /// Z-score contra a baseline local.
    pub fn zscore(&self, value: f64) -> f64 {
        if self.samples == 0 {
            return 0.0;
        }
        let sigma = self.var.max(0.0).sqrt().max(0.0005).max(0.05 * self.ema.abs());
        ((value - self.ema) / sigma).clamp(-12.0, 12.0)
    }

    /// Atualiza a baseline.
    pub fn observe(&mut self, value: f64, alpha: f64) {
        if self.samples == 0 {
            self.ema = value;
            self.var = 0.0;
        } else {
            let delta = value - self.ema;
            self.ema += alpha * delta;
            self.var = (1.0 - alpha) * (self.var + alpha * delta * delta);
        }
        self.samples = self.samples.saturating_add(1);
    }
}

fn load_drive_baseline(conn: &Connection) -> Result<DriveBaseline, ServiceError> {
    let row: Option<(f64, f64, i64)> = conn
        .query_row(
            "SELECT ema, var, samples FROM drive_baseline WHERE metric = 'activation'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    Ok(match row {
        Some((ema, var, samples)) => DriveBaseline {
            ema,
            var,
            samples: samples.max(0) as u64,
        },
        None => DriveBaseline::default(),
    })
}

fn save_drive_baseline(
    conn: &Connection,
    baseline: &DriveBaseline,
    ts: f64,
) -> Result<(), ServiceError> {
    conn.execute(
        "INSERT INTO drive_baseline (metric, ema, var, samples, updated_at) VALUES ('activation', ?1, ?2, ?3, ?4)
         ON CONFLICT(metric) DO UPDATE SET ema = excluded.ema, var = excluded.var, samples = excluded.samples, updated_at = excluded.updated_at",
        rusqlite::params![baseline.ema, baseline.var, baseline.samples as i64, ts],
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Domínio
// ---------------------------------------------------------------------------

/// Leitura da máquina publicada no domínio.
#[derive(Debug, Clone, Default)]
pub struct MachineView {
    /// Núcleos.
    pub cores: usize,
    /// Ativação composta.
    pub activation: Option<f64>,
    /// CPU ocupada.
    pub cpu_busy: Option<f64>,
    /// RAM usada.
    pub ram_used_fraction: Option<f64>,
    /// Carga 1 min.
    pub load1: Option<f64>,
    /// PSI CPU.
    pub pressure_cpu: Option<f64>,
    /// GPU util.
    pub gpu_util_pct: Option<f64>,
    /// GPU temp.
    pub gpu_temp_c: Option<f64>,
    /// Motivo da ausência de GPU.
    pub gpu_error: Option<String>,
}

/// Resultado de um ciclo septenário.
#[derive(Debug, Clone)]
pub struct CycleOutcome {
    /// Snapshot Parquet.
    pub snap: CycleSnapshot,
    /// Resultado cru do crate (7 passos).
    pub cycle: SeptenaryCycleResult,
    /// Probabilidades de Born do ququart.
    pub born: [f64; 4],
    /// Sombra ternária.
    pub shadow: [Trit; 7],
    /// Ações do batch paralelo.
    pub batch_actions: Vec<SeptenaryAction>,
    /// `status` do ciclo.
    pub status: String,
    /// Motivo de degradação.
    pub reason: Option<String>,
    /// Invariantes verificados.
    pub invariants_ok: bool,
    /// Parquet do ciclo.
    pub parquet_path: Option<PathBuf>,
    /// Round-trip Parquet verificado.
    pub parquet_verified: bool,
    /// Máquina do ciclo.
    pub machine: MachineView,
    /// Baseline ainda sem histórico neste ciclo.
    pub baseline_warmup: bool,
}

fn trit_char(t: Trit) -> char {
    match t {
        Trit::Neg => '-',
        Trit::Zero => '0',
        Trit::Pos => '+',
    }
}

fn trit_name(t: Trit) -> &'static str {
    match t {
        Trit::Neg => "NEG",
        Trit::Zero => "TRMU",
        Trit::Pos => "POS",
    }
}

fn shadow_string(shadow: &[Trit; 7]) -> String {
    shadow.iter().map(|&t| trit_char(t)).collect()
}

fn entropy_bits(probabilities: &[f64]) -> f64 {
    let mut h = 0.0;
    for &p in probabilities {
        if p > 0.0 {
            h -= p * p.log2();
        }
    }
    h.max(0.0)
}

fn cycle_type_name(ct: CycleType) -> &'static str {
    match ct {
        CycleType::Micro => "MICRO",
        CycleType::Meso => "MESO",
        CycleType::Macro => "MACRO",
    }
}

fn norm_sq(values: &[f64]) -> f64 {
    values.iter().map(|v| v * v).sum()
}

fn run_cycle(
    cfg: &ServiceConfig,
    nav: &mut SeptenaryNavigator,
    meter: &mut CpuMeter,
    baseline: &mut DriveBaseline,
    run_id: &str,
    cycle: u32,
    state_dir: &Path,
) -> Result<CycleOutcome, ServiceError> {
    let t0 = std::time::Instant::now();
    let ts = now_epoch();
    let tel: Telemetry = telemetry::collect(meter);
    let activation = tel.activation();
    let warmup = baseline.samples == 0;
    let input_signal = match activation {
        Some(a) => (baseline.zscore(a) / 3.0).clamp(-1.0, 1.0),
        None => 0.0,
    };

    // Ciclo real de 7 passos do crate.
    let result = nav.run_cycle(input_signal);

    // Batch paralelo com sinais derivados de canais reais.
    let mut batch_signals = Vec::with_capacity(cfg.batch_size);
    let cpu_dev = tel.cpu.map(|c| (c.busy - 0.5) * 2.0).unwrap_or(0.0);
    let ram_dev = tel
        .mem
        .map(|m| (m.used_fraction() - 0.5) * 2.0)
        .unwrap_or(0.0);
    let psi_dev = tel
        .pressure_cpu
        .map(|p| (p * 2.0 - 1.0).clamp(-1.0, 1.0))
        .unwrap_or(0.0);
    for i in 0..cfg.batch_size {
        let s = match i % 4 {
            0 => input_signal,
            1 => cpu_dev,
            2 => ram_dev,
            _ => psi_dev,
        };
        batch_signals.push(s.clamp(-1.0, 1.0));
    }
    let mut batch = ParallelSeptenaryNavigator::new(
        cfg.batch_size,
        cfg.seed ^ (u64::from(cycle) << 17) ^ 0xA5A5_5A5A,
    );
    let batch_results = batch.run_parallel_cycle(&batch_signals);
    let batch_actions: Vec<SeptenaryAction> = batch_results.iter().map(|r| r.action).collect();
    let batch_actions_str = batch_actions
        .iter()
        .map(|a| a.as_str())
        .collect::<Vec<_>>()
        .join(",");

    // Probabilidades de Born do ququart e entropias.
    let thermo_sq = [
        nav.thermo_state[0].norm_sq(),
        nav.thermo_state[1].norm_sq(),
        nav.thermo_state[2].norm_sq(),
        nav.thermo_state[3].norm_sq(),
    ];
    let thermo_sum: f64 = thermo_sq.iter().sum();
    let born = if thermo_sum > 0.0 {
        [
            thermo_sq[0] / thermo_sum,
            thermo_sq[1] / thermo_sum,
            thermo_sq[2] / thermo_sum,
            thermo_sq[3] / thermo_sum,
        ]
    } else {
        [0.0; 4]
    };
    let born_max = born.iter().copied().fold(0.0f64, f64::max);
    let rsi_sq = [result.rsi_abs[0].powi(2), result.rsi_abs[1].powi(2), result.rsi_abs[2].powi(2)];
    let rsi_sum: f64 = rsi_sq.iter().sum();
    let rsi_probs = if rsi_sum > 0.0 {
        [rsi_sq[0] / rsi_sum, rsi_sq[1] / rsi_sum, rsi_sq[2] / rsi_sum]
    } else {
        [0.0; 3]
    };
    let rsi_entropy_bits = entropy_bits(&rsi_probs);
    let thermo_entropy_bits = entropy_bits(&born);

    let shadow = nav.to_ternary_shadow(cfg.shadow_deadzone);
    let membrane = nav.to_membrane_embedding(cfg.embedding_dim);
    let membrane_norm = membrane.iter().map(|v| (*v as f64).powi(2)).sum::<f64>().sqrt();
    let ternary_membrane = nav.to_ternary_membrane(cfg.embedding_dim, cfg.shadow_deadzone);
    let ternary_membrane_norm = ternary_membrane
        .iter()
        .map(|v| (*v as f64).powi(2))
        .sum::<f64>()
        .sqrt();

    let rsi_norm = norm_sq(&result.rsi_abs);
    let thermo_norm = norm_sq(&result.thermo_abs);
    let born_sum: f64 = born.iter().sum();
    let invariants_ok = (rsi_norm - 1.0).abs() < NORM_ATOL
        && (thermo_norm - 1.0).abs() < NORM_ATOL
        && (born_sum - 1.0).abs() < NORM_ATOL
        && born_max > 0.0
        && born_max <= 1.0 + NORM_ATOL
        && membrane_norm.is_finite();

    let mut reasons: Vec<String> = Vec::new();
    if activation.is_none() {
        reasons.push("sem ativação da máquina (/proc indisponível)".into());
    }
    if !invariants_ok {
        reasons.push(format!(
            "invariantes violados (‖RSI‖²={rsi_norm:.12}, ‖Thermo‖²={thermo_norm:.12}, ΣBorn={born_sum:.12}, born_max={born_max:.12})"
        ));
    }
    let reason = if reasons.is_empty() {
        None
    } else {
        Some(reasons.join("; "))
    };
    let status = if reason.is_some() { "degraded" } else { "operational" };

    let mut snap = CycleSnapshot {
        run_id: run_id.to_string(),
        cycle,
        ts,
        status: status.to_string(),
        input_signal,
        action: result.action.as_str().to_string(),
        cycle_type: cycle_type_name(result.cycle_type).to_string(),
        rsi_0: result.rsi_abs[0],
        rsi_1: result.rsi_abs[1],
        rsi_2: result.rsi_abs[2],
        thermo_0: result.thermo_abs[0],
        thermo_1: result.thermo_abs[1],
        thermo_2: result.thermo_abs[2],
        thermo_3: result.thermo_abs[3],
        rsi_entropy_bits,
        thermo_entropy_bits,
        born_max,
        shadow: shadow_string(&shadow),
        membrane_norm,
        ternary_membrane_norm,
        batch_actions: batch_actions_str,
        invariants_ok,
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
                        && rows[0].action == snap.action
                        && rows[0].shadow == snap.shadow
                        && rows[0].rsi_1.to_bits() == snap.rsi_1.to_bits();
                    parquet_verified = exact;
                    if !exact {
                        let merged = match snap.reason.take() {
                            Some(r) => format!("{r}; parquet round-trip divergente"),
                            None => "parquet round-trip divergente".into(),
                        };
                        snap.reason = Some(merged);
                        snap.status = "degraded".into();
                    }
                }
                Err(err) => {
                    let merged = match snap.reason.take() {
                        Some(r) => format!("{r}; parquet leitura falhou: {err}"),
                        None => format!("parquet leitura falhou: {err}"),
                    };
                    snap.reason = Some(merged);
                    snap.status = "degraded".into();
                }
            }
        }
        Err(err) => {
            let merged = match snap.reason.take() {
                Some(r) => format!("{r}; parquet escrita falhou: {err}"),
                None => format!("parquet escrita falhou: {err}"),
            };
            snap.reason = Some(merged);
            snap.status = "degraded".into();
        }
    }

    snap.duration_ms = t0.elapsed().as_secs_f64() * 1000.0;

    if let Some(a) = activation {
        baseline.observe(a, cfg.ema_alpha);
    }

    let machine = MachineView {
        cores: tel.cores,
        activation,
        cpu_busy: tel.cpu.map(|c| c.busy),
        ram_used_fraction: tel.mem.map(|m| m.used_fraction()),
        load1: tel.load.map(|l| l.one),
        pressure_cpu: tel.pressure_cpu,
        gpu_util_pct: tel.gpu.map(|g| g.utilization_pct),
        gpu_temp_c: tel.gpu.map(|g| g.temperature_c),
        gpu_error: tel.gpu_error.clone(),
    };

    Ok(CycleOutcome {
        status: snap.status.clone(),
        reason: snap.reason.clone(),
        snap,
        cycle: result,
        born,
        shadow,
        batch_actions,
        invariants_ok,
        parquet_path,
        parquet_verified,
        machine,
        baseline_warmup: warmup,
    })
}

fn store_cycle(conn: &Connection, outcome: &CycleOutcome, ts: f64) -> Result<(), ServiceError> {
    let s = &outcome.snap;
    conn.execute(
        "INSERT INTO septenary_cycles (
            run_id, cycle, ts, status, input_signal, action, cycle_type,
            rsi_0, rsi_1, rsi_2, thermo_0, thermo_1, thermo_2, thermo_3,
            rsi_entropy_bits, thermo_entropy_bits, born_max, shadow,
            membrane_norm, ternary_membrane_norm, batch_actions, invariants_ok,
            duration_ms, parquet_path, reason
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
                   ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25)",
        rusqlite::params![
            s.run_id,
            s.cycle as i64,
            s.ts,
            s.status,
            s.input_signal,
            s.action,
            s.cycle_type,
            s.rsi_0,
            s.rsi_1,
            s.rsi_2,
            s.thermo_0,
            s.thermo_1,
            s.thermo_2,
            s.thermo_3,
            s.rsi_entropy_bits,
            s.thermo_entropy_bits,
            s.born_max,
            s.shadow,
            s.membrane_norm,
            s.ternary_membrane_norm,
            s.batch_actions,
            i64::from(s.invariants_ok),
            s.duration_ms,
            outcome.parquet_path.as_ref().map(|p| p.display().to_string()),
            s.reason,
        ],
    )?;

    let cycle = s.cycle as u64;
    let numeric: [(&str, f64); 17] = [
        ("input_signal", s.input_signal),
        ("rsi_0", s.rsi_0),
        ("rsi_1", s.rsi_1),
        ("rsi_2", s.rsi_2),
        ("thermo_0", s.thermo_0),
        ("thermo_1", s.thermo_1),
        ("thermo_2", s.thermo_2),
        ("thermo_3", s.thermo_3),
        ("rsi_entropy_bits", s.rsi_entropy_bits),
        ("thermo_entropy_bits", s.thermo_entropy_bits),
        ("born_max", s.born_max),
        ("membrane_norm", s.membrane_norm),
        ("ternary_membrane_norm", s.ternary_membrane_norm),
        ("invariants_ok", if s.invariants_ok { 1.0 } else { 0.0 }),
        ("rsi_norm_sq", norm_sq(&outcome.cycle.rsi_abs)),
        ("thermo_norm_sq", norm_sq(&outcome.cycle.thermo_abs)),
        ("duration_ms", s.duration_ms),
    ];
    for (key, value) in numeric {
        insert_metric(conn, ts, cycle, key, Some(value), None)?;
    }
    insert_metric(conn, ts, cycle, "action", None, Some(&s.action))?;
    insert_metric(conn, ts, cycle, "cycle_type", None, Some(&s.cycle_type))?;
    insert_metric(conn, ts, cycle, "shadow", None, Some(&s.shadow))?;
    Ok(())
}

fn action_histogram(conn: &Connection) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    let Ok(mut stmt) = conn.prepare("SELECT action, COUNT(*) FROM septenary_cycles GROUP BY action")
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

fn cycle_type_histogram(conn: &Connection) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    let Ok(mut stmt) =
        conn.prepare("SELECT cycle_type, COUNT(*) FROM septenary_cycles GROUP BY cycle_type")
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
        "seed": format!("0x{:016x}", cfg.seed),
        "batch_size": cfg.batch_size,
        "shadow_deadzone": cfg.shadow_deadzone,
        "embedding_dim": cfg.embedding_dim,
        "ema_alpha": cfg.ema_alpha,
    })
}

fn domain_doc(
    outcome: Option<&CycleOutcome>,
    lake: &LakeSummary,
    run: Value,
    reason: Option<&str>,
    cfg: &ServiceConfig,
    actions: &BTreeMap<String, i64>,
    cycle_types: &BTreeMap<String, i64>,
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
    let (rsi_abs, thermo_abs, rsi_norm, thermo_norm) = match outcome {
        Some(o) => (
            o.cycle.rsi_abs.to_vec(),
            o.cycle.thermo_abs.to_vec(),
            norm_sq(&o.cycle.rsi_abs),
            norm_sq(&o.cycle.thermo_abs),
        ),
        None => (vec![], vec![], 0.0, 0.0),
    };
    let (born, born_max, rsi_h, thermo_h) = match outcome {
        Some(o) => (
            o.born.to_vec(),
            o.snap.born_max,
            o.snap.rsi_entropy_bits,
            o.snap.thermo_entropy_bits,
        ),
        None => (vec![], 0.0, 0.0, 0.0),
    };
    let shadow_counts = match outcome {
        Some(o) => {
            let mut c = [0u32; 3];
            for t in o.shadow {
                c[(t.as_i8() + 1) as usize] += 1;
            }
            c
        }
        None => [0; 3],
    };
    let batch_counts: Map<String, Value> = match outcome {
        Some(o) => {
            let mut m = Map::new();
            for a in &o.batch_actions {
                let key = a.as_str().to_string();
                let entry = m.entry(key).or_insert_with(|| json!(0));
                if let Some(n) = entry.as_i64() {
                    *entry = json!(n + 1);
                }
            }
            m
        }
        None => Map::new(),
    };

    json!({
        "navigator": {
            "levels": 7,
            "rsi_levels": 3,
            "thermo_levels": 4,
            "seed": format!("0x{:016x}", cfg.seed),
            "shadow_deadzone": cfg.shadow_deadzone,
            "embedding_dim": cfg.embedding_dim,
            "source": "omnimind_septenary::SeptenaryNavigator (7 passos)",
            "reason": if outcome.is_none() { json!(no_cycle) } else { Value::Null },
        },
        "cycle": {
            "input_signal": metric_or_null(
                outcome.map(|o| o.snap.input_signal),
                "signal_-1_1",
                "desvio da ativação da máquina contra EMA local / 3σ",
                Some(no_cycle),
            ),
            "action": match outcome {
                Some(o) => json!(o.snap.action),
                None => Value::Null,
            },
            "cycle_type": match outcome {
                Some(o) => json!(o.snap.cycle_type),
                None => Value::Null,
            },
            "batch_actions": match outcome {
                Some(o) => json!(o.batch_actions.iter().map(|a| a.as_str()).collect::<Vec<_>>()),
                None => Value::Null,
            },
            "batch_histogram": Value::Object(batch_counts),
        },
        "rsi": {
            "abs": rsi_abs,
            "norm_sq": metric(json!(rsi_norm), "probability_norm", "Σ|RSI_i|²"),
            "entropy_bits": metric(json!(rsi_h), "bits", "Shannon sobre |RSI_i|²/Σ"),
            "source": "SeptenaryCycleResult::rsi_abs",
        },
        "thermo": {
            "abs": thermo_abs,
            "norm_sq": metric(json!(thermo_norm), "probability_norm", "Σ|Thermo_i|²"),
            "born_probabilities": born,
            "born_max": metric(json!(born_max), "probability_0_1", "max |Thermo_i|²/Σ"),
            "entropy_bits": metric(json!(thermo_h), "bits", "Shannon sobre Born"),
            "source": "SeptenaryNavigator::thermo_state",
        },
        "shadow": {
            "trits": match outcome {
                Some(o) => json!(shadow_string(&o.shadow)),
                None => Value::Null,
            },
            "neg": shadow_counts[0],
            "zero": shadow_counts[1],
            "pos": shadow_counts[2],
            "names": match outcome {
                Some(o) => json!(o.shadow.iter().map(|&t| trit_name(t)).collect::<Vec<_>>()),
                None => Value::Null,
            },
            "deadzone": cfg.shadow_deadzone,
            "source": "SeptenaryNavigator::to_ternary_shadow (baseline 1/√3 e 1/2)",
        },
        "membrane": {
            "dim": cfg.embedding_dim,
            "norm": metric_or_null(
                outcome.map(|o| o.snap.membrane_norm),
                "l2_norm",
                "SeptenaryNavigator::to_membrane_embedding",
                Some(no_cycle),
            ),
            "ternary_norm": metric_or_null(
                outcome.map(|o| o.snap.ternary_membrane_norm),
                "l2_norm",
                "SeptenaryNavigator::to_ternary_membrane",
                Some(no_cycle),
            ),
        },
        "actions": {
            "histogram": json!(actions),
            "cycle_types": json!(cycle_types),
            "possible": ["WAIT_FOR_INPUT", "IMAGINARY_REVERIE", "SYMBOLIC_ARTICULATION", "DISSIPATE_TRAUMA"],
            "source": "septenary_cycles GROUP BY action/cycle_type",
        },
        "invariants": {
            "norm_atol": NORM_ATOL,
            "ok": outcome.map(|o| o.invariants_ok),
            "checked": ["‖RSI‖²=1", "‖Thermo‖²=1", "ΣBorn=1", "0<born_max≤1"],
            "source": "verificação por ciclo no serviço",
        },
        "machine": {
            "cores": outcome.map(|o| o.machine.cores),
            "activation": metric_or_null(
                outcome.and_then(|o| o.machine.activation),
                "fraction_0_1",
                "composição CPU/GPU/carga/PSI",
                Some("sem /proc para compor a ativação"),
            ),
            "cpu_busy_fraction": metric_or_null(
                outcome.and_then(|o| o.machine.cpu_busy),
                "fraction_0_1",
                "/proc/stat (delta busy/total)",
                Some("sem /proc/stat"),
            ),
            "ram_used_fraction": metric_or_null(
                outcome.and_then(|o| o.machine.ram_used_fraction),
                "fraction_0_1",
                "/proc/meminfo",
                Some("sem /proc/meminfo"),
            ),
            "load1": metric_or_null(
                outcome.and_then(|o| o.machine.load1),
                "load",
                "/proc/loadavg",
                Some("sem /proc/loadavg"),
            ),
            "pressure_cpu_some": metric_or_null(
                outcome.and_then(|o| o.machine.pressure_cpu),
                "fraction_0_1",
                "/proc/pressure/cpu",
                Some("PSI de CPU indisponível"),
            ),
            "gpu_utilization_pct": metric_or_null(
                outcome.and_then(|o| o.machine.gpu_util_pct),
                "percent_0_100",
                "nvidia-smi utilization.gpu",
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
            "gpu_note": "GPU é opcional para o ciclo septenário; ausência não degrada",
            "baseline_warmup": outcome.map(|o| o.baseline_warmup),
            "baseline_mode": "ema_local_da_maquina",
            "source": "omnimind_septenary::telemetry::collect",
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
    let mut baseline = load_drive_baseline(&conn)?;
    let journal = journal_mode(&conn).unwrap_or_else(|| "unknown".into());
    let mut lake = snapshot::scan(&cfg.state_dir);
    let mut nav = SeptenaryNavigator::new(cfg.seed);

    let run_id = format!(
        "septenary-{:x}-{:x}",
        (now_epoch() * 1e9) as u64,
        std::process::id()
    );
    let started_at = now_epoch();
    let pid = std::process::id();

    start_run(&conn, &run_id, started_at, build_id())?;
    state_put(&conn, "run_id", &run_id, started_at)?;
    state_put(&conn, "pid", &pid.to_string(), started_at)?;
    state_put(&conn, "journal_mode", &journal, started_at)?;
    state_put(&conn, "seed", &format!("0x{:016x}", cfg.seed), started_at)?;

    let mut total: u64 = 0;
    let mut ok: u64 = 0;
    let mut failed: u64 = 0;
    let mut last_outcome: Option<CycleOutcome> = None;
    let mut last_error: Option<String> = None;
    let mut status = "degraded";
    let mut stopped_by_signal = false;

    println!(
        "[{SERVICE_NAME}] pid={pid} run={run_id} build={} state_dir={} seed=0x{:016x} batch={} levels=7 (3+4) deadzone={} dim={} ticks={} interval_ms={}",
        build_id(),
        cfg.state_dir.display(),
        cfg.seed,
        cfg.batch_size,
        cfg.shadow_deadzone,
        cfg.embedding_dim,
        if cfg.ticks == 0 {
            "inf".to_string()
        } else {
            cfg.ticks.to_string()
        },
        cfg.interval_ms
    );

    {
        let actions = action_histogram(&conn);
        let types = cycle_type_histogram(&conn);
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
                &actions,
                &types,
            ),
        );
        write_metrics(&metrics_path, &doc)?;
    }

    let mut meter = CpuMeter::default();
    let _ = meter.sample();
    std::thread::sleep(Duration::from_millis(20));

    loop {
        if shutdown_requested() {
            stopped_by_signal = true;
            break;
        }
        let outcome = match run_cycle(
            cfg,
            &mut nav,
            &mut meter,
            &mut baseline,
            &run_id,
            (total + 1) as u32,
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
        if let Err(err) = save_drive_baseline(&conn, &baseline, now_epoch()) {
            println!("[{SERVICE_NAME}] baseline não persistida: {err}");
        }

        let actions = action_histogram(&conn);
        let types = cycle_type_histogram(&conn);
        let domain = domain_doc(
            Some(&outcome),
            &lake,
            run_map(&run_id, "running", cfg, total),
            outcome.reason.as_deref(),
            cfg,
            &actions,
            &types,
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
            cycle_ok,
            last_error.as_deref(),
            domain,
        );
        write_metrics(&metrics_path, &doc)?;

        let ts = now_epoch();
        state_put(&conn, "cycles_total", &total.to_string(), ts)?;
        state_put(&conn, "last_status", status, ts)?;
        state_put(&conn, "last_cycle", &outcome.snap.cycle.to_string(), ts)?;
        state_put(&conn, "last_action", &outcome.snap.action, ts)?;

        println!(
            "[{SERVICE_NAME}] cycle={} status={} signal={:+.3} action={} type={} rsi=[{:.3},{:.3},{:.3}] thermo=[{:.3},{:.3},{:.3},{:.3}] born_max={:.3} shadow={} parquet_ok={} dur_ms={:.3}",
            outcome.snap.cycle,
            outcome.snap.status,
            outcome.snap.input_signal,
            outcome.snap.action,
            outcome.snap.cycle_type,
            outcome.snap.rsi_0,
            outcome.snap.rsi_1,
            outcome.snap.rsi_2,
            outcome.snap.thermo_0,
            outcome.snap.thermo_1,
            outcome.snap.thermo_2,
            outcome.snap.thermo_3,
            outcome.snap.born_max,
            outcome.snap.shadow,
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
    let actions = action_histogram(&conn);
    let types = cycle_type_histogram(&conn);
    let domain = domain_doc(
        last_outcome.as_ref(),
        &lake,
        run,
        last_error.as_deref(),
        cfg,
        &actions,
        &types,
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
            .map(|o| o.status == "operational")
            .unwrap_or(false),
        last_error.as_deref(),
        domain,
    );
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

fn enrich_status_from_db(conn: &Connection, doc: &mut Value) {
    let table_counts = |name: &str| -> Option<i64> {
        conn.query_row(&format!("SELECT COUNT(*) FROM {name}"), [], |r| r.get(0))
            .ok()
    };
    let last: Option<(i64, f64, String, String, f64, String)> = conn
        .query_row(
            "SELECT cycle, ts, action, cycle_type, born_max, shadow
             FROM septenary_cycles ORDER BY cycle DESC LIMIT 1",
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
                    "drive_baseline": table_counts("drive_baseline"),
                    "septenary_cycles": table_counts("septenary_cycles"),
                },
                "last_cycle": last.map(|(cycle, ts, action, ctype, born_max, shadow)| json!({
                    "cycle": cycle,
                    "ts": ts,
                    "action": action,
                    "cycle_type": ctype,
                    "born_max": born_max,
                    "shadow": shadow,
                })),
                "last_run": run.map(|(run_id, status, ended_at)| json!({
                    "run_id": run_id,
                    "status": status,
                    "ended_at": ended_at,
                })),
                "actions": action_histogram(conn),
                "cycle_types": cycle_type_histogram(conn),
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
                .query_row("SELECT COUNT(*) FROM septenary_cycles", [], |r| r.get(0))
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
        match parse_args(["--ticks", "3", "--interval-ms", "50", "--state-dir", "/tmp/x"]).unwrap()
        {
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
        assert!(parse_args(["--status", "--seed", "2"]).is_err());
        assert!(parse_args(["--once", "--ticks", "2"]).is_err());
        assert!(parse_args(["--seed", "zzz"]).is_err());
        assert!(parse_args(["--batch-size", "0"]).is_err());
    }

    #[test]
    fn cli_accepts_hex_seed() {
        match parse_args(["--seed", "0x5E97E4A21337CAFE"]).unwrap() {
            ServiceCommand::Run(cfg) => assert_eq!(cfg.seed, DEFAULT_SEED),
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
            interval_ms: 30,
            state_dir: dir.path().to_path_buf(),
            ..ServiceConfig::default()
        };
        let summary = run(&cfg).expect("run");
        assert_eq!(summary.cycles_total, 3);
        assert_eq!(summary.parquet.partitions, 3);
        assert_eq!(summary.parquet.rows, 3);

        let counts = table_counts(&summary.db_path).unwrap();
        assert_eq!(counts["septenary_cycles"], 3);
        assert_eq!(counts["service_runs"], 1);
        assert_eq!(counts["drive_baseline"], 1);
        assert!(
            counts["service_metrics"] >= 3 * 17,
            "service_metrics: {counts:?}"
        );

        let doc: Value =
            serde_json::from_str(&fs::read_to_string(&summary.metrics_path).unwrap()).unwrap();
        assert_eq!(doc["service"], SERVICE_NAME);
        assert_eq!(doc["cycles_total"], 3);
        assert_eq!(doc["last_cycle"], 3);
        let action = doc["domain"]["cycle"]["action"].as_str().unwrap();
        assert!(
            [
                "WAIT_FOR_INPUT",
                "IMAGINARY_REVERIE",
                "SYMBOLIC_ARTICULATION",
                "DISSIPATE_TRAUMA"
            ]
            .contains(&action)
        );
        assert_eq!(doc["domain"]["shadow"]["trits"].as_str().unwrap().len(), 7);
        assert!(doc["domain"]["rsi"]["norm_sq"]["value"].as_f64().unwrap() > 0.999);
        assert!(doc["domain"]["thermo"]["born_probabilities"]
            .as_array()
            .unwrap()
            .len()
            == 4);
        assert!(doc["domain"]["parquet"]["verified_roundtrip"].as_bool().unwrap());
        assert_eq!(doc["domain"]["parquet"]["partitions"], 3);
        if doc["status"] == "operational" {
            assert_eq!(
                doc["domain"]["degraded_reasons"]
                    .as_array()
                    .unwrap()
                    .len(),
                0
            );
        }

        let status = read_status(dir.path());
        assert_eq!(status["read_only"], true);
        assert_eq!(status["writes"], 0);
        assert_eq!(status["db"]["mode"], "not_opened_service_alive");
        let conn = open_read_only(&summary.db_path).unwrap();
        assert_eq!(state_get(&conn, "journal_mode").as_deref(), Some("wal"));
    }

    #[test]
    fn macro_cycle_arrives_at_21_and_action_histogram_covers_db() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = ServiceConfig {
            ticks: 21,
            interval_ms: 0,
            state_dir: dir.path().to_path_buf(),
            ..ServiceConfig::default()
        };
        run(&cfg).expect("run 21");
        let conn = open_read_only(&dir.path().join(DB_FILE)).unwrap();
        let types = cycle_type_histogram(&conn);
        assert_eq!(types.get("MACRO").copied().unwrap_or(0), 1);
        assert_eq!(types.get("MESO").copied().unwrap_or(0), 1);
        assert_eq!(types.get("MICRO").copied().unwrap_or(0), 19);
        let total: i64 = action_histogram(&conn).values().sum();
        assert_eq!(total, 21);
        let shadows: Vec<String> = {
            let mut stmt = conn
                .prepare("SELECT shadow FROM septenary_cycles ORDER BY cycle")
                .unwrap();
            stmt.query_map([], |r| r.get::<_, String>(0))
                .unwrap()
                .flatten()
                .collect()
        };
        assert_eq!(shadows.len(), 21);
        assert!(shadows.iter().all(|s| s.len() == 7));
    }

    #[test]
    fn two_runs_accumulate_and_resume_seed_state() {
        let dir = tempfile::tempdir().unwrap();
        let base = ServiceConfig {
            ticks: 1,
            interval_ms: 0,
            state_dir: dir.path().to_path_buf(),
            ..ServiceConfig::default()
        };
        run(&base).expect("run 1");
        run(&ServiceConfig { ticks: 2, ..base }).expect("run 2");
        let conn = open_read_only(&dir.path().join(DB_FILE)).unwrap();
        let cycles: i64 = conn
            .query_row("SELECT COUNT(*) FROM septenary_cycles", [], |r| r.get(0))
            .unwrap();
        assert_eq!(cycles, 3);
        let runs: i64 = conn
            .query_row("SELECT COUNT(*) FROM service_runs", [], |r| r.get(0))
            .unwrap();
        assert_eq!(runs, 2);
    }

    #[test]
    fn drive_baseline_is_bounded() {
        let mut b = DriveBaseline::default();
        assert_eq!(b.zscore(0.9), 0.0);
        b.observe(0.5, 0.2);
        b.observe(0.6, 0.2);
        assert!((b.ema - 0.52).abs() < 1e-12);
        assert!(b.zscore(0.9) > 0.0);
        assert!(b.zscore(9.0).abs() <= 12.0);
    }
}
