// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Encerramento gracioso: pedido de parada (mesma via de SIGTERM/SIGINT)
//! termina o loop com `stopped_by_signal`, run `stopped` e métricas finais.
//!
//! Binário de teste próprio: o flag de shutdown é global ao processo, então
//! não pode conviver com outros testes que rodam o serviço em paralelo.

use std::time::{Duration, Instant};

use omnimind_mesh::service::{self, ServiceConfig};
use omnimind_mesh::store;

#[test]
fn request_shutdown_stops_infinite_run_gracefully() {
    std::env::remove_var("OMNI_MESH_ANCHOR_DB");
    let dir = tempfile::tempdir().unwrap();
    let state_dir = dir.path().to_path_buf();
    let cfg = ServiceConfig {
        ticks: 0,
        interval_ms: 20,
        state_dir: state_dir.clone(),
        ..Default::default()
    };
    let handle = std::thread::spawn(move || service::run(&cfg));

    // Espera o primeiro ciclo aparecer (metrics.json publicado atomicamente).
    let metrics_path = state_dir.join(service::METRICS_FILE);
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if Instant::now() > deadline {
            panic!("serviço não iniciou em 20s");
        }
        if let Ok(body) = std::fs::read_to_string(&metrics_path) {
            if let Ok(doc) = serde_json::from_str::<serde_json::Value>(&body) {
                if doc["cycles_total"].as_u64().unwrap_or(0) >= 1 {
                    break;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }

    service::request_shutdown();
    let summary = handle.join().expect("thread do serviço").expect("run ok");
    assert!(summary.stopped_by_signal, "parada não veio de sinal/pedido");
    assert!(summary.cycles_total >= 1);
    assert_eq!(summary.run_status, "stopped");

    let conn = store::open_read_only(&summary.db_path).unwrap();
    let run_status: String = conn
        .query_row(
            "SELECT status FROM service_runs ORDER BY started_at DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(run_status, "stopped");
    let ended: Option<f64> = conn
        .query_row(
            "SELECT ended_at FROM service_runs ORDER BY started_at DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(ended.is_some(), "run sem ended_at");
    drop(conn);

    let doc: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&summary.metrics_path).unwrap()).unwrap();
    assert_eq!(doc["domain"]["run"]["stopped_by_signal"], true);
    assert!(doc["cycles_total"].as_u64().unwrap() >= 1);
}
