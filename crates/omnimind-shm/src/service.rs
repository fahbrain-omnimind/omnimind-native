// SPDX-License-Identifier: Apache-2.0
//! `omnimind-shm-service` — serviço de runtime do canal `OMNIHOT1` próprio do
//! `omnimind-shm` (não é o canal do workspace).
//!
//! Contrato (`docs/RUNTIME_CONTRACT.md`):
//! - processo próprio, `state.sqlite` (WAL, `synchronous=NORMAL`),
//!   `metrics.json` atômico e frame `OMNIHOT1` em `/dev/shm/omnimind_shm_service.bin`;
//! - CLI `--ticks N` (0 = infinito), `--interval-ms MS`, `--state-dir PATH`,
//!   `--once`, `--status` (somente leitura);
//! - SIGTERM/SIGINT encerram graciosamente, gravam métricas finais e saem
//!   com código 0.
//!
//! Cada ciclo: mede a máquina (`/proc`), publica o payload no **canal
//! próprio** com [`write_omnihot1_file`], lê de volta com
//! [`read_omnihot1_file`] (round-trip real com SHA-256), persiste o ciclo no
//! SQLite e publica `metrics.json`. O canal do workspace é **observado**
//! somente-leitura (proveniência), nunca escrito.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use omnimind_service_cli::{ArgScanner, CommonArgs};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{read_omnihot1_file, write_omnihot1_file};

/// Nome canônico do serviço.
pub const SERVICE_NAME: &str = "omnimind-shm-service";
/// Diretório de estado padrão (manifesto/contrato).
pub const DEFAULT_STATE_DIR: &str = "/tmp/omnimind/run/shm";
/// Canal `OMNIHOT1` **próprio** deste serviço (jamais o do workspace).
pub const DEFAULT_SHM_PATH: &str = "/dev/shm/omnimind_shm_service.bin";
/// Região do canal próprio (payload pequeno; 4 MiB de folga).
pub const DEFAULT_SHM_MAX_BYTES: usize = 4 * 1024 * 1024;
/// Canal do workspace — observado somente-leitura (nunca escrito aqui).
pub const DEFAULT_WORKSPACE_SHM_PATH: &str = "/dev/shm/omnimind_workspace.bin";
/// Região do canal do workspace (8 MiB, igual ao mailbox do workspace).
pub const DEFAULT_WORKSPACE_MAX_BYTES: usize = 8 * 1024 * 1024;

omnimind_daemon_core::define_service_error!(Shm, "shm: {0}");

pub use omnimind_daemon_core::{
    clear_shutdown, journal_mode, now_epoch, pid_alive, request_shutdown, shutdown_requested,
    sleep_interruptible, state_get,
};

/// Alias de compatibilidade para chamadores antigos.
pub fn stop_requested() -> bool {
    shutdown_requested()
}

const TABLES: &[&str] = &[
    "service_runs",
    "service_metrics",
    "service_state",
    "shm_frames",
];
omnimind_daemon_core::define_service_wrappers!(ServiceError, SCHEMA_SQL, TABLES);

impl From<crate::ShmReadError> for ServiceError {
    fn from(err: crate::ShmReadError) -> Self {
        Self::Shm(err.to_string())
    }
}

// ---------------------------------------------------------------------------
// Configuração
// ---------------------------------------------------------------------------

/// Configuração de execução do serviço de shm.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceConfig {
    pub ticks: u64,
    pub interval_ms: u64,
    pub state_dir: PathBuf,
    /// Canal próprio `OMNIHOT1` (nunca o do workspace).
    pub shm_path: PathBuf,
    pub shm_offset: usize,
    pub shm_max_bytes: usize,
    /// Canal do workspace observado somente-leitura.
    pub workspace_shm_path: PathBuf,
    pub workspace_offset: usize,
    pub workspace_max_bytes: usize,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            ticks: 0,
            interval_ms: 1000,
            state_dir: PathBuf::from(DEFAULT_STATE_DIR),
            shm_path: PathBuf::from(DEFAULT_SHM_PATH),
            shm_offset: 0,
            shm_max_bytes: DEFAULT_SHM_MAX_BYTES,
            workspace_shm_path: PathBuf::from(DEFAULT_WORKSPACE_SHM_PATH),
            workspace_offset: 0,
            workspace_max_bytes: DEFAULT_WORKSPACE_MAX_BYTES,
        }
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => false,
    }
}

impl ServiceConfig {
    pub fn db_path(&self) -> PathBuf {
        self.state_dir.join("state.sqlite")
    }
    pub fn metrics_path(&self) -> PathBuf {
        self.state_dir.join("metrics.json")
    }
    pub fn service_json_path(&self) -> PathBuf {
        self.state_dir.join("service.json")
    }

    /// O canal próprio não pode ser o canal do workspace (nem literal nem por
    /// canonicalização). Garante o requisito "canal OMNIHOT1 próprio".
    pub fn validate(&self) -> Result<(), ServiceError> {
        if self.state_dir.as_os_str().is_empty() {
            return Err(ServiceError::Usage("--state-dir vazio".into()));
        }
        if self.shm_max_bytes < 1024 {
            return Err(ServiceError::Usage("--shm-max-bytes deve ser >= 1024".into()));
        }
        let workspace_default = Path::new(DEFAULT_WORKSPACE_SHM_PATH);
        if same_file(&self.shm_path, workspace_default)
            || same_file(&self.shm_path, &self.workspace_shm_path)
        {
            return Err(ServiceError::Usage(format!(
                "--shm-path {} é o canal do workspace; o serviço exige canal próprio",
                self.shm_path.display()
            )));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Utilidades
// ---------------------------------------------------------------------------

fn fin(v: f64) -> Value {
    if v.is_finite() {
        json!(v)
    } else {
        Value::Null
    }
}

fn fin_opt(v: Option<f64>) -> Value {
    match v {
        Some(x) if x.is_finite() => json!(x),
        _ => Value::Null,
    }
}

fn sql_opt(v: Option<f64>) -> Option<f64> {
    v.filter(|x| x.is_finite())
}

// ---------------------------------------------------------------------------
// Telemetria real da máquina (/proc)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
struct CpuTimes {
    idle: u64,
    total: u64,
}

/// Amostra da máquina usada como módulos do canal próprio.
#[derive(Debug, Clone, Default)]
pub struct HostSample {
    pub collected_at: f64,
    pub ncpu: usize,
    pub cpu_util: Option<f64>,
    pub load1: Option<f64>,
    pub mem_total_kb: Option<f64>,
    pub mem_available_kb: Option<f64>,
    pub uptime_s: Option<f64>,
    pub unavailable: BTreeMap<String, String>,
}

impl HostSample {
    fn mem_used_fraction(&self) -> Option<f64> {
        match (self.mem_total_kb, self.mem_available_kb) {
            (Some(t), Some(a)) if t > 0.0 => Some(((t - a) / t).clamp(0.0, 1.0)),
            _ => None,
        }
    }
}

/// Amostrador com estado (CPU precisa de delta de jiffies).
#[derive(Debug, Default)]
pub struct HostSampler {
    prev_cpu: Option<CpuTimes>,
}

impl HostSampler {
    fn read_cpu_times() -> Option<CpuTimes> {
        let raw = fs::read_to_string("/proc/stat").ok()?;
        let line = raw.lines().next()?;
        let mut it = line.split_whitespace();
        if it.next()? != "cpu" {
            return None;
        }
        let vals: Vec<u64> = it.filter_map(|v| v.parse::<u64>().ok()).collect();
        if vals.len() < 4 {
            return None;
        }
        let total: u64 = vals.iter().sum();
        let idle = vals[3] + vals.get(4).copied().unwrap_or(0);
        Some(CpuTimes { idle, total })
    }

    fn read_meminfo() -> Option<(f64, f64)> {
        let raw = fs::read_to_string("/proc/meminfo").ok()?;
        let mut total = None;
        let mut avail = None;
        for line in raw.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                total = rest.split_whitespace().next().and_then(|v| v.parse().ok());
            } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                avail = rest.split_whitespace().next().and_then(|v| v.parse().ok());
            }
        }
        match (total, avail) {
            (Some(t), Some(a)) => Some((t, a)),
            _ => None,
        }
    }

    fn read_load1() -> Option<f64> {
        fs::read_to_string("/proc/loadavg")
            .ok()?
            .split_whitespace()
            .next()?
            .parse()
            .ok()
    }

    fn read_uptime() -> Option<f64> {
        fs::read_to_string("/proc/uptime")
            .ok()?
            .split_whitespace()
            .next()?
            .parse()
            .ok()
    }

    /// Coleta uma amostra; falhas viram `None` + motivo.
    pub fn sample(&mut self) -> HostSample {
        let mut unavailable = BTreeMap::new();
        let ncpu = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        let cpu_now = Self::read_cpu_times();
        let cpu_util = match (self.prev_cpu, cpu_now) {
            (Some(prev), Some(now)) if now.total > prev.total => {
                let d_total = (now.total - prev.total) as f64;
                let d_idle = now.idle.saturating_sub(prev.idle) as f64;
                Some(((d_total - d_idle) / d_total).clamp(0.0, 1.0))
            }
            (Some(prev), Some(now)) if now.total == prev.total => {
                unavailable.insert(
                    "cpu_util".to_string(),
                    "sem delta de jiffies entre amostras".to_string(),
                );
                None
            }
            (None, Some(_)) => {
                unavailable.insert(
                    "cpu_util".to_string(),
                    "primeira amostra de /proc/stat: delta ainda indisponível".to_string(),
                );
                None
            }
            _ => {
                unavailable.insert("cpu_util".to_string(), "/proc/stat ilegível".to_string());
                None
            }
        };
        if let Some(now) = cpu_now {
            self.prev_cpu = Some(now);
        }
        let mem = Self::read_meminfo();
        if mem.is_none() {
            unavailable.insert("meminfo".to_string(), "/proc/meminfo ilegível".to_string());
        }
        let load1 = Self::read_load1();
        if load1.is_none() {
            unavailable.insert("loadavg".to_string(), "/proc/loadavg ilegível".to_string());
        }
        let uptime_s = Self::read_uptime();
        if uptime_s.is_none() {
            unavailable.insert("uptime".to_string(), "/proc/uptime ilegível".to_string());
        }
        HostSample {
            collected_at: now_epoch(),
            ncpu,
            cpu_util,
            load1,
            mem_total_kb: mem.map(|m| m.0),
            mem_available_kb: mem.map(|m| m.1),
            uptime_s,
            unavailable,
        }
    }
}

// ---------------------------------------------------------------------------
// Linha de ciclo + SQLite
// ---------------------------------------------------------------------------

/// Uma linha de frame publicada (SQLite; o Parquet não é usado aqui — o canal
/// de troca deste serviço é o próprio `OMNIHOT1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShmFrame {
    pub run_id: String,
    pub cycle: u32,
    pub ts: f64,
    pub status: String,
    pub ok: bool,
    pub frame_cycle: u32,
    pub module_count: u32,
    pub frame_bytes: u64,
    pub sha256: String,
    pub region_bytes: u64,
    pub verified: bool,
    pub cpu_util: Option<f64>,
    pub mem_used_fraction: Option<f64>,
    pub load1: Option<f64>,
    pub workspace_present: bool,
    pub workspace_cycle: Option<u32>,
    pub workspace_modules: Option<u32>,
    pub workspace_sha256: Option<String>,
    pub duration_ms: f64,
    pub reason: Option<String>,
}

impl Default for ShmFrame {
    fn default() -> Self {
        Self {
            run_id: String::new(),
            cycle: 0,
            ts: 0.0,
            status: "degraded".to_string(),
            ok: false,
            frame_cycle: 0,
            module_count: 0,
            frame_bytes: 0,
            sha256: String::new(),
            region_bytes: 0,
            verified: false,
            cpu_util: None,
            mem_used_fraction: None,
            load1: None,
            workspace_present: false,
            workspace_cycle: None,
            workspace_modules: None,
            workspace_sha256: None,
            duration_ms: 0.0,
            reason: None,
        }
    }
}

impl ShmFrame {
    fn metric_pairs(&self) -> Vec<(&'static str, Option<f64>, Option<String>)> {
        vec![
            ("shm.frame_cycle", Some(self.frame_cycle as f64), None),
            ("shm.module_count", Some(self.module_count as f64), None),
            ("shm.frame_bytes", Some(self.frame_bytes as f64), None),
            ("shm.region_bytes", Some(self.region_bytes as f64), None),
            ("shm.sha256", None, Some(self.sha256.clone())),
            ("shm.verified", Some(if self.verified { 1.0 } else { 0.0 }), None),
            ("shm.cpu_util", self.cpu_util, None),
            ("shm.mem_used_fraction", self.mem_used_fraction, None),
            ("shm.load1", self.load1, None),
            (
                "shm.workspace_present",
                Some(if self.workspace_present { 1.0 } else { 0.0 }),
                None,
            ),
            ("shm.workspace_cycle", self.workspace_cycle.map(f64::from), None),
            ("shm.duration_ms", Some(self.duration_ms), None),
        ]
    }
}

const SCHEMA_SQL: &str = "
CREATE TABLE IF NOT EXISTS shm_frames (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id TEXT NOT NULL DEFAULT '',
    cycle INTEGER NOT NULL,
    ts REAL NOT NULL,
    status TEXT NOT NULL,
    ok INTEGER NOT NULL,
    frame_cycle INTEGER NOT NULL,
    module_count INTEGER NOT NULL,
    frame_bytes INTEGER NOT NULL,
    sha256 TEXT NOT NULL,
    region_bytes INTEGER NOT NULL,
    verified INTEGER NOT NULL,
    cpu_util REAL,
    mem_used_fraction REAL,
    load1 REAL,
    workspace_present INTEGER NOT NULL DEFAULT 0,
    workspace_cycle INTEGER,
    workspace_modules INTEGER,
    workspace_sha256 TEXT,
    duration_ms REAL NOT NULL,
    reason TEXT,
    UNIQUE(run_id, cycle)
);
CREATE INDEX IF NOT EXISTS idx_shm_frames_ts ON shm_frames(ts);
CREATE INDEX IF NOT EXISTS idx_shm_frames_run ON shm_frames(run_id, cycle);
";

fn insert_frame(conn: &Connection, rec: &ShmFrame) -> Result<(), ServiceError> {
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO shm_frames (
            run_id, cycle, ts, status, ok, frame_cycle, module_count, frame_bytes,
            sha256, region_bytes, verified, cpu_util, mem_used_fraction, load1,
            workspace_present, workspace_cycle, workspace_modules, workspace_sha256,
            duration_ms, reason
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                   ?15, ?16, ?17, ?18, ?19, ?20)",
        params![
            rec.run_id,
            rec.cycle as i64,
            rec.ts,
            rec.status,
            if rec.ok { 1 } else { 0 },
            rec.frame_cycle as i64,
            rec.module_count as i64,
            rec.frame_bytes as i64,
            rec.sha256,
            rec.region_bytes as i64,
            if rec.verified { 1 } else { 0 },
            rec.cpu_util,
            rec.mem_used_fraction,
            rec.load1,
            if rec.workspace_present { 1 } else { 0 },
            rec.workspace_cycle.map(i64::from),
            rec.workspace_modules.map(i64::from),
            rec.workspace_sha256,
            rec.duration_ms,
            rec.reason,
        ],
    )?;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO service_metrics (ts, cycle, key, value, text_value, run_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        for (key, value, text) in rec.metric_pairs() {
            stmt.execute(params![rec.ts, rec.cycle as i64, key, value, text, rec.run_id])?;
        }
    }
    tx.commit()?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Canal: escrita + round-trip
// ---------------------------------------------------------------------------

/// Observação do canal do workspace (somente leitura).
#[derive(Debug, Clone, Default)]
pub struct WorkspaceChannel {
    pub path: PathBuf,
    pub present: bool,
    pub verified: bool,
    pub cycle: Option<u64>,
    pub module_count: Option<usize>,
    pub sha256: Option<String>,
    pub reason: Option<String>,
}

fn observe_workspace(cfg: &ServiceConfig) -> WorkspaceChannel {
    let mut obs = WorkspaceChannel {
        path: cfg.workspace_shm_path.clone(),
        ..Default::default()
    };
    if !obs.path.exists() {
        obs.reason = Some(format!("canal do workspace ausente: {}", obs.path.display()));
        return obs;
    }
    obs.present = true;
    match read_omnihot1_file(&obs.path, cfg.workspace_offset, cfg.workspace_max_bytes) {
        Ok(snap) => {
            obs.verified = true;
            obs.cycle = snap.header.cycle;
            obs.module_count = snap.header.module_count;
            obs.sha256 = Some(snap.payload_sha256);
        }
        Err(e) => obs.reason = Some(e.to_string()),
    }
    obs
}

/// Resultado do round-trip do canal próprio.
struct RoundTrip {
    bytes: u64,
    sha256: String,
    verified: bool,
    reason: Option<String>,
}

/// Payload publicado no canal próprio.
fn build_payload(cycle: u32, ts: f64, sample: &HostSample) -> Value {
    let mem_used = sample.mem_used_fraction();
    let mut modules = serde_json::Map::new();
    modules.insert(
        "host.cpu".into(),
        json!([sample.cpu_util.map(|v| v as f32).unwrap_or(0.0)]),
    );
    modules.insert(
        "host.ram".into(),
        json!([mem_used.map(|v| v as f32).unwrap_or(0.0)]),
    );
    modules.insert(
        "host.load1".into(),
        json!([sample.load1.unwrap_or(0.0) as f32]),
    );
    modules.insert(
        "host.uptime_days".into(),
        json!([((sample.uptime_s.unwrap_or(0.0) / 86_400.0) as f32)]),
    );
    modules.insert(
        "service.cycle".into(),
        json!([(cycle as f64 % 1000.0) / 1000.0]),
    );
    let module_count = modules.len();
    json!({
        "schema": "omnimind.shm.channel/v1",
        "cycle": cycle,
        "ts": fin(ts),
        "producer": SERVICE_NAME,
        "channel": DEFAULT_SHM_PATH,
        "module_count": module_count,
        "modules": modules,
        "host": {
            "ncpu": sample.ncpu,
            "cpu_util": fin_opt(sample.cpu_util),
            "mem_used_fraction": fin_opt(mem_used),
            "load1": fin_opt(sample.load1),
            "uptime_s": fin_opt(sample.uptime_s),
            "unavailable": serde_json::to_value(&sample.unavailable).unwrap_or(json!({})),
            "source": ["/proc/stat", "/proc/meminfo", "/proc/loadavg", "/proc/uptime"],
        },
    })
}
fn write_and_verify(
    cfg: &ServiceConfig,
    cycle: u32,
    module_count: usize,
    payload: &Value,
) -> RoundTrip {
    let mut trip = RoundTrip {
        bytes: 0,
        sha256: String::new(),
        verified: false,
        reason: None,
    };
    let written = match write_omnihot1_file(
        &cfg.shm_path,
        cfg.shm_offset,
        cfg.shm_max_bytes,
        cycle as u64,
        module_count,
        payload,
    ) {
        Ok(n) => n,
        Err(e) => {
            trip.reason = Some(format!("escrita OMNIHOT1 falhou: {e}"));
            return trip;
        }
    };
    trip.bytes = written as u64;
    match read_omnihot1_file(&cfg.shm_path, cfg.shm_offset, cfg.shm_max_bytes) {
        Ok(snap) => {
            trip.sha256 = snap.payload_sha256.clone();
            let modules = snap
                .payload_json
                .get("modules")
                .and_then(|m| m.as_object())
                .map(|m| m.len())
                .unwrap_or(0);
            let check = snap.header.cycle == Some(cycle as u64)
                && snap.header.module_count == Some(module_count)
                && snap.payload_json.get("cycle").and_then(Value::as_u64) == Some(cycle as u64)
                && modules == module_count
                && snap.header.payload_sha256.as_deref() == Some(snap.payload_sha256.as_str());
            if check {
                trip.verified = true;
            } else {
                trip.reason = Some(format!(
                    "round-trip divergente: header.cycle={:?} module_count={:?} payload_modules={modules} esperado={module_count}",
                    snap.header.cycle, snap.header.module_count
                ));
            }
        }
        Err(e) => trip.reason = Some(format!("leitura OMNIHOT1 falhou: {e}")),
    }
    trip
}

// ---------------------------------------------------------------------------
// Serviço
// ---------------------------------------------------------------------------

/// O serviço do canal `OMNIHOT1` próprio.
pub struct Service {
    pub cfg: ServiceConfig,
    pub run_id: String,
    pub started_at: f64,
    pub build: String,
    pub cycles_total: u64,
    pub cycles_ok: u64,
    pub cycles_failed: u64,
    pub last_error: Option<String>,
    pub status: String,
    last: Option<ShmFrame>,
    last_trip: RoundTrip,
    last_host: HostSample,
    last_workspace: WorkspaceChannel,
    conn: Connection,
    sampler: HostSampler,
}

impl Service {
    /// Cria dirs, abre `state.sqlite` (WAL), valida o canal próprio e publica
    /// métricas iniciais.
    pub fn start(cfg: ServiceConfig) -> Result<Self, ServiceError> {
        cfg.validate()?;
        fs::create_dir_all(&cfg.state_dir)?;
        let conn = init_db(&cfg.db_path())?;
        let build = build_id().to_string();
        let started_at = now_epoch();
        let run_id = format!("shm-{:x}-{:x}", (started_at * 1e9) as u64, std::process::id());
        omnimind_daemon_core::start_run(&conn, &run_id, started_at, &build)?;
        let _ = omnimind_daemon_core::state_put(
            &conn,
            "journal_mode",
            &journal_mode(&conn).unwrap_or_else(|| "unknown".to_string()),
            started_at,
        );

        let mut svc = Self {
            cfg,
            run_id,
            started_at,
            build,
            cycles_total: 0,
            cycles_ok: 0,
            cycles_failed: 0,
            last_error: None,
            status: "degraded".to_string(),
            last: None,
            last_trip: RoundTrip {
                bytes: 0,
                sha256: String::new(),
                verified: false,
                reason: None,
            },
            last_host: HostSample::default(),
            last_workspace: WorkspaceChannel::default(),
            conn,
            sampler: HostSampler::default(),
        };
        let _ = svc.sampler.sample();

        let service_json = json!({
            "service": SERVICE_NAME,
            "run_id": svc.run_id,
            "build": svc.build,
            "state_dir": svc.cfg.state_dir.display().to_string(),
            "db_path": svc.cfg.db_path().display().to_string(),
            "shm_path": svc.cfg.shm_path.display().to_string(),
            "shm_offset": svc.cfg.shm_offset,
            "shm_max_bytes": svc.cfg.shm_max_bytes,
            "own_channel": true,
            "workspace_shm_path": svc.cfg.workspace_shm_path.display().to_string(),
            "workspace_read_only": true,
        });
        omnimind_daemon_core::write_metrics(&svc.cfg.service_json_path(), &service_json)?;
        let metrics = svc.metrics_json();
        svc.write_metrics(&metrics)?;
        Ok(svc)
    }

    /// Executa um ciclo: mede, publica no canal próprio, lê de volta, persiste.
    pub fn tick(&mut self) -> ShmFrame {
        let t0 = Instant::now();
        let cycle = (self.cycles_total + 1) as u32;
        let ts = now_epoch();
        let sample = self.sampler.sample();
        let payload = build_payload(cycle, ts, &sample);
        let module_count = payload
            .get("modules")
            .and_then(|m| m.as_object())
            .map(|m| m.len())
            .unwrap_or(0);
        let trip = write_and_verify(&self.cfg, cycle, module_count, &payload);
        let workspace = observe_workspace(&self.cfg);

        let mut reasons = Vec::new();
        if let Some(r) = &trip.reason {
            reasons.push(format!("canal próprio: {r}"));
        }
        if let Some(r) = &sample.unavailable.get("cpu_util") {
            // Primeira amostra não tem delta: informativo, não degrada.
            if !r.contains("primeira amostra") {
                reasons.push(format!("cpu_util: {r}"));
            }
        }

        let mut record = ShmFrame {
            run_id: self.run_id.clone(),
            cycle,
            ts,
            status: if trip.verified { "operational" } else { "degraded" }.to_string(),
            ok: trip.verified,
            frame_cycle: cycle,
            module_count: module_count as u32,
            frame_bytes: trip.bytes,
            sha256: trip.sha256.clone(),
            region_bytes: (self.cfg.shm_offset + self.cfg.shm_max_bytes) as u64,
            verified: trip.verified,
            cpu_util: sql_opt(sample.cpu_util),
            mem_used_fraction: sql_opt(sample.mem_used_fraction()),
            load1: sql_opt(sample.load1),
            workspace_present: workspace.verified,
            workspace_cycle: workspace.cycle.map(|c| c as u32),
            workspace_modules: workspace.module_count.map(|m| m as u32),
            workspace_sha256: workspace.sha256.clone(),
            duration_ms: 0.0,
            reason: None,
        };
        record.duration_ms = t0.elapsed().as_secs_f64() * 1000.0;
        record.reason = if reasons.is_empty() {
            None
        } else {
            Some(reasons.join("; "))
        };
        if record.reason.is_some() {
            record.status = "degraded".to_string();
        }

        let mut ok = record.ok;
        if let Err(e) = insert_frame(&self.conn, &record) {
            ok = false;
            record.ok = false;
            record.status = "degraded".to_string();
            self.last_error = Some(format!("persistência falhou: {e}"));
            record.reason = Some(format!(
                "{}persistência falhou: {e}",
                record
                    .reason
                    .as_ref()
                    .map(|r| format!("{r}; "))
                    .unwrap_or_default()
            ));
        }
        self.cycles_total += 1;
        if ok {
            self.cycles_ok += 1;
        } else {
            self.cycles_failed += 1;
        }
        self.status = record.status.clone();
        if record.reason.is_some() {
            self.last_error = record.reason.clone();
        }
        self.last_trip = trip;
        self.last_host = sample;
        self.last_workspace = workspace;
        self.last = Some(record.clone());

        let metrics = self.metrics_json();
        if let Err(e) = self.write_metrics(&metrics) {
            self.last_error = Some(format!("metrics: {e}"));
        }
        let _ = omnimind_daemon_core::state_put(&self.conn, "cycles_total", &self.cycles_total.to_string(), now_epoch());
        let _ = omnimind_daemon_core::state_put(&self.conn, "last_status", &self.status, now_epoch());
        record
    }

    /// Finaliza o run e publica as métricas finais.
    pub fn finish(&mut self, final_status: &str) -> Result<(), ServiceError> {
        let ended_at = now_epoch();
        self.conn.execute(
            "UPDATE service_runs SET ended_at = ?1, status = ?2 WHERE run_id = ?3",
            params![ended_at, final_status, self.run_id],
        )?;
        let _ = omnimind_daemon_core::state_put(&self.conn, "run_status", final_status, ended_at);
        let mut metrics = self.metrics_json();
        if let Value::Object(map) = &mut metrics {
            map.insert(
                "run".into(),
                json!({
                    "run_id": self.run_id,
                    "status": final_status,
                    "ended_at": ended_at,
                    "stopped_by_signal": final_status == "terminated",
                }),
            );
        }
        self.write_metrics(&metrics)?;
        Ok(())
    }

    fn write_metrics(&self, body: &Value) -> Result<(), ServiceError> {
        omnimind_daemon_core::write_metrics(&self.cfg.metrics_path(), body)?;
        Ok(())
    }

    /// Documento mínimo do contrato.
    pub fn metrics_json(&self) -> Value {
        let domain = self.domain_json();
        json!({
            "service": SERVICE_NAME,
            "status": self.status,
            "pid": std::process::id(),
            "started_at": fin(self.started_at),
            "updated_at": fin(now_epoch()),
            "build": self.build,
            "state_dir": self.cfg.state_dir.display().to_string(),
            "db_path": self.cfg.db_path().display().to_string(),
            "cycles_total": self.cycles_total,
            "cycles_ok": self.cycles_ok,
            "cycles_failed": self.cycles_failed,
            "last_cycle": self.last.as_ref().map(|f| f.cycle).unwrap_or(0),
            "last_success": self.last.as_ref().map(|f| f.verified).unwrap_or(false),
            "last_error": self.last_error,
            "domain": domain,
        })
    }

    fn domain_json(&self) -> Value {
        let no_cycle = "nenhum ciclo executado ainda";
        let trip = &self.last_trip;
        let host = &self.last_host;
        let ws = &self.last_workspace;
        json!({
            "frame": {
                "path": self.cfg.shm_path.display().to_string(),
                "offset": self.cfg.shm_offset,
                "region_bytes": self.cfg.shm_max_bytes,
                "frame_bytes": self.last.as_ref().map(|f| f.frame_bytes),
                "sha256": if trip.sha256.is_empty() { Value::Null } else { json!(trip.sha256) },
                "cycle": self.last.as_ref().map(|f| f.frame_cycle),
                "module_count": self.last.as_ref().map(|f| f.module_count),
                "verified": if self.last.is_some() { json!(trip.verified) } else { Value::Null },
                "reader": "omnimind_shm::read_omnihot1_file",
                "writer": "omnimind_shm::write_omnihot1_file",
                "format": "OMNIHOT1/gzip+json/SHA-256",
                "own_channel": true,
                "reason": if self.last.is_none() { json!(no_cycle) } else { json!(trip.reason) },
            },
            "workspace_channel": {
                "path": ws.path.display().to_string(),
                "present": ws.present,
                "verified": ws.verified,
                "cycle": ws.cycle,
                "module_count": ws.module_count,
                "sha256": ws.sha256,
                "access": "read_only",
                "reason": ws.reason,
            },
            "host": {
                "status": "real",
                "ncpu": host.ncpu,
                "cpu_util": fin_opt(host.cpu_util),
                "mem_used_fraction": fin_opt(host.mem_used_fraction()),
                "load1": fin_opt(host.load1),
                "uptime_s": fin_opt(host.uptime_s),
                "unavailable": serde_json::to_value(&host.unavailable).unwrap_or(json!({})),
                "source": ["/proc/stat", "/proc/meminfo", "/proc/loadavg", "/proc/uptime"],
            },
            "channel_modules": ["host.cpu", "host.ram", "host.load1", "host.uptime_days", "service.cycle"],
            "degraded_reasons": self.last.as_ref().and_then(|f| f.reason.clone()).map(|r| vec![r]).unwrap_or_default(),
            "cycle_status": self.last.as_ref().map(|f| f.status.clone()),
            "cycle_duration_ms": self.last.as_ref().map(|f| fin(f.duration_ms)),
            "units": {
                "frame.region_bytes": "bytes",
                "frame.frame_bytes": "bytes",
                "host.cpu_util": "fraction_0_1",
                "host.mem_used_fraction": "fraction_0_1",
                "host.load1": "loadavg_1min",
            },
            "origin": {
                "machine_state": "esta máquina (sem baseline i5)",
                "channel": "canal OMNIHOT1 próprio do omnimind-shm",
                "workspace_channel": "observado somente-leitura (nunca escrito)",
            },
        })
    }
}

// ---------------------------------------------------------------------------
// Status somente-leitura
// ---------------------------------------------------------------------------

fn enrich_status_from_db(conn: &Connection, doc: &mut Value) {
    let count = |table: &str| -> Option<i64> {
        conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .ok()
    };
    let last: Option<(i64, f64, i64, i64, String, i64)> = conn
        .query_row(
            "SELECT cycle, ts, frame_cycle, module_count, sha256, verified
             FROM shm_frames ORDER BY cycle DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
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
    if let Value::Object(map) = doc {
        map.insert(
            "db".into(),
            json!({
                "path": Value::Null,
                "journal_mode": state_get(conn, "journal_mode").or_else(|| journal_mode(conn)),
                "tables": {
                    "service_runs": count("service_runs"),
                    "service_metrics": count("service_metrics"),
                    "shm_frames": count("shm_frames"),
                    "service_state": count("service_state"),
                },
                "last_frame": last.map(|(cycle, ts, frame_cycle, module_count, sha256, verified)| json!({
                    "cycle": cycle,
                    "ts": ts,
                    "frame_cycle": frame_cycle,
                    "module_count": module_count,
                    "sha256": sha256,
                    "verified": verified != 0,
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

fn frame_status(cfg: &ServiceConfig) -> Value {
    match read_omnihot1_file(&cfg.shm_path, cfg.shm_offset, cfg.shm_max_bytes) {
        Ok(snap) => json!({
            "path": cfg.shm_path.display().to_string(),
            "present": true,
            "verified": true,
            "cycle": snap.header.cycle,
            "module_count": snap.header.module_count,
            "sha256": snap.payload_sha256,
            "reader": "omnimind_shm::read_omnihot1_file",
        }),
        Err(e) => json!({
            "path": cfg.shm_path.display().to_string(),
            "present": cfg.shm_path.exists(),
            "verified": false,
            "reason": e.to_string(),
        }),
    }
}

fn parsed_source(metrics_path: &Path) -> bool {
    fs::read_to_string(metrics_path)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .map(|v| v.get("service").and_then(Value::as_str) == Some(SERVICE_NAME))
        .unwrap_or(false)
}

/// Lê status **sem escrever nada** (`metrics.json` + SQLite `mode=ro` + canal
/// próprio e do workspace lidos pelo leitor canônico).
pub fn status_report(cfg: &ServiceConfig) -> Value {
    let db_path = cfg.db_path();
    let metrics_path = cfg.metrics_path();
    let parsed = fs::read_to_string(&metrics_path)
        .ok()
        .and_then(|body| serde_json::from_str::<Value>(&body).ok())
        .filter(|v| v.get("service").and_then(Value::as_str) == Some(SERVICE_NAME));

    let mut doc = match parsed {
        Some(doc) => doc,
        None => {
            let mut doc = json!({
                "service": SERVICE_NAME,
                "status": "absent",
                "pid": Value::Null,
                "started_at": Value::Null,
                "updated_at": fin(now_epoch()),
                "build": build_id(),
                "state_dir": cfg.state_dir.display().to_string(),
                "db_path": db_path.display().to_string(),
                "metrics_path": metrics_path.display().to_string(),
                "cycles_total": Value::Null,
                "cycles_ok": Value::Null,
                "cycles_failed": Value::Null,
                "last_cycle": Value::Null,
                "last_success": Value::Null,
                "last_error": "sem metrics.json e sem state.sqlite: serviço nunca executou neste state_dir",
                "domain": {"source": "status_from_db"},
            });
            if db_path.exists() {
                if let Ok(conn) = open_read_only(&db_path) {
                    enrich_status_from_db(&conn, &mut doc);
                    let cycles: Option<i64> = conn
                        .query_row("SELECT COUNT(*) FROM shm_frames", [], |r| r.get(0))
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
    };

    if db_path.exists() {
        if let Ok(conn) = open_read_only(&db_path) {
            enrich_status_from_db(&conn, &mut doc);
        }
    }
    if let Value::Object(map) = &mut doc {
        map.insert("read_only".into(), json!(true));
        map.insert("writes".into(), json!(0));
        map.insert(
            "source".into(),
            json!(if parsed_source(&metrics_path) {
                "metrics.json+sqlite"
            } else {
                "sqlite"
            }),
        );
        map.insert("db_path".into(), json!(db_path.display().to_string()));
        map.insert("updated_at".into(), json!(now_epoch()));
        map.insert("frame_live".into(), frame_status(cfg));
        map.insert("workspace_channel_live".into(), {
            let ws = observe_workspace(cfg);
            json!({
                "path": ws.path.display().to_string(),
                "present": ws.present,
                "verified": ws.verified,
                "cycle": ws.cycle,
                "module_count": ws.module_count,
                "sha256": ws.sha256,
                "reason": ws.reason,
            })
        });
    }
    doc
}

/// Contagens por tabela (evidência/testes).
pub fn db_table_counts(path: &Path) -> Result<Vec<(String, i64)>, ServiceError> {
    Ok(table_counts(path)?.into_iter().collect())
}

#[derive(Debug, Clone)]
pub enum ServiceCommand {
    Help,
    Status(ServiceConfig),
    Run(ServiceConfig),
}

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

    while let Some(arg) = scanner.next_arg() {
        if common.handle(&arg, &mut scanner).map_err(ServiceError::Usage)? {
            continue;
        }
        match arg.as_str() {
            "--shm-path" => cfg.shm_path = PathBuf::from(scanner.take_value("--shm-path").map_err(ServiceError::Usage)?),
            "--shm-offset" => cfg.shm_offset = scanner.take_parsed("--shm-offset").map_err(ServiceError::Usage)?,
            "--shm-max-bytes" => cfg.shm_max_bytes = scanner.take_parsed("--shm-max-bytes").map_err(ServiceError::Usage)?,
            "--workspace-shm-path" => cfg.workspace_shm_path = PathBuf::from(scanner.take_value("--workspace-shm-path").map_err(ServiceError::Usage)?),
            "--workspace-max-bytes" => cfg.workspace_max_bytes = scanner.take_parsed("--workspace-max-bytes").map_err(ServiceError::Usage)?,
            other => return Err(ServiceError::Usage(ArgScanner::unknown_argument(other))),
        }
    }

    cfg.state_dir = common.state_dir().to_path_buf();
    if common.status_mode() {
        common.check_status_exclusivity(false).map_err(ServiceError::Usage)?;
        return Ok(ServiceCommand::Status(cfg));
    }
    common.resolve_once().map_err(ServiceError::Usage)?;
    cfg.ticks = common.ticks();
    cfg.interval_ms = common.interval_ms();
    cfg.validate()?;
    Ok(ServiceCommand::Run(cfg))
}

pub type RunSummary = omnimind_daemon_core::RunSummary<()>;

pub fn run(cfg: &ServiceConfig) -> Result<RunSummary, ServiceError> {
    cfg.validate()?;
    clear_shutdown();
    omnimind_daemon_core::install_signal_handlers()?;
    let ticks = cfg.ticks;
    let interval_ms = cfg.interval_ms;

    let mut svc = Service::start(cfg.clone())?;
    println!(
        "[{SERVICE_NAME}] pid={} run={} build={} state_dir={} own_channel={} workspace_channel={} ticks={} interval_ms={}",
        std::process::id(),
        svc.run_id,
        svc.build,
        svc.cfg.state_dir.display(),
        svc.cfg.shm_path.display(),
        svc.cfg.workspace_shm_path.display(),
        if ticks == 0 { "inf".to_string() } else { ticks.to_string() },
        interval_ms
    );

    let mut ran: u64 = 0;
    loop {
        let rec = svc.tick();
        ran += 1;
        println!(
            "[{SERVICE_NAME}] cycle={} status={} frame_cycle={} modules={} bytes={} sha256={} verified={} workspace={} dur_ms={:.3}",
            rec.cycle, rec.status, rec.frame_cycle, rec.module_count,
            rec.frame_bytes, rec.sha256, rec.verified,
            rec.workspace_cycle.map(|c| c.to_string()).unwrap_or_else(|| "null".into()),
            rec.duration_ms
        );
        if ticks != 0 && ran >= ticks {
            break;
        }
        if sleep_interruptible(interval_ms) {
            println!("[{SERVICE_NAME}] sinal recebido: parando após {ran} ciclo(s)");
            break;
        }
    }

    let stopped = shutdown_requested();
    let final_status = if stopped {
        "terminated"
    } else if svc.cycles_failed > 0 {
        "failed"
    } else {
        "completed"
    };
    svc.finish(final_status)?;

    Ok(RunSummary {
        run_id: svc.run_id.clone(),
        cycles_total: svc.cycles_total,
        cycles_ok: svc.cycles_ok,
        cycles_failed: svc.cycles_failed,
        stopped_by_signal: stopped,
        run_status: final_status.to_string(),
        status: if svc.cycles_failed == 0 { "operational" } else { "degraded" }.to_string(),
        last_error: None,
        db_path: svc.cfg.db_path(),
        metrics_path: svc.cfg.metrics_path(),
        parquet: (),
    })
}

/// Ajuda do binário.
pub fn usage_text() -> &'static str {
    "uso: omnimind-shm-service [OPÇÕES]

  --ticks N              número de ciclos (0 = infinito; padrão 0)
  --interval-ms MS       intervalo entre ciclos em ms (padrão 1000)
  --state-dir PATH       diretório de estado (padrão /tmp/omnimind/run/shm)
  --shm-path PATH        canal OMNIHOT1 próprio (padrão /dev/shm/omnimind_shm_service.bin;
                         o canal do workspace é rejeitado)
  --shm-offset N         offset do frame no canal próprio (padrão 0)
  --shm-max-bytes N      região do canal próprio (padrão 4194304)
  --workspace-shm-path PATH  canal do workspace observado somente-leitura
  --once                 roda um único ciclo e sai
  --status               imprime o status em JSON e sai, sem escrever nada
  -h, --help             mostra esta ajuda"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_channel_defaults_and_validation() {
        let cfg = ServiceConfig::default();
        assert_eq!(cfg.shm_path, PathBuf::from(DEFAULT_SHM_PATH));
        assert_ne!(cfg.shm_path, PathBuf::from(DEFAULT_WORKSPACE_SHM_PATH));
        cfg.validate().unwrap();

        let mut bad = cfg.clone();
        bad.shm_path = PathBuf::from(DEFAULT_WORKSPACE_SHM_PATH);
        assert!(bad.validate().is_err(), "canal do workspace deve ser rejeitado");

        let mut same = cfg.clone();
        same.workspace_shm_path = same.shm_path.clone();
        assert!(same.validate().is_err());
    }

    #[test]
    fn empty_state_dir_status_is_absent_and_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = ServiceConfig::default();
        cfg.state_dir = dir.path().to_path_buf();
        cfg.shm_path = dir.path().join("own-channel.bin");
        cfg.workspace_shm_path = dir.path().join("workspace-channel.bin");
        let doc = status_report(&cfg);
        assert_eq!(doc["service"], SERVICE_NAME);
        assert_eq!(doc["status"], "absent");
        assert_eq!(doc["read_only"], true);
        assert_eq!(doc["writes"], 0);
        let entries: Vec<_> = fs::read_dir(dir.path()).unwrap().flatten().collect();
        assert!(entries.is_empty(), "status escreveu em diretório vazio");
    }

    #[test]
    fn payload_has_five_modules_and_real_host_fields() {
        let mut sampler = HostSampler::default();
        let sample = sampler.sample();
        let payload = build_payload(3, 1000.0, &sample);
        assert_eq!(payload["cycle"], 3);
        assert_eq!(payload["module_count"], 5);
        assert_eq!(
            payload["modules"].as_object().unwrap().len(),
            5,
            "módulos do canal"
        );
        assert!(payload["host"]["mem_used_fraction"].is_number());
    }
}
