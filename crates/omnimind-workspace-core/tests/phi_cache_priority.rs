// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! SQLite phi-cache priority + producer/generation provenance tests.
//! Mirrors `_read_external_phi_value` priority:
//!   1) phi_cache_runtime.sqlite (validated payload_json provenance)
//!   2) dodecatiad_live.json
//!   3) phi_cache.json

use std::fs;
use std::path::Path;

use rusqlite::{params, Connection};

use omnimind_workspace_core::types::WorkspaceConfig;
use omnimind_workspace_core::workspace::SharedWorkspace;

fn test_config(dir: &Path) -> WorkspaceConfig {
    let workspace_dir = dir.join("workspace");
    fs::create_dir_all(&workspace_dir).unwrap();
    WorkspaceConfig {
        workspace_dir: workspace_dir.clone(),
        producer_id: "test_consumer".into(),
        phi_cache_file: workspace_dir.join("phi_cache.json"),
        phi_cache_sqlite: workspace_dir.join("phi_cache_runtime.sqlite"),
        phi_cache_audit: workspace_dir.join("phi_cache_audit.jsonl"),
        hot_memory_mirror_enabled: false,
        ..Default::default()
    }
}

fn setup_sqlite(path: &Path) -> Connection {
    let conn = Connection::open(path).unwrap();
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS phi_cache_runtime_snapshots (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            recorded_at REAL NOT NULL,
            nats REAL,
            normalized REAL,
            source TEXT,
            payload_json TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_phi_cache_runtime_recorded_at
            ON phi_cache_runtime_snapshots(recorded_at);",
    )
    .unwrap();
    conn
}

fn insert_row(
    conn: &Connection,
    nats: f64,
    source: &str,
    recorded_at: f64,
    producer: &str,
    generation: &str,
) {
    let payload = serde_json::json!({
        "nats": nats,
        "producer": producer,
        "source_generation": generation,
        "source": source,
        "timestamp": recorded_at,
    });
    conn.execute(
        "INSERT INTO phi_cache_runtime_snapshots
         (recorded_at, nats, normalized, source, payload_json)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![recorded_at, nats, nats / 10.0, source, payload.to_string()],
    )
    .unwrap();
}

#[test]
fn sqlite_priority_accepted_with_foreign_producer() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = test_config(dir.path());
    let sqlite_path = cfg.phi_cache_sqlite.clone();
    let conn = setup_sqlite(&sqlite_path);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64();
    insert_row(
        &conn,
        0.42,
        "ext_producer_run",
        now,
        "ext_producer",
        "gen-1",
    );
    drop(conn);

    let ws = SharedWorkspace::new(cfg);
    let pv = ws.read_external_phi_value().expect("external phi accepted");
    assert!((pv.nats - 0.42).abs() < 1e-9);
    assert_eq!(pv.producer.as_deref(), Some("ext_producer"));
    assert!(pv.source.starts_with("phi_cache_sqlite_priority|"));
}

#[test]
fn self_producer_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = test_config(dir.path());
    let sqlite_path = cfg.phi_cache_sqlite.clone();
    let conn = setup_sqlite(&sqlite_path);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64();
    // producer == workspace producer_id → self-loop → must reject.
    insert_row(&conn, 9.9, "self_cache", now, "test_consumer", "gen-self");
    drop(conn);

    let ws = SharedWorkspace::new(cfg);
    assert!(ws.read_external_phi_value().is_none());
}

#[test]
fn repeated_generation_rejected_then_new_generation_accepted() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = test_config(dir.path());
    let sqlite_path = cfg.phi_cache_sqlite.clone();
    let conn = setup_sqlite(&sqlite_path);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64();
    insert_row(&conn, 0.5, "ext_run", now, "ext_producer", "gen-A");
    drop(conn);

    let ws = SharedWorkspace::new(cfg.clone());
    assert!(ws.read_external_phi_value().is_some());

    // Insert a *newer* row reusing the same generation → rejected.
    let conn = setup_sqlite(&sqlite_path);
    insert_row(&conn, 1.7, "ext_run2", now + 1.0, "ext_producer", "gen-A");
    assert!(ws.read_external_phi_value().is_none());

    // A fresh generation is accepted again.
    insert_row(&conn, 1.7, "ext_run3", now + 2.0, "ext_producer", "gen-B");
    let pv = ws.read_external_phi_value().expect("gen-B accepted");
    assert!((pv.nats - 1.7).abs() < 1e-9);
    drop(conn);
}

#[test]
fn stale_row_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = test_config(dir.path());
    let sqlite_path = cfg.phi_cache_sqlite.clone();
    let conn = setup_sqlite(&sqlite_path);
    // >300 s old → ignored by the SQLite priority path.
    insert_row(
        &conn,
        0.9,
        "old_run",
        1_000_000.0,
        "ext_producer",
        "gen-old",
    );
    drop(conn);

    let ws = SharedWorkspace::new(cfg);
    assert!(ws.read_external_phi_value().is_none());
}

#[test]
fn json_fallback_accepted_with_provenance() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = test_config(dir.path());
    let cache = serde_json::json!({
        "nats": 0.33,
        "normalized": 0.033,
        "source": "phi_cache_file",
        "producer": "ext_writer",
        "source_generation": "gen-json-1",
        "timestamp": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64(),
    });
    fs::write(&cfg.phi_cache_file, cache.to_string()).unwrap();

    let ws = SharedWorkspace::new(cfg);
    let pv = ws.read_external_phi_value().expect("json phi accepted");
    assert!((pv.nats - 0.33).abs() < 1e-9);
    assert_eq!(pv.producer.as_deref(), Some("ext_writer"));
}

#[test]
fn phi_measurement_absent_without_modules() {
    let dir = tempfile::tempdir().unwrap();
    let ws = SharedWorkspace::new(test_config(dir.path()));
    let m = ws.calculate_phi_measurement();
    assert_eq!(
        m.status,
        omnimind_workspace_core::types::MeasurementStatus::Absent
    );
    assert_eq!(
        m.status_reason.as_deref(),
        Some("no_modules_no_causal_edges")
    );
    assert!(!m.is_usable());
}
