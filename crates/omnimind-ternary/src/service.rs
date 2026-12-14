// SPDX-License-Identifier: Apache-2.0
//! Serviço de runtime do substrato ternário (`omnimind-ternary-service`).
//!
//! Implementa `docs/RUNTIME_CONTRACT.md`: processo próprio, `state.sqlite`
//! (WAL, `synchronous=NORMAL`), `metrics.json` atômico, CLI
//! `--ticks/--interval-ms/--state-dir/--once/--status`, SIGTERM/SIGINT
//! graciosos com código 0.
//!
//! Cada ciclo **calcula o substrato de verdade** (nada de stub):
//! 1. lê 15 canais da máquina (`/proc/stat`, `/proc/meminfo`, `/proc/loadavg`,
//!    `/proc/pressure/*`, `nvidia-smi` opcional);
//! 2. converte cada canal em z-score contra a **baseline EMA local da própria
//!    máquina** (persistida em `channel_baseline`; sem baseline do i5) e
//!    quantiza em `Trit` com deadzone TRMU configurável;
//! 3. roda a álgebra do crate: `Tryte` (empacotamento 6 trits), Kleene
//!    TUF/TRMU (leis verificadas a cada ciclo), Hamming `[7,4,3]` sobre 7
//!    grupos e `[15,11,3]` sobre os 15 setores, checksum em base 3 balanceada,
//!    entropia de trits e membrana `float32` (`encode_trits_to_f32` →
//!    `decode_f32_to_trits`, com fidelidade de round-trip obrigatória);
//! 4. persiste o ciclo em `ternary_cycles` + `service_metrics`, escreve uma
//!    partição Parquet do snapshot e a relê (round-trip);
//! 5. publica `metrics.json`.
//!
//! A baseline é a média/variância exponencial de cada canal **nesta** máquina.
//! Canal sem fonte nesta máquina vira `null` + motivo; nunca zero inventado.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use omnimind_service_cli::{ArgScanner, CommonArgs};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Map, Value};

use crate::snapshot::{self, CycleSnapshot, LakeSummary};
use crate::telemetry::{self, CpuMeter, Telemetry, CHANNEL_COUNT, CHANNELS};
use crate::{
    decode_f32_to_trits, decode_hamming_7_4, diagnose_15_sectors, diagnose_7_channels,
    encode_hamming_7_4, encode_trits_to_f32, Trit, Tryte,
};

/// Nome canônico do serviço.
pub const SERVICE_NAME: &str = "omnimind-ternary-service";
/// Diretório de estado padrão (o mesmo do `runtime/manifest.yaml`).
pub const DEFAULT_STATE_DIR: &str = "/tmp/omnimind/run/ternary";
/// Arquivo SQLite de estado.
pub const DB_FILE: &str = "state.sqlite";
/// Arquivo de métricas.
pub const METRICS_FILE: &str = "metrics.json";
/// Schema do `metrics.json` declarado no manifesto.
pub const METRICS_SCHEMA: &str = "omnimind-runtime-metrics/v1";
/// Mínimo de canais medidos para o ciclo ser `operational`.
pub const MIN_CHANNELS: usize = 12;
/// Dimensão padrão da membrana `float32`.
pub const DEFAULT_MEMBRANE_DIM: usize = 64;
/// Deadzone TRMU padrão (em sigmas da baseline local).
pub const DEFAULT_DEADZONE: f64 = 1.0;
/// Sigma de fault para os decodificadores Hamming.
pub const DEFAULT_FAULT_SIGMA: f64 = 3.0;
/// Alfa da EMA da baseline por ciclo.
pub const DEFAULT_EMA_ALPHA: f64 = 0.2;

/// Grupos de canais usados nos 7 canais do Hamming `[7,4,3]`.
const GROUPS: [&[usize]; 7] = [
    &[0, 1, 2, 3, 4, 5, 6],
    &[7],
    &[8, 9],
    &[10],
    &[11, 12],
    &[13],
    &[14],
];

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
    /// Invariante do substrato violada.
    #[error("substrato: {0}")]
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
    /// Deadzone TRMU em sigmas.
    pub deadzone: f64,
    /// Sigma de fault dos decodificadores.
    pub fault_sigma: f64,
    /// Dimensão da membrana.
    pub membrane_dim: usize,
    /// Alfa da EMA.
    pub ema_alpha: f64,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            ticks: 0,
            interval_ms: 1000,
            state_dir: PathBuf::from(DEFAULT_STATE_DIR),
            deadzone: DEFAULT_DEADZONE,
            fault_sigma: DEFAULT_FAULT_SIGMA,
            membrane_dim: DEFAULT_MEMBRANE_DIM,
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
        if !(0.0..=6.0).contains(&self.deadzone) || !self.deadzone.is_finite() {
            return Err(ServiceError::Usage(
                "--deadzone deve estar em [0, 6] sigmas".into(),
            ));
        }
        if !(1.0..=12.0).contains(&self.fault_sigma) || !self.fault_sigma.is_finite() {
            return Err(ServiceError::Usage(
                "--fault-sigma deve estar em [1, 12]".into(),
            ));
        }
        if self.membrane_dim == 0 || self.membrane_dim > 4096 {
            return Err(ServiceError::Usage(
                "--membrane-dim deve estar em [1, 4096]".into(),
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
    "uso: omnimind-ternary-service [OPÇÕES]

  --ticks N          número de ciclos (0 = infinito; padrão 0)
  --interval-ms MS   intervalo entre ciclos em ms (padrão 1000)
  --state-dir PATH   diretório de estado (padrão /tmp/omnimind/run/ternary)
  --deadzone SIGMA   deadzone TRMU em sigmas da baseline local (padrão 1.0)
  --fault-sigma S    limiar de fault dos decodificadores Hamming (padrão 3.0)
  --membrane-dim N   dimensão da membrana float32 (padrão 64)
  --ema-alpha A      alfa da baseline EMA da máquina (padrão 0.2)
  --once             roda um único ciclo e sai
  --status           imprime o status em JSON e sai, sem escrever nada
  -h, --help         mostra esta ajuda"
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
            "--deadzone" => {
                let v = take_value("--deadzone")?;
                cfg.deadzone = v
                    .parse()
                    .map_err(|_| ServiceError::Usage(format!("--deadzone inválido: {v}")))?;
                tuning_seen = true;
            }
            "--fault-sigma" => {
                let v = take_value("--fault-sigma")?;
                cfg.fault_sigma = v
                    .parse()
                    .map_err(|_| ServiceError::Usage(format!("--fault-sigma inválido: {v}")))?;
                tuning_seen = true;
            }
            "--membrane-dim" => {
                let v = take_value("--membrane-dim")?;
                cfg.membrane_dim = v
                    .parse()
                    .map_err(|_| ServiceError::Usage(format!("--membrane-dim inválido: {v}")))?;
                tuning_seen = true;
            }
            "--ema-alpha" => {
                let v = take_value("--ema-alpha")?;
                cfg.ema_alpha = v
                    .parse()
                    .map_err(|_| ServiceError::Usage(format!("--ema-alpha inválido: {v}")))?;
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
CREATE TABLE IF NOT EXISTS channel_baseline (
    channel TEXT PRIMARY KEY,
    ema REAL NOT NULL,
    var REAL NOT NULL,
    samples INTEGER NOT NULL,
    updated_at REAL NOT NULL
);
CREATE TABLE IF NOT EXISTS ternary_cycles (
    run_id TEXT NOT NULL,
    cycle INTEGER NOT NULL,
    ts REAL NOT NULL,
    status TEXT NOT NULL,
    channels_seen INTEGER NOT NULL,
    trits_neg INTEGER NOT NULL,
    trits_zero INTEGER NOT NULL,
    trits_pos INTEGER NOT NULL,
    tmu_ratio REAL NOT NULL,
    entropy_bits REAL NOT NULL,
    checksum INTEGER NOT NULL,
    tryte_sum INTEGER NOT NULL,
    syndrome7 INTEGER NOT NULL,
    syndrome15 INTEGER NOT NULL,
    faulty_groups INTEGER NOT NULL,
    faulty_sectors INTEGER NOT NULL,
    ecc_corrected INTEGER NOT NULL,
    ecc_selfcheck_ok INTEGER NOT NULL,
    roundtrip_fidelity REAL NOT NULL,
    kleene_ok INTEGER NOT NULL,
    membrane_norm REAL NOT NULL,
    trits TEXT NOT NULL,
    duration_ms REAL NOT NULL,
    parquet_path TEXT,
    reason TEXT,
    PRIMARY KEY (run_id, cycle)
);
CREATE INDEX IF NOT EXISTS idx_ternary_cycles_cycle ON ternary_cycles(cycle);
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
///
/// Um `state.sqlite` em WAL exige `-shm` para leitura normal; abrir com
/// `immutable=1` informa ao SQLite que o arquivo não muda, então a leitura
/// usa só o arquivo principal e não escreve nada no diretório. Só é usado
/// quando o processo publicador não está vivo (ver [`read_status`]).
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

/// Contagens de tabela (evidência e testes).
pub fn table_counts(path: &Path) -> Result<BTreeMap<String, i64>, ServiceError> {
    let conn = open_read_only(path)?;
    let mut out = BTreeMap::new();
    for table in [
        "service_runs",
        "service_metrics",
        "service_state",
        "channel_baseline",
        "ternary_cycles",
    ] {
        let n: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?;
        out.insert(table.to_string(), n);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Baseline local da máquina
// ---------------------------------------------------------------------------

/// Baseline exponencial de um canal (média e variância desta máquina).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Baseline {
    /// Média exponencial.
    pub ema: f64,
    /// Variância exponencial.
    pub var: f64,
    /// Amostras observadas.
    pub samples: u64,
}

impl Baseline {
    /// Z-score contra a baseline local, com piso relativo para não amplificar
    /// ruído numérico quando a variância é ~0.
    pub fn zscore(&self, value: f64) -> f64 {
        if self.samples == 0 {
            return 0.0;
        }
        let sigma = self
            .var
            .max(0.0)
            .sqrt()
            .max(0.0005)
            .max(0.05 * self.ema.abs());
        ((value - self.ema) / sigma).clamp(-12.0, 12.0)
    }

    /// Atualiza a baseline com a amostra do ciclo.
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

fn load_baselines(conn: &Connection) -> Result<[Baseline; CHANNEL_COUNT], ServiceError> {
    let mut out = [Baseline::default(); CHANNEL_COUNT];
    let mut stmt =
        conn.prepare("SELECT channel, ema, var, samples FROM channel_baseline")?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, f64>(1)?,
            r.get::<_, f64>(2)?,
            r.get::<_, i64>(3)?,
        ))
    })?;
    for row in rows {
        let (name, ema, var, samples) = row?;
        if let Some(idx) = CHANNELS.iter().position(|c| c.name == name) {
            out[idx] = Baseline {
                ema,
                var,
                samples: samples.max(0) as u64,
            };
        }
    }
    Ok(out)
}

fn save_baselines(conn: &Connection, baselines: &[Baseline], ts: f64) -> Result<(), ServiceError> {
    let mut stmt = conn.prepare(
        "INSERT INTO channel_baseline (channel, ema, var, samples, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(channel) DO UPDATE SET ema = excluded.ema, var = excluded.var, samples = excluded.samples, updated_at = excluded.updated_at",
    )?;
    for (spec, b) in CHANNELS.iter().zip(baselines.iter()) {
        stmt.execute(rusqlite::params![
            spec.name,
            b.ema,
            b.var,
            b.samples as i64,
            ts
        ])?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Domínio
// ---------------------------------------------------------------------------

fn quantize(z: f64, deadzone: f64) -> Trit {
    if z > deadzone {
        Trit::Pos
    } else if z < -deadzone {
        Trit::Neg
    } else {
        Trit::Zero
    }
}

fn trit_char(t: Trit) -> char {
    match t {
        Trit::Neg => '-',
        Trit::Zero => '0',
        Trit::Pos => '+',
    }
}

/// Nome canônico do trit (para `metrics.json`).
fn trit_name(t: Trit) -> &'static str {
    match t {
        Trit::Neg => "NEG",
        Trit::Zero => "TRMU",
        Trit::Pos => "POS",
    }
}

fn trits_string(trits: &[Trit]) -> String {
    trits.iter().map(|&t| trit_char(t)).collect()
}

/// Entropia de Shannon (bits) da distribuição de trits observada.
fn trit_entropy(trits: &[Trit]) -> f64 {
    let total = trits.len() as f64;
    if total <= 0.0 {
        return 0.0;
    }
    let mut counts = [0usize; 3];
    for &t in trits {
        counts[(t.as_i8() + 1) as usize] += 1;
    }
    let mut h = 0.0;
    for c in counts {
        if c > 0 {
            let p = c as f64 / total;
            h -= p * p.log2();
        }
    }
    h.max(0.0)
}

/// Checksum em base 3 balanceada: `Σ t_i · 3^i`.
fn balanced_checksum(trits: &[Trit]) -> i64 {
    let mut acc: i64 = 0;
    let mut weight: i64 = 1;
    for &t in trits {
        acc += i64::from(t.as_i8()) * weight;
        weight *= 3;
    }
    acc
}

/// Trit de consenso de um grupo: sinal da soma balanceada (0 = TRMU).
fn group_trit(trits: &[Trit], group: &[usize]) -> Trit {
    let sum: i32 = group
        .iter()
        .filter_map(|&i| trits.get(i))
        .map(|t| i32::from(t.as_i8()))
        .sum();
    Trit::from_i8_signum(sum.clamp(-1, 1) as i8)
}

/// Verifica as leis de Kleene sobre os trits do ciclo (De Morgan, involução,
/// consenso e absorção). Qualquer violação é falha do substrato.
fn kleene_laws_ok(trits: &[Trit]) -> bool {
    for &a in trits {
        if a.k_not().k_not() != a {
            return false;
        }
        if a.consensus(a) != a {
            return false;
        }
        if a.consensus(a.k_not()) != Trit::Zero {
            return false;
        }
    }
    for &a in trits {
        for &b in trits {
            if a.k_and(b).k_not() != a.k_not().k_or(b.k_not()) {
                return false;
            }
            if a.k_or(b).k_not() != a.k_not().k_and(b.k_not()) {
                return false;
            }
            if a.k_and(a.k_or(b)) != a || a.k_or(a.k_and(b)) != a {
                return false;
            }
        }
    }
    true
}

fn fold_kleene(trits: &[Trit], and: bool) -> Trit {
    trits
        .iter()
        .copied()
        .reduce(|acc, t| if and { acc.k_and(t) } else { acc.k_or(t) })
        .unwrap_or(Trit::Zero)
}

/// Linha por canal publicada em `metrics.json`.
#[derive(Debug, Clone)]
pub struct ChannelRow {
    /// Nome do canal.
    pub name: String,
    /// Unidade.
    pub unit: String,
    /// Origem.
    pub source: String,
    /// Valor medido.
    pub value: Option<f64>,
    /// Z-score contra a baseline.
    pub z: f64,
    /// Trit quantizado.
    pub trit: Trit,
    /// Amostras da baseline.
    pub samples: u64,
}

/// Leitura da máquina publicada no domínio (valores brutos do ciclo).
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
    /// Carga de 5 min.
    pub load5: Option<f64>,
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

/// Resultado de um ciclo do substrato.
#[derive(Debug, Clone)]
pub struct CycleOutcome {
    /// Snapshot persistido em Parquet.
    pub snap: CycleSnapshot,
    /// Canais do ciclo.
    pub channels: Vec<ChannelRow>,
    /// Trits dos 15 setores.
    pub trits: [Trit; CHANNEL_COUNT],
    /// Trits dos 7 grupos.
    pub group_trits: [Trit; 7],
    /// Grupo localizado pelo `[7,4,3]`.
    pub faulty_group: Option<usize>,
    /// Setor localizado pelo `[15,11,3]`.
    pub faulty_sector: Option<usize>,
    /// `status` do ciclo.
    pub status: String,
    /// Motivo de degradação.
    pub reason: Option<String>,
    /// Invariantes (leis, round-trip, autoteste ECC).
    pub invariants_ok: bool,
    /// Fidelidade do round-trip da membrana.
    pub roundtrip_fidelity: f64,
    /// Partição Parquet do ciclo.
    pub parquet_path: Option<PathBuf>,
    /// Round-trip Parquet verificado.
    pub parquet_verified: bool,
    /// Leitura da máquina do ciclo.
    pub machine: MachineView,
    /// Canais cuja baseline foi inicializada neste ciclo.
    pub baseline_warmup_channels: usize,
}

fn run_cycle(
    cfg: &ServiceConfig,
    meter: &mut CpuMeter,
    baselines: &mut [Baseline; CHANNEL_COUNT],
    run_id: &str,
    cycle: u32,
    state_dir: &Path,
) -> Result<CycleOutcome, ServiceError> {
    let t0 = std::time::Instant::now();
    let ts = now_epoch();
    let tel: Telemetry = telemetry::collect(meter);
    let values = tel.channel_values();

    let mut trits = [Trit::Zero; CHANNEL_COUNT];
    let mut zscores = [0.0f64; CHANNEL_COUNT];
    let mut faults = [false; CHANNEL_COUNT];
    let mut rows = Vec::with_capacity(CHANNEL_COUNT);
    let mut channels_seen = 0usize;
    let mut warmup = 0usize;

    for (idx, spec) in CHANNELS.iter().enumerate() {
        let value = values[idx];
        let fresh = baselines[idx].samples == 0;
        if let Some(v) = value {
            channels_seen += 1;
            if fresh {
                warmup += 1;
            }
            let z = baselines[idx].zscore(v);
            zscores[idx] = z;
            trits[idx] = quantize(z, cfg.deadzone);
            faults[idx] = z.abs() > cfg.fault_sigma;
        }
        rows.push(ChannelRow {
            name: spec.name.to_string(),
            unit: spec.unit.to_string(),
            source: spec.source.to_string(),
            value,
            z: zscores[idx],
            trit: trits[idx],
            samples: baselines[idx].samples,
        });
    }

    let mut counts = [0u32; 3];
    for &t in &trits {
        counts[(t.as_i8() + 1) as usize] += 1;
    }
    let entropy_bits = trit_entropy(&trits);
    let checksum = balanced_checksum(&trits);
    let tmu_ratio = f64::from(counts[1]) / CHANNEL_COUNT as f64;

    // Trytes: 18 trits (15 + 3 TRMU de padding) → 3 palavras de 6 trits.
    let mut padded = [Trit::Zero; 18];
    padded[..CHANNEL_COUNT].copy_from_slice(&trits);
    let mut tryte_sum: i64 = 0;
    let mut tryte_roundtrip_ok = true;
    for chunk in padded.chunks_exact(Tryte::LEN) {
        let mut word = [Trit::Zero; Tryte::LEN];
        word.copy_from_slice(chunk);
        let tryte = Tryte::from_trits(word);
        tryte_sum += i64::from(tryte.to_i16());
        match tryte.try_to_trits() {
            Some(back) if back == word => {}
            _ => tryte_roundtrip_ok = false,
        }
    }

    // Hamming [7,4,3] sobre os 7 grupos (word recebido = flags de fault).
    let mut group_trits = [Trit::Zero; 7];
    let mut received = [false; 7];
    for (g, idxs) in GROUPS.iter().enumerate() {
        group_trits[g] = group_trit(&trits, idxs);
        received[g] = idxs.iter().any(|&i| faults[i]);
    }
    let diag7 = diagnose_7_channels(&received);
    let mut corrected = received;
    if let Some(idx) = diag7.faulty_channel {
        corrected[idx] = !corrected[idx];
    }
    let ecc_corrected = diag7.faulty_channel.is_some();
    let residual = diagnose_7_channels(&corrected).syndrome;
    let (_, encode_diag) = decode_hamming_7_4(encode_hamming_7_4([
        received[2],
        received[4],
        received[5],
        received[6],
    ]));
    let ecc_selfcheck_ok = encode_diag.syndrome == 0;
    let faulty_groups = received.iter().filter(|&&f| f).count();

    let diag15 = diagnose_15_sectors(&faults);
    let faulty_sectors = faults.iter().filter(|&&f| f).count();

    let kleene_ok = kleene_laws_ok(&trits);
    let and_all = fold_kleene(&group_trits, true);
    let or_all = fold_kleene(&group_trits, false);
    debug_assert_eq!(and_all.k_and(or_all), and_all);
    debug_assert_eq!(and_all.k_or(or_all), or_all);

    // Membrana: encode → decode com limiar na metade da amplitude.
    let nnz = trits.iter().filter(|&&t| t != Trit::Zero).count();
    let emb = encode_trits_to_f32(&trits, cfg.membrane_dim, true);
    let membrane_norm = emb.iter().map(|v| v * v).sum::<f32>().sqrt() as f64;
    let threshold = if nnz > 0 {
        0.5 / (nnz as f32).sqrt()
    } else {
        0.5
    };
    let decoded = decode_f32_to_trits(&emb[..CHANNEL_COUNT], threshold);
    let matches = decoded
        .iter()
        .zip(trits.iter())
        .filter(|(a, b)| a == b)
        .count();
    let roundtrip_fidelity = matches as f64 / CHANNEL_COUNT as f64;

    let missing = tel.missing_channels();
    let mut reasons: Vec<String> = Vec::new();
    if channels_seen < MIN_CHANNELS {
        reasons.push(format!(
            "canais de máquina insuficientes ({channels_seen}/{CHANNEL_COUNT}; mínimo {MIN_CHANNELS}); faltando: {}",
            missing.join(", ")
        ));
    }
    if !kleene_ok {
        reasons.push("leis de Kleene violadas no ciclo".into());
    }
    if !ecc_selfcheck_ok {
        reasons.push("autoteste Hamming [7,4,3] (encode→decode) falhou".into());
    }
    if (roundtrip_fidelity - 1.0).abs() > 1e-12 {
        reasons.push(format!(
            "round-trip da membrana divergente (fidelidade {roundtrip_fidelity:.6})"
        ));
    }
    if !tryte_roundtrip_ok {
        reasons.push("round-trip de Tryte divergente".into());
    }
    if residual != 0 {
        reasons.push(format!(
            "word de 7 grupos com múltiplos faults (fora do alcance [7,4,3]): síndrome residual {residual}"
        ));
    }
    let reason = if reasons.is_empty() {
        None
    } else {
        Some(reasons.join("; "))
    };
    let invariants_ok = kleene_ok && ecc_selfcheck_ok && tryte_roundtrip_ok && (roundtrip_fidelity - 1.0).abs() < 1e-12;
    let status = if reason.is_some() { "degraded" } else { "operational" };

    let z_json = serde_json::to_string(
        &zscores
            .iter()
            .map(|z| json!(z))
            .collect::<Vec<Value>>(),
    )?;
    let mut snap = CycleSnapshot {
        run_id: run_id.to_string(),
        cycle,
        ts,
        status: status.to_string(),
        channels_seen: channels_seen as u32,
        trits_neg: counts[0],
        trits_zero: counts[1],
        trits_pos: counts[2],
        tmu_ratio,
        entropy_bits,
        checksum,
        tryte_sum,
        syndrome7: u32::from(diag7.syndrome),
        syndrome15: u32::from(diag15.syndrome),
        faulty_groups: faulty_groups as u32,
        faulty_sectors: faulty_sectors as u32,
        ecc_corrected,
        ecc_selfcheck_ok,
        roundtrip_fidelity,
        kleene_ok,
        membrane_norm,
        trits: trits_string(&trits),
        zscores_json: z_json,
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
                        && rows[0].checksum == snap.checksum
                        && rows[0].trits == snap.trits
                        && rows[0].syndrome7 == snap.syndrome7;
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

    // Atualiza a baseline **depois** de medir o ciclo.
    for (idx, value) in values.iter().enumerate() {
        if let Some(v) = value {
            baselines[idx].observe(*v, cfg.ema_alpha);
        }
    }

    let machine = MachineView {
        cores: tel.cores,
        cpu_busy: tel.cpu.map(|c| c.busy),
        ram_used_fraction: tel.mem.map(|m| m.used_fraction()),
        ram_total_mb: tel.mem.map(|m| m.total_mb),
        load1: tel.load.map(|l| l.one),
        load5: tel.load.map(|l| l.five),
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
        channels: rows,
        trits,
        group_trits,
        faulty_group: diag7.faulty_channel,
        faulty_sector: diag15.faulty_channel,
        invariants_ok,
        roundtrip_fidelity,
        parquet_path,
        parquet_verified,
        machine,
        baseline_warmup_channels: warmup,
    })
}

fn store_cycle(
    conn: &Connection,
    outcome: &CycleOutcome,
    ts: f64,
) -> Result<(), ServiceError> {
    let s = &outcome.snap;
    conn.execute(
        "INSERT INTO ternary_cycles (
            run_id, cycle, ts, status, channels_seen, trits_neg, trits_zero, trits_pos,
            tmu_ratio, entropy_bits, checksum, tryte_sum, syndrome7, syndrome15,
            faulty_groups, faulty_sectors, ecc_corrected, ecc_selfcheck_ok,
            roundtrip_fidelity, kleene_ok, membrane_norm, trits, duration_ms,
            parquet_path, reason
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
                   ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25)",
        rusqlite::params![
            s.run_id,
            s.cycle as i64,
            s.ts,
            s.status,
            s.channels_seen as i64,
            s.trits_neg as i64,
            s.trits_zero as i64,
            s.trits_pos as i64,
            s.tmu_ratio,
            s.entropy_bits,
            s.checksum,
            s.tryte_sum,
            s.syndrome7 as i64,
            s.syndrome15 as i64,
            s.faulty_groups as i64,
            s.faulty_sectors as i64,
            i64::from(s.ecc_corrected),
            i64::from(s.ecc_selfcheck_ok),
            s.roundtrip_fidelity,
            i64::from(s.kleene_ok),
            s.membrane_norm,
            s.trits,
            s.duration_ms,
            outcome
                .parquet_path
                .as_ref()
                .map(|p| p.display().to_string()),
            s.reason,
        ],
    )?;

    let cycle = s.cycle as u64;
    let numeric: [(&str, f64); 16] = [
        ("channels_seen", f64::from(s.channels_seen)),
        ("trits_neg", f64::from(s.trits_neg)),
        ("trits_zero", f64::from(s.trits_zero)),
        ("trits_pos", f64::from(s.trits_pos)),
        ("tmu_ratio", s.tmu_ratio),
        ("entropy_bits", s.entropy_bits),
        ("checksum", s.checksum as f64),
        ("tryte_sum", s.tryte_sum as f64),
        ("syndrome7", f64::from(s.syndrome7)),
        ("syndrome15", f64::from(s.syndrome15)),
        ("faulty_groups", f64::from(s.faulty_groups)),
        ("faulty_sectors", f64::from(s.faulty_sectors)),
        ("ecc_corrected", if s.ecc_corrected { 1.0 } else { 0.0 }),
        ("roundtrip_fidelity", s.roundtrip_fidelity),
        ("membrane_norm", s.membrane_norm),
        ("duration_ms", s.duration_ms),
    ];
    for (key, value) in numeric {
        insert_metric(conn, ts, cycle, key, Some(value), None)?;
    }
    insert_metric(conn, ts, cycle, "trits", None, Some(&s.trits))?;
    insert_metric(
        conn,
        ts,
        cycle,
        "kleene_ok",
        None,
        Some(if s.kleene_ok { "true" } else { "false" }),
    )?;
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
        "deadzone_sigma": cfg.deadzone,
        "fault_sigma": cfg.fault_sigma,
        "membrane_dim": cfg.membrane_dim,
        "ema_alpha": cfg.ema_alpha,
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
    let mut channels = Map::new();
    if let Some(out) = outcome {
        for row in &out.channels {
            channels.insert(
                row.name.clone(),
                json!({
                    "value": row.value,
                    "unit": row.unit,
                    "zscore": row.z,
                    "trit": trit_char(row.trit).to_string(),
                    "baseline_samples": row.samples,
                    "source": row.source,
                }),
            );
        }
    }
    let (neg, zero, pos, tmu, entropy, checksum, tryte_sum) = match outcome {
        Some(o) => (
            o.snap.trits_neg,
            o.snap.trits_zero,
            o.snap.trits_pos,
            o.snap.tmu_ratio,
            o.snap.entropy_bits,
            o.snap.checksum,
            o.snap.tryte_sum,
        ),
        None => (0, 0, 0, 0.0, 0.0, 0, 0),
    };
    let (sy7, sy15, fg, fs, corrected, selfcheck) = match outcome {
        Some(o) => (
            o.snap.syndrome7,
            o.snap.syndrome15,
            o.snap.faulty_groups,
            o.snap.faulty_sectors,
            o.snap.ecc_corrected,
            o.snap.ecc_selfcheck_ok,
        ),
        None => (0, 0, 0, 0, false, true),
    };
    let (kleene_ok, fidelity, membrane_norm, channels_seen) = match outcome {
        Some(o) => (
            o.snap.kleene_ok,
            o.snap.roundtrip_fidelity,
            o.snap.membrane_norm,
            o.snap.channels_seen,
        ),
        None => (true, 0.0, 0.0, 0),
    };
    let degraded_reasons: Vec<String> = match outcome {
        Some(o) => o
            .reason
            .as_ref()
            .map(|r| r.split("; ").map(str::to_string).collect())
            .unwrap_or_default(),
        None => reason.map(|r| vec![r.to_string()]).unwrap_or_default(),
    };
    let group_map: Value = match outcome {
        Some(o) => json!(
            o.group_trits
                .iter()
                .enumerate()
                .map(|(i, t)| json!({
                    "group": i,
                    "trit": trit_char(*t).to_string(),
                    "channels": GROUPS[i],
                }))
                .collect::<Vec<Value>>()
        ),
        None => Value::Null,
    };

    json!({
        "substrate": {
            "channels_total": CHANNEL_COUNT,
            "channels_seen": channels_seen,
            "min_channels_operational": MIN_CHANNELS,
            "deadzone_sigma": cfg.deadzone,
            "fault_sigma": cfg.fault_sigma,
            "baseline": {
                "mode": "ema_local_da_maquina",
                "alpha": cfg.ema_alpha,
                "persisted_table": "channel_baseline",
                "note": "calibração vem dos canais desta máquina; nenhum baseline do i5",
            },
            "source": "parsers de /proc + nvidia-smi em omnimind_ternary::telemetry",
            "reason": if outcome.is_none() { json!(no_cycle) } else { Value::Null },
        },
        "channels": Value::Object(channels),
        "trits": {
            "neg": neg,
            "zero": zero,
            "pos": pos,
            "tmu_ratio": metric(json!(tmu), "fraction_0_1", "contagem de Trit::Zero"),
            "entropy_bits": metric(json!(entropy), "bits", "Shannon sobre {-,0,+}"),
            "checksum": metric(json!(checksum), "balanced_ternary_base3", "Σ t_i 3^i"),
            "string": match outcome {
                Some(o) => json!(trits_string(&o.trits)),
                None => Value::Null,
            },
            "source": "omnimind_ternary::trit::Trit",
            "reason": if outcome.is_none() { json!(no_cycle) } else { Value::Null },
        },
        "ecc7": {
            "syndrome": sy7,
            "faulty_group": outcome.and_then(|o| o.faulty_group),
            "faulty_groups": fg,
            "corrected": corrected,
            "encode_selfcheck_ok": selfcheck,
            "data_bits_positions": [3, 5, 6, 7],
            "source": "diagnose_7_channels + decode_hamming_7_4 + encode_hamming_7_4",
        },
        "ecc15": {
            "syndrome": sy15,
            "faulty_sector": outcome.and_then(|o| o.faulty_sector),
            "faulty_sectors": fs,
            "source": "diagnose_15_sectors",
        },
        "groups": group_map,
        "kleene": {
            "consensus": match outcome {
                Some(o) => json!(trit_name(o.group_trits.iter().copied().reduce(|a, b| a.consensus(b)).unwrap_or(Trit::Zero))),
                None => Value::Null,
            },
            "and_all": match outcome {
                Some(o) => json!(trit_name(fold_kleene(&o.group_trits, true))),
                None => Value::Null,
            },
            "or_all": match outcome {
                Some(o) => json!(trit_name(fold_kleene(&o.group_trits, false))),
                None => Value::Null,
            },
            "laws_ok": kleene_ok,
            "source": "Trit::{k_and,k_or,k_not,consensus} + De Morgan",
        },
        "membrane": {
            "dim": cfg.membrane_dim,
            "norm": metric_or_null(Some(membrane_norm), "l2_norm", "encode_trits_to_f32(..., l2_normalize=true)", None),
            "roundtrip_fidelity": metric(json!(fidelity), "fraction_0_1", "decode_f32_to_trits(encode(...))"),
        },
        "trytes": {
            "count": 3,
            "trit_len": Tryte::LEN,
            "sum": metric(json!(tryte_sum), "balanced_ternary_value", "Σ Tryte::to_i16()"),
            "source": "omnimind_ternary::tryte::Tryte",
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
            "gpu_note": "GPU é opcional para o substrato ternário; ausência não degrada o ciclo",
            "baseline_warmup_channels": outcome.map(|o| o.baseline_warmup_channels),
            "source": "omnimind_ternary::telemetry::collect",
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
    let mut baselines = load_baselines(&conn)?;
    let journal = journal_mode(&conn).unwrap_or_else(|| "unknown".into());
    let mut lake = snapshot::scan(&cfg.state_dir);

    let run_id = format!(
        "ternary-{:x}-{:x}",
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
        "[{SERVICE_NAME}] pid={pid} run={run_id} build={} state_dir={} channels={CHANNEL_COUNT} deadzone={} fault_sigma={} membrane_dim={} alpha={} ticks={} interval_ms={}",
        build_id(),
        cfg.state_dir.display(),
        cfg.deadzone,
        cfg.fault_sigma,
        cfg.membrane_dim,
        cfg.ema_alpha,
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
    // Aquece a janela de CPU para o 1º ciclo já ter delta real.
    let _ = meter.sample();
    std::thread::sleep(Duration::from_millis(20));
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
        let outcome = match run_cycle(
            cfg,
            &mut meter,
            &mut baselines,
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
            println!("[{SERVICE_NAME}] ciclo {} não persistido: {err}", outcome.snap.cycle);
        } else {
            lake.partitions += u64::from(outcome.parquet_path.is_some());
            lake.rows += 1;
            if let Some(p) = &outcome.parquet_path {
                lake.last_file = Some(p.clone());
            }
        }
        if let Err(err) = save_baselines(&conn, &baselines, now_epoch()) {
            println!("[{SERVICE_NAME}] baseline não persistida: {err}");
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
            u64::from(outcome.snap.cycle),
            cycle_ok,
            last_error.as_deref(),
            domain,
        );
        // P1-1: keep the inbound integration-bus trace instead of discarding it.
        let bus_sync = omnimind_bus::sync_specialist_doc_with_outcome(
            bus_handle.as_ref(),
            SERVICE_NAME,
            "ternary.trit",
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
            "[{SERVICE_NAME}] cycle={} status={} channels={} trits={} tmu={:.3} H={:.4} ECC7={} ECC15={} fidelity={:.3} parquet_ok={} dur_ms={:.3}",
            outcome.snap.cycle,
            outcome.snap.status,
            outcome.snap.channels_seen,
            outcome.snap.trits,
            outcome.snap.tmu_ratio,
            outcome.snap.entropy_bits,
            outcome.snap.syndrome7,
            outcome.snap.syndrome15,
            outcome.snap.roundtrip_fidelity,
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
    let last: Option<(i64, f64, i64, i64, i64, i64, f64, String)> = conn
        .query_row(
            "SELECT cycle, ts, channels_seen, trits_neg, trits_zero, trits_pos,
                    roundtrip_fidelity, trits
             FROM ternary_cycles ORDER BY cycle DESC LIMIT 1",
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
    let baseline_channels: Option<i64> = conn
        .query_row("SELECT COUNT(*) FROM channel_baseline", [], |r| r.get(0))
        .ok();
    if let Value::Object(map) = doc {
        map.insert(
            "db".into(),
            json!({
                "journal_mode": journal,
                "tables": {
                    "service_runs": table_counts("service_runs"),
                    "service_metrics": table_counts("service_metrics"),
                    "service_state": table_counts("service_state"),
                    "channel_baseline": baseline_channels,
                    "ternary_cycles": table_counts("ternary_cycles"),
                },
                "last_cycle": last.map(|(cycle, ts, seen, neg, zero, pos, fid, trits)| json!({
                    "cycle": cycle,
                    "ts": ts,
                    "channels_seen": seen,
                    "trits_neg": neg,
                    "trits_zero": zero,
                    "trits_pos": pos,
                    "roundtrip_fidelity": fid,
                    "trits": trits,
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
        // Processo vivo ⇒ metrics.json é a fonte fresca; não abrir o WAL
        // (abrir exigiria `-shm` e escreveria no diretório).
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
                .query_row("SELECT COUNT(*) FROM ternary_cycles", [], |r| r.get(0))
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
    use crate::trit::Trit as _Trit;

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
        assert!(parse_args(["--status", "--deadzone", "2"]).is_err());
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
        assert!(parse_args(["--deadzone", "9"]).is_err());
        assert!(parse_args(["--fault-sigma", "0.5"]).is_err());
        assert!(parse_args(["--membrane-dim", "0"]).is_err());
        assert!(parse_args(["--ema-alpha", "0"]).is_err());
        assert!(parse_args(["--nope"]).is_err());
    }

    #[test]
    fn quantitative_core_matches_crate_semantics() {
        assert_eq!(quantize(1.01, 1.0), Trit::Pos);
        assert_eq!(quantize(-1.01, 1.0), Trit::Neg);
        assert_eq!(quantize(0.5, 1.0), Trit::Zero);
        assert_eq!(quantize(-1.0, 1.0), Trit::Zero, "deadzone inclusa");

        let trits = [Trit::Pos, Trit::Zero, Trit::Neg, Trit::Pos, Trit::Pos, Trit::Neg];
        // Checksum: 1 + 0*3 + (-1)*9 + 1*27 + 1*81 + (-1)*243 = -143
        assert_eq!(balanced_checksum(&trits), 1 - 9 + 27 + 81 - 243);
        assert!(kleene_laws_ok(&trits));

        // Entropia máxima ocorre com as três classes equiprováveis.
        let uniform = [Trit::Pos, Trit::Zero, Trit::Neg];
        assert!((trit_entropy(&uniform) - 3.0f64.log2()).abs() < 1e-12);
        let monotone = [Trit::Pos; 5];
        assert_eq!(trit_entropy(&monotone), 0.0);
    }

    #[test]
    fn baseline_behaviour_is_local_and_bounded() {
        let mut b = Baseline::default();
        assert_eq!(b.zscore(1.0), 0.0, "sem amostra não há z-score");
        b.observe(10.0, 0.2);
        assert_eq!(b.samples, 1);
        assert_eq!(b.ema, 10.0);
        b.observe(20.0, 0.2);
        assert!((b.ema - 12.0).abs() < 1e-12);
        assert!(b.zscore(20.0) > 0.0);
        assert!(b.zscore(1e9).abs() <= 12.0, "z-score é limitado");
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
            ..ServiceConfig::default()
        };
        let summary = run(&cfg).expect("run");
        assert_eq!(summary.cycles_total, 3);
        assert_eq!(summary.parquet.partitions, 3);
        assert_eq!(summary.parquet.rows, 3);

        let counts = table_counts(&summary.db_path).unwrap();
        assert_eq!(counts["ternary_cycles"], 3);
        assert!(counts["service_metrics"] >= 3 * 16, "service_metrics: {counts:?}");
        assert_eq!(counts["service_runs"], 1);
        assert_eq!(counts["channel_baseline"], CHANNEL_COUNT as i64);

        let doc: Value =
            serde_json::from_str(&fs::read_to_string(&summary.metrics_path).unwrap()).unwrap();
        assert_eq!(doc["service"], SERVICE_NAME);
        assert_eq!(doc["cycles_total"], 3);
        assert_eq!(doc["last_cycle"], 3);
        assert!(doc["status"].as_str().unwrap() == "operational" || doc["status"].as_str().unwrap() == "degraded");
        assert!(doc["domain"]["trits"]["string"].is_string());
        assert!(doc["domain"]["ecc7"]["syndrome"].is_number());
        assert!(doc["domain"]["membrane"]["roundtrip_fidelity"]["value"]
            .as_f64()
            .unwrap()
            > 0.99);
        assert_eq!(doc["domain"]["parquet"]["partitions"], 3);
        // Coinência do contrato: operational ⇒ degraded_reasons vazio.
        if doc["status"] == "operational" {
            assert_eq!(doc["domain"]["degraded_reasons"].as_array().unwrap().len(), 0);
        }

        let status = read_status(dir.path());
        assert_eq!(status["read_only"], true);
        assert_eq!(status["writes"], 0);
        // In-process, o pid do metrics.json é o do próprio harness (vivo):
        // o status então não abre o WAL e declara isso explicitamente.
        assert_eq!(status["db"]["mode"], "not_opened_service_alive");
        assert_eq!(status["source"], "metrics.json+sqlite");
        // Contagens diretas no DB confirmam o mesmo estado. O modo WAL vem do
        // `service_state` porque leitura `immutable` não abre o WAL.
        let conn = open_read_only(&summary.db_path).unwrap();
        assert_eq!(state_get(&conn, "journal_mode").as_deref(), Some("wal"));
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM ternary_cycles", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 3);
    }

    #[test]
    fn second_run_resumes_baseline_and_cycles() {
        let dir = tempfile::tempdir().unwrap();
        let base = ServiceConfig {
            ticks: 1,
            interval_ms: 0,
            state_dir: dir.path().to_path_buf(),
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
            .query_row("SELECT COUNT(*) FROM ternary_cycles", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 3, "ciclos acumulam entre runs");
        let runs: i64 = conn
            .query_row("SELECT COUNT(*) FROM service_runs", [], |r| r.get(0))
            .unwrap();
        assert_eq!(runs, 2);
        let samples: i64 = conn
            .query_row("SELECT MIN(samples) FROM channel_baseline", [], |r| r.get(0))
            .unwrap();
        assert!(samples >= 3, "baseline acumula amostras: {samples}");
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

    #[test]
    fn _trit_is_public_via_service_import() {
        // Garante que o serviço usa o `Trit` do crate (não uma cópia).
        let t: _Trit = Trit::Pos;
        assert_eq!(t.as_i8(), 1);
    }
}
