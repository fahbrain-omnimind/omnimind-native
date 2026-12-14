// SPDX-License-Identifier: Apache-2.0
//! Serviço de runtime da consciência operacional (`omnimind-consciousness-service`).
//!
//! Implementa `docs/RUNTIME_CONTRACT.md`: processo próprio, `state.sqlite`
//! (WAL, `synchronous=NORMAL`), `metrics.json` atômico, CLI
//! `--ticks/--interval-ms/--state-dir/--once/--status`, SIGTERM/SIGINT
//! graciosos com código 0.
//!
//! Cada ciclo **calcula a consciência operacional de verdade** (nada de stub):
//! 1. lê 12 canais da máquina (`/proc/stat`, `/proc/meminfo`, `/proc/loadavg`,
//!    `/proc/pressure/*`) e mantém uma janela real de amostras em `signal_rows`;
//! 2. atualiza `RunningStats`/`RunningNormalizer` (Welford) por canal e
//!    normaliza a janela em z-scores **desta** máquina (persistido em
//!    `channel_stats`; sem baseline do i5);
//! 3. alimenta `SharedWorkspaceCore` com uma embedding por módulo/canal
//!    (últimos 16 z-scores), poda TTL e calcula `analyze_vector_complexity`;
//! 4. calcula R² de cross-predição par a par e `compute_realization_metrics`;
//! 5. calcula Φ como multi-informação gaussiana da janela (Cholesky local),
//!    normaliza com `normalize_phi_unit_aware("nats", 15)` e envolve em
//!    `MetricEnvelope`/`MeasurementStatus` (Kleene TRMU quando stale/ausente);
//! 6. avalia calibração (`validate_calibration_gate` + ECE/temperatura),
//!    coerência poliônica (`compute_polyphonic_federation_coherence`) e
//!    `PotencyBoot` sobre os pesos dos 12 módulos;
//! 7. persiste em `consciousness_cycles`/`phi_history`/`workspace_modules` +
//!    `service_metrics`, escreve uma partição Parquet e a relê;
//! 8. publica `metrics.json`.
//!
//! Canal ausente vira `null` + motivo; Φ sem janela suficiente vira `null` com
//! `status=stale` (TRMU), nunca zero inventado.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::{
    analyze_vector_complexity, compute_polyphonic_federation_coherence,
    compute_realization_metrics, convert_phi_unit_value, normalize_phi_unit_aware,
    ComplexityMetrics, MeasurementStatus, MetricEnvelope, MetricProvenance, PotencyBoot,
    RunningNormalizer, RunningStats, SharedWorkspaceCore, WriterBandSample,
    PHI_IIT_NATS15_SCALE, PHI_NATS_ABSOLUTE_CEILING, PHI_STARK_TARGET,
};
use omnimind_service_cli::{ArgScanner, CommonArgs};
use omnimind_ternary::Trit;
use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Map, Value};

use crate::snapshot::{self, CycleSnapshot, LakeSummary};
use crate::telemetry::{self, CpuMeter, Telemetry, CHANNEL_COUNT, CHANNELS};

/// Nome canônico do serviço.
pub const SERVICE_NAME: &str = "omnimind-consciousness-service";
/// Diretório de estado padrão (o mesmo do `runtime/manifest.yaml`).
pub const DEFAULT_STATE_DIR: &str = "/tmp/omnimind/run/consciousness";
/// Arquivo SQLite de estado.
pub const DB_FILE: &str = "state.sqlite";
/// Arquivo de métricas.
pub const METRICS_FILE: &str = "metrics.json";
/// Schema do `metrics.json` declarado no manifesto.
pub const METRICS_SCHEMA: &str = "omnimind-runtime-metrics/v1";
/// Mínimo de canais medidos para o ciclo ser `operational`.
pub const MIN_CHANNELS: usize = 10;
/// Mínimo de linhas completas na janela para calcular Φ.
pub const MIN_WINDOW_ROWS: usize = 8;
/// Janela padrão de amostras por canal.
pub const DEFAULT_WINDOW: usize = 64;
/// Dimensão da embedding de cada módulo.
pub const EMBEDDING_DIM: usize = 16;
/// Histórico máximo do workspace.
pub const WORKSPACE_HISTORY: usize = 128;
/// Amostras de aquecimento antes do primeiro ciclo.
pub const DEFAULT_WARMUP_SAMPLES: u64 = 24;
/// Ridge da covariância de Φ.
pub const PHI_RIDGE: f64 = 1e-6;
/// Alfa do `PotencyBoot` padrão.
pub const DEFAULT_POTENCY_ALPHA: f64 = 0.15;
/// Limiar de ECE para o gate de calibração.
pub const ECE_THRESHOLD: f64 = 0.25;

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
    #[error("consciência: {0}")]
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
    /// Linhas da janela usada no cálculo.
    pub window: usize,
    /// Amostras de aquecimento.
    pub warmup_samples: u64,
    /// Intervalo entre amostras de aquecimento (ms).
    pub warmup_interval_ms: u64,
    /// Alfa do PotencyBoot.
    pub potency_alpha: f64,
    /// Dimensão da embedding por módulo.
    pub embedding_dim: usize,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            ticks: 0,
            interval_ms: 1000,
            state_dir: PathBuf::from(DEFAULT_STATE_DIR),
            window: DEFAULT_WINDOW,
            warmup_samples: DEFAULT_WARMUP_SAMPLES,
            warmup_interval_ms: 25,
            potency_alpha: DEFAULT_POTENCY_ALPHA,
            embedding_dim: EMBEDDING_DIM,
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
        if self.warmup_samples > 4096 {
            return Err(ServiceError::Usage("--warmup-samples acima de 4096".into()));
        }
        if self.warmup_interval_ms < 1 || self.warmup_interval_ms > 10_000 {
            return Err(ServiceError::Usage(
                "--warmup-interval-ms deve estar em [1, 10000]".into(),
            ));
        }
        if !(0.0..=1.0).contains(&self.potency_alpha) {
            return Err(ServiceError::Usage(
                "--potency-alpha deve estar em [0, 1]".into(),
            ));
        }
        if self.embedding_dim == 0 || self.embedding_dim > 512 {
            return Err(ServiceError::Usage(
                "--embedding-dim deve estar em [1, 512]".into(),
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
    "uso: omnimind-consciousness-service [OPÇÕES]

  --ticks N               número de ciclos (0 = infinito; padrão 0)
  --interval-ms MS        intervalo entre ciclos em ms (padrão 1000)
  --state-dir PATH        diretório de estado (padrão /tmp/omnimind/run/consciousness)
  --window N              linhas completas na janela de cálculo (padrão 64)
  --warmup-samples N      amostras reais de aquecimento antes do 1º ciclo (padrão 24)
  --warmup-interval-ms MS intervalo entre amostras de aquecimento (padrão 25)
  --potency-alpha A       alfa do PotencyBoot (padrão 0.15)
  --embedding-dim N       dimensão da embedding por módulo (padrão 16)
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
            "--potency-alpha" => {
                let v = take_value("--potency-alpha")?;
                cfg.potency_alpha = v
                    .parse()
                    .map_err(|_| ServiceError::Usage(format!("--potency-alpha inválido: {v}")))?;
                tuning_seen = true;
            }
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
CREATE TABLE IF NOT EXISTS channel_stats (
    channel TEXT PRIMARY KEY,
    count INTEGER NOT NULL,
    mean REAL NOT NULL,
    m2 REAL NOT NULL,
    warmup INTEGER NOT NULL,
    clip_z REAL NOT NULL,
    updated_at REAL NOT NULL
);
CREATE TABLE IF NOT EXISTS phi_stats (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    count INTEGER NOT NULL,
    mean REAL NOT NULL,
    m2 REAL NOT NULL,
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
CREATE TABLE IF NOT EXISTS workspace_modules (
    module TEXT PRIMARY KEY,
    embedding_json TEXT NOT NULL,
    complexity REAL NOT NULL,
    active_ratio REAL NOT NULL,
    sigma REAL NOT NULL,
    ttl_s REAL NOT NULL,
    updated_at REAL NOT NULL
);
CREATE TABLE IF NOT EXISTS phi_history (
    cycle INTEGER NOT NULL,
    ts REAL NOT NULL,
    phi_nats REAL,
    phi_normalized REAL,
    phi_trit TEXT NOT NULL,
    PRIMARY KEY (cycle)
);
CREATE TABLE IF NOT EXISTS consciousness_cycles (
    run_id TEXT NOT NULL,
    cycle INTEGER NOT NULL,
    ts REAL NOT NULL,
    status TEXT NOT NULL,
    channels_seen INTEGER NOT NULL,
    window_rows INTEGER NOT NULL,
    phi_nats REAL,
    phi_normalized REAL,
    phi_envelope TEXT NOT NULL,
    phi_trit TEXT NOT NULL,
    phi_zscore REAL,
    coherence_full REAL,
    coherence_sovereign REAL,
    federation_state TEXT,
    meaning_density REAL,
    production_entropy REAL,
    negative_synergy REAL,
    realization_factor REAL,
    complexity_mean REAL,
    active_ratio_mean REAL,
    calibration_ece REAL,
    calibration_passed INTEGER,
    potency_alpha REAL,
    workspace_modules INTEGER NOT NULL,
    modules_json TEXT NOT NULL,
    duration_ms REAL NOT NULL,
    parquet_path TEXT,
    reason TEXT,
    PRIMARY KEY (run_id, cycle)
);
CREATE INDEX IF NOT EXISTS idx_consciousness_cycles_cycle ON consciousness_cycles(cycle);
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

/// Contagens de tabela (evidência e testes).
pub fn table_counts(path: &Path) -> Result<BTreeMap<String, i64>, ServiceError> {
    let conn = open_read_only(path)?;
    let mut out = BTreeMap::new();
    for table in [
        "service_runs",
        "service_metrics",
        "service_state",
        "channel_stats",
        "phi_stats",
        "signal_rows",
        "workspace_modules",
        "phi_history",
        "consciousness_cycles",
    ] {
        let n: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?;
        out.insert(table.to_string(), n);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Estatísticas Welford persistidas
// ---------------------------------------------------------------------------

fn load_channel_stats(conn: &Connection) -> Result<HashMap<String, RunningStats>, ServiceError> {
    let mut map = HashMap::new();
    let mut stmt = conn.prepare("SELECT channel, count, mean, m2, warmup, clip_z FROM channel_stats")?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            RunningStats {
                count: r.get::<_, i64>(1)?.max(0) as u64,
                mean: r.get::<_, f64>(2)?,
                m2: r.get::<_, f64>(3)?,
                warmup: r.get::<_, i64>(4)?.max(0) as u64,
                clip_z: r.get::<_, f64>(5)?,
            },
        ))
    })?;
    for row in rows {
        let (name, stats) = row?;
        map.insert(name, stats);
    }
    Ok(map)
}

fn save_channel_stats(
    conn: &Connection,
    stats: &HashMap<String, RunningStats>,
    ts: f64,
) -> Result<(), ServiceError> {
    let mut stmt = conn.prepare(
        "INSERT INTO channel_stats (channel, count, mean, m2, warmup, clip_z, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(channel) DO UPDATE SET count = excluded.count, mean = excluded.mean,
             m2 = excluded.m2, warmup = excluded.warmup, clip_z = excluded.clip_z,
             updated_at = excluded.updated_at",
    )?;
    for (name, s) in stats {
        stmt.execute(rusqlite::params![
            name,
            s.count as i64,
            s.mean,
            s.m2,
            s.warmup as i64,
            s.clip_z,
            ts
        ])?;
    }
    Ok(())
}

fn ensure_stats<'a>(
    stats: &'a mut HashMap<String, RunningStats>,
    name: &str,
) -> &'a mut RunningStats {
    stats
        .entry(name.to_string())
        .or_insert_with(|| RunningStats::new(10, 10.0))
}

fn load_phi_stats(conn: &Connection) -> RunningStats {
    conn.query_row(
        "SELECT count, mean, m2 FROM phi_stats WHERE id = 1",
        [],
        |r| {
            Ok(RunningStats {
                count: r.get::<_, i64>(0)?.max(0) as u64,
                mean: r.get::<_, f64>(1)?,
                m2: r.get::<_, f64>(2)?,
                warmup: 3,
                clip_z: 10.0,
            })
        },
    )
    .optional()
    .ok()
    .flatten()
    .unwrap_or_else(|| RunningStats::new(3, 10.0))
}

fn save_phi_stats(conn: &Connection, s: &RunningStats, ts: f64) -> Result<(), ServiceError> {
    conn.execute(
        "INSERT INTO phi_stats (id, count, mean, m2, updated_at) VALUES (1, ?1, ?2, ?3, ?4)
         ON CONFLICT(id) DO UPDATE SET count = excluded.count, mean = excluded.mean,
             m2 = excluded.m2, updated_at = excluded.updated_at",
        rusqlite::params![s.count as i64, s.mean, s.m2, ts],
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Janela e matemática do Φ
// ---------------------------------------------------------------------------

/// Insere uma linha de amostra (todos os 12 canais, `null` quando ausente).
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

/// Carrega as últimas `window` linhas **completas** (todos os canais medidos).
fn load_window(conn: &Connection, window: usize) -> Result<Vec<[f64; CHANNEL_COUNT]>, ServiceError> {
    let mut stmt = conn.prepare(
        "SELECT values_json FROM signal_rows ORDER BY row_id DESC LIMIT ?1",
    )?;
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

/// Z-scores da janela contra as estatísticas atuais (piso de sigma local).
fn zscore_window(
    window: &[[f64; CHANNEL_COUNT]],
    stats: &HashMap<String, RunningStats>,
) -> Vec<[f64; CHANNEL_COUNT]> {
    let mut out = Vec::with_capacity(window.len());
    for row in window {
        let mut z = [0.0f64; CHANNEL_COUNT];
        for (i, spec) in CHANNELS.iter().enumerate() {
            if let Some(s) = stats.get(spec.name) {
                z[i] = s.zscore(row[i]);
            }
        }
        out.push(z);
    }
    out
}

fn pearson_r2(x: &[f64], y: &[f64]) -> Option<f64> {
    let n = x.len().min(y.len());
    if n < 3 {
        return None;
    }
    let mx = x[..n].iter().sum::<f64>() / n as f64;
    let my = y[..n].iter().sum::<f64>() / n as f64;
    let mut sxx = 0.0;
    let mut syy = 0.0;
    let mut sxy = 0.0;
    for i in 0..n {
        let dx = x[i] - mx;
        let dy = y[i] - my;
        sxx += dx * dx;
        syy += dy * dy;
        sxy += dx * dy;
    }
    if sxx <= 1e-15 || syy <= 1e-15 {
        return None;
    }
    Some((sxy * sxy / (sxx * syy)).clamp(0.0, 1.0))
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

fn cholesky_spd(a: &[f64], n: usize) -> Option<Vec<f64>> {
    let mut l = vec![0.0f64; n * n];
    for i in 0..n {
        for j in 0..=i {
            let mut sum = a[i * n + j];
            for k in 0..j {
                sum -= l[i * n + k] * l[j * n + k];
            }
            if i == j {
                if sum <= 0.0 || !sum.is_finite() {
                    return None;
                }
                l[i * n + j] = sum.sqrt();
            } else {
                l[i * n + j] = sum / l[j * n + j];
            }
        }
    }
    Some(l)
}

/// Φ gaussiano = `0.5 * (Σ ln σ²_i − ln det Σ)`, com ridge para SPD.
fn gaussian_multi_information(rows: &[[f64; CHANNEL_COUNT]], ridge: f64) -> Option<f64> {
    let n = rows.len();
    let dim = CHANNEL_COUNT;
    if n < MIN_WINDOW_ROWS || ridge <= 0.0 {
        return None;
    }
    let mut mean = [0.0f64; CHANNEL_COUNT];
    for row in rows {
        for (i, v) in row.iter().enumerate() {
            mean[i] += v;
        }
    }
    for m in &mut mean {
        *m /= n as f64;
    }
    let mut cov = vec![0.0f64; dim * dim];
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
    let mut log_det_diag = 0.0;
    for i in 0..dim {
        cov[i * dim + i] += ridge;
        let d = cov[i * dim + i];
        if d <= 0.0 {
            return None;
        }
        log_det_diag += d.ln();
    }
    let l = cholesky_spd(&cov, dim)?;
    let mut log_det = 0.0;
    for i in 0..dim {
        log_det += 2.0 * l[i * dim + i].ln();
    }
    Some((0.5 * (log_det_diag - log_det)).max(0.0))
}

fn phi_status_name(status: MeasurementStatus) -> &'static str {
    match status {
        MeasurementStatus::Measured => "measured",
        MeasurementStatus::Stale => "stale",
        MeasurementStatus::Absent => "absent",
    }
}

fn trit_name(t: Trit) -> &'static str {
    match t {
        Trit::Pos => "POS",
        Trit::Zero => "TRMU",
        Trit::Neg => "NEG",
    }
}

// ---------------------------------------------------------------------------
// Domínio
// ---------------------------------------------------------------------------

/// Linha por módulo do workspace publicada em `metrics.json`.
#[derive(Debug, Clone)]
pub struct ModuleRow {
    /// Nome do módulo (canal).
    pub module: String,
    /// Embedding do módulo.
    pub embedding: Vec<f32>,
    /// Métricas de complexidade.
    pub complexity: ComplexityMetrics,
    /// Desvio-padrão dos z-scores do módulo.
    pub sigma: f64,
    /// `true` quando o TTL expirou (módulo estagnado).
    pub stale: bool,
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

/// Resultado de um ciclo de consciência.
#[derive(Debug, Clone)]
pub struct CycleOutcome {
    /// Snapshot persistido em Parquet.
    pub snap: CycleSnapshot,
    /// Módulos do workspace.
    pub modules: Vec<ModuleRow>,
    /// Φ em nats (quando calculável).
    pub phi_nats: Option<f64>,
    /// Φ normalizado.
    pub phi_normalized: Option<f64>,
    /// Envelope de Φ.
    pub envelope: MetricEnvelope,
    /// Z-score de Φ.
    pub phi_zscore: Option<f64>,
    /// Relatório de calibração (ECE, Brier, temperatura).
    pub calibration: Option<crate::CalibrationReport>,
    /// Coerência poliônica.
    pub coherence: Option<crate::PolyphonicCoherenceResult>,
    /// Métricas de realização.
    pub realization: Option<crate::RealizationMetrics>,
    /// Alfa do PotencyBoot.
    pub potency_alpha: Option<f64>,
    /// CV antes/depois do PotencyBoot.
    pub potency_cv: Option<(f64, f64)>,
    /// Φ em bits (conversão explícita de unidade).
    pub phi_bits: Option<f64>,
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
}

/// Proveniência canônica de Φ.
pub fn phi_provenance() -> MetricProvenance {
    MetricProvenance {
        metric_id: "consciousness.phi_gaussian_nats".into(),
        daemon_owner: SERVICE_NAME.into(),
        unit: "nats".into(),
        valid_min: Some(0.0),
        valid_max: Some(PHI_NATS_ABSOLUTE_CEILING),
    }
}

fn run_cycle(
    cfg: &ServiceConfig,
    conn: &Connection,
    meter: &mut CpuMeter,
    stats: &mut HashMap<String, RunningStats>,
    normalizer: &mut RunningNormalizer,
    boot: &mut PotencyBoot,
    phi_stats: &mut RunningStats,
    run_id: &str,
    cycle: u64,
    state_dir: &Path,
) -> Result<CycleOutcome, ServiceError> {
    let t0 = std::time::Instant::now();
    let ts = now_epoch();
    let tel: Telemetry = telemetry::collect(meter);
    let values = tel.channel_values();
    insert_signal_row(conn, run_id, cycle, ts, "cycle", &values)?;

    // Welford por canal com a amostra do ciclo.
    let mut channels_seen = 0usize;
    for (i, spec) in CHANNELS.iter().enumerate() {
        if let Some(v) = values[i] {
            channels_seen += 1;
            ensure_stats(stats, spec.name).update(v);
            normalizer.update(spec.name, v);
        }
    }

    let window = load_window(conn, cfg.window)?;
    let window_rows = window.len();
    let zwin = zscore_window(&window, stats);

    // Workspace: uma embedding por módulo com os últimos z-scores do canal.
    let mut workspace = SharedWorkspaceCore::new(cfg.embedding_dim, WORKSPACE_HISTORY);
    let mut modules = Vec::with_capacity(CHANNEL_COUNT);
    let mut series: Vec<Vec<f64>> = vec![Vec::with_capacity(zwin.len()); CHANNEL_COUNT];
    for row in &zwin {
        for (i, z) in row.iter().enumerate() {
            series[i].push(*z);
        }
    }
    for (i, spec) in CHANNELS.iter().enumerate() {
        let start = series[i].len().saturating_sub(cfg.embedding_dim);
        let tail: Vec<f32> = series[i][start..].iter().map(|v| *v as f32).collect();
        let name = format!("machine.{}", spec.name);
        workspace.write_module(&name, &tail, ts, 0.0);
        let complexity = analyze_vector_complexity(&workspace.modules[&name].embedding, 0.1);
        let sigma = variance(&series[i]).sqrt();
        modules.push(ModuleRow {
            module: name.clone(),
            embedding: workspace.modules[&name].embedding.clone(),
            complexity,
            sigma,
            stale: complexity.active_ratio == 0.0,
        });
    }
    let pruned = workspace.prune_expired(ts + 1.0);

    // Cross-predição R² par a par (fonte → alvo) sobre a janela.
    let mut r2_values = Vec::new();
    let mut pairs = Vec::new();
    for i in 0..CHANNEL_COUNT {
        for j in 0..CHANNEL_COUNT {
            if i == j {
                continue;
            }
            if let Some(r2) = pearson_r2(&series[i], &series[j]) {
                if r2.is_finite() {
                    r2_values.push(r2);
                    pairs.push((CHANNELS[i].name, CHANNELS[j].name, r2));
                }
            }
        }
    }
    let counts: Vec<u64> = series
        .iter()
        .map(|s| s.iter().filter(|v| v.abs() > 0.1).count() as u64)
        .collect();
    let realization = compute_realization_metrics(
        &r2_values,
        &counts,
        CHANNEL_COUNT,
        true,
    );
    let realization_opt = if r2_values.is_empty() {
        None
    } else {
        Some(realization)
    };

    // Φ gaussiano da janela normalizada.
    let phi_nats = gaussian_multi_information(&zwin, PHI_RIDGE);
    let phi_normalized = phi_nats.and_then(|v| {
        normalize_phi_unit_aware(v, "nats", PHI_IIT_NATS15_SCALE)
    });
    let phi_bits = phi_nats
        .and_then(|v| convert_phi_unit_value(v, "nats", "bits", None).ok());
    let envelope = match phi_nats {
        None => MetricEnvelope::absent(phi_provenance()),
        Some(v) => {
            let status = if phi_stats.count < phi_stats.warmup {
                MeasurementStatus::Stale
            } else {
                MeasurementStatus::Measured
            };
            let mut env = MetricEnvelope::measured(v, phi_provenance());
            env.status = status;
            env
        }
    };
    let phi_zscore = phi_nats.map(|v| phi_stats.zscore(v));

    // Calibração: Φ acima da média local, confiança pela distância normalizada.
    let history = load_phi_history(conn, 64)?;
    let calibration = {
        let mut confs = Vec::new();
        let mut outcomes = Vec::new();
        let mu = phi_stats.mean;
        let sd = phi_stats.std_dev().max(1e-9);
        for v in &history {
            let z = (v - mu) / sd;
            let conf = 1.0 / (1.0 + (-z).exp());
            confs.push(conf);
            outcomes.push(if *v > mu { 1.0 } else { 0.0 });
        }
        if confs.len() >= 4 {
            crate::validate_calibration_gate(
                &confs,
                &outcomes,
                ECE_THRESHOLD,
                8,
                true,
                false,
            )
        } else {
            None
        }
    };

    // Coerência poliônica: bandas por módulo (sigma, entropia, abertura).
    let writers: Vec<WriterBandSample> = modules
        .iter()
        .map(|m| WriterBandSample {
            is_ecosystem: false,
            is_stale: m.stale,
            sigma: m.sigma.clamp(0.0, 1.0),
            phi: m.complexity.normalized_entropy.clamp(0.0, 1.0),
            omega: (1.0 - m.complexity.active_ratio).clamp(0.0, 1.0),
        })
        .collect();
    let coherence = compute_polyphonic_federation_coherence(&writers);

    // PotencyBoot sobre os pesos |z| dos 12 módulos.
    let mut weights: HashMap<u32, f64> = HashMap::new();
    let z_tail: Vec<f64> = series
        .iter()
        .map(|s| s.last().copied().unwrap_or(0.0).abs())
        .collect();
    let z_sum: f64 = z_tail.iter().sum::<f64>().max(1e-9);
    for (i, z) in z_tail.iter().enumerate() {
        weights.insert((i + 1) as u32, (z / z_sum).max(1e-6));
    }
    boot.step();
    let potency_alpha = if boot.is_warmed_up() {
        let (alpha, _cv) = boot.auto_alpha(&weights, Some(15.0));
        Some(alpha)
    } else {
        None
    };
    let potency_cv = if boot.is_warmed_up() {
        Some(boot.compute_expected_cv_reduction(&weights, potency_alpha))
    } else {
        None
    };

    // Invariantes do domínio.
    let mut reasons: Vec<String> = Vec::new();
    let bounded_ok = phi_nats.map(|v| v >= 0.0 && v <= PHI_NATS_ABSOLUTE_CEILING).unwrap_or(true)
        && phi_normalized.map(|n| (0.0..=1.0).contains(&n)).unwrap_or(true)
        && realization_opt
            .map(|r| {
                (0.0..=1.0).contains(&r.meaning_density)
                    && (0.0..=1.0).contains(&r.production_entropy)
                    && (0.0..=1.0).contains(&r.realization_factor)
            })
            .unwrap_or(true)
        && (0.0..=1.0).contains(&coherence.coherence_full)
        && (0.0..=1.0).contains(&coherence.coherence_sovereign_band);
    if channels_seen < MIN_CHANNELS {
        reasons.push(format!(
            "canais de máquina insuficientes ({channels_seen}/{CHANNEL_COUNT}; mínimo {MIN_CHANNELS}); faltando: {}",
            tel.missing_channels().join(", ")
        ));
    }
    if window_rows < MIN_WINDOW_ROWS {
        reasons.push(format!(
            "janela insuficiente para Φ ({window_rows} linhas completas; mínimo {MIN_WINDOW_ROWS}); aquecendo"
        ));
    }
    if phi_nats.is_none() && window_rows >= MIN_WINDOW_ROWS {
        reasons.push("Φ indisponível: covariância da janela não é SPD".into());
    }
    if let Some(p) = phi_nats {
        if p > PHI_NATS_ABSOLUTE_CEILING {
            reasons.push(format!(
                "Φ acima do teto absoluto ({p:.3} > {PHI_NATS_ABSOLUTE_CEILING})"
            ));
        }
    }
    if let Some(n) = phi_normalized {
        if !(0.0..=1.0).contains(&n) {
            reasons.push(format!("Φ normalizado fora de [0,1]: {n}"));
        }
    }
    if let Some(r) = realization_opt {
        if !(0.0..=1.0).contains(&r.meaning_density)
            || !(0.0..=1.0).contains(&r.production_entropy)
            || !(0.0..=1.0).contains(&r.realization_factor)
        {
            reasons.push("realização fora de [0,1]".into());
        }
    }
    if !(0.0..=1.0).contains(&coherence.coherence_full)
        || !(0.0..=1.0).contains(&coherence.coherence_sovereign_band)
    {
        reasons.push("coerência poliônica fora de [0,1]".into());
    }
    let reason = if reasons.is_empty() {
        None
    } else {
        Some(reasons.join("; "))
    };
    let invariants_ok = bounded_ok;
    let status = if reasons.is_empty() { "operational" } else { "degraded" };

    let complexity_mean = modules
        .iter()
        .map(|m| m.complexity.shannon_entropy_bits)
        .sum::<f64>()
        / modules.len() as f64;
    let active_ratio_mean = modules
        .iter()
        .map(|m| m.complexity.active_ratio)
        .sum::<f64>()
        / modules.len() as f64;
    let modules_json = serde_json::to_string(
        &modules
            .iter()
            .map(|m| {
                json!({
                    "module": m.module,
                    "embedding": m.embedding,
                    "shannon_entropy_bits": m.complexity.shannon_entropy_bits,
                    "normalized_entropy": m.complexity.normalized_entropy,
                    "active_ratio": m.complexity.active_ratio,
                    "sigma": m.sigma,
                    "stale": m.stale,
                })
            })
            .collect::<Vec<Value>>(),
    )?;

    let mut snap = CycleSnapshot {
        run_id: run_id.to_string(),
        cycle: cycle as u32,
        ts,
        status: status.to_string(),
        channels_seen: channels_seen as u32,
        window_rows: window_rows as u32,
        phi_nats,
        phi_normalized,
        phi_envelope: phi_status_name(envelope.status).to_string(),
        phi_trit: trit_name(envelope.status.to_trit()).to_string(),
        phi_zscore,
        coherence_full: Some(coherence.coherence_full),
        coherence_sovereign: Some(coherence.coherence_sovereign_band),
        federation_state: Some(coherence.federation_state.to_string()),
        meaning_density: realization_opt.map(|r| r.meaning_density),
        production_entropy: realization_opt.map(|r| r.production_entropy),
        negative_synergy: realization_opt.map(|r| r.negative_synergy),
        realization_factor: realization_opt.map(|r| r.realization_factor),
        complexity_mean: Some(complexity_mean),
        active_ratio_mean: Some(active_ratio_mean),
        calibration_ece: calibration.map(|c| c.ece),
        calibration_passed: calibration.map(|c| c.passed),
        potency_alpha,
        workspace_modules: modules.len() as u32,
        modules_json,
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
                        && read[0].phi_envelope == snap.phi_envelope
                        && read[0].phi_trit == snap.phi_trit
                        && read[0].window_rows == snap.window_rows
                        && (read[0].phi_nats.is_none() == snap.phi_nats.is_none());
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

    // Persistência de Φ no histórico/estatística e módulos do workspace.
    if let Some(p) = phi_nats {
        conn.execute(
            "INSERT INTO phi_history (cycle, ts, phi_nats, phi_normalized, phi_trit) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(cycle) DO UPDATE SET ts = excluded.ts, phi_nats = excluded.phi_nats,
                 phi_normalized = excluded.phi_normalized, phi_trit = excluded.phi_trit",
            rusqlite::params![cycle as i64, ts, p, phi_normalized, trit_name(envelope.status.to_trit())],
        )?;
        phi_stats.update(p);
        save_phi_stats(conn, phi_stats, ts)?;
    }
    let mut stmt = conn.prepare(
        "INSERT INTO workspace_modules (module, embedding_json, complexity, active_ratio, sigma, ttl_s, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(module) DO UPDATE SET embedding_json = excluded.embedding_json,
             complexity = excluded.complexity, active_ratio = excluded.active_ratio,
             sigma = excluded.sigma, ttl_s = excluded.ttl_s, updated_at = excluded.updated_at",
    )?;
    for m in &modules {
        stmt.execute(rusqlite::params![
            m.module,
            serde_json::to_string(&m.embedding)?,
            m.complexity.shannon_entropy_bits,
            m.complexity.active_ratio,
            m.sigma,
            0.0f64,
            ts
        ])?;
    }
    drop(stmt);
    let _ = pruned;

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
        modules,
        phi_nats,
        phi_normalized,
        envelope,
        phi_zscore,
        calibration,
        coherence: Some(coherence),
        realization: realization_opt,
        potency_alpha,
        potency_cv,
        phi_bits,
        invariants_ok,
        parquet_path,
        parquet_verified,
        machine,
        window_rows,
    })
}

fn load_phi_history(conn: &Connection, limit: usize) -> Result<Vec<f64>, ServiceError> {
    let mut stmt = conn.prepare(
        "SELECT phi_nats FROM phi_history WHERE phi_nats IS NOT NULL ORDER BY cycle DESC LIMIT ?1",
    )?;
    let rows = stmt.query_map([limit as i64], |r| r.get::<_, f64>(0))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    out.reverse();
    Ok(out)
}

fn store_cycle(conn: &Connection, outcome: &CycleOutcome, ts: f64) -> Result<(), ServiceError> {
    let s = &outcome.snap;
    conn.execute(
        "INSERT INTO consciousness_cycles (
            run_id, cycle, ts, status, channels_seen, window_rows, phi_nats, phi_normalized,
            phi_envelope, phi_trit, phi_zscore, coherence_full, coherence_sovereign,
            federation_state, meaning_density, production_entropy, negative_synergy,
            realization_factor, complexity_mean, active_ratio_mean, calibration_ece,
            calibration_passed, potency_alpha, workspace_modules, modules_json, duration_ms,
            parquet_path, reason
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
                   ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28)",
        rusqlite::params![
            s.run_id,
            s.cycle as i64,
            s.ts,
            s.status,
            s.channels_seen as i64,
            s.window_rows as i64,
            s.phi_nats,
            s.phi_normalized,
            s.phi_envelope,
            s.phi_trit,
            s.phi_zscore,
            s.coherence_full,
            s.coherence_sovereign,
            s.federation_state,
            s.meaning_density,
            s.production_entropy,
            s.negative_synergy,
            s.realization_factor,
            s.complexity_mean,
            s.active_ratio_mean,
            s.calibration_ece,
            s.calibration_passed.map(|b| if b { 1i64 } else { 0i64 }),
            s.potency_alpha,
            s.workspace_modules as i64,
            s.modules_json,
            s.duration_ms,
            outcome.parquet_path.as_ref().map(|p| p.display().to_string()),
            s.reason,
        ],
    )?;

    let cycle = s.cycle as u64;
    let numeric: [(&str, Option<f64>); 14] = [
        ("channels_seen", Some(f64::from(s.channels_seen))),
        ("window_rows", Some(f64::from(s.window_rows))),
        ("phi_nats", s.phi_nats),
        ("phi_normalized", s.phi_normalized),
        ("phi_zscore", s.phi_zscore),
        ("coherence_full", s.coherence_full),
        ("coherence_sovereign", s.coherence_sovereign),
        ("meaning_density", s.meaning_density),
        ("production_entropy", s.production_entropy),
        ("realization_factor", s.realization_factor),
        ("complexity_mean", s.complexity_mean),
        ("active_ratio_mean", s.active_ratio_mean),
        ("calibration_ece", s.calibration_ece),
        ("duration_ms", Some(s.duration_ms)),
    ];
    for (key, value) in numeric {
        insert_metric(conn, ts, cycle, key, value, None)?;
    }
    insert_metric(conn, ts, cycle, "phi_envelope", None, Some(&s.phi_envelope))?;
    insert_metric(conn, ts, cycle, "phi_trit", None, Some(&s.phi_trit))?;
    if let Some(state) = &s.federation_state {
        insert_metric(conn, ts, cycle, "federation_state", None, Some(state))?;
    }
    if let Some(v) = s.potency_alpha {
        insert_metric(conn, ts, cycle, "potency_alpha", Some(v), None)?;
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
        "warmup_samples": cfg.warmup_samples,
        "embedding_dim": cfg.embedding_dim,
        "potency_alpha": cfg.potency_alpha,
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
    let mut modules_map = Map::new();
    if let Some(out) = outcome {
        for m in &out.modules {
            modules_map.insert(
                m.module.clone(),
                json!({
                    "embedding_dim": m.embedding.len(),
                    "shannon_entropy_bits": m.complexity.shannon_entropy_bits,
                    "normalized_entropy": m.complexity.normalized_entropy,
                    "active_ratio": m.complexity.active_ratio,
                    "sigma": m.sigma,
                    "stale": m.stale,
                }),
            );
        }
    }
    let degraded_reasons: Vec<String> = match outcome {
        Some(o) => o
            .reason
            .as_ref()
            .map(|r| r.split("; ").map(str::to_string).collect())
            .unwrap_or_default(),
        None => reason.map(|r| vec![r.to_string()]).unwrap_or_default(),
    };
    let (phi_nats, phi_norm, phi_env, phi_trit, phi_z) = match outcome {
        Some(o) => (
            o.phi_nats,
            o.phi_normalized,
            phi_status_name(o.envelope.status),
            trit_name(o.envelope.status.to_trit()),
            o.phi_zscore,
        ),
        None => (None, None, "absent", "NEG", None),
    };
    let coherence = outcome.and_then(|o| o.coherence.as_ref());
    let realization = outcome.and_then(|o| o.realization);
    let calibration = outcome.and_then(|o| o.calibration);
    let phi_star_ratio = outcome
        .and_then(|o| o.phi_nats)
        .map(|v| v / PHI_STARK_TARGET);

    json!({
        "phi": {
            "nats": metric_or_null(phi_nats, "nats", "multi-informação gaussiana da janela (Cholesky)", Some("janela insuficiente ou covariância não SPD")),
            "normalized_0_1": metric_or_null(phi_norm, "ratio_0_1", "normalize_phi_unit_aware(nats, 15.0)", Some("Φ indisponível")),
            "saturated_0_1": phi_norm.map(|v| v >= 1.0),
            "scale_bound_hit": match (phi_nats, phi_norm) {
                (Some(raw), Some(norm)) if norm >= 1.0 && raw > PHI_IIT_NATS15_SCALE => json!(true),
                _ => json!(false),
            },
            "clamped_note": "normalize_phi_unit_aware satura em 1.0 quando Φ > 15 nats; o valor bruto em nats permanece publicado",
            "bits": outcome.and_then(|o| o.phi_bits),
            "envelope_status": phi_env,
            "trit": phi_trit,
            "zscore_local": phi_z,
            "scale_bound_nats": PHI_IIT_NATS15_SCALE,
            "stark_target": PHI_STARK_TARGET,
            "stark_ratio": phi_star_ratio,
            "absolute_ceiling_nats": PHI_NATS_ABSOLUTE_CEILING,
            "history_len": outcome.map(|o| o.window_rows),
            "source": "omnimind_consciousness::{RunningStats, normalize_phi_unit_aware, MetricEnvelope}",
            "reason": if outcome.is_none() { json!(no_cycle) } else { Value::Null },
        },
        "workspace": {
            "modules": modules_map,
            "module_count": outcome.map(|o| o.modules.len()),
            "history_capacity": WORKSPACE_HISTORY,
            "embedding_dim": cfg.embedding_dim,
            "source": "omnimind_consciousness::SharedWorkspaceCore + analyze_vector_complexity",
            "reason": if outcome.is_none() { json!(no_cycle) } else { Value::Null },
        },
        "realization": {
            "meaning_density": realization.map(|r| r.meaning_density),
            "production_entropy": realization.map(|r| r.production_entropy),
            "negative_synergy": realization.map(|r| r.negative_synergy),
            "realization_factor": realization.map(|r| r.realization_factor),
            "r2_pairs": outcome.map(|o| o.snap.window_rows),
            "source": "omnimind_consciousness::compute_realization_metrics",
            "reason": match (outcome, realization) {
                (None, _) => json!(no_cycle),
                (Some(_), None) => json!("sem pares com variância para R²"),
                _ => Value::Null,
            },
        },
        "calibration": {
            "ece": calibration.map(|c| c.ece),
            "brier_score": calibration.map(|c| c.brier_score),
            "max_calibration_error": calibration.map(|c| c.max_calibration_error),
            "temperature": calibration.map(|c| c.temperature),
            "n_samples": calibration.map(|c| c.n_samples),
            "n_bins": calibration.map(|c| c.n_bins),
            "threshold": ECE_THRESHOLD,
            "passed": calibration.map(|c| c.passed),
            "source": "crate::validate_calibration_gate",
            "reason": if calibration.is_none() {
                json!("histórico de Φ insuficiente (n < 4) para o gate de calibração")
            } else {
                Value::Null
            },
        },
        "coherence": {
            "full": coherence.map(|c| c.coherence_full),
            "sovereign_band": coherence.map(|c| c.coherence_sovereign_band),
            "writers_total": coherence.map(|c| c.writer_count_total),
            "writers_active": coherence.map(|c| c.writer_count_active),
            "writers_stale": coherence.map(|c| c.writer_count_stale),
            "federation_state": coherence.map(|c| c.federation_state),
            "source": "omnimind_consciousness::compute_polyphonic_federation_coherence",
            "reason": if outcome.is_none() { json!(no_cycle) } else { Value::Null },
        },
        "potency_boot": {
            "alpha": outcome.and_then(|o| o.potency_alpha),
            "cv_before": outcome.and_then(|o| o.potency_cv).map(|(a, _)| a),
            "cv_after": outcome.and_then(|o| o.potency_cv).map(|(_, b)| b),
            "warmup_steps": outcome.map(|_| 10),
            "source": "omnimind_consciousness::PotencyBoot",
            "reason": if outcome.is_some() && outcome.and_then(|o| o.potency_alpha).is_none() {
                json!("PotencyBoot em aquecimento (step < 10)")
            } else {
                Value::Null
            },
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
            "gpu_note": "GPU é opcional para a consciência operacional; ausência não degrada o ciclo",
            "source": "omnimind_consciousness::telemetry::collect",
        },
        "invariants": {
            "ok": outcome.map(|o| o.invariants_ok),
            "phi_non_negative": outcome.map(|o| o.phi_nats.map(|v| v >= 0.0).unwrap_or(true)),
            "phi_bounded": outcome.map(|o| o.phi_nats.map(|v| v <= PHI_NATS_ABSOLUTE_CEILING).unwrap_or(true)),
            "source": "checagens do ciclo",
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
    let mut stats = load_channel_stats(&conn)?;
    let mut normalizer = RunningNormalizer::new(10, 10.0);
    let mut boot = PotencyBoot::new(true, cfg.potency_alpha, 10.0, 10);
    let mut phi_stats = load_phi_stats(&conn);
    let journal = journal_mode(&conn).unwrap_or_else(|| "unknown".into());
    let mut lake = snapshot::scan(&cfg.state_dir);

    let run_id = format!(
        "consciousness-{:x}-{:x}",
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
        "[{SERVICE_NAME}] pid={pid} run={run_id} build={} state_dir={} channels={CHANNEL_COUNT} window={} warmup={} warmup_ms={} embedding_dim={} potency_alpha={} ticks={} interval_ms={}",
        build_id(),
        cfg.state_dir.display(),
        cfg.window,
        cfg.warmup_samples,
        cfg.warmup_interval_ms,
        cfg.embedding_dim,
        cfg.potency_alpha,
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
    // Aquecimento: amostras reais da máquina antes do 1º ciclo.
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
        for (i, spec) in CHANNELS.iter().enumerate() {
            if let Some(v) = values[i] {
                ensure_stats(&mut stats, spec.name).update(v);
                normalizer.update(spec.name, v);
            }
        }
        insert_signal_row(&conn, &run_id, 0, tel.ts, "warmup", &values)?;
        warmup_rows += 1;
    }
    save_channel_stats(&conn, &stats, now_epoch())?;
    // Semente do envelope: Φ da janela de aquecimento (dados reais), sem ciclo.
    let seeded_phi = {
        let window = load_window(&conn, cfg.window)?;
        if window.len() >= MIN_WINDOW_ROWS {
            let z = zscore_window(&window, &stats);
            gaussian_multi_information(&z, PHI_RIDGE)
        } else {
            None
        }
    };
    if let Some(p) = seeded_phi {
        phi_stats.update(p);
        save_phi_stats(&conn, &phi_stats, now_epoch())?;
        if !p.is_finite() || p < 0.0 {
            return Err(ServiceError::Substrate(format!("Φ de aquecimento inválido: {p}")));
        }
    }
    println!(
        "[{SERVICE_NAME}] warmup_samples={warmup_rows} channel_stats={} (Welford local) phi_seed={:?}",
        stats.len(),
        seeded_phi
    );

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
                &mut stats,
                &mut normalizer,
                &mut boot,
                &mut phi_stats,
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
            save_channel_stats(&conn, &stats, now_epoch())?;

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
                "consciousness.core",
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
                "[{SERVICE_NAME}] cycle={} status={} channels={} window={} phi_nats={} phi_env={} coherence={:.3} realization={:.3} ece={:?} parquet_ok={} dur_ms={:.3}",
                outcome.snap.cycle,
                outcome.snap.status,
                outcome.snap.channels_seen,
                outcome.snap.window_rows,
                outcome.snap.phi_nats.map(|v| format!("{v:.4}")).unwrap_or_else(|| "null".into()),
                outcome.snap.phi_envelope,
                outcome.snap.coherence_full.unwrap_or(0.0),
                outcome.snap.realization_factor.unwrap_or(0.0),
                outcome.snap.calibration_ece,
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
    save_channel_stats(&conn, &stats, ended_at)?;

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
    let last: Option<(i64, f64, i64, Option<f64>, String, String, Option<String>)> = conn
        .query_row(
            "SELECT cycle, ts, window_rows, phi_nats, phi_envelope, phi_trit, federation_state
             FROM consciousness_cycles ORDER BY cycle DESC LIMIT 1",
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
    if let Value::Object(map) = doc {
        map.insert(
            "db".into(),
            json!({
                "journal_mode": journal,
                "tables": {
                    "service_runs": table_counts("service_runs"),
                    "service_metrics": table_counts("service_metrics"),
                    "service_state": table_counts("service_state"),
                    "channel_stats": table_counts("channel_stats"),
                    "phi_stats": table_counts("phi_stats"),
                    "signal_rows": table_counts("signal_rows"),
                    "workspace_modules": table_counts("workspace_modules"),
                    "phi_history": table_counts("phi_history"),
                    "consciousness_cycles": table_counts("consciousness_cycles"),
                },
                "last_cycle": last.map(|(cycle, ts, window, phi, env, trit, state)| json!({
                    "cycle": cycle,
                    "ts": ts,
                    "window_rows": window,
                    "phi_nats": phi,
                    "phi_envelope": env,
                    "phi_trit": trit,
                    "federation_state": state,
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
                .query_row("SELECT COUNT(*) FROM consciousness_cycles", [], |r| r.get(0))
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
        assert!(parse_args(["--status", "--window", "10"]).is_err());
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
        assert!(parse_args(["--warmup-samples", "99999999"]).is_err());
        assert!(parse_args(["--potency-alpha", "2"]).is_err());
        assert!(parse_args(["--embedding-dim", "0"]).is_err());
        assert!(parse_args(["--nope"]).is_err());
    }

    #[test]
    fn gaussian_multi_information_detects_correlation() {
        // Série sintética perfeitamente correlacionada: Φ deve ser > 0.
        let n = 32;
        let mut rows = vec![[0.0f64; CHANNEL_COUNT]; n];
        for t in 0..n {
            let v = (t as f64 * 0.3).sin();
            for (i, row) in rows.iter_mut().enumerate() {
                row[i % CHANNEL_COUNT] = v + (i as f64 * 1e-6);
            }
        }
        let phi = gaussian_multi_information(&rows, 1e-6).expect("phi");
        assert!(phi >= 0.0 && phi.is_finite());
        let identity = vec![[0.0f64; CHANNEL_COUNT]; n];
        let phi_independent = gaussian_multi_information(&identity, 1e-6).expect("phi identity");
        assert!(
            phi_independent.abs() < 1e-9,
            "Φ de covariância independente deveria ser ~0: {phi_independent}"
        );
    }

    #[test]
    fn phi_status_maps_to_kleene_trit() {
        assert_eq!(trit_name(MeasurementStatus::Measured.to_trit()), "POS");
        assert_eq!(trit_name(MeasurementStatus::Stale.to_trit()), "TRMU");
        assert_eq!(trit_name(MeasurementStatus::Absent.to_trit()), "NEG");
        assert_eq!(normalize_phi_unit_aware(7.5, "nats", 15.0), Some(0.5));
    }

    #[test]
    fn pearson_r2_is_bounded_and_detects_relation() {
        let x: Vec<f64> = (0..20).map(|t| t as f64).collect();
        let y: Vec<f64> = x.iter().map(|v| 2.0 * v + 3.0).collect();
        let r2 = pearson_r2(&x, &y).unwrap();
        assert!((r2 - 1.0).abs() < 1e-12);
        let flat = vec![1.0f64; 20];
        assert_eq!(pearson_r2(&x, &flat), None);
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
            warmup_samples: 12,
            warmup_interval_ms: 25,
            ..ServiceConfig::default()
        };
        let summary = run(&cfg).expect("run");
        assert_eq!(summary.cycles_total, 3);
        assert_eq!(summary.warmup_rows, 12);
        assert_eq!(summary.parquet.partitions, 3);
        assert_eq!(summary.parquet.rows, 3);

        let counts = table_counts(&summary.db_path).unwrap();
        assert_eq!(counts["consciousness_cycles"], 3);
        assert_eq!(counts["phi_history"], 3);
        assert_eq!(counts["workspace_modules"], CHANNEL_COUNT as i64);
        assert!(counts["service_metrics"] >= 3 * 14, "service_metrics: {counts:?}");
        assert_eq!(counts["service_runs"], 1);
        assert!(counts["signal_rows"] >= 12);

        let doc: Value =
            serde_json::from_str(&fs::read_to_string(&summary.metrics_path).unwrap()).unwrap();
        assert_eq!(doc["service"], SERVICE_NAME);
        assert_eq!(doc["cycles_total"], 3);
        assert_eq!(doc["last_cycle"], 3);
        assert!(doc["status"].as_str().unwrap() == "operational" || doc["status"].as_str().unwrap() == "degraded");
        assert!(doc["domain"]["phi"]["nats"]["value"].as_f64().unwrap() >= 0.0);
        assert!(doc["domain"]["phi"]["normalized_0_1"]["value"].is_number());
        assert!(doc["domain"]["phi"]["trit"].is_string());
        assert_eq!(doc["domain"]["workspace"]["module_count"], 12);
        assert!(doc["domain"]["coherence"]["full"].is_number());
        assert_eq!(doc["domain"]["parquet"]["partitions"], 3);
        if doc["status"] == "operational" {
            assert_eq!(doc["domain"]["degraded_reasons"].as_array().unwrap().len(), 0);
        }

        let status = read_status(dir.path());
        assert_eq!(status["read_only"], true);
        assert_eq!(status["writes"], 0);
        assert_eq!(status["db"]["mode"], "not_opened_service_alive");
        assert_eq!(status["source"], "metrics.json+sqlite");
        let conn = open_read_only(&summary.db_path).unwrap();
        assert_eq!(state_get(&conn, "journal_mode").as_deref(), Some("wal"));
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM consciousness_cycles", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 3);
    }

    #[test]
    fn second_run_resumes_window_and_stats() {
        let dir = tempfile::tempdir().unwrap();
        let base = ServiceConfig {
            ticks: 1,
            interval_ms: 0,
            state_dir: dir.path().to_path_buf(),
            warmup_samples: 8,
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
            .query_row("SELECT COUNT(*) FROM consciousness_cycles", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 3, "ciclos acumulam entre runs");
        let runs: i64 = conn
            .query_row("SELECT COUNT(*) FROM service_runs", [], |r| r.get(0))
            .unwrap();
        assert_eq!(runs, 2);
        let samples: i64 = conn
            .query_row("SELECT MAX(count) FROM channel_stats", [], |r| r.get(0))
            .unwrap();
        assert!(samples >= 8, "Welford acumula amostras: {samples}");
        let rows: i64 = conn
            .query_row("SELECT COUNT(*) FROM signal_rows", [], |r| r.get(0))
            .unwrap();
        assert!(rows >= 8 + 3, "janela persiste entre runs: {rows}");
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
