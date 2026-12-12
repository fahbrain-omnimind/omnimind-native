// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Serviço de runtime do armazenamento vetorial (`omnimind-vector-service`).
//!
//! Implementa `docs/RUNTIME_CONTRACT.md`: processo próprio, `state.sqlite`
//! (WAL, `synchronous=NORMAL`), `metrics.json` atômico, CLI
//! `--ticks/--interval-ms/--state-dir/--once/--status`, SIGTERM/SIGINT
//! graciosos com código 0.
//!
//! Política do repositório: **sem Qdrant** e **cada máquina tem seu banco**.
//! O serviço usa apenas [`ParquetVectorStore`] (lake Parquet por ciclo) e o
//! SQLite de contrato; `dual_store`/Qdrant não são tocados.
//!
//! Cada ciclo executa o cálculo real do crate:
//! 1. lê 15 canais da máquina e converte em z-scores contra a baseline EMA
//!    **local** (persistida em `channel_baseline`; nenhum baseline do i5);
//! 2. compõe um embedding `f32[dim]` com `tanh(z/3)` dos canais + produtos
//!    pairwise (features não lineares da máquina), normalizado em L2;
//! 3. insere o embedding no corpus (`vector_records`) e grava uma partição
//!    Parquet append-only (`<lake>/<collection>/dt=/part-*.parquet`);
//! 4. relê a partição gravada e compara bit a bit (round-trip obrigatório);
//! 5. consulta o corpus com `search_cosine` (f32 exato) e `search_ternary`
//!    (deadzone TRMU), medindo latência, top-1 e `recall@k` da busca
//!    quantizada contra a exata;
//! 6. persiste o ciclo em `vector_cycles` + `service_metrics`, mede o tamanho
//!    do lake e publica `metrics.json`.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Value};

use omnimind_ternary::{decode_f32_to_trits, Trit};

use crate::parquet_store::{ParquetVectorStore, SearchHit, VectorRecord};
use crate::telemetry::{self, CpuMeter, Telemetry, CHANNEL_COUNT, CHANNELS};

/// Nome canônico do serviço.
pub const SERVICE_NAME: &str = "omnimind-vector-service";
/// Diretório de estado padrão (o mesmo do `runtime/manifest.yaml`).
pub const DEFAULT_STATE_DIR: &str = "/tmp/omnimind/run/vector";
/// Arquivo SQLite de estado.
pub const DB_FILE: &str = "state.sqlite";
/// Arquivo de métricas.
pub const METRICS_FILE: &str = "metrics.json";
/// Schema do `metrics.json` declarado no manifesto.
pub const METRICS_SCHEMA: &str = "omnimind-runtime-metrics/v1";
/// Coleção padrão do corpus da máquina.
pub const DEFAULT_COLLECTION: &str = "omnimind_machine";
/// Domínio das linhas inseridas.
pub const RECORD_DOMAIN: &str = "machine_state";
/// Dimensão padrão do embedding.
pub const DEFAULT_DIM: usize = 32;
/// Dimensão máxima (15 z-scores + 120 produtos pairwise).
pub const MAX_DIM: usize = CHANNEL_COUNT + (CHANNEL_COUNT * (CHANNEL_COUNT + 1)) / 2;
/// `k` padrão das buscas.
pub const DEFAULT_TOPK: usize = 3;
/// Deadzone TRMU padrão da busca ternária.
pub const DEFAULT_TRMU_THRESHOLD: f32 = 0.15;
/// Alfa da EMA da baseline.
pub const DEFAULT_EMA_ALPHA: f64 = 0.2;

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
    /// Store vetorial.
    #[error("vector: {0}")]
    Vector(#[from] crate::VectorStoreError),
    /// Uso incorreto da CLI.
    #[error("uso: {0}")]
    Usage(String),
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
    /// Coleção do corpus.
    pub collection: String,
    /// Dimensão do embedding.
    pub dim: usize,
    /// `k` das buscas.
    pub topk: usize,
    /// Deadzone TRMU da busca ternária.
    pub trmu_threshold: f32,
    /// Alfa da EMA.
    pub ema_alpha: f64,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            ticks: 0,
            interval_ms: 1000,
            state_dir: PathBuf::from(DEFAULT_STATE_DIR),
            collection: DEFAULT_COLLECTION.to_string(),
            dim: DEFAULT_DIM,
            topk: DEFAULT_TOPK,
            trmu_threshold: DEFAULT_TRMU_THRESHOLD,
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

    /// Raiz do lake Parquet.
    pub fn lake_root(&self) -> PathBuf {
        self.state_dir.join("lake")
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
        if self.collection.is_empty()
            || !self
                .collection
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err(ServiceError::Usage(
                "--collection deve ser [a-zA-Z0-9_-]+".into(),
            ));
        }
        if !(CHANNEL_COUNT..=MAX_DIM).contains(&self.dim) {
            return Err(ServiceError::Usage(format!(
                "--dim deve estar em [{CHANNEL_COUNT}, {MAX_DIM}]"
            )));
        }
        if !(1..=64).contains(&self.topk) {
            return Err(ServiceError::Usage("--topk deve estar em [1, 64]".into()));
        }
        if !(0.0..=1.0).contains(&self.trmu_threshold) {
            return Err(ServiceError::Usage(
                "--trmu-threshold deve estar em [0, 1]".into(),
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
    "uso: omnimind-vector-service [OPÇÕES]

  --ticks N              número de ciclos (0 = infinito; padrão 0)
  --interval-ms MS       intervalo entre ciclos em ms (padrão 1000)
  --state-dir PATH       diretório de estado (padrão /tmp/omnimind/run/vector)
  --collection NAME      coleção do corpus (padrão omnimind_machine)
  --dim N                dimensão do embedding (padrão 32; máx 135)
  --topk K               k das buscas cosine/ternária (padrão 3)
  --trmu-threshold T     deadzone TRMU da busca ternária (padrão 0.15)
  --ema-alpha A          alfa da baseline EMA da máquina (padrão 0.2)
  --once                 roda um único ciclo e sai
  --status               imprime o status em JSON e sai, sem escrever nada
  -h, --help             mostra esta ajuda"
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
            "--collection" => {
                let v = take_value(&mut i, "--collection")?;
                cfg.collection = v;
                tuning_seen = true;
            }
            "--dim" => {
                let v = take_value(&mut i, "--dim")?;
                cfg.dim = v
                    .parse()
                    .map_err(|_| ServiceError::Usage(format!("--dim inválido: {v}")))?;
                tuning_seen = true;
            }
            "--topk" => {
                let v = take_value(&mut i, "--topk")?;
                cfg.topk = v
                    .parse()
                    .map_err(|_| ServiceError::Usage(format!("--topk inválido: {v}")))?;
                tuning_seen = true;
            }
            "--trmu-threshold" => {
                let v = take_value(&mut i, "--trmu-threshold")?;
                cfg.trmu_threshold = v
                    .parse()
                    .map_err(|_| ServiceError::Usage(format!("--trmu-threshold inválido: {v}")))?;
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
CREATE TABLE IF NOT EXISTS channel_baseline (
    channel TEXT PRIMARY KEY,
    ema REAL NOT NULL,
    var REAL NOT NULL,
    samples INTEGER NOT NULL,
    updated_at REAL NOT NULL
);
CREATE TABLE IF NOT EXISTS vector_cycles (
    run_id TEXT NOT NULL,
    cycle INTEGER NOT NULL,
    ts REAL NOT NULL,
    status TEXT NOT NULL,
    collection TEXT NOT NULL,
    dim INTEGER NOT NULL,
    corpus_size INTEGER NOT NULL,
    corpus_effective INTEGER NOT NULL,
    inserted INTEGER NOT NULL,
    query_id TEXT NOT NULL,
    topk INTEGER NOT NULL,
    trmu_threshold REAL NOT NULL,
    cosine_top1 REAL NOT NULL,
    ternary_top1 REAL NOT NULL,
    recall_at_k REAL NOT NULL,
    overlap INTEGER NOT NULL,
    cosine_us REAL NOT NULL,
    ternary_us REAL NOT NULL,
    nonzero_trit_ratio REAL NOT NULL,
    roundtrip_ok INTEGER NOT NULL,
    lake_parts INTEGER NOT NULL,
    lake_rows INTEGER NOT NULL,
    lake_bytes INTEGER NOT NULL,
    duration_ms REAL NOT NULL,
    reason TEXT,
    PRIMARY KEY (run_id, cycle)
);
CREATE INDEX IF NOT EXISTS idx_vector_cycles_cycle ON vector_cycles(cycle);
CREATE TABLE IF NOT EXISTS vector_records (
    record_id TEXT PRIMARY KEY,
    run_id TEXT NOT NULL,
    cycle INTEGER NOT NULL,
    ts REAL NOT NULL,
    collection TEXT NOT NULL,
    domain TEXT NOT NULL,
    dim INTEGER NOT NULL,
    norm REAL NOT NULL,
    part_path TEXT NOT NULL,
    payload_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_vector_records_cycle ON vector_records(cycle);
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
        "channel_baseline",
        "vector_cycles",
        "vector_records",
    ] {
        let n: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?;
        out.insert(table.to_string(), n);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Baseline local da máquina
// ---------------------------------------------------------------------------

/// Baseline exponencial de um canal.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Baseline {
    /// Média exponencial.
    pub ema: f64,
    /// Variância exponencial.
    pub var: f64,
    /// Amostras.
    pub samples: u64,
}

impl Baseline {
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

fn load_baselines(conn: &Connection) -> Result<[Baseline; CHANNEL_COUNT], ServiceError> {
    let mut out = [Baseline::default(); CHANNEL_COUNT];
    let mut stmt = conn.prepare("SELECT channel, ema, var, samples FROM channel_baseline")?;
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
// Embedding da máquina
// ---------------------------------------------------------------------------

/// Compõe o embedding `f32[dim]` a partir dos z-scores dos canais.
///
/// Features: `tanh(z/3)` dos 15 canais e produtos pairwise `t_i·t_j`
/// (não linearidade real da máquina). Normalizado em L2; `None` se o vetor
/// for nulo (sem baseline/medição), para nunca gravar vetor degenerado.
pub fn machine_embedding(z: &[f64; CHANNEL_COUNT], dim: usize) -> Option<Vec<f32>> {
    let t: Vec<f64> = z.iter().map(|&v| (v / 3.0).tanh()).collect();
    let mut features: Vec<f64> = Vec::with_capacity(MAX_DIM);
    features.extend_from_slice(&t);
    for i in 0..CHANNEL_COUNT {
        for j in i..CHANNEL_COUNT {
            features.push(t[i] * t[j]);
        }
    }
    let take = dim.min(features.len());
    let mut out: Vec<f32> = features[..take].iter().map(|v| *v as f32).collect();
    let norm = l2_norm(&out);
    if !norm.is_finite() || norm <= 1e-12 {
        return None;
    }
    let inv = (1.0 / norm) as f32;
    for v in &mut out {
        *v *= inv;
    }
    if out.iter().any(|v| !v.is_finite()) {
        return None;
    }
    Some(out)
}

fn l2_norm(v: &[f32]) -> f64 {
    v.iter().map(|x| f64::from(*x) * f64::from(*x)).sum::<f64>().sqrt()
}

fn nonzero_trit_ratio(v: &[f32], threshold: f32) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let trits = decode_f32_to_trits(v, threshold);
    let nnz = trits.iter().filter(|&&t| t != Trit::Zero).count();
    nnz as f64 / v.len() as f64
}

fn overlap_ids(a: &[SearchHit], b: &[SearchHit]) -> usize {
    let ids: std::collections::BTreeSet<&str> = a.iter().map(|h| h.id.as_str()).collect();
    b.iter().filter(|h| ids.contains(h.id.as_str())).count()
}

/// Tamanho do lake em arquivos/bytes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LakeSize {
    /// Partições Parquet.
    pub parts: u64,
    /// Bytes totais.
    pub bytes: u64,
}

fn lake_size(root: &Path) -> LakeSize {
    fn walk(dir: &Path, parts: &mut u64, bytes: &mut u64) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, parts, bytes);
            } else if path.extension().and_then(|e| e.to_str()) == Some("parquet") {
                *parts += 1;
                if let Ok(meta) = path.metadata() {
                    *bytes += meta.len();
                }
            }
        }
    }
    let mut parts = 0;
    let mut bytes = 0;
    walk(root, &mut parts, &mut bytes);
    LakeSize { parts, bytes }
}

// ---------------------------------------------------------------------------
// Ciclo
// ---------------------------------------------------------------------------

/// Resultado de um ciclo vetorial.
#[derive(Debug, Clone)]
pub struct CycleOutcome {
    /// Ciclo.
    pub cycle: u32,
    /// `status`.
    pub status: String,
    /// Motivo.
    pub reason: Option<String>,
    /// Coleção.
    pub collection: String,
    /// Dimensão.
    pub dim: usize,
    /// Corpus em memória (todas as dimensões).
    pub corpus_size: usize,
    /// Corpus com a dimensão da consulta.
    pub corpus_effective: usize,
    /// Registros inseridos no ciclo.
    pub inserted: usize,
    /// Id consultado.
    pub query_id: String,
    /// `k` efetivo.
    pub topk: usize,
    /// Top-1 cosine.
    pub cosine_top1: f64,
    /// Top-1 ternário.
    pub ternary_top1: f64,
    /// `recall@k` ternário vs cosine.
    pub recall_at_k: f64,
    /// Hits em comum.
    pub overlap: usize,
    /// Latência cosine (µs).
    pub cosine_us: f64,
    /// Latência ternária (µs).
    pub ternary_us: f64,
    /// Fração de trits não nulos da consulta.
    pub nonzero_trit_ratio: f64,
    /// Deadzone TRMU usada na busca.
    pub trmu_threshold: f32,
    /// Round-trip Parquet verificado.
    pub roundtrip_ok: bool,
    /// Partição Parquet do ciclo.
    pub part_path: Option<PathBuf>,
    /// Lake.
    pub lake: LakeSize,
    /// Linhas do lake (registros no store recarregados).
    pub lake_rows: usize,
    /// Duração (ms).
    pub duration_ms: f64,
    /// Payload do registro inserido.
    pub payload: Value,
}

fn run_cycle(
    cfg: &ServiceConfig,
    store: &mut ParquetVectorStore,
    meter: &mut CpuMeter,
    baselines: &mut [Baseline; CHANNEL_COUNT],
    run_id: &str,
    cycle: u32,
) -> Result<CycleOutcome, ServiceError> {
    let t0 = Instant::now();
    let ts = now_epoch();
    let tel: Telemetry = telemetry::collect(meter);
    let values = tel.channel_values();

    let mut z = [0.0f64; CHANNEL_COUNT];
    let mut channels_seen = 0usize;
    for (idx, value) in values.iter().enumerate() {
        if let Some(v) = value {
            channels_seen += 1;
            z[idx] = baselines[idx].zscore(*v);
        }
    }

    let mut reasons: Vec<String> = Vec::new();
    let embedding = machine_embedding(&z, cfg.dim);
    let mut inserted = 0usize;
    let mut query_id = String::new();
    let mut query: Option<Vec<f32>> = None;
    let mut roundtrip_ok = false;
    let mut part_path: Option<PathBuf> = None;
    let mut payload = json!(null);

    if let Some(emb) = embedding.clone() {
        let record_id = format!("{run_id}:c{cycle:06}");
        payload = json!({
            "cycle": cycle,
            "run_id": run_id,
            "ts": ts,
            "source": "machine_telemetry",
            "channels_seen": channels_seen,
            "dim": cfg.dim,
            "cores": tel.cores,
            "cpu_busy_fraction": tel.cpu.map(|c| c.busy),
            "ram_used_fraction": tel.mem.map(|m| m.used_fraction()),
            "load1": tel.load.map(|l| l.one),
            "pressure_cpu_some": tel.pressure_cpu,
            "gpu_utilization_pct": tel.gpu.map(|g| g.utilization_pct),
        });
        let text = format!(
            "machine state cycle {cycle}: cpu {:?} ram {:?} load {:?}",
            tel.cpu.map(|c| c.busy),
            tel.mem.map(|m| m.used_fraction()),
            tel.load.map(|l| l.one)
        );
        let record = VectorRecord::new(
            record_id.clone(),
            emb.clone(),
            payload.clone(),
            RECORD_DOMAIN,
            cfg.collection.clone(),
        )
        .with_text(text);

        match ParquetVectorStore::write_partitioned_part(
            &cfg.lake_root(),
            &cfg.collection,
            std::slice::from_ref(&record),
        ) {
            Ok(path) => {
                part_path = Some(path.clone());
                // Round-trip: relê a partição e compara id + vetor bit a bit.
                let mut probe = ParquetVectorStore::new();
                match probe.load_parquet(&path, None) {
                    Ok(n) => {
                        let exact = n == 1
                            && probe.records().len() == 1
                            && probe.records()[0].id == record.id
                            && probe.records()[0].vector.len() == record.vector.len()
                            && probe.records()[0]
                                .vector
                                .iter()
                                .zip(record.vector.iter())
                                .all(|(a, b)| a.to_bits() == b.to_bits());
                        roundtrip_ok = exact;
                        if !exact {
                            reasons.push("partição Parquet relida diverge do registro".into());
                        }
                    }
                    Err(err) => reasons.push(format!("partição Parquet ilegível: {err}")),
                }
                store.upsert_records(std::slice::from_ref(&record));
                inserted = 1;
                query_id = record_id;
                query = Some(emb);
            }
            Err(err) => reasons.push(format!("escrita Parquet falhou: {err}")),
        }
    } else {
        reasons.push(format!(
            "embedding nulo: nenhum canal com baseline/medição ({channels_seen}/{CHANNEL_COUNT})"
        ));
    }

    let corpus_size = store.len();
    let corpus_effective = query
        .as_ref()
        .map(|q| {
            store
                .records()
                .iter()
                .filter(|r| r.vector.len() == q.len())
                .count()
        })
        .unwrap_or(0);
    let k = cfg.topk.min(corpus_effective.max(1));

    let mut cosine_hits: Vec<SearchHit> = Vec::new();
    let mut ternary_hits: Vec<SearchHit> = Vec::new();
    let mut cosine_us = 0.0;
    let mut ternary_us = 0.0;
    if let Some(q) = &query {
        let t = Instant::now();
        cosine_hits = store.search_cosine(q, k, None);
        cosine_us = t.elapsed().as_secs_f64() * 1e6;
        let t = Instant::now();
        ternary_hits = store.search_ternary(q, k, cfg.trmu_threshold, None);
        ternary_us = t.elapsed().as_secs_f64() * 1e6;
    }
    let overlap = overlap_ids(&cosine_hits, &ternary_hits);
    let recall_at_k = if k == 0 { 0.0 } else { overlap as f64 / k as f64 };
    let cosine_top1 = cosine_hits.first().map(|h| f64::from(h.score)).unwrap_or(0.0);
    let ternary_top1 = ternary_hits.first().map(|h| f64::from(h.score)).unwrap_or(0.0);
    let nonzero = query
        .as_ref()
        .map(|q| nonzero_trit_ratio(q, cfg.trmu_threshold))
        .unwrap_or(0.0);

    if query.is_some() && cosine_hits.is_empty() {
        reasons.push("busca cosine não retornou hits com o corpus atual".into());
    }

    let status = if reasons.is_empty() { "operational" } else { "degraded" };
    let lake = lake_size(&cfg.lake_root());
    let lake_rows = store.len();

    for (idx, value) in values.iter().enumerate() {
        if let Some(v) = value {
            baselines[idx].observe(*v, cfg.ema_alpha);
        }
    }

    let duration_ms = t0.elapsed().as_secs_f64() * 1000.0;

    Ok(CycleOutcome {
        cycle,
        status: status.to_string(),
        reason: if reasons.is_empty() {
            None
        } else {
            Some(reasons.join("; "))
        },
        collection: cfg.collection.clone(),
        dim: cfg.dim,
        corpus_size,
        corpus_effective,
        inserted,
        query_id,
        topk: k,
        cosine_top1,
        ternary_top1,
        recall_at_k,
        overlap,
        cosine_us,
        ternary_us,
        nonzero_trit_ratio: nonzero,
        trmu_threshold: cfg.trmu_threshold,
        roundtrip_ok,
        part_path,
        lake,
        lake_rows,
        duration_ms,
        payload,
    })
}

fn store_cycle(
    conn: &Connection,
    outcome: &CycleOutcome,
    run_id: &str,
    ts: f64,
) -> Result<(), ServiceError> {
    conn.execute(
        "INSERT INTO vector_cycles (
            run_id, cycle, ts, status, collection, dim, corpus_size, corpus_effective,
            inserted, query_id, topk, trmu_threshold, cosine_top1, ternary_top1,
            recall_at_k, overlap, cosine_us, ternary_us, nonzero_trit_ratio,
            roundtrip_ok, lake_parts, lake_rows, lake_bytes, duration_ms, reason
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
                   ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25)",
        rusqlite::params![
            run_id,
            outcome.cycle as i64,
            ts,
            outcome.status,
            outcome.collection,
            outcome.dim as i64,
            outcome.corpus_size as i64,
            outcome.corpus_effective as i64,
            outcome.inserted as i64,
            outcome.query_id,
            outcome.topk as i64,
            f64::from(outcome.trmu_threshold),
            outcome.cosine_top1,
            outcome.ternary_top1,
            outcome.recall_at_k,
            outcome.overlap as i64,
            outcome.cosine_us,
            outcome.ternary_us,
            outcome.nonzero_trit_ratio,
            i64::from(outcome.roundtrip_ok),
            outcome.lake.parts as i64,
            outcome.lake_rows as i64,
            outcome.lake.bytes as i64,
            outcome.duration_ms,
            outcome.reason,
        ],
    )?;

    if let Some(path) = &outcome.part_path {
        if outcome.inserted > 0 {
            conn.execute(
                "INSERT OR REPLACE INTO vector_records (
                    record_id, run_id, cycle, ts, collection, domain, dim, norm, part_path, payload_json
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                rusqlite::params![
                    outcome.query_id,
                    run_id,
                    outcome.cycle as i64,
                    ts,
                    outcome.collection,
                    RECORD_DOMAIN,
                    outcome.dim as i64,
                    outcome.cosine_top1,
                    path.display().to_string(),
                    outcome.payload.to_string(),
                ],
            )?;
        }
    }

    let cycle = outcome.cycle as u64;
    let numeric: [(&str, f64); 15] = [
        ("corpus_size", outcome.corpus_size as f64),
        ("corpus_effective", outcome.corpus_effective as f64),
        ("inserted", outcome.inserted as f64),
        ("topk", outcome.topk as f64),
        ("cosine_top1", outcome.cosine_top1),
        ("ternary_top1", outcome.ternary_top1),
        ("recall_at_k", outcome.recall_at_k),
        ("overlap", outcome.overlap as f64),
        ("cosine_us", outcome.cosine_us),
        ("ternary_us", outcome.ternary_us),
        ("nonzero_trit_ratio", outcome.nonzero_trit_ratio),
        ("lake_parts", outcome.lake.parts as f64),
        ("lake_rows", outcome.lake_rows as f64),
        ("lake_bytes", outcome.lake.bytes as f64),
        ("duration_ms", outcome.duration_ms),
    ];
    for (key, value) in numeric {
        insert_metric(conn, ts, cycle, key, Some(value), None)?;
    }
    insert_metric(conn, ts, cycle, "query_id", None, Some(&outcome.query_id))?;
    insert_metric(
        conn,
        ts,
        cycle,
        "roundtrip_ok",
        None,
        Some(if outcome.roundtrip_ok { "true" } else { "false" }),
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
        "collection": cfg.collection,
        "dim": cfg.dim,
        "topk": cfg.topk,
        "trmu_threshold": cfg.trmu_threshold,
        "ema_alpha": cfg.ema_alpha,
        "storage": "parquet_only",
        "qdrant": "not_used",
    })
}

fn domain_doc(
    outcome: Option<&CycleOutcome>,
    corpus_size: usize,
    lake: LakeSize,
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
    json!({
        "corpus": {
            "collection": cfg.collection,
            "dim": cfg.dim,
            "size": outcome.map(|o| o.corpus_size).unwrap_or(corpus_size),
            "effective_size": outcome.map(|o| o.corpus_effective),
            "inserted_this_cycle": outcome.map(|o| o.inserted),
            "domain": RECORD_DOMAIN,
            "source": "ParquetVectorStore::load_partitioned_dir + upsert_records",
            "reason": if outcome.is_none() { json!(no_cycle) } else { Value::Null },
        },
        "embedding": {
            "kind": "tanh(z/3) dos 15 canais + produtos pairwise (L2-normalizado)",
            "dim": cfg.dim,
            "max_dim": MAX_DIM,
            "baseline": {
                "mode": "ema_local_da_maquina",
                "alpha": cfg.ema_alpha,
                "persisted_table": "channel_baseline",
                "note": "calibração vem dos canais desta máquina; nenhum baseline do i5",
            },
            "query_norm": metric_or_null(
                outcome.map(|o| o.cosine_top1.min(1.0)),
                "cosine_0_1",
                "top-1 cosine da consulta contra o próprio corpus",
                Some(no_cycle),
            ),
            "source": "service::machine_embedding",
        },
        "search": {
            "query_id": match outcome {
                Some(o) => json!(o.query_id),
                None => Value::Null,
            },
            "topk": outcome.map(|o| o.topk).unwrap_or(cfg.topk),
            "cosine_top1": metric_or_null(
                outcome.map(|o| o.cosine_top1),
                "cosine_0_1",
                "ParquetVectorStore::search_cosine (f32 exato)",
                Some(no_cycle),
            ),
            "ternary_top1": metric_or_null(
                outcome.map(|o| o.ternary_top1),
                "cosine_0_1",
                "ParquetVectorStore::search_ternary (TRMU deadzone)",
                Some(no_cycle),
            ),
            "recall_at_k": metric_or_null(
                outcome.map(|o| o.recall_at_k),
                "fraction_0_1",
                "|ternário ∩ exato| / k no mesmo corpus",
                Some(no_cycle),
            ),
            "overlap": outcome.map(|o| o.overlap),
            "definition": "recall@k da busca quantizada contra a busca exata f32",
        },
        "latency": {
            "cosine_us": metric_or_null(
                outcome.map(|o| o.cosine_us),
                "microseconds",
                "duração de search_cosine",
                Some(no_cycle),
            ),
            "ternary_us": metric_or_null(
                outcome.map(|o| o.ternary_us),
                "microseconds",
                "duração de search_ternary",
                Some(no_cycle),
            ),
        },
        "quantization": {
            "trmu_threshold": cfg.trmu_threshold,
            "nonzero_trit_ratio": metric_or_null(
                outcome.map(|o| o.nonzero_trit_ratio),
                "fraction_0_1",
                "decode_f32_to_trits(consulta, threshold)",
                Some(no_cycle),
            ),
            "source": "omnimind_ternary::decode_f32_to_trits",
        },
        "storage": {
            "mode": "parquet_only",
            "qdrant": "not_used",
            "note": "Qdrant não é caminho nativo; o corpus é Parquet por máquina",
            "root": cfg.lake_root().display().to_string(),
            "collection": cfg.collection,
            "parts": outcome.map(|o| o.lake.parts).unwrap_or(lake.parts),
            "bytes": outcome.map(|o| o.lake.bytes).unwrap_or(lake.bytes),
            "rows_in_store": outcome.map(|o| o.lake_rows).unwrap_or(corpus_size),
            "roundtrip_ok": outcome.map(|o| o.roundtrip_ok),
            "last_part": outcome
                .and_then(|o| o.part_path.as_ref())
                .map(|p| p.display().to_string()),
            "source": "ParquetVectorStore::write_partitioned_part + load_parquet",
        },
        "machine": {
            "source": "omnimind_vector::telemetry::collect",
            "channels_total": CHANNEL_COUNT,
            "gpu_required": false,
            "gpu_note": "GPU é opcional para o corpus vetorial; ausência não degrada",
            "payload_last": outcome.map(|o| o.payload.clone()).unwrap_or(Value::Null),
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
    /// Tamanho do lake ao final.
    pub lake: LakeSize,
    /// Corpus final.
    pub corpus_size: usize,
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

    // Corpus persistente desta máquina: recarrega do lake Parquet.
    let mut store = ParquetVectorStore::new();
    let load_stats = store
        .load_partitioned_dir(&cfg.lake_root(), Some(&cfg.collection), None)
        .unwrap_or_default();
    let lake = lake_size(&cfg.lake_root());

    let run_id = format!(
        "vector-{:x}-{:x}",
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
        "corpus_loaded",
        &store.len().to_string(),
        started_at,
    )?;

    let mut total: u64 = 0;
    let mut ok: u64 = 0;
    let mut failed: u64 = 0;
    let mut last_outcome: Option<CycleOutcome> = None;
    let mut last_error: Option<String> = None;
    let mut status = "degraded";
    let mut stopped_by_signal = false;

    println!(
        "[{SERVICE_NAME}] pid={pid} run={run_id} build={} state_dir={} collection={} dim={} topk={} thr={} corpus_carregado={} parts={} bytes={} ticks={} interval_ms={}",
        build_id(),
        cfg.state_dir.display(),
        cfg.collection,
        cfg.dim,
        cfg.topk,
        cfg.trmu_threshold,
        store.len(),
        lake.parts,
        lake.bytes,
        if cfg.ticks == 0 {
            "inf".to_string()
        } else {
            cfg.ticks.to_string()
        },
        cfg.interval_ms
    );
    println!(
        "[{SERVICE_NAME}] lake load: files_loaded={} files_skipped={} records={} invalid_skipped={} dims={:?}",
        load_stats.files_loaded,
        load_stats.files_skipped,
        load_stats.records_loaded,
        load_stats.skipped_invalid_vectors,
        load_stats.dims_seen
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
                store.len(),
                lake,
                run_map(&run_id, "running", cfg, 0),
                Some("nenhum ciclo executado ainda"),
                cfg,
            ),
        );
        write_metrics(&metrics_path, &doc)?;
    }

    let mut meter = CpuMeter::default();
    let _ = meter.sample();
    std::thread::sleep(Duration::from_millis(20));

    // Priming: se esta é a primeira execução, inicializa a baseline com uma
    // amostra real desta máquina (sem baseline importado).
    if baselines.iter().all(|b| b.samples == 0) {
        let tel = telemetry::collect(&mut meter);
        let values = tel.channel_values();
        for (idx, value) in values.iter().enumerate() {
            if let Some(v) = value {
                baselines[idx].observe(*v, cfg.ema_alpha);
            }
        }
        save_baselines(&conn, &baselines, now_epoch())?;
        println!("[{SERVICE_NAME}] baseline inicializada com amostra real desta máquina");
        std::thread::sleep(Duration::from_millis(20));
    }

    loop {
        if shutdown_requested() {
            stopped_by_signal = true;
            break;
        }
        let outcome = match run_cycle(
            cfg,
            &mut store,
            &mut meter,
            &mut baselines,
            &run_id,
            (total + 1) as u32,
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

        if let Err(err) = store_cycle(&conn, &outcome, &run_id, now_epoch()) {
            failed += 1;
            last_error = Some(format!("persistência falhou: {err}"));
            status = "degraded";
            println!(
                "[{SERVICE_NAME}] ciclo {} não persistido: {err}",
                outcome.cycle
            );
        }
        if let Err(err) = save_baselines(&conn, &baselines, now_epoch()) {
            println!("[{SERVICE_NAME}] baseline não persistida: {err}");
        }

        let domain = domain_doc(
            Some(&outcome),
            store.len(),
            outcome.lake,
            run_map(&run_id, "running", cfg, total),
            outcome.reason.as_deref(),
            cfg,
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
            u64::from(outcome.cycle),
            cycle_ok,
            last_error.as_deref(),
            domain,
        );
        write_metrics(&metrics_path, &doc)?;

        let ts = now_epoch();
        state_put(&conn, "cycles_total", &total.to_string(), ts)?;
        state_put(&conn, "last_status", status, ts)?;
        state_put(&conn, "last_cycle", &outcome.cycle.to_string(), ts)?;
        state_put(&conn, "corpus_size", &outcome.corpus_size.to_string(), ts)?;

        println!(
            "[{SERVICE_NAME}] cycle={} status={} corpus={}/{} inserted={} k={} cos_top1={:.4} tern_top1={:.4} recall@k={:.3} cos_us={:.1} tern_us={:.1} nnz_trit={:.3} roundtrip={} parts={} bytes={} dur_ms={:.3}",
            outcome.cycle,
            outcome.status,
            outcome.corpus_size,
            outcome.corpus_effective,
            outcome.inserted,
            outcome.topk,
            outcome.cosine_top1,
            outcome.ternary_top1,
            outcome.recall_at_k,
            outcome.cosine_us,
            outcome.ternary_us,
            outcome.nonzero_trit_ratio,
            outcome.roundtrip_ok,
            outcome.lake.parts,
            outcome.lake.bytes,
            outcome.duration_ms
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

    let final_lake = lake_size(&cfg.lake_root());
    let mut run = run_map(&run_id, final_status, cfg, total);
    if let Value::Object(map) = &mut run {
        map.insert("stopped_by_signal".into(), json!(stopped_by_signal));
        map.insert("ended_at".into(), json!(ended_at));
    }
    let domain = domain_doc(
        last_outcome.as_ref(),
        store.len(),
        final_lake,
        run,
        last_error.as_deref(),
        cfg,
    );
    let last_cycle = last_outcome
        .as_ref()
        .map(|o| u64::from(o.cycle))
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
        "[{SERVICE_NAME}] run={} encerrado status={} ciclos={} ok={} falhas={} sinal={} corpus={} parts={} bytes={}",
        run_id,
        final_status,
        total,
        ok,
        failed,
        stopped_by_signal,
        store.len(),
        final_lake.parts,
        final_lake.bytes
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
        lake: final_lake,
        corpus_size: store.len(),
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
    let last: Option<(i64, f64, i64, f64, f64, f64, i64)> = conn
        .query_row(
            "SELECT cycle, ts, corpus_size, cosine_top1, ternary_top1, recall_at_k, topk
             FROM vector_cycles ORDER BY cycle DESC LIMIT 1",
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
                    "channel_baseline": table_counts("channel_baseline"),
                    "vector_cycles": table_counts("vector_cycles"),
                    "vector_records": table_counts("vector_records"),
                },
                "last_cycle": last.map(|(cycle, ts, corpus, cos, tern, recall, k)| json!({
                    "cycle": cycle,
                    "ts": ts,
                    "corpus_size": corpus,
                    "cosine_top1": cos,
                    "ternary_top1": tern,
                    "recall_at_k": recall,
                    "topk": k,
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
        }
        return doc;
    }

    status_from_db(state_dir, db_path, metrics_path)
}

fn status_from_db(state_dir: &Path, db_path: PathBuf, metrics_path: PathBuf) -> Value {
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
    });
    if db_path.exists() {
        if let Ok(conn) = open_read_only(&db_path) {
            enrich_status_from_db(&conn, &mut doc);
            let cycles: Option<i64> = conn
                .query_row("SELECT COUNT(*) FROM vector_cycles", [], |r| r.get(0))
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
    fn cli_parses_contract_flags_and_tuning() {
        match parse_args([
            "--ticks",
            "3",
            "--interval-ms",
            "50",
            "--state-dir",
            "/tmp/x",
            "--dim",
            "16",
            "--topk",
            "2",
        ])
        .unwrap()
        {
            ServiceCommand::Run(cfg) => {
                assert_eq!(cfg.ticks, 3);
                assert_eq!(cfg.interval_ms, 50);
                assert_eq!(cfg.dim, 16);
                assert_eq!(cfg.topk, 2);
                assert_eq!(cfg.state_dir, PathBuf::from("/tmp/x"));
            }
            other => panic!("esperado Run, veio {other:?}"),
        }
    }

    #[test]
    fn cli_rejects_out_of_range() {
        assert!(parse_args(["--dim", "4"]).is_err());
        assert!(parse_args(["--dim", "999"]).is_err());
        assert!(parse_args(["--topk", "0"]).is_err());
        assert!(parse_args(["--trmu-threshold", "2"]).is_err());
        assert!(parse_args(["--collection", "a/b"]).is_err());
        assert!(parse_args(["--once", "--ticks", "2"]).is_err());
        assert!(parse_args(["--status", "--topk", "2"]).is_err());
        assert!(parse_args(["--nope"]).is_err());
    }

    #[test]
    fn embedding_is_unit_norm_and_rejects_null() {
        let mut z = [0.0f64; CHANNEL_COUNT];
        assert!(machine_embedding(&z, 32).is_none(), "vetor nulo não é gravável");
        z[0] = 2.0;
        z[7] = -1.0;
        let emb = machine_embedding(&z, 32).unwrap();
        assert_eq!(emb.len(), 32);
        assert!((l2_norm(&emb) - 1.0).abs() < 1e-6);
        assert!(emb.iter().all(|v| v.is_finite()));
        let full = machine_embedding(&z, MAX_DIM).unwrap();
        assert_eq!(full.len(), MAX_DIM);
    }

    #[test]
    fn trit_ratio_and_overlap_behave() {
        let v = vec![1.0f32, 0.0, -1.0, 0.0];
        assert!((nonzero_trit_ratio(&v, 0.15) - 0.5).abs() < 1e-12);
        let mk = |id: &str| SearchHit {
            id: id.into(),
            score: 1.0,
            domain: RECORD_DOMAIN.into(),
            collection: DEFAULT_COLLECTION.into(),
            payload: json!({}),
            text: None,
        };
        let a = vec![mk("a"), mk("b")];
        let b = vec![mk("b"), mk("c")];
        assert_eq!(overlap_ids(&a, &b), 1);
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
    fn three_ticks_grow_corpus_search_and_persist() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = ServiceConfig {
            ticks: 3,
            interval_ms: 30,
            state_dir: dir.path().to_path_buf(),
            ..ServiceConfig::default()
        };
        let summary = run(&cfg).expect("run");
        assert_eq!(summary.cycles_total, 3);
        assert_eq!(summary.corpus_size, 3);
        assert_eq!(summary.lake.parts, 3);
        assert!(summary.lake.bytes > 0);

        let counts = table_counts(&summary.db_path).unwrap();
        assert_eq!(counts["vector_cycles"], 3);
        assert_eq!(counts["vector_records"], 3);
        assert_eq!(counts["service_runs"], 1);
        assert_eq!(counts["channel_baseline"], CHANNEL_COUNT as i64);
        assert!(counts["service_metrics"] >= 3 * 15);

        let doc: Value =
            serde_json::from_str(&fs::read_to_string(&summary.metrics_path).unwrap()).unwrap();
        assert_eq!(doc["service"], SERVICE_NAME);
        assert_eq!(doc["cycles_total"], 3);
        assert_eq!(doc["domain"]["corpus"]["size"], 3);
        assert_eq!(doc["domain"]["corpus"]["effective_size"], 3);
        assert_eq!(doc["domain"]["storage"]["parts"], 3);
        assert_eq!(doc["domain"]["storage"]["qdrant"], "not_used");
        assert!(doc["domain"]["storage"]["roundtrip_ok"].as_bool().unwrap());
        let recall = doc["domain"]["search"]["recall_at_k"]["value"]
            .as_f64()
            .unwrap();
        assert!((0.0..=1.0).contains(&recall));
        assert!(doc["domain"]["search"]["cosine_top1"]["value"]
            .as_f64()
            .unwrap()
            > 0.99);
        assert!(doc["domain"]["latency"]["cosine_us"]["value"]
            .as_f64()
            .unwrap()
            >= 0.0);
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
    fn second_run_reloads_corpus_from_parquet() {
        let dir = tempfile::tempdir().unwrap();
        let base = ServiceConfig {
            ticks: 2,
            interval_ms: 20,
            state_dir: dir.path().to_path_buf(),
            ..ServiceConfig::default()
        };
        let first = run(&base).expect("run 1");
        assert_eq!(first.corpus_size, 2);
        let second = run(&ServiceConfig {
            ticks: 1,
            ..base.clone()
        })
        .expect("run 2");
        assert_eq!(second.corpus_size, 3, "corpus recarregado do lake + 1 novo");
        assert_eq!(second.lake.parts, 3);
        let conn = open_read_only(&dir.path().join(DB_FILE)).unwrap();
        let records: i64 = conn
            .query_row("SELECT COUNT(*) FROM vector_records", [], |r| r.get(0))
            .unwrap();
        assert_eq!(records, 3);
        let runs: i64 = conn
            .query_row("SELECT COUNT(*) FROM service_runs", [], |r| r.get(0))
            .unwrap();
        assert_eq!(runs, 2);
    }

    #[test]
    fn shutdown_flag_roundtrip() {
        clear_shutdown();
        assert!(!shutdown_requested());
        request_shutdown();
        assert!(shutdown_requested());
        clear_shutdown();
    }
}
