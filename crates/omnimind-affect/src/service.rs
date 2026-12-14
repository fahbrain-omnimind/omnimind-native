// SPDX-License-Identifier: Apache-2.0
//! Serviço de runtime do substrato psicoafetivo (`omnimind-affect-service`).
//!
//! Implementa `docs/RUNTIME_CONTRACT.md`: processo próprio, `state.sqlite`
//! (WAL, `synchronous=NORMAL`), `metrics.json` atômico, CLI
//! `--ticks/--interval-ms/--state-dir/--once/--status`, SIGTERM/SIGINT
//! graciosos com código 0.
//!
//! Cada ciclo **calcula o afeto de verdade** (nada de stub):
//! 1. lê 20 canais da máquina (`/proc/stat`, `/proc/meminfo`, `/proc/loadavg`,
//!    `/proc/pressure/*`, `/proc/stat:procs_blocked`, cgroup v2, `nvidia-smi`
//!    opcional);
//! 2. converte cada canal em intensidade `[0,1]` e em z-score contra a
//!    **baseline EMA local desta máquina** (persistida em `affect_baseline`;
//!    sem baseline do i5); `classify_affect_trit` quantiza em Kleene:
//!    `Pos` = ativa, `Neg` = presente/suprimida, `Zero` = ausente (TRMU);
//! 3. roda a álgebra do crate: 18 afecções basais (Dunker), 12 afecções
//!    solerianas (`soler_product_neg_third` / `soler_passion_verdict`), 6 flags
//!    de cabeçalho (`EthicalState`), empacotamento em 6 `Tryte`
//!    (`PsychoAffectiveTrytes`), 7 sistemas de Panksepp com Hamming `[7,4,3]`
//!    (`diagnose_panksepp_7`), `AffectFrame28` (`normalize_affect_frame_28d`)
//!    e membrana `float32` com round-trip obrigatório;
//! 4. persiste o ciclo em `affect_cycles` + `service_metrics`, escreve uma
//!    partição Parquet do snapshot e a relê (round-trip);
//! 5. publica `metrics.json`.
//!
//! Canal ausente vira `Zero` (TRMU) com motivo; nunca zero inventado.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use omnimind_service_cli::{ArgScanner, CommonArgs};
use omnimind_ternary::{decode_f32_to_trits, Trit, Tryte};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Map, Value};

use crate::snapshot::{self, CycleSnapshot, LakeSummary};
use crate::telemetry::{self, CpuMeter, Telemetry, CHANNEL_COUNT, CHANNELS};
use crate::{
    classify_affect_trit, diagnose_panksepp_7, normalize_affect_frame_28d, soler_passion_verdict,
    soler_product_neg_third, EthicalState, PsychoAffectiveTrytes,
};

/// Nome canônico do serviço.
pub const SERVICE_NAME: &str = "omnimind-affect-service";
/// Diretório de estado padrão (o mesmo do `runtime/manifest.yaml`).
pub const DEFAULT_STATE_DIR: &str = "/tmp/omnimind/run/affect";
/// Arquivo SQLite de estado.
pub const DB_FILE: &str = "state.sqlite";
/// Arquivo de métricas.
pub const METRICS_FILE: &str = "metrics.json";
/// Schema do `metrics.json` declarado no manifesto.
pub const METRICS_SCHEMA: &str = "omnimind-runtime-metrics/v1";
/// Mínimo de canais medidos para o ciclo ser `operational`.
pub const MIN_CHANNELS: usize = 14;
/// Número de afecções basais (Dunker).
pub const BASAL_COUNT: usize = 18;
/// Número de afecções solerianas.
pub const SOLER_COUNT: usize = 12;
/// Número de flags de cabeçalho.
pub const HEADER_COUNT: usize = 6;
/// Número de sistemas de Panksepp.
pub const PANKSEPP_COUNT: usize = 7;
/// Dimensão do `AffectFrame28`.
pub const FRAME28_DIM: usize = 28;
/// Dimensão padrão da membrana.
pub const DEFAULT_MEMBRANE_DIM: usize = 64;
/// Limiar padrão de ativação (sigmas da baseline local).
pub const DEFAULT_THRESHOLD: f64 = 1.0;
/// Sigma de fault dos sistemas de Panksepp.
pub const DEFAULT_FAULT_SIGMA: f64 = 3.0;
/// Alfa da EMA da baseline por ciclo.
pub const DEFAULT_EMA_ALPHA: f64 = 0.2;

/// Afecção basal: nome, canal de máquina, fator de escala e origem.
#[derive(Debug, Clone, Copy)]
pub struct BasalSpec {
    /// Nome canônico.
    pub name: &'static str,
    /// Índice em [`CHANNELS`].
    pub channel: usize,
    /// Fator que leva o valor do canal para a faixa `[0,1]`.
    pub scale: f64,
}

/// As 18 afecções basais (Dunker) e seu canal de máquina.
pub const BASAL: [BasalSpec; BASAL_COUNT] = [
    BasalSpec { name: "excitacao", channel: 0, scale: 1.0 },
    BasalSpec { name: "tensao", channel: 2, scale: 1.0 },
    BasalSpec { name: "espera", channel: 3, scale: 1.0 },
    BasalSpec { name: "irritacao", channel: 5, scale: 1.0 },
    BasalSpec { name: "impotencia", channel: 6, scale: 1.0 },
    BasalSpec { name: "peso", channel: 7, scale: 1.0 },
    BasalSpec { name: "alivio", channel: 8, scale: 1.0 },
    BasalSpec { name: "reserva", channel: 9, scale: 1.0 },
    BasalSpec { name: "acumulo", channel: 10, scale: 100.0 },
    BasalSpec { name: "pressao", channel: 11, scale: 0.5 },
    BasalSpec { name: "persistencia", channel: 12, scale: 0.5 },
    BasalSpec { name: "sobrecarga", channel: 13, scale: 1.0 },
    BasalSpec { name: "angustia", channel: 14, scale: 1.0 },
    BasalSpec { name: "bloqueio", channel: 15, scale: 0.125 },
    BasalSpec { name: "desejo", channel: 16, scale: 0.01 },
    BasalSpec { name: "ocupacao", channel: 17, scale: 1.0 },
    BasalSpec { name: "ardor", channel: 18, scale: 0.01 },
    BasalSpec { name: "limite", channel: 19, scale: 1.0 },
];

/// Fórmula soleriana de uma afecção.
#[derive(Debug, Clone, Copy)]
pub enum SolerFormula {
    /// `k_and(a, k_and(b, k_not(c)))` — conjunção com ausência constitutiva.
    Constitutive {
        /// Primeiro termo.
        a: usize,
        /// Segundo termo.
        b: usize,
        /// Termo ausente (negado).
        c: usize,
    },
    /// `k_and(captured, k_not(didactic))` — veredito de paixão.
    Passion {
        /// Termo capturado.
        captured: usize,
        /// Termo didático (negado).
        didactic: usize,
    },
}

/// Afecção soleriana.
#[derive(Debug, Clone, Copy)]
pub struct SolerSpec {
    /// Nome canônico.
    pub name: &'static str,
    /// Fórmula Kleene sobre trits basais.
    pub formula: SolerFormula,
}

/// As 12 afecções solerianas.
pub const SOLER: [SolerSpec; SOLER_COUNT] = [
    SolerSpec { name: "nostalgia", formula: SolerFormula::Constitutive { a: 6, b: 9, c: 0 } },
    SolerSpec { name: "luto", formula: SolerFormula::Constitutive { a: 5, b: 13, c: 8 } },
    SolerSpec { name: "entusiasmo", formula: SolerFormula::Constitutive { a: 0, b: 14, c: 12 } },
    SolerSpec { name: "vergonha", formula: SolerFormula::Constitutive { a: 1, b: 7, c: 16 } },
    SolerSpec { name: "culpa", formula: SolerFormula::Constitutive { a: 7, b: 15, c: 6 } },
    SolerSpec { name: "admiracao", formula: SolerFormula::Constitutive { a: 14, b: 17, c: 1 } },
    SolerSpec { name: "desprezo", formula: SolerFormula::Passion { captured: 13, didactic: 14 } },
    SolerSpec { name: "inveja", formula: SolerFormula::Passion { captured: 15, didactic: 6 } },
    SolerSpec { name: "ciume", formula: SolerFormula::Passion { captured: 9, didactic: 8 } },
    SolerSpec { name: "esperanca", formula: SolerFormula::Constitutive { a: 8, b: 10, c: 12 } },
    SolerSpec { name: "raiva", formula: SolerFormula::Passion { captured: 3, didactic: 12 } },
    SolerSpec { name: "medo", formula: SolerFormula::Passion { captured: 11, didactic: 0 } },
];

/// Sistema de Panksepp e suas afecções basais constituintes.
#[derive(Debug, Clone, Copy)]
pub struct PankseppSpec {
    /// Nome do sistema.
    pub name: &'static str,
    /// Índices em [`BASAL`].
    pub members: &'static [usize],
}

/// Os 7 sistemas afetivos de Panksepp.
pub const PANKSEPP: [PankseppSpec; PANKSEPP_COUNT] = [
    PankseppSpec { name: "SEEKING", members: &[0, 14] },
    PankseppSpec { name: "RAGE", members: &[1, 3] },
    PankseppSpec { name: "FEAR", members: &[11, 12] },
    PankseppSpec { name: "LUST", members: &[14, 15] },
    PankseppSpec { name: "CARE", members: &[6, 7] },
    PankseppSpec { name: "PANIC", members: &[13, 5] },
    PankseppSpec { name: "PLAY", members: &[17, 9] },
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
    #[error("afeto: {0}")]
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
    /// Limiar de ativação em sigmas.
    pub threshold: f64,
    /// Sigma de fault dos sistemas de Panksepp.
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
            threshold: DEFAULT_THRESHOLD,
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
        if !(0.0..=6.0).contains(&self.threshold) || !self.threshold.is_finite() {
            return Err(ServiceError::Usage(
                "--threshold deve estar em [0, 6] sigmas".into(),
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
    "uso: omnimind-affect-service [OPÇÕES]

  --ticks N          número de ciclos (0 = infinito; padrão 0)
  --interval-ms MS   intervalo entre ciclos em ms (padrão 1000)
  --state-dir PATH   diretório de estado (padrão /tmp/omnimind/run/affect)
  --threshold SIGMA  limiar de ativação em sigmas da baseline local (padrão 1.0)
  --fault-sigma S    limiar de fault dos sistemas de Panksepp (padrão 3.0)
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
            "--threshold" => {
                let v = take_value("--threshold")?;
                cfg.threshold = v
                    .parse()
                    .map_err(|_| ServiceError::Usage(format!("--threshold inválido: {v}")))?;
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
CREATE TABLE IF NOT EXISTS affect_baseline (
    affect TEXT PRIMARY KEY,
    ema REAL NOT NULL,
    var REAL NOT NULL,
    samples INTEGER NOT NULL,
    updated_at REAL NOT NULL
);
CREATE TABLE IF NOT EXISTS affect_cycles (
    run_id TEXT NOT NULL,
    cycle INTEGER NOT NULL,
    ts REAL NOT NULL,
    status TEXT NOT NULL,
    channels_seen INTEGER NOT NULL,
    basal_neg INTEGER NOT NULL,
    basal_zero INTEGER NOT NULL,
    basal_pos INTEGER NOT NULL,
    soler_neg INTEGER NOT NULL,
    soler_zero INTEGER NOT NULL,
    soler_pos INTEGER NOT NULL,
    panksepp_syndrome INTEGER NOT NULL,
    faulty_systems INTEGER NOT NULL,
    frame28_norm REAL NOT NULL,
    frame28_entropy REAL NOT NULL,
    membrane_norm REAL NOT NULL,
    roundtrip_fidelity REAL NOT NULL,
    kleene_ok INTEGER NOT NULL,
    tryte_sum INTEGER NOT NULL,
    basal_trits TEXT NOT NULL,
    soler_trits TEXT NOT NULL,
    header_trits TEXT NOT NULL,
    frame28_json TEXT NOT NULL,
    panksepp_json TEXT NOT NULL,
    duration_ms REAL NOT NULL,
    parquet_path TEXT,
    reason TEXT,
    PRIMARY KEY (run_id, cycle)
);
CREATE INDEX IF NOT EXISTS idx_affect_cycles_cycle ON affect_cycles(cycle);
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
        "affect_baseline",
        "affect_cycles",
    ] {
        let n: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?;
        out.insert(table.to_string(), n);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Baseline local da máquina
// ---------------------------------------------------------------------------

/// Baseline exponencial de uma afecção (média e variância desta máquina).
#[derive(Debug, Clone, Copy, Default)]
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

fn load_baselines(conn: &Connection) -> Result<[Baseline; BASAL_COUNT], ServiceError> {
    let mut out = [Baseline::default(); BASAL_COUNT];
    let mut stmt = conn.prepare("SELECT affect, ema, var, samples FROM affect_baseline")?;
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
        if let Some(idx) = BASAL.iter().position(|b| b.name == name) {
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
        "INSERT INTO affect_baseline (affect, ema, var, samples, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(affect) DO UPDATE SET ema = excluded.ema, var = excluded.var, samples = excluded.samples, updated_at = excluded.updated_at",
    )?;
    for (spec, b) in BASAL.iter().zip(baselines.iter()) {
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

fn count_trits<const N: usize>(trits: &[Trit; N]) -> [u32; 3] {
    let mut counts = [0u32; 3];
    for &t in trits {
        counts[(t.as_i8() + 1) as usize] += 1;
    }
    counts
}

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

fn shannon_entropy_f64(values: &[f64]) -> f64 {
    let sum: f64 = values.iter().map(|v| v.abs()).sum();
    if sum <= 1e-15 || values.is_empty() {
        return 0.0;
    }
    let mut h = 0.0;
    for v in values {
        let p = v.abs() / sum;
        if p > 1e-15 {
            h -= p * p.log2();
        }
    }
    h.max(0.0)
}

fn l2_norm(values: &[f32]) -> f64 {
    values.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>().sqrt()
}

/// Linha por afecção basal publicada em `metrics.json`.
#[derive(Debug, Clone)]
pub struct AffectRow {
    /// Nome.
    pub name: String,
    /// Canal de máquina.
    pub channel: String,
    /// Valor do canal (None quando a fonte não existe).
    pub channel_value: Option<f64>,
    /// Intensidade normalizada em `[0,1]`.
    pub intensity: Option<f64>,
    /// Z-score contra a baseline local.
    pub z: f64,
    /// Trit Kleene.
    pub trit: Trit,
    /// Amostras da baseline.
    pub samples: u64,
    /// Origem.
    pub source: String,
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

/// Resultado de um ciclo afetivo.
#[derive(Debug, Clone)]
pub struct CycleOutcome {
    /// Snapshot persistido em Parquet.
    pub snap: CycleSnapshot,
    /// Linhas basais.
    pub rows: Vec<AffectRow>,
    /// Trits basais.
    pub basal: [Trit; BASAL_COUNT],
    /// Trits solerianos.
    pub soler: [Trit; SOLER_COUNT],
    /// Trits de cabeçalho.
    pub header: [Trit; HEADER_COUNT],
    /// Intensidades basais medidas (None quando ausente).
    pub intensities: [Option<f64>; BASAL_COUNT],
    /// Z-scores basais.
    pub zscores: [f64; BASAL_COUNT],
    /// Sistemas de Panksepp (nome, intensidade, z máximo, fault).
    pub panksepp: Vec<(String, Option<f64>, f64, bool)>,
    /// Sistema localizado pelo Hamming `[7,4,3]` (0-based).
    pub faulty_system: Option<usize>,
    /// `AffectFrame28` normalizado.
    pub frame28: Vec<f64>,
    /// Norma da membrana.
    pub membrane_norm: f64,
    /// Fidelidade do round-trip da membrana.
    pub roundtrip_fidelity: f64,
    /// Invariantes (Kleene, Tryte, frame, ECC).
    pub invariants_ok: bool,
    /// Round-trip dos 6 Tryte verificado.
    pub tryte_roundtrip_ok: bool,
    /// Status do ciclo.
    pub status: String,
    /// Motivo de degradação.
    pub reason: Option<String>,
    /// Partição Parquet.
    pub parquet_path: Option<PathBuf>,
    /// Round-trip Parquet verificado.
    pub parquet_verified: bool,
    /// Leitura da máquina.
    pub machine: MachineView,
    /// Baselines inicializadas neste ciclo.
    pub baseline_warmup: usize,
}

fn run_cycle(
    cfg: &ServiceConfig,
    meter: &mut CpuMeter,
    baselines: &mut [Baseline; BASAL_COUNT],
    run_id: &str,
    cycle: u32,
    state_dir: &Path,
) -> Result<CycleOutcome, ServiceError> {
    let t0 = std::time::Instant::now();
    let ts = now_epoch();
    let tel: Telemetry = telemetry::collect(meter);
    let values = tel.channel_values();

    let mut basal = [Trit::Zero; BASAL_COUNT];
    let mut intensities: [Option<f64>; BASAL_COUNT] = [None; BASAL_COUNT];
    let mut zscores = [0.0f64; BASAL_COUNT];
    let mut rows = Vec::with_capacity(BASAL_COUNT);
    let mut channels_seen = 0usize;
    let mut warmup = 0usize;

    for (idx, spec) in BASAL.iter().enumerate() {
        let raw = values[spec.channel];
        if raw.is_some() {
            channels_seen += 1;
        }
        let intensity = raw.map(|v| (v * spec.scale).clamp(0.0, 1.0));
        intensities[idx] = intensity;
        let fresh = baselines[idx].samples == 0;
        if let Some(i) = intensity {
            if fresh {
                warmup += 1;
            }
            let z = baselines[idx].zscore(i);
            zscores[idx] = z;
            basal[idx] = classify_affect_trit(Some(z), cfg.threshold);
        } else {
            basal[idx] = classify_affect_trit(None, cfg.threshold);
        }
        rows.push(AffectRow {
            name: spec.name.to_string(),
            channel: CHANNELS[spec.channel].name.to_string(),
            channel_value: raw,
            intensity,
            z: zscores[idx],
            trit: basal[idx],
            samples: baselines[idx].samples,
            source: CHANNELS[spec.channel].source.to_string(),
        });
    }

    // 12 afecções solerianas: fórmulas Kleene sobre os trits basais.
    let mut soler = [Trit::Zero; SOLER_COUNT];
    for (idx, spec) in SOLER.iter().enumerate() {
        soler[idx] = match spec.formula {
            SolerFormula::Constitutive { a, b, c } => {
                let expected = soler_product_neg_third(basal[a], basal[b], basal[c]);
                debug_assert_eq!(
                    expected,
                    basal[a].k_and(basal[b]).k_and(basal[c].k_not()),
                    "soler_product_neg_third divergiu da composição Kleene"
                );
                expected
            }
            SolerFormula::Passion { captured, didactic } => {
                let v = soler_passion_verdict(basal[captured], basal[didactic]);
                debug_assert_eq!(v, basal[captured].k_and(basal[didactic].k_not()));
                v
            }
        };
    }

    // 6 flags de cabeçalho: estados éticos (presente/potencial/ausente),
    // veredito de paixão, conjunção e disjunção de todas as basais.
    let bcounts = count_trits(&basal);
    let ethical = |n: u32| -> EthicalState {
        if n >= 6 {
            EthicalState::Presente
        } else if n >= 1 {
            EthicalState::Potencial
        } else {
            EthicalState::Ausente
        }
    };
    let header = [
        ethical(bcounts[2]).to_trit(),
        ethical(bcounts[1]).to_trit(),
        ethical(bcounts[0]).to_trit(),
        soler_passion_verdict(basal[14], basal[16]),
        fold_kleene(&basal, true),
        fold_kleene(&basal, false),
    ];

    // Empacotamento: 18 + 12 + 6 trits em 6 Tryte.
    let pack = PsychoAffectiveTrytes::pack(&basal, &soler, &header);
    let mut all36: Vec<Trit> = Vec::with_capacity(36);
    all36.extend_from_slice(&basal);
    all36.extend_from_slice(&soler);
    all36.extend_from_slice(&header);
    let mut tryte_sum: i64 = 0;
    let mut tryte_roundtrip_ok = true;
    for t in pack.basal.iter().chain(pack.soler.iter()).chain(std::iter::once(&pack.header)) {
        tryte_sum += i64::from(t.to_i16());
        let back = t.try_to_trits();
        if back != Some(t.to_trits()) {
            tryte_roundtrip_ok = false;
        }
    }

    let kleene_ok = kleene_laws_ok(&all36);

    // Panksepp: intensidade média dos membros + fault por z.
    let mut panksepp = Vec::with_capacity(PANKSEPP_COUNT);
    let mut faults = [false; PANKSEPP_COUNT];
    for (idx, spec) in PANKSEPP.iter().enumerate() {
        let mut sum = 0.0;
        let mut n = 0usize;
        let mut z_abs_max: f64 = 0.0;
        for &m in spec.members {
            if let Some(i) = intensities[m] {
                sum += i;
                n += 1;
            }
            z_abs_max = z_abs_max.max(zscores[m].abs());
        }
        let intensity = if n > 0 { Some(sum / n as f64) } else { None };
        let fault = z_abs_max > cfg.fault_sigma;
        faults[idx] = fault;
        panksepp.push((spec.name.to_string(), intensity, z_abs_max, fault));
    }
    let (panksepp_syndrome, faulty_system) = diagnose_panksepp_7(&faults);
    let faulty_systems = faults.iter().filter(|&&f| f).count();
    let ecc_selfcheck_ok = diagnose_panksepp_7(&[false; PANKSEPP_COUNT]).0 == 0;

    // AffectFrame28: 18 basais + 7 Panksepp + 3 sumários; ausente vira NAN e o
    // contrato `normalize_affect_frame_28d` fixa 0.0 (documentado no domínio).
    let mut raw28 = Vec::with_capacity(FRAME28_DIM);
    for i in &intensities {
        raw28.push(i.unwrap_or(f64::NAN));
    }
    for (_, i, _, _) in &panksepp {
        raw28.push(i.unwrap_or(f64::NAN));
    }
    let measured: Vec<f64> = intensities.iter().filter_map(|v| *v).collect();
    let mean_basal = if measured.is_empty() {
        f64::NAN
    } else {
        measured.iter().sum::<f64>() / measured.len() as f64
    };
    let max_basal = measured.iter().copied().fold(f64::NAN, f64::max);
    raw28.push(mean_basal);
    raw28.push(max_basal);
    raw28.push(f64::from(bcounts[1]) / BASAL_COUNT as f64);
    let frame28 = normalize_affect_frame_28d(&raw28);
    let frame28_norm = frame28.iter().map(|v| v * v).sum::<f64>().sqrt();
    let frame28_entropy = shannon_entropy_f64(&frame28);

    // Membrana afetiva: encode → decode com limiar na metade da amplitude.
    let emb = pack.to_membrane_embedding(cfg.membrane_dim);
    let membrane_norm = l2_norm(&emb);
    let nnz = all36.iter().filter(|&&t| t != Trit::Zero).count();
    let threshold = if nnz > 0 {
        0.5 / (nnz as f32).sqrt()
    } else {
        0.5
    };
    let decoded = decode_f32_to_trits(&emb[..36], threshold);
    let matches = decoded
        .iter()
        .zip(all36.iter())
        .filter(|(a, b)| a == b)
        .count();
    let roundtrip_fidelity = matches as f64 / 36.0;

    let mut reasons: Vec<String> = Vec::new();
    let missing = tel.missing_channels();
    if channels_seen < MIN_CHANNELS {
        reasons.push(format!(
            "canais de máquina insuficientes ({channels_seen}/{BASAL_COUNT}; mínimo {MIN_CHANNELS}); faltando: {}",
            missing.join(", ")
        ));
    }
    if !kleene_ok {
        reasons.push("leis de Kleene violadas nos 36 trits".into());
    }
    if !tryte_roundtrip_ok {
        reasons.push("round-trip de Tryte divergente".into());
    }
    if (roundtrip_fidelity - 1.0).abs() > 1e-12 {
        reasons.push(format!(
            "round-trip da membrana divergente (fidelidade {roundtrip_fidelity:.6})"
        ));
    }
    if frame28.len() != FRAME28_DIM {
        reasons.push(format!(
            "AffectFrame28 com {} dimensões (contrato exige {FRAME28_DIM})",
            frame28.len()
        ));
    }
    if !ecc_selfcheck_ok {
        reasons.push("autoteste Hamming [7,4,3] dos sistemas de Panksepp falhou".into());
    }
    let reason = if reasons.is_empty() {
        None
    } else {
        Some(reasons.join("; "))
    };
    let invariants_ok = kleene_ok
        && tryte_roundtrip_ok
        && ecc_selfcheck_ok
        && (roundtrip_fidelity - 1.0).abs() < 1e-12
        && frame28.len() == FRAME28_DIM;
    let status = if reason.is_some() { "degraded" } else { "operational" };

    let scounts = count_trits(&soler);
    let hstring = trits_string(&header);
    let bstring = trits_string(&basal);
    let sstring = trits_string(&soler);
    let frame_json = serde_json::to_string(
        &frame28.iter().map(|v| json!(v)).collect::<Vec<Value>>(),
    )?;
    let panksepp_json = serde_json::to_string(
        &panksepp
            .iter()
            .map(|(name, intensity, z, fault)| {
                json!({
                    "system": name,
                    "intensity": intensity,
                    "z_abs_max": z,
                    "fault": fault,
                })
            })
            .collect::<Vec<Value>>(),
    )?;

    let mut snap = CycleSnapshot {
        run_id: run_id.to_string(),
        cycle,
        ts,
        status: status.to_string(),
        channels_seen: channels_seen as u32,
        basal_neg: bcounts[0],
        basal_zero: bcounts[1],
        basal_pos: bcounts[2],
        soler_neg: scounts[0],
        soler_zero: scounts[1],
        soler_pos: scounts[2],
        panksepp_syndrome: u32::from(panksepp_syndrome),
        faulty_systems: faulty_systems as u32,
        frame28_norm,
        frame28_entropy,
        membrane_norm,
        roundtrip_fidelity,
        kleene_ok,
        tryte_sum,
        basal_trits: bstring,
        soler_trits: sstring,
        header_trits: hstring,
        frame28_json: frame_json,
        panksepp_json,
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
                        && read[0].basal_trits == snap.basal_trits
                        && read[0].soler_trits == snap.soler_trits
                        && read[0].frame28_json == snap.frame28_json
                        && read[0].panksepp_syndrome == snap.panksepp_syndrome;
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

    // Atualiza a baseline **depois** de medir o ciclo.
    for (idx, value) in intensities.iter().enumerate() {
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
        pressure_cpu: tel.pressure_cpu,
        pressure_mem: tel.pressure_mem,
        gpu_util_pct: tel.gpu.map(|g| g.utilization_pct),
        gpu_mem_fraction: tel.gpu.map(|g| g.memory_fraction()),
        gpu_temp_c: tel.gpu.map(|g| g.temperature_c),
        gpu_error: tel.gpu_error.clone(),
    };

    let _ = trit_entropy(&all36);

    Ok(CycleOutcome {
        status: snap.status.clone(),
        reason: snap.reason.clone(),
        snap,
        rows,
        basal,
        soler,
        header,
        intensities,
        zscores,
        panksepp,
        faulty_system,
        frame28,
        membrane_norm,
        roundtrip_fidelity,
        invariants_ok,
        tryte_roundtrip_ok,
        parquet_path,
        parquet_verified,
        machine,
        baseline_warmup: warmup,
    })
}

fn store_cycle(conn: &Connection, outcome: &CycleOutcome, ts: f64) -> Result<(), ServiceError> {
    let s = &outcome.snap;
    conn.execute(
        "INSERT INTO affect_cycles (
            run_id, cycle, ts, status, channels_seen, basal_neg, basal_zero, basal_pos,
            soler_neg, soler_zero, soler_pos, panksepp_syndrome, faulty_systems,
            frame28_norm, frame28_entropy, membrane_norm, roundtrip_fidelity, kleene_ok,
            tryte_sum, basal_trits, soler_trits, header_trits, frame28_json, panksepp_json,
            duration_ms, parquet_path, reason
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
                   ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27)",
        rusqlite::params![
            s.run_id,
            s.cycle as i64,
            s.ts,
            s.status,
            s.channels_seen as i64,
            s.basal_neg as i64,
            s.basal_zero as i64,
            s.basal_pos as i64,
            s.soler_neg as i64,
            s.soler_zero as i64,
            s.soler_pos as i64,
            s.panksepp_syndrome as i64,
            s.faulty_systems as i64,
            s.frame28_norm,
            s.frame28_entropy,
            s.membrane_norm,
            s.roundtrip_fidelity,
            i64::from(s.kleene_ok),
            s.tryte_sum,
            s.basal_trits,
            s.soler_trits,
            s.header_trits,
            s.frame28_json,
            s.panksepp_json,
            s.duration_ms,
            outcome.parquet_path.as_ref().map(|p| p.display().to_string()),
            s.reason,
        ],
    )?;

    let cycle = s.cycle as u64;
    let numeric: [(&str, f64); 15] = [
        ("channels_seen", f64::from(s.channels_seen)),
        ("basal_neg", f64::from(s.basal_neg)),
        ("basal_zero", f64::from(s.basal_zero)),
        ("basal_pos", f64::from(s.basal_pos)),
        ("soler_neg", f64::from(s.soler_neg)),
        ("soler_zero", f64::from(s.soler_zero)),
        ("soler_pos", f64::from(s.soler_pos)),
        ("panksepp_syndrome", f64::from(s.panksepp_syndrome)),
        ("faulty_systems", f64::from(s.faulty_systems)),
        ("frame28_norm", s.frame28_norm),
        ("frame28_entropy", s.frame28_entropy),
        ("membrane_norm", s.membrane_norm),
        ("roundtrip_fidelity", s.roundtrip_fidelity),
        ("tryte_sum", s.tryte_sum as f64),
        ("duration_ms", s.duration_ms),
    ];
    for (key, value) in numeric {
        insert_metric(conn, ts, cycle, key, Some(value), None)?;
    }
    insert_metric(conn, ts, cycle, "basal_trits", None, Some(&s.basal_trits))?;
    insert_metric(conn, ts, cycle, "soler_trits", None, Some(&s.soler_trits))?;
    insert_metric(conn, ts, cycle, "header_trits", None, Some(&s.header_trits))?;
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
        "threshold_sigma": cfg.threshold,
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
    let mut affects = Map::new();
    if let Some(out) = outcome {
        for row in &out.rows {
            affects.insert(
                row.name.clone(),
                json!({
                    "value": row.intensity,
                    "unit": "fraction_0_1",
                    "channel": row.channel,
                    "channel_value": row.channel_value,
                    "zscore": row.z,
                    "trit": trit_char(row.trit).to_string(),
                    "baseline_samples": row.samples,
                    "source": row.source,
                }),
            );
        }
    }
    let soler_map: Value = match outcome {
        Some(o) => json!(SOLER
            .iter()
            .enumerate()
            .map(|(i, spec)| json!({
                "name": spec.name,
                "trit": trit_char(o.soler[i]).to_string(),
                "formula": match spec.formula {
                    SolerFormula::Constitutive { a, b, c } => format!(
                        "soler_product_neg_third({}, {}, {})",
                        BASAL[a].name, BASAL[b].name, BASAL[c].name
                    ),
                    SolerFormula::Passion { captured, didactic } => format!(
                        "soler_passion_verdict({}, {})",
                        BASAL[captured].name, BASAL[didactic].name
                    ),
                },
            }))
            .collect::<Vec<Value>>()),
        None => Value::Null,
    };
    let panksepp_map: Value = match outcome {
        Some(o) => json!(o
            .panksepp
            .iter()
            .map(|(name, intensity, z, fault)| json!({
                "system": name,
                "intensity": intensity,
                "unit": "fraction_0_1",
                "z_abs_max": z,
                "fault": fault,
            }))
            .collect::<Vec<Value>>()),
        None => Value::Null,
    };
    let degraded_reasons: Vec<String> = match outcome {
        Some(o) => o
            .reason
            .as_ref()
            .map(|r| r.split("; ").map(str::to_string).collect())
            .unwrap_or_default(),
        None => reason.map(|r| vec![r.to_string()]).unwrap_or_default(),
    };
    let (bneg, bzero, bpos, sneg, szero, spos, syndrome, faulty, f28n, f28h, mnorm, fidelity) =
        match outcome {
            Some(o) => (
                o.snap.basal_neg,
                o.snap.basal_zero,
                o.snap.basal_pos,
                o.snap.soler_neg,
                o.snap.soler_zero,
                o.snap.soler_pos,
                o.snap.panksepp_syndrome,
                o.snap.faulty_systems,
                o.snap.frame28_norm,
                o.snap.frame28_entropy,
                o.snap.membrane_norm,
                o.snap.roundtrip_fidelity,
            ),
            None => (0, 0, 0, 0, 0, 0, 0, 0, 0.0, 0.0, 0.0, 0.0),
        };
    let absent_dims = outcome.map(|o| o.frame28.iter().filter(|v| **v == 0.0).count());

    json!({
        "basal": {
            "count": BASAL_COUNT,
            "channels_seen": outcome.map(|o| o.snap.channels_seen),
            "min_channels_operational": MIN_CHANNELS,
            "threshold_sigma": cfg.threshold,
            "baseline": {
                "mode": "ema_local_da_maquina",
                "alpha": cfg.ema_alpha,
                "persisted_table": "affect_baseline",
                "note": "calibração vem dos canais desta máquina; nenhum baseline do i5",
            },
            "neg": bneg,
            "zero": bzero,
            "pos": bpos,
            "trit_entropy_bits": metric(
                json!(trit_entropy(&outcome.map(|o| o.basal.to_vec()).unwrap_or_default())),
                "bits",
                "Shannon sobre {-,0,+} das 18 basais"
            ),
            "trits_string": match outcome {
                Some(o) => json!(trits_string(&o.basal)),
                None => Value::Null,
            },
            "affects": Value::Object(affects),
            "baseline_warmup_this_cycle": outcome.map(|o| o.baseline_warmup),
            "source": "omnimind_affect::classify_affect_trit + telemetry local",
            "reason": if outcome.is_none() { json!(no_cycle) } else { Value::Null },
        },
        "soler": {
            "count": SOLER_COUNT,
            "neg": sneg,
            "zero": szero,
            "pos": spos,
            "negated": match outcome {
                Some(o) => json!(trits_string(&o.soler)),
                None => Value::Null,
            },
            "affects": soler_map,
            "source": "omnimind_affect::{soler_product_neg_third, soler_passion_verdict}",
            "reason": if outcome.is_none() { json!(no_cycle) } else { Value::Null },
        },
        "header": {
            "count": HEADER_COUNT,
            "trits": match outcome {
                Some(o) => json!(trits_string(&o.header)),
                None => Value::Null,
            },
            "ethical_states": match outcome {
                Some(o) => json!({
                    "presente": trit_name(o.header[0]),
                    "potencial": trit_name(o.header[1]),
                    "ausente": trit_name(o.header[2]),
                }),
                None => Value::Null,
            },
            "source": "omnimind_affect::EthicalState + Kleene folds",
        },
        "trytes": {
            "count": 6,
            "trit_len": Tryte::LEN,
            "sum": match outcome {
                Some(o) => json!(o.snap.tryte_sum),
                None => Value::Null,
            },
            "roundtrip_ok": outcome.map(|o| o.tryte_roundtrip_ok),
            "source": "omnimind_affect::PsychoAffectiveTrytes::pack",
        },
        "panksepp": {
            "syndrome": syndrome,
            "faulty_system": outcome.and_then(|o| o.faulty_system),
            "faulty_systems": faulty,
            "fault_sigma": cfg.fault_sigma,
            "systems": panksepp_map,
            "source": "omnimind_affect::diagnose_panksepp_7 (Hamming [7,4,3])",
            "reason": if outcome.is_none() { json!(no_cycle) } else { Value::Null },
        },
        "frame28": {
            "dim": outcome.map(|o| o.frame28.len()),
            "expected_dim": FRAME28_DIM,
            "norm": metric(json!(f28n), "l2_norm", "normalize_affect_frame_28d"),
            "entropy_bits": metric(json!(f28h), "bits", "Shannon sobre |v|/Σ|v|"),
            "absent_dims": absent_dims,
            "absent_note": "posição sem medição vira 0.0 pelo contrato normalize_affect_frame_28d; a contagem fica explícita em absent_dims",
            "vector": match outcome {
                Some(o) => json!(o.frame28),
                None => Value::Null,
            },
            "source": "omnimind_affect::normalize_affect_frame_28d",
        },
        "membrane": {
            "dim": cfg.membrane_dim,
            "norm": metric(json!(mnorm), "l2_norm", "PsychoAffectiveTrytes::to_membrane_embedding"),
            "roundtrip_fidelity": metric(json!(fidelity), "fraction_0_1", "decode_f32_to_trits(encode(...))"),
        },
        "kleene": {
            "laws_ok": outcome.map(|o| o.snap.kleene_ok),
            "invariants_ok": outcome.map(|o| o.invariants_ok),
            "source": "Trit::{k_and,k_or,k_not,consensus} + De Morgan",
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
            "gpu_note": "GPU é opcional para o substrato afetivo; ausência não degrada o ciclo",
            "source": "omnimind_affect::telemetry::collect",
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
        "affect-{:x}-{:x}",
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
        "[{SERVICE_NAME}] pid={pid} run={run_id} build={} state_dir={} channels={CHANNEL_COUNT} basal={BASAL_COUNT} soler={SOLER_COUNT} threshold={} fault_sigma={} membrane_dim={} alpha={} ticks={} interval_ms={}",
        build_id(),
        cfg.state_dir.display(),
        cfg.threshold,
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
            "affect.frame",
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
            "[{SERVICE_NAME}] cycle={} status={} channels={} basal={} soler={} panksepp={} frame28_norm={:.3} fidelity={:.3} parquet_ok={} dur_ms={:.3}",
            outcome.snap.cycle,
            outcome.snap.status,
            outcome.snap.channels_seen,
            outcome.snap.basal_trits,
            outcome.snap.soler_trits,
            outcome.snap.panksepp_syndrome,
            outcome.snap.frame28_norm,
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
    let last: Option<(i64, f64, i64, String, String, i64)> = conn
        .query_row(
            "SELECT cycle, ts, channels_seen, basal_trits, soler_trits, panksepp_syndrome
             FROM affect_cycles ORDER BY cycle DESC LIMIT 1",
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
    let baseline_affects: Option<i64> = conn
        .query_row("SELECT COUNT(*) FROM affect_baseline", [], |r| r.get(0))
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
                    "affect_baseline": baseline_affects,
                    "affect_cycles": table_counts("affect_cycles"),
                },
                "last_cycle": last.map(|(cycle, ts, seen, basal, soler, syndrome)| json!({
                    "cycle": cycle,
                    "ts": ts,
                    "channels_seen": seen,
                    "basal_trits": basal,
                    "soler_trits": soler,
                    "panksepp_syndrome": syndrome,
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
                .query_row("SELECT COUNT(*) FROM affect_cycles", [], |r| r.get(0))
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
        assert!(parse_args(["--status", "--threshold", "2"]).is_err());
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
        assert!(parse_args(["--threshold", "9"]).is_err());
        assert!(parse_args(["--fault-sigma", "0.5"]).is_err());
        assert!(parse_args(["--membrane-dim", "0"]).is_err());
        assert!(parse_args(["--ema-alpha", "0"]).is_err());
        assert!(parse_args(["--nope"]).is_err());
    }

    #[test]
    fn domain_tables_are_well_formed() {
        assert_eq!(BASAL.len(), BASAL_COUNT);
        assert_eq!(SOLER.len(), SOLER_COUNT);
        assert_eq!(PANKSEPP.len(), PANKSEPP_COUNT);
        for spec in BASAL {
            assert!(spec.channel < CHANNEL_COUNT, "canal fora da tabela: {}", spec.name);
        }
        for spec in SOLER {
            match spec.formula {
                SolerFormula::Constitutive { a, b, c } => {
                    assert!(a < BASAL_COUNT && b < BASAL_COUNT && c < BASAL_COUNT);
                }
                SolerFormula::Passion { captured, didactic } => {
                    assert!(captured < BASAL_COUNT && didactic < BASAL_COUNT);
                }
            }
        }
        for spec in PANKSEPP {
            assert!(!spec.members.is_empty());
            for &m in spec.members {
                assert!(m < BASAL_COUNT, "membro inválido em {}", spec.name);
            }
        }
    }

    #[test]
    fn soler_formulas_reduce_to_kleene_composition() {
        for a in [Trit::Pos, Trit::Zero, Trit::Neg] {
            for b in [Trit::Pos, Trit::Zero, Trit::Neg] {
                for c in [Trit::Pos, Trit::Zero, Trit::Neg] {
                    assert_eq!(
                        soler_product_neg_third(a, b, c),
                        a.k_and(b).k_and(c.k_not())
                    );
                }
            }
        }
        assert_eq!(soler_passion_verdict(Trit::Pos, Trit::Neg), Trit::Pos);
        assert_eq!(soler_passion_verdict(Trit::Pos, Trit::Pos), Trit::Neg);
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
        assert_eq!(counts["affect_cycles"], 3);
        assert!(counts["service_metrics"] >= 3 * 15, "service_metrics: {counts:?}");
        assert_eq!(counts["service_runs"], 1);
        assert_eq!(counts["affect_baseline"], BASAL_COUNT as i64);

        let doc: Value =
            serde_json::from_str(&fs::read_to_string(&summary.metrics_path).unwrap()).unwrap();
        assert_eq!(doc["service"], SERVICE_NAME);
        assert_eq!(doc["cycles_total"], 3);
        assert_eq!(doc["last_cycle"], 3);
        assert!(doc["status"].as_str().unwrap() == "operational" || doc["status"].as_str().unwrap() == "degraded");
        assert_eq!(doc["domain"]["basal"]["count"], 18);
        assert_eq!(doc["domain"]["soler"]["count"], 12);
        assert_eq!(doc["domain"]["trytes"]["count"], 6);
        assert!(doc["domain"]["basal"]["trits_string"].as_str().unwrap().len() == 18);
        assert!(doc["domain"]["frame28"]["vector"].as_array().unwrap().len() == 28);
        assert!(doc["domain"]["membrane"]["roundtrip_fidelity"]["value"].as_f64().unwrap() > 0.99);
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
            .query_row("SELECT COUNT(*) FROM affect_cycles", [], |r| r.get(0))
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
            .query_row("SELECT COUNT(*) FROM affect_cycles", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 3, "ciclos acumulam entre runs");
        let runs: i64 = conn
            .query_row("SELECT COUNT(*) FROM service_runs", [], |r| r.get(0))
            .unwrap();
        assert_eq!(runs, 2);
        let samples_max: i64 = conn
            .query_row("SELECT MAX(samples) FROM affect_baseline", [], |r| r.get(0))
            .unwrap();
        assert!(samples_max >= 3, "baseline acumula amostras: {samples_max}");
        let observed: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM affect_baseline WHERE samples > 0",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(
            observed >= MIN_CHANNELS as i64,
            "baseline observada em {observed} afecções (mínimo {MIN_CHANNELS})"
        );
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
    fn trit_helpers_agree_on_counts() {
        let trits = [Trit::Pos, Trit::Zero, Trit::Neg, Trit::Pos, Trit::Pos, Trit::Neg];
        let counts = count_trits(&trits);
        assert_eq!(counts, [2, 1, 3]);
        assert!((trit_entropy(&trits) - 1.459_147_9).abs() < 1e-6);
        assert_eq!(trits_string(&trits), "+0-++-");
    }
}
