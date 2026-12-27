// SPDX-License-Identifier: Apache-2.0
//! Cross-daemon SQLite WAL event bus (`bus.sqlite`) for OmniMind.
//!
//! Provides durable, cursor-based, multi-producer/multi-consumer messaging across
//! the 14 Rust daemons and `erika_server` without socket-port contention.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum BusError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusEvent {
    pub seq: i64,
    pub ts: f64,
    pub topic: String,
    pub origin: String,
    pub msg_type: String,
    pub payload: Value,
    pub correlation_id: Option<String>,
}

pub fn now_epoch_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Resolve the default shared bus DB path (`$OMNIMIND_BUS_DB` or `$OMNIMIND_RUN_ROOT/bus/bus.sqlite`).
pub fn resolve_bus_db_path() -> PathBuf {
    if let Some(p) = std::env::var_os("OMNIMIND_BUS_DB").filter(|v| !v.is_empty()) {
        return PathBuf::from(p);
    }
    let run_root = std::env::var_os("OMNIMIND_RUN_ROOT")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."))
                .join(".local")
                .join("share")
                .join("omnimind")
                .join("run")
        });
    run_root.join("bus").join("bus.sqlite")
}

pub struct BusHandle {
    path: PathBuf,
    conn: Connection,
}

impl BusHandle {
    /// Open or initialize the shared WAL SQLite bus database.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, BusError> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(&path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA busy_timeout = 3000;
             CREATE TABLE IF NOT EXISTS bus_events (
                 seq INTEGER PRIMARY KEY AUTOINCREMENT,
                 ts REAL NOT NULL,
                 topic TEXT NOT NULL,
                 origin TEXT NOT NULL,
                 msg_type TEXT NOT NULL,
                 payload TEXT NOT NULL,
                 correlation_id TEXT,
                 created_at REAL NOT NULL
             );
             CREATE INDEX IF NOT EXISTS ix_bus_topic_seq ON bus_events(topic, seq);
             CREATE INDEX IF NOT EXISTS ix_bus_origin_seq ON bus_events(origin, seq);
             CREATE INDEX IF NOT EXISTS ix_bus_ts ON bus_events(ts);
             CREATE TABLE IF NOT EXISTS bus_acks (
                 seq INTEGER NOT NULL,
                 daemon TEXT NOT NULL,
                 acked_at REAL NOT NULL,
                 PRIMARY KEY(seq, daemon)
             );
             CREATE TABLE IF NOT EXISTS bus_cursors (
                 daemon TEXT PRIMARY KEY,
                 last_seq INTEGER NOT NULL,
                 updated_at REAL NOT NULL
             );",
        )?;
        Ok(Self { path, conn })
    }

    /// Open the bus in read-only mode (returns `Ok(None)` if the DB does not exist yet).
    pub fn open_readonly(path: impl AsRef<Path>) -> Result<Option<Self>, BusError> {
        let path = path.as_ref().to_path_buf();
        if !path.is_file() {
            return Ok(None);
        }
        let conn = Connection::open_with_flags(
            &path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        conn.execute_batch("PRAGMA busy_timeout = 2000; PRAGMA query_only = ON;")?;
        Ok(Some(Self { path, conn }))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Publish an event to the shared bus and return its monotonic sequence id.
    pub fn publish(
        &self,
        topic: &str,
        origin: &str,
        msg_type: &str,
        payload: &Value,
        correlation_id: Option<&str>,
    ) -> Result<i64, BusError> {
        let ts = now_epoch_secs();
        let payload_str = serde_json::to_string(payload)?;
        self.conn.execute(
            "INSERT INTO bus_events (ts, topic, origin, msg_type, payload, correlation_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![ts, topic, origin, msg_type, payload_str, correlation_id, ts],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Fetch events after `last_seq` matching `topic_prefixes` (empty slice = all topics).
    pub fn subscribe_since(
        &self,
        last_seq: i64,
        topic_prefixes: &[&str],
        limit: usize,
    ) -> Result<Vec<BusEvent>, BusError> {
        let mut params_vec: Vec<rusqlite::types::Value> =
            vec![rusqlite::types::Value::Integer(last_seq)];
        let sql = if topic_prefixes.is_empty() {
            params_vec.push(rusqlite::types::Value::Integer(limit as i64));
            "SELECT seq, ts, topic, origin, msg_type, payload, correlation_id
             FROM bus_events
             WHERE seq > ?1
             ORDER BY seq ASC
             LIMIT ?2"
                .to_string()
        } else {
            let mut clauses = Vec::with_capacity(topic_prefixes.len());
            for (idx, p) in topic_prefixes.iter().enumerate() {
                clauses.push(format!("instr(topic, ?{}) = 1", idx + 2));
                params_vec.push(rusqlite::types::Value::Text((*p).to_string()));
            }
            let limit_idx = topic_prefixes.len() + 2;
            params_vec.push(rusqlite::types::Value::Integer(limit as i64));
            format!(
                "SELECT seq, ts, topic, origin, msg_type, payload, correlation_id
                 FROM bus_events
                 WHERE seq > ?1 AND ({})
                 ORDER BY seq ASC
                 LIMIT ?{}",
                clauses.join(" OR "),
                limit_idx
            )
        };
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(params_vec), |r| {
            let payload_raw: String = r.get(5)?;
            let payload: Value = serde_json::from_str(&payload_raw).unwrap_or(Value::Null);
            Ok(BusEvent {
                seq: r.get(0)?,
                ts: r.get(1)?,
                topic: r.get(2)?,
                origin: r.get(3)?,
                msg_type: r.get(4)?,
                payload,
                correlation_id: r.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Read the latest event per `origin` within `max_age_s` seconds.
    pub fn read_latest_by_origin(&self, max_age_s: f64) -> Result<Vec<BusEvent>, BusError> {
        let cutoff = now_epoch_secs() - max_age_s.max(0.0);
        let mut stmt = self.conn.prepare(
            "SELECT e.seq, e.ts, e.topic, e.origin, e.msg_type, e.payload, e.correlation_id
             FROM bus_events e
             INNER JOIN (
                 SELECT origin, MAX(seq) AS max_seq
                 FROM bus_events
                 WHERE ts >= ?1
                 GROUP BY origin
             ) latest ON e.origin = latest.origin AND e.seq = latest.max_seq
             ORDER BY e.origin ASC",
        )?;
        let rows = stmt.query_map(params![cutoff], |r| {
            let payload_raw: String = r.get(5)?;
            let payload: Value = serde_json::from_str(&payload_raw).unwrap_or(Value::Null);
            Ok(BusEvent {
                seq: r.get(0)?,
                ts: r.get(1)?,
                topic: r.get(2)?,
                origin: r.get(3)?,
                msg_type: r.get(4)?,
                payload,
                correlation_id: r.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Record an acknowledgment for `seq` by `daemon`.
    pub fn ack(&self, seq: i64, daemon: &str) -> Result<(), BusError> {
        let ts = now_epoch_secs();
        self.conn.execute(
            "INSERT OR IGNORE INTO bus_acks (seq, daemon, acked_at) VALUES (?1, ?2, ?3)",
            params![seq, daemon, ts],
        )?;
        Ok(())
    }

    /// Load persisted cursor `last_seq` for `daemon` (returns 0 if unset).
    pub fn load_cursor(&self, daemon: &str) -> Result<i64, BusError> {
        let res = self.conn.query_row(
            "SELECT last_seq FROM bus_cursors WHERE daemon = ?1",
            params![daemon],
            |r| r.get(0),
        );
        match res {
            Ok(v) => Ok(v),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(0),
            Err(e) => Err(BusError::Sqlite(e)),
        }
    }

    /// Save persisted cursor `last_seq` for `daemon`.
    pub fn save_cursor(&self, daemon: &str, last_seq: i64) -> Result<(), BusError> {
        let ts = now_epoch_secs();
        self.conn.execute(
            "INSERT INTO bus_cursors (daemon, last_seq, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(daemon) DO UPDATE SET last_seq = excluded.last_seq, updated_at = excluded.updated_at",
            params![daemon, last_seq, ts],
        )?;
        Ok(())
    }

    /// Prune events and acks older than `max_age_s` seconds.
    pub fn prune_older_than(&self, max_age_s: f64) -> Result<usize, BusError> {
        let cutoff = now_epoch_secs() - max_age_s.max(1.0);
        self.conn.execute(
            "DELETE FROM bus_acks WHERE seq IN (SELECT seq FROM bus_events WHERE created_at < ?1)",
            params![cutoff],
        )?;
        let n = self.conn.execute(
            "DELETE FROM bus_events WHERE created_at < ?1",
            params![cutoff],
        )?;
        Ok(n)
    }
}

/// Maximum number of unread `integration.cycle` events a single
/// [`sync_specialist_doc_with_outcome`] call will consume/ack.
///
/// The bus is allowed to deliver at most this many events per sync so a busy
/// primary loop cannot make a specialist daemon's tick unbounded; the rest
/// stays queued for the next tick (cursor advances only past what was read).
pub const MAX_INTEGRATION_EVENTS_PER_SYNC: usize = 32;

/// Result of a specialist↔bus synchronization cycle.
///
/// `integration_phi` is the phi of the **newest** `integration.cycle` event
/// consumed by this call (not an average, not the daemon's own phi).
/// `events_acked` is the number of acks this call actually wrote.
/// `cursor` is the daemon's persisted/advanced cursor after the call.
#[derive(Debug, Clone, Copy, Default)]
pub struct BusSyncOutcome {
    pub integration_phi: Option<f64>,
    pub events_acked: usize,
    pub cursor: i64,
}

/// Shared helper for specialist daemons: consumes unread `integration.cycle`
/// events (returning the latest `phi` if any), acks them as `daemon`, and
/// publishes the daemon's own cycle payload onto `bus.sqlite`.
///
/// Returns `(latest_phi, events_acked, cursor)`; `sync_specialist_cycle`
/// wraps this for backwards compatibility.
fn sync_specialist_cycle_inner(
    bus: Option<&BusHandle>,
    daemon: &str,
    topic: &str,
    payload: &Value,
    cursor: &mut i64,
) -> (Option<f64>, usize, i64, Option<Value>) {
    let Some(handle) = bus else {
        return (None, 0, *cursor, None);
    };
    let mut latest_integration_phi: Option<f64> = None;
    let mut latest_integration_payload: Option<Value> = None;
    let mut events_acked: usize = 0;
    if let Ok(events) =
        handle.subscribe_since(*cursor, &["integration."], MAX_INTEGRATION_EVENTS_PER_SYNC)
    {
        let mut max_seq = *cursor;
        for ev in &events {
            if ev.seq > max_seq {
                max_seq = ev.seq;
            }
            if let Some(phi) = ev.payload.get("phi").and_then(|v| v.as_f64()) {
                latest_integration_phi = Some(phi);
            }
            latest_integration_payload = Some(ev.payload.clone());
            if handle.ack(ev.seq, daemon).is_ok() {
                events_acked += 1;
            }
        }
        if max_seq > *cursor {
            *cursor = max_seq;
            let _ = handle.save_cursor(daemon, max_seq);
        }
    }
    let _ = handle.publish(topic, daemon, "cycle", payload, None);
    (
        latest_integration_phi,
        events_acked,
        *cursor,
        latest_integration_payload,
    )
}

/// Shared helper for specialist daemons: consumes unread `integration.cycle`
/// events (returning the latest `phi` if any), acks them as `daemon`, and
/// publishes the daemon's own cycle payload onto `bus.sqlite`.
pub fn sync_specialist_cycle(
    bus: Option<&BusHandle>,
    daemon: &str,
    topic: &str,
    payload: &Value,
    cursor: &mut i64,
) -> Option<f64> {
    sync_specialist_cycle_inner(bus, daemon, topic, payload, cursor).0
}

/// Compactly publish a specialist daemon's `metrics.json` document onto
/// `bus.sqlite` while consuming and acking unread `integration.cycle` events.
///
/// P1-1: this variant returns a [`BusSyncOutcome`] so the caller can record
/// the inbound integration phi and ack count in its live state / metrics
/// instead of discarding them.
pub fn sync_specialist_doc_with_payload(
    bus: Option<&BusHandle>,
    daemon: &str,
    topic: &str,
    metrics_doc: &Value,
    cursor: &mut i64,
) -> (BusSyncOutcome, Option<Value>) {
    let compact = serde_json::json!({
        "status": metrics_doc.get("status").cloned().unwrap_or(Value::Null),
        "cycles_ok": metrics_doc.get("cycles_ok").cloned().unwrap_or(Value::Null),
        "domain": metrics_doc.get("domain").cloned().unwrap_or(Value::Null),
    });
    let (integration_phi, events_acked, cursor, latest_payload) =
        sync_specialist_cycle_inner(bus, daemon, topic, &compact, cursor);
    (
        BusSyncOutcome {
            integration_phi,
            events_acked,
            cursor,
        },
        latest_payload,
    )
}

pub fn sync_specialist_doc_with_outcome(
    bus: Option<&BusHandle>,
    daemon: &str,
    topic: &str,
    metrics_doc: &Value,
    cursor: &mut i64,
) -> BusSyncOutcome {
    sync_specialist_doc_with_payload(bus, daemon, topic, metrics_doc, cursor).0
}

/// Resolve and open `bus.sqlite` relative to a daemon's `--state-dir`
/// (`$OMNIMIND_BUS_DB` or `<state_dir>/../bus/bus.sqlite`).
pub fn open_for_state_dir(state_dir: &Path) -> Option<BusHandle> {
    let path = std::env::var_os("OMNIMIND_BUS_DB")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            state_dir
                .parent()
                .map(|p| p.join("bus").join("bus.sqlite"))
                .unwrap_or_else(resolve_bus_db_path)
        });
    BusHandle::open(&path).ok()
}

/// Compactly publish a specialist daemon's `metrics.json` document onto `bus.sqlite`
/// while consuming and acking unread `integration.cycle` events.
pub fn sync_specialist_doc(
    bus: Option<&BusHandle>,
    daemon: &str,
    topic: &str,
    metrics_doc: &Value,
    cursor: &mut i64,
) -> Option<f64> {
    let compact = serde_json::json!({
        "status": metrics_doc.get("status").cloned().unwrap_or(Value::Null),
        "cycles_ok": metrics_doc.get("cycles_ok").cloned().unwrap_or(Value::Null),
        "domain": metrics_doc.get("domain").cloned().unwrap_or(Value::Null),
    });
    sync_specialist_cycle(bus, daemon, topic, &compact, cursor)
}

/// Stateful tracker for specialist daemon bus synchronization and inbound Φ tracing.
pub struct SpecialistBusTracker {
    handle: Option<BusHandle>,
    daemon: String,
    topic: String,
    cursor: i64,
    pub last_phi: Option<f64>,
    pub acked_total: usize,
}

impl SpecialistBusTracker {
    pub fn open(
        state_dir: &Path,
        daemon: &str,
        topic: &str,
        initial_phi: Option<f64>,
        initial_acked: usize,
    ) -> Self {
        let handle = open_for_state_dir(state_dir);
        let cursor = handle
            .as_ref()
            .and_then(|b| b.load_cursor(daemon).ok())
            .unwrap_or(0);
        Self {
            handle,
            daemon: daemon.to_string(),
            topic: topic.to_string(),
            cursor,
            last_phi: initial_phi,
            acked_total: initial_acked,
        }
    }

    pub fn sync_and_enrich(&mut self, doc: &mut Value) {
        let outcome = sync_specialist_doc_with_outcome(
            self.handle.as_ref(),
            &self.daemon,
            &self.topic,
            doc,
            &mut self.cursor,
        );
        if let Some(p) = outcome.integration_phi.map(|p| p.clamp(0.0, 1.0)) {
            self.last_phi = Some(p);
        }
        self.acked_total += outcome.events_acked;
        self.cursor = outcome.cursor;
        if let Some(obj) = doc.as_object_mut() {
            obj.insert(
                "bus_integration_phi".into(),
                self.last_phi
                    .filter(|p| p.is_finite())
                    .map(|p| serde_json::json!(p))
                    .unwrap_or(Value::Null),
            );
            obj.insert("bus_events_acked".into(), serde_json::json!(self.acked_total));
            obj.insert("bus_cursor".into(), serde_json::json!(self.cursor));
        }
    }

    pub fn cursor(&self) -> i64 {
        self.cursor
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tempfile::tempdir;

    #[test]
    fn publish_subscribe_ack_cursor_and_prune_roundtrip() {
        let dir = tempdir().unwrap();
        let db = dir.path().join("bus.sqlite");
        let bus = BusHandle::open(&db).unwrap();

        let s1 = bus
            .publish("ternary.trit", "ternary", "cycle", &json!({"tryte_sum": 42}), Some("corr-1"))
            .unwrap();
        let s2 = bus
            .publish("mesh.464d", "mesh", "cycle", &json!({"norm_s": 7.9}), None)
            .unwrap();
        let s3 = bus
            .publish("erika.llm", "erika_server", "turn", &json!({"chi_eff": 10.5}), Some("turn-9"))
            .unwrap();
        assert!(s1 < s2 && s2 < s3);

        let cur0 = bus.load_cursor("integration-loop").unwrap();
        assert_eq!(cur0, 0);

        let evs = bus.subscribe_since(cur0, &["ternary.", "erika."], 16).unwrap();
        assert_eq!(evs.len(), 2);
        assert_eq!(evs[0].origin, "ternary");
        assert_eq!(evs[0].correlation_id.as_deref(), Some("corr-1"));
        assert_eq!(evs[1].origin, "erika_server");

        bus.ack(evs[0].seq, "integration-loop").unwrap();
        bus.ack(evs[1].seq, "integration-loop").unwrap();
        bus.save_cursor("integration-loop", s3).unwrap();
        assert_eq!(bus.load_cursor("integration-loop").unwrap(), s3);

        let latest = bus.read_latest_by_origin(60.0).unwrap();
        assert_eq!(latest.len(), 3);
    }

    #[test]
    fn sync_specialist_doc_with_outcome_reports_phi_and_acks() {
        let dir = tempdir().unwrap();
        let bus = BusHandle::open(&dir.path().join("bus.sqlite")).unwrap();
        let seq = bus
            .publish(
                "integration.cycle",
                "integration-loop",
                "cycle",
                &json!({"cycle": 7, "phi": 0.42}),
                None,
            )
            .unwrap();

        let metrics_doc = json!({"status": "operational", "cycles_ok": 3, "domain": {"x": 1}});
        let mut cursor = 0i64;
        let out = sync_specialist_doc_with_outcome(
            Some(&bus),
            "ternary",
            "ternary.trit",
            &metrics_doc,
            &mut cursor,
        );

        assert_eq!(out.integration_phi, Some(0.42));
        assert_eq!(out.events_acked, 1);
        assert_eq!(out.cursor, seq);
        assert_eq!(cursor, seq);
        // the specialist's own cycle was published on the bus
        let published = bus.subscribe_since(seq, &["ternary.trit"], 8).unwrap();
        assert_eq!(published.len(), 1);
        assert_eq!(published[0].origin, "ternary");
        assert_eq!(published[0].msg_type, "cycle");
    }

    #[test]
    fn sync_specialist_doc_with_outcome_is_idempotent_and_keeps_cursor() {
        let dir = tempdir().unwrap();
        let bus = BusHandle::open(&dir.path().join("bus.sqlite")).unwrap();
        let seq = bus
            .publish(
                "integration.cycle",
                "integration-loop",
                "cycle",
                &json!({"cycle": 8, "phi": 0.75}),
                None,
            )
            .unwrap();

        let metrics_doc = json!({"status": "operational", "cycles_ok": 1, "domain": {}});
        let mut cursor = 0i64;
        let first = sync_specialist_doc_with_outcome(
            Some(&bus),
            "mesh",
            "mesh.464d",
            &metrics_doc,
            &mut cursor,
        );
        assert_eq!(first.integration_phi, Some(0.75));
        assert_eq!(first.events_acked, 1);
        assert_eq!(first.cursor, seq);

        // second sync with the advanced cursor: nothing new to ack, phi None
        let second = sync_specialist_doc_with_outcome(
            Some(&bus),
            "mesh",
            "mesh.464d",
            &metrics_doc,
            &mut cursor,
        );
        assert_eq!(second.integration_phi, None);
        assert_eq!(second.events_acked, 0);
        assert_eq!(second.cursor, seq);
        assert_eq!(cursor, seq);
    }

    #[test]
    fn sync_specialist_doc_backward_compat_returns_phi() {
        let dir = tempdir().unwrap();
        let bus = BusHandle::open(&dir.path().join("bus.sqlite")).unwrap();
        bus.publish(
            "integration.cycle",
            "integration-loop",
            "cycle",
            &json!({"cycle": 9, "phi": 0.125}),
            None,
        )
        .unwrap();

        let metrics_doc = json!({"status": "operational", "cycles_ok": 1, "domain": {}});
        let mut cursor = 0i64;
        let phi = sync_specialist_doc(Some(&bus), "consciousness", "consciousness.core", &metrics_doc, &mut cursor);
        assert_eq!(phi, Some(0.125));
        assert_eq!(cursor, 1);

        // no bus handle still compiles and yields None
        let mut cursor2 = 0i64;
        assert_eq!(
            sync_specialist_doc(None, "iit", "iit.phi", &metrics_doc, &mut cursor2),
            None
        );
        assert_eq!(cursor2, 0);
    }

    #[test]
    fn subscribe_since_no_starvation_past_many_unrelated_events() {
        let dir = tempdir().unwrap();
        let bus = BusHandle::open(&dir.path().join("bus.sqlite")).unwrap();
        for i in 0..50 {
            bus.publish(
                "other.tick",
                "noise-daemon",
                "cycle",
                &json!({"cycle": i}),
                None,
            )
            .unwrap();
        }
        let target_seq = bus
            .publish(
                "integration.cycle",
                "integration-loop",
                "cycle",
                &json!({"cycle": 51, "phi": 0.91}),
                None,
            )
            .unwrap();

        let metrics_doc = json!({"status": "operational", "cycles_ok": 1, "domain": {}});
        let mut cursor = 0i64;
        let out = sync_specialist_doc_with_outcome(
            Some(&bus),
            "affect",
            "affect.trit",
            &metrics_doc,
            &mut cursor,
        );
        assert_eq!(out.integration_phi, Some(0.91));
        assert_eq!(out.events_acked, 1);
        assert_eq!(out.cursor, target_seq);
        assert_eq!(cursor, target_seq);
    }

    #[test]
    fn subscribe_since_no_starvation_past_64_plus_interleaved_events() {
        let dir = tempdir().unwrap();
        let bus = BusHandle::open(&dir.path().join("bus.sqlite")).unwrap();

        // Publish >64 unrelated events interleaved with two target `integration.cycle` events.
        for i in 0..40 {
            bus.publish("other.alpha", "noise-a", "cycle", &json!({"i": i}), None)
                .unwrap();
        }
        let first_target = bus
            .publish(
                "integration.cycle",
                "integration-loop",
                "cycle",
                &json!({"cycle": 1, "phi": 0.31}),
                None,
            )
            .unwrap();
        for i in 0..40 {
            bus.publish("other.beta", "noise-b", "cycle", &json!({"i": i}), None)
                .unwrap();
        }
        let second_target = bus
            .publish(
                "integration.cycle",
                "integration-loop",
                "cycle",
                &json!({"cycle": 2, "phi": 0.87}),
                None,
            )
            .unwrap();

        // Direct query with LIMIT 32 must skip the 80 unrelated events and return both targets in order.
        let direct = bus
            .subscribe_since(0, &["integration."], MAX_INTEGRATION_EVENTS_PER_SYNC)
            .unwrap();
        assert_eq!(direct.len(), 2);
        assert_eq!(direct[0].seq, first_target);
        assert_eq!(direct[1].seq, second_target);

        // Specialist sync must consume both targets without stalling and advance cursor monotonically.
        let metrics_doc = json!({"status": "operational", "cycles_ok": 1, "domain": {}});
        let mut cursor = 0i64;
        let out = sync_specialist_doc_with_outcome(
            Some(&bus),
            "bayesian",
            "bayesian.elbo",
            &metrics_doc,
            &mut cursor,
        );
        assert_eq!(out.events_acked, 2);
        assert_eq!(out.integration_phi, Some(0.87));
        assert_eq!(out.cursor, second_target);
        assert_eq!(cursor, second_target);

        // Subsequent sync with updated cursor must not re-consume or regress cursor.
        let out2 = sync_specialist_doc_with_outcome(
            Some(&bus),
            "bayesian",
            "bayesian.elbo",
            &metrics_doc,
            &mut cursor,
        );
        assert_eq!(out2.events_acked, 0);
        assert_eq!(out2.integration_phi, None);
        assert_eq!(out2.cursor, second_target);
        assert_eq!(cursor, second_target);
    }
}
