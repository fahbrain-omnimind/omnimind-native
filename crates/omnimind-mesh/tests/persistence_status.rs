// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Persistência (SQLite WAL + `service_metrics` + `mesh_cycles`) e status
//! **somente leitura** (sem criar arquivos, sem mudar mtime, sem escrever em
//! diretório vazio).

use std::fs;
use std::time::Duration;

use omnimind_mesh::service::{self, ServiceConfig};
use omnimind_mesh::store;

fn run_two_cycles(dir: &std::path::Path) -> service::RunSummary {
    std::env::remove_var("OMNI_MESH_ANCHOR_DB");
    let cfg = ServiceConfig {
        ticks: 2,
        interval_ms: 5,
        state_dir: dir.to_path_buf(),
        ..Default::default()
    };
    service::run(&cfg).expect("serviço deve rodar 2 ciclos")
}

#[test]
fn cycles_persist_in_db_metrics_and_parquet() {
    let dir = tempfile::tempdir().unwrap();
    let summary = run_two_cycles(dir.path());
    assert_eq!(summary.cycles_total, 2);
    assert_eq!(summary.parquet.partitions, 2);
    assert_eq!(summary.parquet.rows, 2);

    let counts = service::db_table_counts(&summary.db_path).unwrap();
    assert_eq!(counts["mesh_cycles"], 2);
    assert_eq!(counts["service_runs"], 1);
    assert!(counts["service_metrics"] >= 40, "poucas métricas: {counts:?}");

    let conn = store::open_read_only(&summary.db_path).unwrap();
    let journal: String = store::state_get(&conn, "journal_mode")
        .unwrap()
        .expect("journal_mode registrado no run");
    assert_eq!(journal.to_lowercase(), "wal");
    // Cada ciclo tem as quatro chaves de contrato.
    for key in ["res_N2", "res_RC", "w_orth", "norm_ratio"] {
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM service_metrics WHERE key = ?1 AND run_id = ?2",
                rusqlite::params![key, summary.run_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 2, "chave {key} por ciclo");
    }
    let anchor: String = conn
        .query_row("SELECT anchor_source FROM mesh_cycles ORDER BY cycle LIMIT 1", [], |r| r.get(0))
        .unwrap();
    assert_eq!(anchor, "none", "sem anchor DB local: fail-open honesto");
    drop(conn);

    let metrics: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(summary.metrics_path).unwrap()).unwrap();
    assert_eq!(metrics["service"], service::SERVICE_NAME);
    assert_eq!(metrics["cycles_total"], 2);
    // A malha degrada honestamente quando o runner não expõe GPU/telemetria.
    // O contrato de persistência não depende de o host ter GPU.
    let cycles_ok = metrics["cycles_ok"].as_u64().unwrap_or(0);
    let cycles_failed = metrics["cycles_failed"].as_u64().unwrap_or(0);
    assert_eq!(cycles_ok + cycles_failed, 2);
    assert!(
        metrics["status"] == "operational" || metrics["status"] == "degraded",
        "status inesperado: {}",
        metrics["status"]
    );
    assert_eq!(metrics["last_cycle"], 2);
    assert_eq!(metrics["domain"]["contracts"]["ok"], true);
    assert_eq!(metrics["domain"]["anchor_source"]["value"], "none");
    assert_eq!(metrics["domain"]["parquet"]["rows_total"], 2);
}

#[test]
fn status_is_read_only_and_matches_db() {
    let dir = tempfile::tempdir().unwrap();
    let summary = run_two_cycles(dir.path());
    let db = summary.db_path.clone();
    let before = fs::metadata(&db).unwrap().modified().unwrap();
    let before_wal = dir.path().join("state.sqlite-wal").exists();
    let before_files: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();

    let doc = service::read_status(dir.path());
    assert_eq!(doc["read_only"], true);
    assert_eq!(doc["writes"], 0);
    assert_eq!(doc["cycles_total"], 2);
    assert_eq!(doc["db"]["tables"]["mesh_cycles"], 2);
    assert_eq!(doc["db"]["journal_mode"].as_str().unwrap().to_lowercase(), "wal");
    assert_eq!(doc["db"]["last_cycle"]["cycle"], 2);
    assert_eq!(doc["parquet"]["partitions"], 2);

    let after = fs::metadata(&db).unwrap().modified().unwrap();
    assert_eq!(before, after, "status alterou o mtime do state.sqlite");
    assert_eq!(before_wal, dir.path().join("state.sqlite-wal").exists());
    let after_files: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(before_files, after_files, "status criou/removeu arquivos");
}

#[test]
fn status_on_fresh_dir_is_absent_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let doc = service::read_status(dir.path());
    assert_eq!(doc["service"], service::SERVICE_NAME);
    assert_eq!(doc["status"], "absent");
    assert_eq!(doc["read_only"], true);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn status_falls_back_to_sqlite_without_metrics_json() {
    let dir = tempfile::tempdir().unwrap();
    let summary = run_two_cycles(dir.path());
    fs::remove_file(&summary.metrics_path).unwrap();
    let doc = service::read_status(dir.path());
    assert_eq!(doc["status"], "stopped");
    assert_eq!(doc["cycles_total"], 2);
    assert_eq!(doc["source"], "sqlite");
    assert_eq!(doc["read_only"], true);
}

#[test]
fn history_is_append_only_across_runs() {
    let dir = tempfile::tempdir().unwrap();
    let first = run_two_cycles(dir.path());
    std::thread::sleep(Duration::from_millis(20));
    let second = run_two_cycles(dir.path());
    assert_ne!(first.run_id, second.run_id);
    let counts = service::db_table_counts(&first.db_path).unwrap();
    assert_eq!(counts["mesh_cycles"], 4, "nenhuma linha antiga foi apagada");
    assert_eq!(counts["service_runs"], 2);
    let summary = omnimind_mesh::parquet_lake::scan(dir.path()).unwrap();
    assert_eq!(summary.partitions, 4, "partições de ambos os runs preservadas");
}
