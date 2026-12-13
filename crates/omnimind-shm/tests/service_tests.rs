// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Testes de serviço do `omnimind-shm-service`: canal `OMNIHOT1` **próprio**,
//! round-trip com `read_omnihot1_file`, SQLite WAL, métricas, status
//! somente-leitura, observação do canal do workspace e SIGTERM gracioso.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

use omnimind_shm::service::{
    db_table_counts, status_report, Service, ServiceConfig, SERVICE_NAME,
};
use omnimind_shm::{read_omnihot1_file, write_omnihot1_file};

fn base_config(dir: &Path) -> ServiceConfig {
    let mut cfg = ServiceConfig::default();
    cfg.state_dir = dir.to_path_buf();
    cfg.shm_path = dir.join("own-channel.bin");
    cfg.shm_offset = 0;
    cfg.shm_max_bytes = 256 * 1024;
    cfg.workspace_shm_path = dir.join("absent-workspace.bin");
    cfg.workspace_offset = 0;
    cfg.workspace_max_bytes = 4096;
    cfg
}

fn counts(path: &Path) -> BTreeMap<String, i64> {
    db_table_counts(path).unwrap().into_iter().collect()
}

fn read_json(path: &Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

#[test]
fn three_ticks_publish_own_channel_db_and_metrics() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = base_config(dir.path());
    let mut svc = Service::start(cfg.clone()).unwrap();

    for expected in 1..=3u32 {
        let rec = svc.tick();
        assert_eq!(rec.cycle, expected);
        assert!(rec.verified, "round-trip do canal próprio falhou no ciclo {expected}");
        assert!(
            rec.status == "operational" || rec.status == "degraded",
            "status inesperado: {}",
            rec.status
        );
        assert_eq!(rec.module_count, 5);
        assert!(!rec.sha256.is_empty());
        assert_eq!(rec.workspace_present, false);
        assert_eq!(
            read_omnihot1_file(&cfg.shm_path, 0, cfg.shm_max_bytes)
                .unwrap()
                .header
                .cycle,
            Some(expected as u64)
        );
    }
    svc.finish("completed").unwrap();

    let map = counts(&cfg.db_path());
    assert_eq!(map["shm_frames"], 3, "uma linha por ciclo");
    assert_eq!(map["service_runs"], 1);
    assert!(map["service_metrics"] >= 33, "métricas chave/valor por ciclo");

    let metrics = read_json(&cfg.metrics_path());
    assert_eq!(metrics["service"], SERVICE_NAME);
    assert_eq!(metrics["cycles_total"], 3);
    assert_eq!(
        metrics["cycles_ok"].as_u64().unwrap_or(0)
            + metrics["cycles_failed"].as_u64().unwrap_or(0),
        3
    );
    assert_eq!(metrics["last_cycle"], 3);
    assert!(
        metrics["status"] == "operational" || metrics["status"] == "degraded",
        "status inesperado: {}",
        metrics["status"]
    );
    assert_eq!(metrics["domain"]["frame"]["verified"], true);
    assert_eq!(metrics["domain"]["frame"]["own_channel"], true);
    assert_eq!(metrics["domain"]["frame"]["cycle"], 3);
    assert_eq!(metrics["domain"]["frame"]["module_count"], 5);
    assert_eq!(metrics["domain"]["workspace_channel"]["present"], false);

    // O frame do canal próprio tem exatamente o header/payload do reader.
    let snap = read_omnihot1_file(&cfg.shm_path, 0, cfg.shm_max_bytes).unwrap();
    assert_eq!(snap.header.magic.as_deref(), Some("OMNIHOT1"));
    assert_eq!(snap.header.cycle, Some(3));
    assert_eq!(snap.header.module_count, Some(5));
    assert_eq!(
        snap.header.payload_sha256.as_deref(),
        Some(snap.payload_sha256.as_str())
    );
    assert_eq!(snap.payload_json["producer"], SERVICE_NAME);
    assert_eq!(snap.payload_json["modules"].as_object().unwrap().len(), 5);
    // Região = offset + max_bytes; frame bem menor que a região.
    let len = fs::metadata(&cfg.shm_path).unwrap().len() as usize;
    assert_eq!(len, cfg.shm_offset + cfg.shm_max_bytes);

    // WAL efetivo e run fechado.
    let conn = omnimind_shm::service::db_table_counts(&cfg.db_path()).unwrap();
    let _ = conn;
    let metrics2 = read_json(&cfg.metrics_path());
    assert_eq!(metrics2["run"]["status"], "completed");
}

#[test]
fn start_rejects_workspace_channel_as_own_channel() {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = base_config(dir.path());
    cfg.shm_path = Path::new("/dev/shm/omnimind_workspace.bin").to_path_buf();
    let err = match Service::start(cfg) {
        Ok(_) => panic!("canal do workspace não pode ser aceito como canal próprio"),
        Err(e) => e.to_string(),
    };
    assert!(err.contains("canal do workspace"), "err={err}");
    // A validação acontece antes de criar qualquer estado.
    assert!(!dir.path().join("state.sqlite").exists());
    assert!(!dir.path().join("metrics.json").exists());
}

#[test]
fn status_is_read_only_and_verifies_live_channel() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = base_config(dir.path());
    let mut svc = Service::start(cfg.clone()).unwrap();
    svc.tick();
    svc.tick();
    svc.finish("completed").unwrap();

    let metrics_before = fs::read(&cfg.metrics_path()).unwrap();
    let entries_before: BTreeMap<String, u64> = fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| {
            (
                e.file_name().to_string_lossy().to_string(),
                e.metadata().map(|m| m.len()).unwrap_or(0),
            )
        })
        .collect();

    let report = status_report(&cfg);

    assert_eq!(report["read_only"], true);
    assert_eq!(report["writes"], 0);
    assert_eq!(report["cycles_total"], 2);
    assert_eq!(report["db"]["tables"]["shm_frames"], 2);
    assert_eq!(report["db"]["journal_mode"], "wal");
    assert_eq!(report["frame_live"]["verified"], true);
    assert_eq!(report["frame_live"]["cycle"], 2);
    assert_eq!(report["frame_live"]["module_count"], 5);
    assert_eq!(report["workspace_channel_live"]["present"], false);

    assert_eq!(fs::read(&cfg.metrics_path()).unwrap(), metrics_before);
    let entries_after: BTreeMap<String, u64> = fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| {
            (
                e.file_name().to_string_lossy().to_string(),
                e.metadata().map(|m| m.len()).unwrap_or(0),
            )
        })
        .collect();
    assert_eq!(entries_before, entries_after, "--status escreveu no state_dir");
}

#[test]
fn workspace_channel_is_observed_read_only_and_never_rewritten() {
    let dir = tempfile::tempdir().unwrap();
    let workspace_path = dir.path().join("workspace-channel.bin");
    let payload = serde_json::json!({
        "cycle": 42,
        "producer": "omnimind-workspace-service",
        "modules": {"dodeca.phi": [0.1, 0.2, 0.3]}
    });
    write_omnihot1_file(&workspace_path, 0, 4096, 42, 1, &payload).unwrap();
    let before = fs::read(&workspace_path).unwrap();

    let mut cfg = base_config(dir.path());
    cfg.workspace_shm_path = workspace_path.clone();
    cfg.workspace_max_bytes = 4096;

    let mut svc = Service::start(cfg.clone()).unwrap();
    let rec = svc.tick();

    assert!(rec.workspace_present);
    assert_eq!(rec.workspace_cycle, Some(42));
    assert_eq!(rec.workspace_modules, Some(1));
    assert_eq!(rec.frame_cycle, 1, "canal próprio tem o ciclo do serviço");

    let after = fs::read(&workspace_path).unwrap();
    assert_eq!(before, after, "canal do workspace foi modificado");
    let ws = read_omnihot1_file(&workspace_path, 0, 4096).unwrap();
    assert_eq!(ws.header.cycle, Some(42));
    assert_ne!(
        ws.payload_json["producer"],
        serde_json::json!(SERVICE_NAME),
        "o serviço não pode publicar no canal do workspace"
    );

    let metrics = read_json(&cfg.metrics_path());
    assert_eq!(metrics["domain"]["workspace_channel"]["cycle"], 42);
    assert_eq!(metrics["domain"]["workspace_channel"]["access"], "read_only");
}

#[test]
fn sigterm_terminates_infinite_mode_with_exit_zero() {
    let dir = tempfile::tempdir().unwrap();
    let bin = env!("CARGO_BIN_EXE_omnimind-shm-service");
    let mut child = Command::new(bin)
        .args([
            "--ticks",
            "0",
            "--interval-ms",
            "20",
            "--state-dir",
            dir.path().to_str().unwrap(),
            "--shm-path",
            dir.path().join("own-channel.bin").to_str().unwrap(),
            "--workspace-shm-path",
            dir.path().join("absent-workspace.bin").to_str().unwrap(),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn do serviço");

    sleep(Duration::from_millis(900));
    let kill = Command::new("kill")
        .args(["-TERM", &child.id().to_string()])
        .status()
        .expect("kill -TERM");
    assert!(kill.success());

    let status = child.wait().expect("wait do serviço");
    assert_eq!(status.code(), Some(0), "SIGTERM deve encerrar com 0");

    let metrics = read_json(&dir.path().join("metrics.json"));
    assert_eq!(metrics["service"], SERVICE_NAME);
    assert!(metrics["cycles_total"].as_u64().unwrap() >= 1);
    assert_eq!(metrics["run"]["status"], "terminated");
    // O canal continua legível após a parada (frame persistido).
    let snap = read_omnihot1_file(&dir.path().join("own-channel.bin"), 0, 256 * 1024).unwrap();
    assert_eq!(snap.header.cycle, metrics["last_cycle"].as_u64());
}
