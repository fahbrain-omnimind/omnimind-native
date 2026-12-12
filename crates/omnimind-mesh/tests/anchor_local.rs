// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Âncora local: leitura fail-open do SQLite **desta** máquina, uso pelo
//! serviço e ausência de caminho default do i5.

use omnimind_mesh::algebra;
use omnimind_mesh::parquet_lake;
use omnimind_mesh::service::{self, ServiceConfig};
use omnimind_mesh::store;
use omnimind_mesh::Mesh464;

fn build_anchor_db(path: &std::path::Path, nodes: i64, edges: &[(i64, i64)]) {
    let conn = rusqlite::Connection::open(path).unwrap();
    conn.execute_batch(
        "CREATE TABLE nodes (nid INTEGER PRIMARY KEY, ntype TEXT NOT NULL);
         CREATE TABLE edges (src INTEGER, dst INTEGER);",
    )
    .unwrap();
    for nid in 0..nodes {
        conn.execute("INSERT INTO nodes (nid, ntype) VALUES (?1, 'area')", [nid])
            .unwrap();
    }
    for (src, dst) in edges {
        conn.execute("INSERT INTO edges (src, dst) VALUES (?1, ?2)", [src, dst])
            .unwrap();
    }
}

#[test]
fn mesh_reads_local_anchor_without_i5() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("anchor.sqlite");
    build_anchor_db(&db, 464, &[(0, 1), (0, 2), (1, 2), (7, 8)]);
    let mesh = Mesh464::new(omnimind_mesh::SEED_W).unwrap();
    let a = mesh.read_anchor(Some(&db)).expect("âncora local");
    assert_eq!(a.vector.len(), 464);
    assert_eq!(a.n_nodes_sampled, 464);
    assert!(a.source.starts_with("local_anchor_db"));
    assert!((algebra::norm(&a.vector) - 1.0).abs() <= 1e-12);
    assert!(a.db_path.ends_with("anchor.sqlite"));
    // Sem caminho explícito e sem env: nenhuma âncora (e nada de default i5).
    std::env::remove_var("OMNI_MESH_ANCHOR_DB");
    assert!(mesh.read_anchor(None).is_none());
}

#[test]
fn service_uses_anchor_db_and_reports_source() {
    let dir = tempfile::tempdir().unwrap();
    std::env::remove_var("OMNI_MESH_ANCHOR_DB");
    let anchor_db = dir.path().join("anchor.sqlite");
    build_anchor_db(&anchor_db, 464, &[(0, 1), (3, 4), (4, 5), (5, 6)]);
    let cfg = ServiceConfig {
        ticks: 1,
        interval_ms: 5,
        state_dir: dir.path().join("state"),
        anchor_db: Some(anchor_db),
        ..Default::default()
    };
    let summary = service::run(&cfg).unwrap();
    let conn = store::open_read_only(&summary.db_path).unwrap();
    let (anchor_source, state_source, nodes, anchor_norm): (String, String, i64, f64) = conn
        .query_row(
            "SELECT anchor_source, state_source, anchor_nodes, anchor_norm
             FROM mesh_cycles LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert!(anchor_source.starts_with("local_anchor_db:nodes+edges"));
    assert_eq!(state_source, "local_anchor_db");
    assert_eq!(nodes, 464);
    assert!((anchor_norm - 1.0).abs() <= 1e-12);
    let rows = parquet_lake::read_all(&cfg.state_dir).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].anchor_source, anchor_source);
    assert_eq!(rows[0].state_source, "local_anchor_db");

    let metrics: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&summary.metrics_path).unwrap()).unwrap();
    assert_eq!(metrics["domain"]["anchor_source"]["value"], anchor_source);
    assert_eq!(metrics["domain"]["anchor_source"]["state_source"], "local_anchor_db");
}

#[test]
fn broken_anchor_db_degrades_to_none_not_error() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("broken.sqlite");
    std::fs::write(&db, b"not a sqlite file").unwrap();
    let mesh = Mesh464::new(omnimind_mesh::SEED_W).unwrap();
    assert!(mesh.read_anchor(Some(&db)).is_none(), "âncora quebrada deve ser fail-open");
}
