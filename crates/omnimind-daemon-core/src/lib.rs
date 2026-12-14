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
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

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
pub fn atomic_write(path: &Path, body: &str) -> Result<(), DaemonError> {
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

/// Pretty-print and atomically write `metrics.json`.
pub fn write_metrics(path: &Path, doc: &Value) -> Result<(), DaemonError> {
    atomic_write(path, &serde_json::to_string_pretty(doc)?)
}

/// `true` if `/proc/<pid>` currently exists on Linux.
pub fn pid_alive(pid: Option<u64>) -> bool {
    match pid {
        Some(p) if p > 0 => Path::new(&format!("/proc/{p}")).exists(),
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

/// Open SQLite in read-only immutable URI mode without creating `-shm` / `-wal`.
pub fn open_read_only(path: &Path) -> Result<Connection, DaemonError> {
    let uri = format!(
        "file:{}?immutable=1",
        path.display().to_string().replace('?', "%3F").replace('#', "%23")
    );
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_URI;
    Ok(Connection::open_with_flags(uri, flags)?)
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
}
