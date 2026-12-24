// SPDX-License-Identifier: Apache-2.0
//! Shared runtime boilerplate for OmniMind daemon services:
//! - SIGTERM/SIGINT cooperative shutdown flags
//! - Atomic file writes and `metrics.json` document assembly
//! - Operational SQLite (`service_runs`, `service_metrics`, `service_state`) + read-only immutable open
//! - `bus.sqlite` inbound trace persistence (`bus_integration_phi`, `bus_events_acked`, `bus_cursor`)

use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Once;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub mod paths;

/// Errors produced by shared daemon infrastructure helpers.
#[derive(Debug, thiserror::Error)]
pub enum DaemonError {
    #[error("erro de I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("erro de SQLite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("erro de JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Usage(String),
}

// ---------------------------------------------------------------------------
// Common runtime contract (CLI flags shared by every daemon service)
// ---------------------------------------------------------------------------

/// Validates the common execution flags shared by every daemon service:
/// `--interval-ms` within the contract bound (1 h) and a non-empty `--state-dir`.
///
/// This is the single implementation of the two checks that each
/// `ServiceConfig::validate` used to repeat; the returned strings are the exact
/// contract messages, so callers keep mapping them to `ServiceError::Usage`
/// (CLI exit code 2) unchanged.
pub fn validate_common_config(interval_ms: u64, state_dir: &Path) -> Result<(), String> {
    if interval_ms > 3_600_000 {
        return Err("--interval-ms acima de 3600000 ms não é aceito".to_string());
    }
    if state_dir.as_os_str().is_empty() {
        return Err("--state-dir vazio".to_string());
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Signals & shutdown
// ---------------------------------------------------------------------------

static SHUTDOWN: AtomicBool = AtomicBool::new(false);
static SIGNALS: Once = Once::new();

extern "C" fn handle_signal(_sig: libc::c_int) {
    SHUTDOWN.store(true, Ordering::Release);
}

/// `true` when SIGTERM/SIGINT or [`request_shutdown`] has requested stop.
pub fn shutdown_requested() -> bool {
    SHUTDOWN.load(Ordering::Acquire)
}

/// Request graceful shutdown programmatically.
pub fn request_shutdown() {
    SHUTDOWN.store(true, Ordering::Release);
}

/// Reset the shutdown flag (used by in-process tests).
pub fn clear_shutdown() {
    SHUTDOWN.store(false, Ordering::Release);
}

/// Install SIGTERM/SIGINT handlers (idempotent).
pub fn install_signal_handlers() -> Result<(), DaemonError> {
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
                result = Err(DaemonError::Usage(format!(
                    "não foi possível instalar handler para o sinal {sig}"
                )));
            }
        }
    });
    result
}

/// Sleep in 20 ms slices, returning `true` immediately if shutdown was requested.
pub fn sleep_interruptible(total_ms: u64) -> bool {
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
// Time, atomic files, and metrics JSON
// ---------------------------------------------------------------------------

/// Current UNIX epoch in seconds.
pub fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Atomic file write (`.tmp` + fsync + rename + parent dir fsync).
///
/// O nome temporário inclui PID e um contador monotônico por processo: sem
/// isso, dois escritores concorrentes no mesmo caminho poderiam truncar/limpar
/// o `.tmp` um do outro entre `File::create` e o rename.
static WRITE_SEQ: AtomicU64 = AtomicU64::new(0);

pub fn atomic_write(path: &Path, body: &str) -> Result<(), DaemonError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let seq = WRITE_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_file_name(format!(
        "{}.tmp.{}.{}",
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "out".into()),
        std::process::id(),
        seq
    ));
    let result = (|| -> Result<(), DaemonError> {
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
    })();
    if result.is_err() {
        // Não deixa `.tmp` órfão em caso de falha de write/rename.
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Pretty-print and atomically write `metrics.json`.
pub fn write_metrics(path: &Path, doc: &Value) -> Result<(), DaemonError> {
    atomic_write(path, &serde_json::to_string_pretty(doc)?)
}

/// Estado do processo lido de `/proc/<pid>/stat` (como `Z`, `S`, `R`...).
///
/// O campo `state` é o 3º campo da linha, mas o `comm` (entre parênteses) pode
/// conter espaços/parenteses, então o parse começa após o último `)`.
fn proc_state(pid: u64) -> Option<char> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let close = stat.rfind(')')?;
    let rest = stat.get(close + 2..)?;
    rest.split_whitespace().next()?.chars().next()
}

/// `true` if `/proc/<pid>` exists and the process is not a zombie (or dead).
///
/// Zumbis (`Z`) ainda aparecem em `/proc` e em `kill -0`, mas não executam
/// nada nem publicam metrics; tratá-los como vivos faria `--status` e o
/// supervisor acusarem serviços mortos como running.
pub fn pid_alive(pid: Option<u64>) -> bool {
    match pid {
        Some(p) if p > 0 => {
            if !Path::new(&format!("/proc/{p}")).exists() {
                return false;
            }
            !matches!(proc_state(p), Some('Z') | Some('X'))
        }
        _ => false,
    }
}

/// Wrap a measured metric value with `unit` and `source`.
pub fn metric(value: Value, unit: &str, source: &str) -> Value {
    json!({ "value": value, "unit": unit, "source": source })
}

/// Wrap an optional `f64` metric with explicit `reason` when null/non-finite.
pub fn metric_or_null(value: Option<f64>, unit: &str, source: &str, reason: Option<&str>) -> Value {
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

/// Static metadata identifying a daemon's `metrics.json` envelope.
pub struct MetricsMeta<'a> {
    pub service_name: &'a str,
    pub schema_version: &'a str,
    pub build: &'a str,
    pub state_dir: &'a Path,
    pub db_path: &'a Path,
}

/// Assemble the standard top-level `metrics.json` document.
#[allow(clippy::too_many_arguments)]
pub fn metrics_document(
    meta: &MetricsMeta<'_>,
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
        "service": meta.service_name,
        "status": status,
        "pid": pid,
        "started_at": started_at,
        "updated_at": updated_at,
        "build": meta.build,
        "state_dir": meta.state_dir.display().to_string(),
        "db_path": meta.db_path.display().to_string(),
        "cycles_total": cycles_total,
        "cycles_ok": cycles_ok,
        "cycles_failed": cycles_failed,
        "last_cycle": last_cycle,
        "last_success": last_success,
        "last_error": last_error,
        "domain": domain,
        "schema_version": meta.schema_version,
    })
}

// ---------------------------------------------------------------------------
// Operational SQLite helpers
// ---------------------------------------------------------------------------

/// Open the service SQLite DB with `WAL`, `synchronous=NORMAL`, `busy_timeout=5000`, and apply `schema_sql`.
pub fn init_db(path: &Path, schema_sql: &str) -> Result<Connection, DaemonError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "busy_timeout", 5000i64)?;
    conn.execute_batch(schema_sql)?;
    Ok(conn)
}

/// Open SQLite in read-only immutable URI mode when there is no live WAL,
/// and normally (read-only, not immutable) when `<db>-wal` has frames.
///
/// `immutable=1` tells SQLite the file cannot change and skips the WAL/shm
/// entirely — wrong when another connection committed into a non-empty `-wal`,
/// because those transactions would be invisible.  `PRAGMA query_only=ON`
/// keeps the handle read-only even if a caller forgets the flag.
pub fn open_read_only(path: &Path) -> Result<Connection, DaemonError> {
    let encoded = path.display().to_string().replace('?', "%3F").replace('#', "%23");
    let wal = PathBuf::from(format!("{}-wal", path.display()));
    let wal_has_frames = fs::metadata(&wal).map(|m| m.len() > 0).unwrap_or(false);
    let uri = if wal_has_frames {
        format!("file:{encoded}")
    } else {
        format!("file:{encoded}?immutable=1")
    };
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_URI;
    let conn = Connection::open_with_flags(uri, flags)?;
    conn.pragma_update(None, "query_only", "ON")?;
    Ok(conn)
}

/// Query effective `PRAGMA journal_mode`.
pub fn journal_mode(conn: &Connection) -> Option<String> {
    conn.query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0))
        .ok()
}

/// Insert a new `'running'` row into `service_runs`.
pub fn start_run(
    conn: &Connection,
    run_id: &str,
    started_at: f64,
    build: &str,
) -> Result<(), DaemonError> {
    conn.execute(
        "INSERT INTO service_runs (run_id, started_at, ended_at, status, build) VALUES (?1, ?2, NULL, 'running', ?3)",
        rusqlite::params![run_id, started_at, build],
    )?;
    Ok(())
}

/// Mark a `service_runs` row as finished with `ended_at` and `status`.
pub fn finish_run(
    conn: &Connection,
    run_id: &str,
    ended_at: f64,
    status: &str,
) -> Result<(), DaemonError> {
    conn.execute(
        "UPDATE service_runs SET ended_at = ?2, status = ?3 WHERE run_id = ?1",
        rusqlite::params![run_id, ended_at, status],
    )?;
    Ok(())
}

/// Upsert a key/value entry in `service_state`.
pub fn state_put(conn: &Connection, key: &str, value: &str, ts: f64) -> Result<(), DaemonError> {
    conn.execute(
        "INSERT INTO service_state (key, value, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        rusqlite::params![key, value, ts],
    )?;
    Ok(())
}

/// Read a key from `service_state`.
pub fn state_get(conn: &Connection, key: &str) -> Option<String> {
    conn.query_row("SELECT value FROM service_state WHERE key = ?1", [key], |r| {
        r.get(0)
    })
    .optional()
    .ok()
    .flatten()
}

/// Insert a metric sample into `service_metrics`.
pub fn insert_metric(
    conn: &Connection,
    ts: f64,
    cycle: u64,
    key: &str,
    value: Option<f64>,
    text: Option<&str>,
) -> Result<(), DaemonError> {
    conn.execute(
        "INSERT INTO service_metrics (ts, cycle, key, value, text_value) VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![ts, cycle as i64, key, value, text],
    )?;
    Ok(())
}

/// Count rows across `tables` using [`open_read_only`].
pub fn table_counts(path: &Path, tables: &[&str]) -> Result<BTreeMap<String, i64>, DaemonError> {
    let conn = open_read_only(path)?;
    let mut out = BTreeMap::new();
    for table in tables {
        let n: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?;
        out.insert((*table).to_string(), n);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Inbound bus trace helpers (P1-1)
// ---------------------------------------------------------------------------

/// Load persisted `(bus_integration_phi, bus_events_acked)` from `service_state`.
pub fn load_bus_trace(conn: &Connection) -> (Option<f64>, usize) {
    let phi = state_get(conn, "bus_integration_phi")
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| v.is_finite());
    let acked = state_get(conn, "bus_events_acked")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    (phi, acked)
}

/// Persist `(bus_integration_phi, bus_events_acked)` into `service_state`.
pub fn save_bus_trace(
    conn: &Connection,
    phi: Option<f64>,
    events_acked: usize,
    ts: f64,
) -> Result<(), DaemonError> {
    let phi_str = phi
        .filter(|p| p.is_finite())
        .map(|p| format!("{p:.9}"))
        .unwrap_or_else(|| "null".to_string());
    state_put(conn, "bus_integration_phi", &phi_str, ts)?;
    state_put(conn, "bus_events_acked", &events_acked.to_string(), ts)?;
    Ok(())
}

/// Attach `bus_integration_phi`, `bus_events_acked`, and `bus_cursor` to a metrics/status JSON object.
pub fn enrich_bus_trace(doc: &mut Value, phi: Option<f64>, events_acked: usize, cursor: i64) {
    if let Some(obj) = doc.as_object_mut() {
        obj.insert(
            "bus_integration_phi".into(),
            phi.filter(|p| p.is_finite())
                .map(|p| json!(p))
                .unwrap_or(Value::Null),
        );
        obj.insert("bus_events_acked".into(), json!(events_acked));
        obj.insert("bus_cursor".into(), json!(cursor));
    }
}

// ---------------------------------------------------------------------------
// Read-only status (--status)
// ---------------------------------------------------------------------------

/// Parquet lake summary passed into [`read_status`] / [`status_from_db`].
pub struct LakeInfo<'a> {
    pub root: &'a Path,
    pub partitions: u64,
    pub rows: u64,
    pub last_file: Option<&'a Path>,
}

/// Static contract specification for [`read_status`].
pub struct StatusSpec<'a> {
    pub service_name: &'a str,
    pub db_file: &'a str,
    pub metrics_file: &'a str,
    pub schema_version: Option<&'a str>,
    pub build: &'a str,
    pub cycle_table: &'a str,
}

fn lake_json(lake: &LakeInfo<'_>) -> Value {
    json!({
        "root": lake.root.display().to_string(),
        "partitions": lake.partitions,
        "rows_total": lake.rows,
        "last_file": lake.last_file.map(|p| p.display().to_string()),
    })
}

/// Read-only `--status` implementation (`metrics.json` + immutable SQLite fallback).
pub fn read_status(
    state_dir: &Path,
    spec: &StatusSpec<'_>,
    lake: &LakeInfo<'_>,
    enrich: impl FnOnce(&Connection, &mut Value),
) -> Value {
    let db_path = state_dir.join(spec.db_file);
    let metrics_path = state_dir.join(spec.metrics_file);
    let parsed = fs::read_to_string(&metrics_path)
        .ok()
        .and_then(|body| serde_json::from_str::<Value>(&body).ok())
        .filter(|v| v.get("service").and_then(Value::as_str) == Some(spec.service_name));

    if let Some(mut doc) = parsed {
        let service_alive = pid_alive(doc.get("pid").and_then(Value::as_u64));
        if db_path.exists() && !service_alive {
            if let Ok(conn) = open_read_only(&db_path) {
                enrich(&conn, &mut doc);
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
            map.entry("parquet".to_string())
                .or_insert_with(|| lake_json(lake));
        }
        return doc;
    }

    status_from_db(state_dir, &db_path, &metrics_path, spec, lake, enrich)
}

/// Build an `absent` or `stopped` (SQLite read-only) status document.
pub fn status_from_db(
    state_dir: &Path,
    db_path: &Path,
    metrics_path: &Path,
    spec: &StatusSpec<'_>,
    lake: &LakeInfo<'_>,
    enrich: impl FnOnce(&Connection, &mut Value),
) -> Value {
    let mut doc = json!({
        "service": spec.service_name,
        "status": "absent",
        "pid": Value::Null,
        "started_at": Value::Null,
        "updated_at": now_epoch(),
        "build": spec.build,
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
        "parquet": lake_json(lake),
    });
    if let (Some(sv), Some(map)) = (spec.schema_version, doc.as_object_mut()) {
        map.insert("schema_version".into(), json!(sv));
    }
    if db_path.exists() {
        if let Ok(conn) = open_read_only(db_path) {
            enrich(&conn, &mut doc);
            let cycles: Option<i64> = conn
                .query_row(&format!("SELECT COUNT(*) FROM {}", spec.cycle_table), [], |r| {
                    r.get(0)
                })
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

/// Conta recursivamente arquivos `.parquet` sob `root` (helper para testes `service_bin`).
pub fn count_parquet_files(root: &Path) -> usize {
    fn walk(dir: &Path, out: &mut usize) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().and_then(|e| e.to_str()) == Some("parquet") {
                *out += 1;
            }
        }
    }
    let mut n = 0;
    walk(root, &mut n);
    n
}

/// Preenche `doc["db"]` com `journal_mode`, contagens das tabelas padrão + `extra_tables`,
/// `last_cycle` e `last_run` (helper compartilhado pelos `enrich_status_from_db` dos daemons).
pub fn insert_status_db(
    conn: &Connection,
    doc: &mut Value,
    extra_tables: &[&str],
    last_cycle: Option<Value>,
) {
    let table_count = |name: &str| -> Option<i64> {
        conn.query_row(&format!("SELECT COUNT(*) FROM {name}"), [], |r| r.get(0))
            .ok()
    };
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
    let mut tables = serde_json::Map::new();
    for name in ["service_runs", "service_metrics", "service_state"] {
        tables.insert(name.into(), json!(table_count(name)));
    }
    for name in extra_tables {
        tables.insert((*name).into(), json!(table_count(name)));
    }
    if let Value::Object(map) = doc {
        map.insert(
            "db".into(),
            json!({
                "journal_mode": journal,
                "tables": tables,
                "last_cycle": last_cycle,
                "last_run": run.map(|(run_id, status, ended_at)| json!({
                    "run_id": run_id,
                    "status": status,
                    "ended_at": ended_at,
                })),
            }),
        );
    }
}

/// Carrega `(count, mean, m2)` de `channel_baseline` para `n` canais indexados `[0..n)`.
pub fn load_channel_baselines(
    conn: &Connection,
    n: usize,
) -> Result<Vec<(u64, f64, f64)>, DaemonError> {
    let mut out = vec![(0u64, 0.0f64, 0.0f64); n];
    let mut stmt = conn.prepare("SELECT channel_idx, count, mean, m2 FROM channel_baseline")?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, f64>(2)?,
            r.get::<_, f64>(3)?,
        ))
    })?;
    for row in rows {
        let (idx, count, mean, m2) = row?;
        if idx >= 0 && (idx as usize) < n && count >= 0 {
            out[idx as usize] = (count as u64, mean, m2);
        }
    }
    Ok(out)
}

/// Persiste `(count, mean, m2)` em `channel_baseline` dentro de uma transação.
pub fn save_channel_baselines(
    conn: &Connection,
    rows: &[(u64, f64, f64)],
    ts: f64,
) -> Result<(), DaemonError> {
    let tx = conn.unchecked_transaction()?;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO channel_baseline (channel_idx, count, mean, m2, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(channel_idx) DO UPDATE SET
               count = excluded.count,
               mean = excluded.mean,
               m2 = excluded.m2,
               updated_at = excluded.updated_at",
        )?;
        for (idx, &(count, mean, m2)) in rows.iter().enumerate() {
            stmt.execute(rusqlite::params![idx as i64, count as i64, mean, m2, ts])?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// Lê e faz parse de `<dir>/metrics.json` (helper para testes `service_bin`).
pub fn read_metrics_json(dir: &Path) -> Value {
    let body = std::fs::read_to_string(dir.join("metrics.json")).expect("metrics.json");
    serde_json::from_str(&body).expect("metrics.json válido")
}

/// Tabelas operacionais padrão compartilhadas por todos os daemons.
pub const COMMON_SERVICE_SCHEMA_SQL: &str = "
CREATE TABLE IF NOT EXISTS service_runs (
    run_id TEXT PRIMARY KEY,
    started_at REAL NOT NULL,
    ended_at REAL,
    status TEXT NOT NULL,
    build TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS service_state (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at REAL NOT NULL
);
CREATE TABLE IF NOT EXISTS service_metrics (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    ts REAL NOT NULL,
    cycle INTEGER NOT NULL,
    key TEXT NOT NULL,
    value REAL,
    text_value TEXT,
    run_id TEXT NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS idx_service_metrics_cycle ON service_metrics(cycle, key);
";

/// Índices que dependem de `service_metrics.run_id`; criados após a migração da coluna
/// (bancos antigos não a possuem e `CREATE TABLE IF NOT EXISTS` não a adiciona).
const SERVICE_METRICS_RUN_INDEXES_SQL: &str = "
CREATE INDEX IF NOT EXISTS idx_service_metrics_run_cycle ON service_metrics(run_id, cycle);
CREATE INDEX IF NOT EXISTS idx_service_metrics_ts ON service_metrics(ts);
";

/// Garante a coluna `run_id` em `service_metrics` de bancos criados antes dela existir.
fn migrate_service_metrics_run_id(conn: &Connection) -> Result<(), DaemonError> {
    let mut has_run_id = false;
    {
        let mut stmt = conn.prepare("PRAGMA table_info(service_metrics)")?;
        let names = stmt.query_map([], |r| r.get::<_, String>(1))?;
        for name in names {
            if name? == "run_id" {
                has_run_id = true;
            }
        }
    }
    if !has_run_id {
        conn.execute_batch("ALTER TABLE service_metrics ADD COLUMN run_id TEXT NOT NULL DEFAULT ''")?;
    }
    conn.execute_batch(SERVICE_METRICS_RUN_INDEXES_SQL)?;
    Ok(())
}

/// Inicializa o banco de serviço aplicando `COMMON_SERVICE_SCHEMA_SQL` seguido de `domain_schema_sql`.
pub fn init_service_db(path: &Path, domain_schema_sql: &str) -> Result<Connection, DaemonError> {
    let conn = init_db(path, COMMON_SERVICE_SCHEMA_SQL)?;
    migrate_service_metrics_run_id(&conn)?;
    if !domain_schema_sql.trim().is_empty() {
        conn.execute_batch(domain_schema_sql)?;
    }
    Ok(conn)
}

/// Returns the highest persisted cycle number (`service_state.last_cycle` or
/// `MAX(service_metrics.cycle)`) so restarts continue monotonically instead of resetting to 1.
pub fn resume_base_cycle(conn: &Connection) -> u64 {
    let from_state = state_get(conn, "last_cycle")
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0);
    let from_metrics: u64 = conn
        .query_row(
            "SELECT COALESCE(MAX(cycle), 0) FROM service_metrics",
            [],
            |row| row.get::<_, i64>(0),
        )
        .ok()
        .and_then(|v| u64::try_from(v).ok())
        .unwrap_or(0);
    from_state.max(from_metrics)
}

/// Persiste os contadores de ciclo e rastreio do barramento em `service_state`.
pub fn record_cycle_state(
    conn: &Connection,
    last_bus_phi: Option<f64>,
    last_bus_acked: usize,
    cycles_total: u64,
    status: &str,
    last_cycle: u64,
    ts: f64,
) -> Result<(), DaemonError> {
    save_bus_trace(conn, last_bus_phi, last_bus_acked, ts)?;
    state_put(conn, "cycles_total", &cycles_total.to_string(), ts)?;
    state_put(conn, "last_status", status, ts)?;
    state_put(conn, "last_cycle", &last_cycle.to_string(), ts)?;
    Ok(())
}

/// Finaliza o `run` em `service_runs` e `service_state`, retornando o `final_status`.
pub fn finalize_run_metadata(
    conn: &Connection,
    run_id: &str,
    ended_at: f64,
    failed: u64,
    stopped_by_signal: bool,
) -> Result<&'static str, DaemonError> {
    let final_status = if stopped_by_signal {
        "stopped"
    } else if failed == 0 {
        "operational"
    } else {
        "degraded"
    };
    finish_run(conn, run_id, ended_at, final_status)?;
    state_put(conn, "run_status", final_status, ended_at)?;
    Ok(final_status)
}

/// Gera os wrappers padrão de `service.rs` delegando para `omnimind_daemon_core`.
#[macro_export]
macro_rules! define_service_wrappers {
    ($err:ty, $schema:expr, $tables:expr) => {
        pub fn install_signal_handlers() -> Result<(), $err> {
            Ok($crate::install_signal_handlers()?)
        }
        pub fn build_id() -> &'static str {
            option_env!("OMNIMIND_BUILD_SHA").unwrap_or("unknown")
        }
        pub fn atomic_write(path: &::std::path::Path, body: &str) -> Result<(), $err> {
            Ok($crate::atomic_write(path, body)?)
        }
        pub fn init_db(path: &::std::path::Path) -> Result<::rusqlite::Connection, $err> {
            Ok($crate::init_service_db(path, $schema)?)
        }
        pub fn open_read_only(path: &::std::path::Path) -> Result<::rusqlite::Connection, $err> {
            Ok($crate::open_read_only(path)?)
        }
        pub fn start_run(
            conn: &::rusqlite::Connection,
            run_id: &str,
            started_at: f64,
            build: &str,
        ) -> Result<(), $err> {
            Ok($crate::start_run(conn, run_id, started_at, build)?)
        }
        pub fn finish_run(
            conn: &::rusqlite::Connection,
            run_id: &str,
            ended_at: f64,
            status: &str,
        ) -> Result<(), $err> {
            Ok($crate::finish_run(conn, run_id, ended_at, status)?)
        }
        pub fn state_put(
            conn: &::rusqlite::Connection,
            key: &str,
            value: &str,
            ts: f64,
        ) -> Result<(), $err> {
            Ok($crate::state_put(conn, key, value, ts)?)
        }
        fn insert_metric(
            conn: &::rusqlite::Connection,
            ts: f64,
            cycle: u64,
            key: &str,
            value: Option<f64>,
            text: Option<&str>,
        ) -> Result<(), $err> {
            Ok($crate::insert_metric(conn, ts, cycle, key, value, text)?)
        }
        pub fn table_counts(
            path: &::std::path::Path,
        ) -> Result<::std::collections::BTreeMap<String, i64>, $err> {
            Ok($crate::table_counts(path, $tables)?)
        }
        fn write_metrics(path: &::std::path::Path, doc: &::serde_json::Value) -> Result<(), $err> {
            Ok($crate::write_metrics(path, doc)?)
        }
    };
}

/// Gera `ServiceError` padrão com uma variante de domínio (`$domain_variant`).
#[macro_export]
macro_rules! define_service_error {
    ($domain_variant:ident, $domain_fmt:literal) => {
        /// Erros do serviço.
        #[derive(Debug, thiserror::Error)]
        pub enum ServiceError {
            /// I/O.
            #[error("io: {0}")]
            Io(#[from] ::std::io::Error),
            /// SQLite.
            #[error("sqlite: {0}")]
            Sqlite(#[from] ::rusqlite::Error),
            /// JSON.
            #[error("json: {0}")]
            Json(#[from] ::serde_json::Error),
            /// Uso incorreto da CLI.
            #[error("uso: {0}")]
            Usage(String),
            /// Erro de domínio.
            #[error($domain_fmt)]
            $domain_variant(String),
        }

        impl From<$crate::DaemonError> for ServiceError {
            fn from(err: $crate::DaemonError) -> Self {
                match err {
                    $crate::DaemonError::Io(e) => Self::Io(e),
                    $crate::DaemonError::Sqlite(e) => Self::Sqlite(e),
                    $crate::DaemonError::Json(e) => Self::Json(e),
                    $crate::DaemonError::Usage(s) => Self::Usage(s),
                }
            }
        }
    };
}

/// Gera `ServiceCommand` padrão (`Help`, `Status { state_dir }`, `Run(ServiceConfig)`).
#[macro_export]
macro_rules! define_service_command {
    () => {
        /// Subcomando resultante do parse da CLI.
        #[derive(Debug, Clone)]
        pub enum ServiceCommand {
            /// Ajuda.
            Help,
            /// Status somente-leitura.
            Status {
                /// Diretório de estado.
                state_dir: ::std::path::PathBuf,
            },
            /// Execução normal.
            Run(ServiceConfig),
        }
    };
}

/// Gera os testes contratuais padrão de CLI, `--status` e shutdown para
/// `service::tests`.
///
/// As tabelas do domínio são passadas como argumento literal (ex.:
/// `define_common_service_tests!( "bayesian_cycles" )`) para que a verificação
/// de tabelas do SQLite use o schema real do serviço.
#[macro_export]
macro_rules! define_common_service_tests {
    ($($extra:literal),* $(,)?) => {
        #[test]
        fn cli_once_and_ticks_conflict() {
            assert!(parse_args(["--once", "--ticks", "2"]).is_err());
            match parse_args(["--once"]).unwrap() {
                ServiceCommand::Run(cfg) => assert_eq!(cfg.ticks, 1),
                other => panic!("esperado Run, veio {other:?}"),
            }
        }

        #[test]
        fn cli_rejects_common_out_of_range() {
            assert!(parse_args(["--interval-ms", "3600001"]).is_err());
            assert!(parse_args(["--state-dir", ""]).is_err());
            assert!(parse_args(["--interval-ms", "3600000"]).is_ok());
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
            let entries: Vec<_> = ::std::fs::read_dir(dir.path()).unwrap().flatten().collect();
            assert!(entries.is_empty(), "status escreveu em diretório vazio");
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
    };
}

/// Estado mutável do loop principal de um daemon (`total`, `ok`, `failed`, `status`, `last_error`, `stopped_by_signal`).
pub struct RunLoopState {
    pub pid: u32,
    pub started_at: f64,
    pub total: u64,
    pub ok: u64,
    pub failed: u64,
    pub status: &'static str,
    pub last_error: Option<String>,
    pub stopped_by_signal: bool,
}

impl Default for RunLoopState {
    fn default() -> Self {
        Self::new()
    }
}

impl RunLoopState {
    pub fn new() -> Self {
        Self {
            pid: std::process::id(),
            started_at: now_epoch(),
            total: 0,
            ok: 0,
            failed: 0,
            status: "degraded",
            last_error: None,
            stopped_by_signal: false,
        }
    }

    /// Registra falha de execução de um ciclo e verifica se o loop deve parar/dormir.
    /// Retorna `true` se o loop deve encerrar (`break`), `false` se deve continuar (`continue`).
    pub fn handle_cycle_err(
        &mut self,
        service_name: &str,
        err: &dyn std::fmt::Display,
        ticks: u64,
        interval_ms: u64,
    ) -> bool {
        self.total += 1;
        self.failed += 1;
        self.last_error = Some(format!("ciclo falhou: {err}"));
        self.status = "degraded";
        println!("[{service_name}] ciclo {} falhou: {err}", self.total);
        self.should_break_after_tick(ticks, interval_ms)
    }

    /// Atualiza contadores após um ciclo bem-sucedido e aplica resultado da persistência.
    pub fn record_cycle_and_store(
        &mut self,
        service_name: &str,
        cycle: u64,
        cycle_status: &str,
        reason: Option<String>,
        store_err: Option<&dyn std::fmt::Display>,
    ) -> bool {
        self.total += 1;
        let cycle_ok = cycle_status == "operational";
        if cycle_ok {
            self.ok += 1;
        } else {
            self.failed += 1;
        }
        self.last_error = reason;
        self.status = if cycle_ok { "operational" } else { "degraded" };
        if let Some(err) = store_err {
            self.failed += 1;
            self.last_error = Some(format!("persistência falhou: {err}"));
            self.status = "degraded";
            println!("[{service_name}] ciclo {cycle} não persistido: {err}");
            false
        } else {
            true
        }
    }

    /// Verifica limite de `ticks` ou `sleep_interruptible(interval_ms)`. Retorna `true` para `break`.
    pub fn should_break_after_tick(&mut self, ticks: u64, interval_ms: u64) -> bool {
        if ticks != 0 && self.total >= ticks {
            return true;
        }
        if sleep_interruptible(interval_ms) {
            self.stopped_by_signal = true;
            return true;
        }
        false
    }
}

/// Baseline exponencial local (EMA + variância) para canais de máquina.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EmaBaseline {
    pub ema: f64,
    pub var: f64,
    pub samples: u64,
}

impl EmaBaseline {
    /// Z-score contra a baseline local, com piso relativo para não amplificar ruído numérico.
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

/// Insere uma linha de amostra em `signal_rows` (`null` quando ausente).
pub fn insert_signal_row<const N: usize>(
    conn: &Connection,
    run_id: &str,
    cycle: u64,
    ts: f64,
    phase: &str,
    values: &[Option<f64>; N],
) -> Result<(), DaemonError> {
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

/// Carrega as últimas `window` linhas completas de `signal_rows`.
pub fn load_signal_window<const N: usize>(
    conn: &Connection,
    window: usize,
) -> Result<Vec<[f64; N]>, DaemonError> {
    let mut stmt =
        conn.prepare("SELECT values_json FROM signal_rows ORDER BY row_id DESC LIMIT ?1")?;
    let take = (window * 8).max(64) as i64;
    let rows = stmt.query_map([take], |r| r.get::<_, String>(0))?;
    let mut complete: Vec<[f64; N]> = Vec::new();
    for row in rows {
        let body = row?;
        let parsed: Vec<Value> = match serde_json::from_str(&body) {
            Ok(v) => v,
            Err(_) => continue,
        };
        if parsed.len() != N {
            continue;
        }
        let mut out = [0.0f64; N];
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

// ---------------------------------------------------------------------------
// Telemetria compartilhada (MachineView + Parquet JSON)
// ---------------------------------------------------------------------------

/// Leitura da máquina publicada no domínio (valores brutos do ciclo).
#[derive(Debug, Clone, Default)]
pub struct MachineView {
    pub cores: usize,
    pub cpu_busy: Option<f64>,
    pub ram_used_fraction: Option<f64>,
    pub ram_total_mb: Option<f64>,
    pub load1: Option<f64>,
    pub load5: Option<f64>,
    pub pressure_cpu: Option<f64>,
    pub pressure_mem: Option<f64>,
    pub gpu_util_pct: Option<f64>,
    pub gpu_mem_fraction: Option<f64>,
    pub gpu_temp_c: Option<f64>,
    pub gpu_error: Option<String>,
}

/// Serializa o bloco `"machine"` padrão do `domain_doc` (com suporte a `None` antes do 1º ciclo).
pub fn machine_doc(
    view: Option<&MachineView>,
    warmup_channels: Option<usize>,
    gpu_note: &str,
    source: &str,
) -> Value {
    json!({
        "cores": view.map(|m| m.cores),
        "cpu_busy_fraction": metric_or_null(
            view.and_then(|m| m.cpu_busy),
            "fraction_0_1",
            "/proc/stat (delta busy/total)",
            Some("sem /proc/stat ou janela sem jiffies"),
        ),
        "ram_used_fraction": metric_or_null(
            view.and_then(|m| m.ram_used_fraction),
            "fraction_0_1",
            "/proc/meminfo ((MemTotal-MemAvailable)/MemTotal)",
            Some("sem /proc/meminfo"),
        ),
        "ram_total_mb": metric_or_null(
            view.and_then(|m| m.ram_total_mb),
            "mb",
            "/proc/meminfo:MemTotal",
            Some("sem /proc/meminfo"),
        ),
        "load1": metric_or_null(
            view.and_then(|m| m.load1),
            "load",
            "/proc/loadavg (1 min)",
            Some("sem /proc/loadavg"),
        ),
        "pressure_cpu_some": metric_or_null(
            view.and_then(|m| m.pressure_cpu),
            "fraction_0_1",
            "/proc/pressure/cpu some avg10/100",
            Some("PSI de CPU indisponível neste kernel"),
        ),
        "pressure_mem_some": metric_or_null(
            view.and_then(|m| m.pressure_mem),
            "fraction_0_1",
            "/proc/pressure/memory some avg10/100",
            Some("PSI de memória indisponível neste kernel"),
        ),
        "gpu_utilization_pct": metric_or_null(
            view.and_then(|m| m.gpu_util_pct),
            "percent_0_100",
            "nvidia-smi utilization.gpu",
            Some("GPU ausente (nvidia-smi indisponível)"),
        ),
        "gpu_memory_fraction": metric_or_null(
            view.and_then(|m| m.gpu_mem_fraction),
            "fraction_0_1",
            "nvidia-smi memory.used/memory.total",
            Some("GPU ausente (nvidia-smi indisponível)"),
        ),
        "gpu_temperature_c": metric_or_null(
            view.and_then(|m| m.gpu_temp_c),
            "celsius",
            "nvidia-smi temperature.gpu",
            Some("GPU ausente (nvidia-smi indisponível)"),
        ),
        "gpu_error": view.and_then(|m| m.gpu_error.clone()),
        "gpu_required": false,
        "gpu_note": gpu_note,
        "baseline_warmup_channels": warmup_channels,
        "source": source,
    })
}

/// Serializa o bloco `"parquet"` padrão do `domain_doc`.
pub fn parquet_doc(
    lake: &LakeInfo<'_>,
    verified_roundtrip: Option<bool>,
    schema_version: &str,
    source: &str,
) -> Value {
    json!({
        "root": lake.root.display().to_string(),
        "partitions": lake.partitions,
        "rows_total": lake.rows,
        "last_file": lake.last_file.map(|p| p.display().to_string()),
        "verified_roundtrip": verified_roundtrip,
        "schema_version": schema_version,
        "source": source,
    })
}

// ---------------------------------------------------------------------------
// Baselines EMA em SQLite (ternary, affect, septenary, vector)
// ---------------------------------------------------------------------------

fn validate_sql_ident(ident: &str) -> Result<(), DaemonError> {
    if ident.is_empty() || !ident.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Err(DaemonError::Usage(format!("identificador SQL inválido: {ident}")));
    }
    Ok(())
}

/// Carrega baselines EMA nomeadas de uma tabela `(key_col, ema, var, samples)`.
pub fn load_ema_baselines(
    conn: &Connection,
    table: &str,
    key_col: &str,
    names: &[&str],
) -> Result<Vec<EmaBaseline>, DaemonError> {
    validate_sql_ident(table)?;
    validate_sql_ident(key_col)?;
    let mut out = vec![EmaBaseline::default(); names.len()];
    let sql = format!("SELECT {key_col}, ema, var, samples FROM {table}");
    let mut stmt = conn.prepare(&sql)?;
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
        if let Some(idx) = names.iter().position(|&n| n == name) {
            out[idx] = EmaBaseline {
                ema,
                var,
                samples: samples.max(0) as u64,
            };
        }
    }
    Ok(out)
}

/// Persiste baselines EMA nomeadas dentro de uma transação.
pub fn save_ema_baselines(
    conn: &Connection,
    table: &str,
    key_col: &str,
    names: &[&str],
    baselines: &[EmaBaseline],
    ts: f64,
) -> Result<(), DaemonError> {
    validate_sql_ident(table)?;
    validate_sql_ident(key_col)?;
    let sql = format!(
        "INSERT INTO {table} ({key_col}, ema, var, samples, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT({key_col}) DO UPDATE SET ema = excluded.ema, var = excluded.var, samples = excluded.samples, updated_at = excluded.updated_at"
    );
    let tx = conn.unchecked_transaction()?;
    {
        let mut stmt = tx.prepare(&sql)?;
        for (name, b) in names.iter().zip(baselines.iter()) {
            stmt.execute(rusqlite::params![name, b.ema, b.var, b.samples as i64, ts])?;
        }
    }
    tx.commit()?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Runner genérico dos serviços especialistas
// ---------------------------------------------------------------------------

/// Resumo padrão de execução (genérico sobre o tipo de `LakeSummary` do serviço).
#[derive(Debug, Clone)]
pub struct RunSummary<L> {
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
    pub parquet: L,
}

/// Metadados mínimos que o loop precisa ler de cada `Outcome`.
pub struct CycleMeta<'a> {
    pub cycle: u64,
    pub status: &'a str,
    pub reason: Option<&'a str>,
}

/// Contrato implementado por cada serviço especialista (`ternary`, `affect`, `bayesian`, `consciousness`, `septenary`).
pub trait SpecialistRuntime {
    type Config;
    type State;
    type Outcome;
    type Lake;
    type Error: From<DaemonError> + From<std::io::Error> + std::fmt::Display;

    const SERVICE_NAME: &'static str;
    const RUN_PREFIX: &'static str;
    const METRICS_SCHEMA: &'static str;
    const SCHEMA_SQL: &'static str;

    fn validate(cfg: &Self::Config) -> Result<(), Self::Error>;
    fn common_cfg(cfg: &Self::Config) -> (u64, u64, &Path);
    fn init_state(
        &mut self,
        conn: &Connection,
        cfg: &Self::Config,
    ) -> Result<(Self::State, Self::Lake), Self::Error>;
    fn log_startup(&self, pid: u32, run_id: &str, build: &str, cfg: &Self::Config);
    fn run_cycle(
        &mut self,
        cfg: &Self::Config,
        state: &mut Self::State,
        run_id: &str,
        cycle: u32,
    ) -> Result<Self::Outcome, Self::Error>;
    fn outcome_meta<'a>(&self, outcome: &'a Self::Outcome) -> CycleMeta<'a>;
    fn store_cycle(
        &self,
        conn: &Connection,
        outcome: &Self::Outcome,
        ts: f64,
    ) -> Result<(), Self::Error>;
    fn after_store_ok(
        &self,
        _conn: &Connection,
        _state: &Self::State,
        _outcome: &Self::Outcome,
        _lake: &mut Self::Lake,
        _ts: f64,
    ) {
    }
    fn domain_doc(
        &self,
        outcome: Option<&Self::Outcome>,
        lake: &Self::Lake,
        run: Value,
        reason: Option<&str>,
        cfg: &Self::Config,
    ) -> Value;
    fn run_map(&self, run_id: &str, status: &str, cfg: &Self::Config, cycles: u64) -> Value;
    fn log_cycle(&self, outcome: &Self::Outcome);
    fn log_shutdown(&self, run_id: &str, final_status: &str, st: &RunLoopState, lake: &Self::Lake);

    /// Hooks opcionais de integração com `omnimind-bus` (mantém `daemon-core` desacoplado do bus).
    fn sync_bus(&mut self, _state: &mut Self::State, _doc: &mut Value) -> (Option<f64>, u64) {
        (None, 0)
    }
    fn enrich_final_bus(&self, _state: &Self::State, _doc: &mut Value) {}
}

/// Executa o ciclo de vida completo de um serviço especialista.
pub fn run_specialist_loop<R: SpecialistRuntime>(
    rt: &mut R,
    cfg: &R::Config,
    build: &'static str,
) -> Result<RunSummary<R::Lake>, R::Error> {
    R::validate(cfg)?;
    clear_shutdown();
    install_signal_handlers()?;

    let (ticks, interval_ms, state_dir_ref) = R::common_cfg(cfg);
    let state_dir = state_dir_ref.to_path_buf();
    std::fs::create_dir_all(&state_dir)?;
    let db_path = state_dir.join("state.sqlite");
    let metrics_path = state_dir.join("metrics.json");

    let conn = init_service_db(&db_path, R::SCHEMA_SQL)?;
    let base_cycle = resume_base_cycle(&conn);
    let (mut state, mut lake) = rt.init_state(&conn, cfg)?;
    let journal = journal_mode(&conn).unwrap_or_else(|| "unknown".into());

    let run_id = format!(
        "{}-{:x}-{:x}",
        R::RUN_PREFIX,
        (now_epoch() * 1e9) as u64,
        std::process::id()
    );
    let mut st = RunLoopState::new();
    let started_at = st.started_at;
    let pid = st.pid;
    let mut last_outcome: Option<R::Outcome> = None;

    start_run(&conn, &run_id, started_at, build)?;
    state_put(&conn, "run_id", &run_id, started_at)?;
    state_put(&conn, "pid", &pid.to_string(), started_at)?;
    state_put(&conn, "journal_mode", &journal, started_at)?;
    rt.log_startup(pid, &run_id, build, cfg);

    let meta_db = db_path.clone();
    let meta = MetricsMeta {
        service_name: R::SERVICE_NAME,
        schema_version: R::METRICS_SCHEMA,
        build,
        state_dir: &state_dir,
        db_path: &meta_db,
    };
    let build_doc = |status: &str,
                     total: u64,
                     ok: u64,
                     failed: u64,
                     last_cycle: u64,
                     last_success: bool,
                     last_error: Option<&str>,
                     domain: Value| {
        metrics_document(
            &meta,
            pid,
            started_at,
            now_epoch(),
            status,
            total,
            ok,
            failed,
            last_cycle,
            last_success,
            last_error,
            domain,
        )
    };

    let init_doc = build_doc(
        "degraded",
        0,
        0,
        0,
        base_cycle,
        false,
        Some("starting: nenhum ciclo executado ainda"),
        rt.domain_doc(
            None,
            &lake,
            rt.run_map(&run_id, "running", cfg, 0),
            Some("nenhum ciclo executado ainda"),
            cfg,
        ),
    );
    write_metrics(&metrics_path, &init_doc)?;

    loop {
        if shutdown_requested() {
            st.stopped_by_signal = true;
            break;
        }
        let next_cycle = base_cycle.saturating_add(st.total + 1).min(u32::MAX as u64) as u32;
        let outcome = match rt.run_cycle(cfg, &mut state, &run_id, next_cycle) {
            Ok(o) => o,
            Err(err) => {
                if st.handle_cycle_err(R::SERVICE_NAME, &err, ticks, interval_ms) {
                    break;
                }
                continue;
            }
        };

        let m = rt.outcome_meta(&outcome);
        let cycle_ok = m.status == "operational";
        let cycle_num = m.cycle;
        let reason_owned = m.reason.map(str::to_string);
        let ts = now_epoch();
        let store_res = rt.store_cycle(&conn, &outcome, ts);
        let stored = st.record_cycle_and_store(
            R::SERVICE_NAME,
            cycle_num,
            m.status,
            reason_owned,
            store_res.as_ref().err().map(|e| e as &dyn std::fmt::Display),
        );
        if stored {
            rt.after_store_ok(&conn, &state, &outcome, &mut lake, ts);
        }

        let domain = rt.domain_doc(
            Some(&outcome),
            &lake,
            rt.run_map(&run_id, "running", cfg, st.total),
            rt.outcome_meta(&outcome).reason,
            cfg,
        );
        let mut doc = build_doc(
            st.status,
            st.total,
            st.ok,
            st.failed,
            cycle_num,
            cycle_ok,
            st.last_error.as_deref(),
            domain,
        );
        let (bus_phi, bus_acked) = rt.sync_bus(&mut state, &mut doc);
        write_metrics(&metrics_path, &doc)?;

        record_cycle_state(
            &conn,
            bus_phi,
            bus_acked as usize,
            st.total,
            st.status,
            cycle_num,
            now_epoch(),
        )?;

        rt.log_cycle(&outcome);
        last_outcome = Some(outcome);

        if st.should_break_after_tick(ticks, interval_ms) {
            break;
        }
    }

    let ended_at = now_epoch();
    let final_status = finalize_run_metadata(
        &conn,
        &run_id,
        ended_at,
        st.failed,
        st.stopped_by_signal,
    )?;

    let mut run_val = rt.run_map(&run_id, final_status, cfg, st.total);
    if let Value::Object(map) = &mut run_val {
        map.insert("stopped_by_signal".into(), json!(st.stopped_by_signal));
        map.insert("ended_at".into(), json!(ended_at));
    }
    let domain = rt.domain_doc(
        last_outcome.as_ref(),
        &lake,
        run_val,
        st.last_error.as_deref(),
        cfg,
    );
    let (last_cycle, last_ok) = last_outcome
        .as_ref()
        .map(|o| {
            let m = rt.outcome_meta(o);
            (m.cycle, m.status == "operational")
        })
        .unwrap_or((0, false));
    let mut doc = build_doc(
        st.status,
        st.total,
        st.ok,
        st.failed,
        last_cycle,
        last_ok,
        st.last_error.as_deref(),
        domain,
    );
    rt.enrich_final_bus(&state, &mut doc);
    write_metrics(&metrics_path, &doc)?;
    rt.log_shutdown(&run_id, final_status, &st, &lake);

    Ok(RunSummary {
        run_id,
        cycles_total: st.total,
        cycles_ok: st.ok,
        cycles_failed: st.failed,
        stopped_by_signal: st.stopped_by_signal,
        run_status: final_status.to_string(),
        status: st.status.to_string(),
        last_error: st.last_error,
        db_path,
        metrics_path,
        parquet: lake,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS service_runs (
        run_id TEXT PRIMARY KEY,
        started_at REAL NOT NULL,
        ended_at REAL,
        status TEXT NOT NULL,
        build TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS service_metrics (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        ts REAL NOT NULL,
        cycle INTEGER NOT NULL,
        key TEXT NOT NULL,
        value REAL,
        text_value TEXT
    );
    CREATE TABLE IF NOT EXISTS service_state (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL,
        updated_at REAL NOT NULL
    );";

    #[test]
    fn db_roundtrip_and_readonly_no_wal_creation() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("state.sqlite");
        let conn = init_db(&db, TEST_SCHEMA).unwrap();
        start_run(&conn, "r1", 1.0, "test").unwrap();
        insert_metric(&conn, 1.0, 1, "phi", Some(0.42), None).unwrap();
        save_bus_trace(&conn, Some(0.55), 7, 1.0).unwrap();
        finish_run(&conn, "r1", 2.0, "stopped").unwrap();
        assert_eq!(load_bus_trace(&conn), (Some(0.55), 7));
        drop(conn);

        let counts = table_counts(&db, &["service_runs", "service_metrics", "service_state"]).unwrap();
        assert_eq!(counts["service_runs"], 1);
        assert_eq!(counts["service_metrics"], 1);
        assert_eq!(counts["service_state"], 2);
    }

    #[test]
    fn enrich_bus_trace_sets_expected_fields() {
        let mut doc = json!({ "service": "test" });
        enrich_bus_trace(&mut doc, Some(0.33), 12, 99);
        assert_eq!(doc["bus_integration_phi"], 0.33);
        assert_eq!(doc["bus_events_acked"], 12);
        assert_eq!(doc["bus_cursor"], 99);
    }

    #[test]
    fn open_read_only_sees_wal_frames_and_blocks_writes() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("state.sqlite");

        // Writer mantém conexão aberta: o commit fica em <db>-wal sem checkpoint.
        let writer = init_db(&db, TEST_SCHEMA).unwrap();
        start_run(&writer, "r1", 1.0, "test").unwrap();
        insert_metric(&writer, 1.0, 1, "phi", Some(0.5), None).unwrap();

        let wal = PathBuf::from(format!("{}-wal", db.display()));
        assert!(
            wal.metadata().map(|m| m.len() > 0).unwrap_or(false),
            "commit deveria deixar -wal não vazio"
        );

        let ro = open_read_only(&db).unwrap();
        let runs: i64 = ro
            .query_row("SELECT COUNT(*) FROM service_runs", [], |r| r.get(0))
            .unwrap();
        assert_eq!(runs, 1, "open_read_only não deve perder frames do -wal");

        let only: i64 = ro
            .query_row("PRAGMA query_only", [], |r| r.get(0))
            .unwrap();
        assert_eq!(only, 1, "query_only deve estar ON");
        assert!(
            ro.execute(
                "INSERT INTO service_runs (run_id, started_at, ended_at, status, build) VALUES ('x', 1.0, NULL, 'running', 't')",
                [],
            )
            .is_err(),
            "query_only deve bloquear escrita"
        );
        drop(ro);
        drop(writer);
    }

    #[test]
    fn open_read_only_is_query_only_without_wal() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("state.sqlite");
        let conn = init_db(&db, TEST_SCHEMA).unwrap();
        start_run(&conn, "r1", 1.0, "test").unwrap();
        drop(conn);

        let ro = open_read_only(&db).unwrap();
        let only: i64 = ro
            .query_row("PRAGMA query_only", [], |r| r.get(0))
            .unwrap();
        assert_eq!(only, 1);
        assert!(ro
            .execute(
                "INSERT INTO service_runs (run_id, started_at, ended_at, status, build) VALUES ('x', 1.0, NULL, 'running', 't')",
                [],
            )
            .is_err());
    }

    #[test]
    fn pid_alive_false_for_zombie() {
        assert!(pid_alive(Some(u64::from(std::process::id()))), "processo atual deve estar vivo");
        assert!(!pid_alive(None));
        assert!(!pid_alive(Some(0)));
        assert!(!pid_alive(Some(u64::MAX / 2)));

        // /bin/true termina e não é reapiedado: vira zumbi (estado Z) e continua
        // com entrada em /proc, mas não é "vivo" para o runtime.
        let mut child = std::process::Command::new("/bin/true").spawn().expect("spawn /bin/true");
        let zombie = child.id();
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(
            !pid_alive(Some(u64::from(zombie))),
            "zumbi (estado Z) não deve contar como vivo"
        );
        let _ = child.wait();
    }

    #[test]
    fn atomic_write_overwrites_and_leaves_no_tmp() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("metrics.json");
        atomic_write(&path, "one").unwrap();
        atomic_write(&path, "two").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "two");

        let leftovers: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp."))
            .collect();
        assert!(leftovers.is_empty(), "tmp órfãos: {leftovers:?}");
    }

    #[test]
    fn atomic_write_concurrent_writers_publish_complete_contents() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("metrics.json");
        let mut handles = Vec::new();

        for writer in 0..8u32 {
            let path = path.to_path_buf();
            handles.push(std::thread::spawn(move || {
                for i in 0..40u32 {
                    atomic_write(&path, &format!("w{writer}-{i}")).unwrap();
                }
            }));
        }
        for handle in handles {
            handle.join().unwrap();
        }

        let content = fs::read_to_string(&path).unwrap();
        let (writer, cycle) = content
            .split_once('-')
            .unwrap_or_else(|| panic!("payload truncado: {content:?}"));
        let writer: u32 = writer
            .strip_prefix('w')
            .unwrap_or_else(|| panic!("prefixo inesperado: {content:?}"))
            .parse()
            .unwrap();
        let cycle: u32 = cycle.parse().unwrap();
        assert!(writer < 8 && cycle < 40, "payload truncado: {content:?}");

        let leftovers: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp."))
            .collect();
        assert!(leftovers.is_empty(), "tmp órfãos: {leftovers:?}");
    }

    #[test]
    fn validate_common_config_bound_and_messages() {
        assert!(validate_common_config(0, Path::new("/tmp/x")).is_ok());
        assert!(validate_common_config(3_600_000, Path::new("/tmp/x")).is_ok());
        assert_eq!(
            validate_common_config(3_600_001, Path::new("/tmp/x")).unwrap_err(),
            "--interval-ms acima de 3600000 ms não é aceito"
        );
        assert_eq!(
            validate_common_config(1000, Path::new("")).unwrap_err(),
            "--state-dir vazio"
        );
    }

    #[test]
    fn init_service_db_migrates_legacy_service_metrics_without_run_id() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.sqlite");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE service_metrics (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    ts REAL NOT NULL, cycle INTEGER NOT NULL, key TEXT NOT NULL,
                    value REAL, text_value TEXT
                );
                INSERT INTO service_metrics (ts, cycle, key, value) VALUES (1.0, 1, 'k', 2.0);",
            )
            .unwrap();
        }
        let conn = init_service_db(&path, "").expect("migração de banco legado");
        let run_id: String = conn
            .query_row("SELECT run_id FROM service_metrics", [], |r| r.get(0))
            .unwrap();
        assert_eq!(run_id, "");
        // idempotente
        drop(conn);
        init_service_db(&path, "").expect("segunda abertura");
    }

    #[test]
    fn resume_base_cycle_picks_max_of_state_and_metrics() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.sqlite");
        let conn = init_service_db(&path, "").unwrap();
        assert_eq!(resume_base_cycle(&conn), 0);

        state_put(&conn, "last_cycle", "37212", 1.0).unwrap();
        assert_eq!(resume_base_cycle(&conn), 37212);

        conn.execute(
            "INSERT INTO service_metrics (run_id, ts, cycle, key, value) VALUES ('r1', 2.0, 40100, 'k', 1.0)",
            [],
        )
        .unwrap();
        assert_eq!(resume_base_cycle(&conn), 40100);
    }
}
