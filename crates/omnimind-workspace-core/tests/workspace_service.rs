// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! End-to-end tests for `omnimind-workspace-service` (workspace + OMNIHOT1 +
//! SQLite + metrics). These exercise the exact code path the binary runs:
//! `WorkspaceService::start` → `tick` → `finish`, then verify the frame with
//! `omnimind_shm::read_omnihot1_file` and the rows in `state.sqlite`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use omnimind_workspace_core::service::{
    frame_len_from_file, status_report, ServiceConfig, WorkspaceService, SERVICE_NAME,
};
use rusqlite::Connection;
use serde_json::Value;

fn test_config(dir: &Path) -> ServiceConfig {
    ServiceConfig {
        state_dir: dir.join("state"),
        embedding_dim: 32,
        shm_path: dir.join("omnimind_workspace.bin"),
        shm_offset: 0,
        shm_max_bytes: 4 * 1024 * 1024,
        // Deliberately point the upstream probes at paths that do not exist so
        // the test asserts the honest `degraded` path (contract §2) instead of
        // depending on the host.
        proc_organs_root: dir.join("no_proc_omnimind"),
        monitor_dir: dir.join("no_monitor"),
        runtime_config_dir: dir.join("no_runtime_config"),
        hf_data_root: dir.join("no_hf_data"),
        producer_id: SERVICE_NAME.to_string(),
        // Same honesty rule for the federation snapshot: point at a path that
        // does not exist so the test asserts `degraded` + explicit reason.
        dodecatiad_live_path: dir.join("no_dodecatiad").join("dodecatiad_live.json"),
        // Same rule for the 464D mesh: a missing `state.sqlite` must surface as
        // `degraded` with an explicit reason and publish no vector.
        mesh_state_path: dir.join("no_mesh").join("state.sqlite"),
    }
}

fn db(path: &Path) -> Connection {
    Connection::open(path).expect("open db")
}

fn count(conn: &Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .expect("count")
}

fn file_snapshot(dir: &Path) -> BTreeMap<String, (u64, u128)> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let rd = match fs::read_dir(&d) {
            Ok(rd) => rd,
            Err(_) => continue,
        };
        for ent in rd.flatten() {
            let p = ent.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let meta = ent.metadata().expect("metadata");
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            out.insert(
                p.strip_prefix(dir).unwrap().display().to_string(),
                (meta.len(), mtime),
            );
        }
    }
    out
}

#[test]
fn three_ticks_persist_rows_metrics_and_readable_frame() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let cfg = test_config(tmp.path());
    let mut svc = WorkspaceService::start(cfg.clone()).expect("start service");

    for _ in 0..3 {
        let out = svc.tick();
        assert!(out.ok, "tick falhou: {:?}", out.error);
        assert!(out.frame_verified, "frame não verificado no ciclo {}", out.cycle);
        assert!(out.frame_bytes > 16);
    }
    svc.finish("completed").expect("finish");

    // --- metrics.json schema (contract §2) ---
    let metrics: Value =
        serde_json::from_str(&fs::read_to_string(cfg.metrics_path()).expect("metrics.json"))
            .expect("metrics json");
    assert_eq!(metrics["service"], SERVICE_NAME);
    assert_eq!(metrics["cycles_total"], 3);
    assert_eq!(metrics["cycles_ok"], 3);
    assert_eq!(metrics["cycles_failed"], 0);
    assert_eq!(metrics["last_cycle"], 3);
    assert_eq!(metrics["last_success"], true);
    assert!(metrics.get("last_error").is_some());
    assert!(!metrics["build"].as_str().unwrap_or("").is_empty());
    assert_eq!(metrics["state_dir"], cfg.state_dir.display().to_string());
    assert_eq!(metrics["db_path"], cfg.db_path().display().to_string());
    // Domain carries units + origin (contract §2).
    let domain = &metrics["domain"];
    assert!(domain["units"].is_object());
    assert!(domain["origin"].is_object());
    assert!(domain["frame"]["verified"].as_bool().unwrap());
    assert_eq!(domain["frame"]["cycle"], 3);
    assert!(domain["modules"].as_u64().unwrap() >= 2);
    // Status honesty: `operational` requires zero degraded reasons; any
    // missing mandated producer must surface as `degraded` with its reason.
    let reasons = domain["degraded_reasons"].as_array().unwrap();
    assert_eq!(
        metrics["status"],
        if reasons.is_empty() { "operational" } else { "degraded" }
    );
    // If the kernel-proc probe failed it must be named in the reasons.
    if reasons
        .iter()
        .any(|r| r.as_str().unwrap_or("").contains("kernel_proc_organs"))
    {
        assert_eq!(metrics["status"], "degraded");
    }

    // --- SQLite: one row per tick, run closed ---
    let conn = db(&cfg.db_path());
    assert_eq!(count(&conn, "service_metrics"), 3);
    assert_eq!(count(&conn, "workspace_snapshots"), 3);
    assert_eq!(count(&conn, "service_runs"), 1);
    let (status, ended, build): (String, Option<f64>, String) = conn
        .query_row(
            "SELECT status, ended_at, build FROM service_runs",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(status, "completed");
    assert!(ended.is_some());
    assert_eq!(build, svc.build);

    let last: (i64, String, i64, i64, String, i64) = conn
        .query_row(
            "SELECT frame_cycle, frame_sha256, frame_modules, frame_verified, status, modules
             FROM workspace_snapshots ORDER BY cycle DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .unwrap();
    assert_eq!(last.0, 3);
    assert_eq!(last.3, 1);
    assert_eq!(last.4, "degraded");
    assert!(last.5 >= 2);

    // --- OMNIHOT1 frame read by the independent reader ---
    let snap = omnimind_shm::read_omnihot1_file(
        &cfg.shm_path,
        cfg.shm_offset as usize,
        cfg.shm_max_bytes,
    )
    .expect("read_omnihot1_file");
    assert_eq!(snap.header.magic.as_deref(), Some("OMNIHOT1"));
    assert_eq!(snap.header.encoding.as_deref(), Some("gzip+json"));
    assert_eq!(snap.header.cycle, Some(3));
    assert_eq!(snap.header.module_count, Some(last.5 as usize));
    assert_eq!(snap.payload_sha256, last.1, "sha do frame != sha no DB");
    assert_eq!(snap.payload_json["producer"], SERVICE_NAME);
    assert!(snap.payload_json["modules"]["host_signal"].is_array());
    assert!(snap.payload_json["modules"]["workspace_state"].is_array());
    assert_eq!(
        frame_len_from_file(&cfg.shm_path, cfg.shm_offset).unwrap(),
        {
            let mut head = [0u8; 16];
            use std::io::Read;
            let mut f = fs::File::open(&cfg.shm_path).unwrap();
            f.read_exact(&mut head).unwrap();
            16 + u32::from_be_bytes([head[8], head[9], head[10], head[11]]) as usize
                + u32::from_be_bytes([head[12], head[13], head[14], head[15]]) as usize
        }
    );
}

#[test]
fn status_is_read_only_and_reports_counts() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let cfg = test_config(tmp.path());
    let mut svc = WorkspaceService::start(cfg.clone()).expect("start");
    for _ in 0..2 {
        assert!(svc.tick().ok);
    }
    svc.finish("completed").expect("finish");
    // Close the writer connection so the WAL is folded and sidecars removed —
    // exactly the state a supervisor finds between runs.
    drop(svc);

    let before = file_snapshot(tmp.path());
    let report = status_report(&cfg);
    let after = file_snapshot(tmp.path());

    assert_eq!(before, after, "status_report escreveu no state dir");

    assert_eq!(report["service"], SERVICE_NAME);
    assert_eq!(report["read_only"], true);
    assert_eq!(report["initialized"], true);
    assert_eq!(report["db_readable"], true);
    assert_eq!(report["counts"]["service_metrics"], 2);
    assert_eq!(report["counts"]["workspace_snapshots"], 2);
    assert_eq!(report["counts"]["service_runs"], 1);
    assert_eq!(report["frame"]["verified"], true);
    assert_eq!(report["frame"]["cycle"], 2);
    assert_eq!(report["last_snapshot"]["cycle"], 2);
    assert_eq!(report["run"]["status"], "completed");
    assert_eq!(report["metrics"]["cycles_total"], 2);
    // In-process the reported pid is this very test process.
    assert_eq!(report["pid"], std::process::id());
    assert_eq!(report["pid_alive"], true);
}

#[test]
fn status_on_empty_state_dir_is_json_and_creates_nothing() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let cfg = test_config(tmp.path());
    let before = file_snapshot(tmp.path());
    let report = status_report(&cfg);
    let after = file_snapshot(tmp.path());
    assert_eq!(before, after, "status não deve criar arquivos");
    assert_eq!(report["service"], SERVICE_NAME);
    assert_eq!(report["initialized"], false);
    assert_eq!(report["db_readable"], false);
    assert_eq!(report["frame"]["verified"], false);
}

#[test]
fn second_run_keeps_history_and_cycles_continue() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let cfg = test_config(tmp.path());

    let mut first = WorkspaceService::start(cfg.clone()).expect("start 1");
    for _ in 0..2 {
        assert!(first.tick().ok);
    }
    first.finish("completed").expect("finish 1");
    let first_run = first.run_id.clone();
    drop(first);

    let mut second = WorkspaceService::start(cfg.clone()).expect("start 2");
    assert!(second.tick().ok);
    second.finish("completed").expect("finish 2");
    drop(second);

    let conn = db(&cfg.db_path());
    assert_eq!(count(&conn, "service_runs"), 2);
    // 2 + 1 ticks → 3 metric rows, 3 domain rows keyed by (run_id, cycle).
    assert_eq!(count(&conn, "service_metrics"), 3);
    assert_eq!(count(&conn, "workspace_snapshots"), 3);
    let runs: Vec<String> = conn
        .prepare("SELECT run_id FROM service_runs ORDER BY started_at")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    assert_eq!(runs[0], first_run);
    assert_ne!(runs[0], runs[1]);
    // A fresh workspace starts at cycle 0 again; the unique key is (run, cycle)
    // so nothing is overwritten.
    let per_run: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM workspace_snapshots WHERE run_id = ?1",
            [&first_run],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(per_run, 2);
}

/// The frame written by `HotMemory` at a non-zero offset must still be readable
/// by `omnimind_shm::read_omnihot1_file` (mailbox layout parity).
#[test]
fn frame_at_nonzero_offset_is_readable_by_shm_reader() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let mut cfg = test_config(tmp.path());
    cfg.shm_path = tmp.path().join("mailbox.bin");
    cfg.shm_offset = 4096;
    cfg.shm_max_bytes = 1024 * 1024;

    let mut svc = WorkspaceService::start(cfg.clone()).expect("start");
    assert!(svc.tick().ok);
    svc.finish("completed").expect("finish");
    drop(svc);

    let meta = fs::metadata(&cfg.shm_path).unwrap();
    assert_eq!(meta.len() as usize, cfg.shm_offset as usize + cfg.shm_max_bytes);
    let snap = omnimind_shm::read_omnihot1_file(
        &cfg.shm_path,
        cfg.shm_offset as usize,
        cfg.shm_max_bytes,
    )
    .expect("frame no offset 4096");
    assert_eq!(snap.header.cycle, Some(1));
    assert!(snap.header.module_count.unwrap_or(0) >= 2);
    // The region before the frame is zero, so a read at offset 0 must fail
    // rather than parse a bogus frame.
    assert!(omnimind_shm::read_omnihot1_file(&cfg.shm_path, 0, cfg.shm_max_bytes).is_err());
}

#[test]
fn metrics_json_is_atomic_no_tmp_left_behind() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let cfg = test_config(tmp.path());
    let mut svc = WorkspaceService::start(cfg.clone()).expect("start");
    assert!(svc.tick().ok);
    svc.finish("completed").expect("finish");
    drop(svc);
    let leftovers: Vec<PathBuf> = fs::read_dir(&cfg.state_dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().map(|e| e == "tmp").unwrap_or(false))
        .collect();
    assert!(leftovers.is_empty(), "sobrou .tmp: {leftovers:?}");
    let raw = fs::read_to_string(cfg.metrics_path()).unwrap();
    let v: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(v["cycles_total"], 1);
}
