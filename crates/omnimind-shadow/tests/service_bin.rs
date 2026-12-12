// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Smoke de processo real do `omnimind-shadow-service`: 3 ticks em modo
//! observer, `--status` somente leitura, SIGTERM gracioso (código 0) e
//! `--once`.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

use serde_json::Value;

const BIN: &str = env!("CARGO_BIN_EXE_omnimind-shadow-service");

fn count_parquet(root: &Path) -> usize {
    fn walk(dir: &Path, out: &mut usize) {
        let Ok(entries) = fs::read_dir(dir) else {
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

fn metrics(dir: &Path) -> Value {
    let body = fs::read_to_string(dir.join("metrics.json")).expect("metrics.json");
    serde_json::from_str(&body).expect("metrics.json válido")
}

#[test]
fn binary_runs_three_ticks_and_publishes_contract_metrics() {
    let dir = tempfile::tempdir().unwrap();
    let shm = dir.path().join("gemelo_nsh.bin");
    let out = Command::new(BIN)
        .args(["--ticks", "3", "--interval-ms", "20", "--mode", "observer"])
        .arg("--state-dir")
        .arg(dir.path())
        .arg("--project-root")
        .arg(dir.path())
        .arg("--shm-path")
        .arg(&shm)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("executar binário");
    assert!(
        out.status.success(),
        "exit={:?}\nstdout={}\nstderr={}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("ticks=3"), "stdout: {stdout}");

    let doc = metrics(dir.path());
    assert_eq!(doc["service"], "omnimind-shadow-service");
    assert_eq!(doc["cycles_total"], 3);
    assert_eq!(doc["last_cycle"], 3);
    assert!(doc["status"] == "operational" || doc["status"] == "degraded");
    assert_eq!(doc["domain"]["twin"]["kind"], "observer");
    assert_eq!(doc["domain"]["twin"]["mode"], "observer_only");
    assert_eq!(doc["domain"]["twin"]["daemon_sqlite_exists"], true);
    assert_ne!(
        doc["domain"]["twin"]["daemon_sqlite"],
        doc["db_path"],
        "o serviço não pode usar o banco do daemon"
    );
    let verdict = &doc["domain"]["verdict"];
    assert!(verdict["kleene"].as_i64().is_some());
    assert!(verdict["syndrome_7"].is_u64());
    assert!(verdict["advisory_hold"].is_boolean());
    assert!(verdict["tryte"].is_i64());
    assert_eq!(
        verdict["authority"],
        "advisory_only — nunca executa kill/restart"
    );
    let machine = &doc["domain"]["machine"];
    assert!(machine["pressure_level"].is_string());
    assert!(machine["mem_used_pct"].is_number());
    assert!(machine["load1"].is_number());
    assert_eq!(doc["domain"]["parquet"]["partitions"], 3);
    assert_eq!(doc["domain"]["parquet"]["rows_total"], 3);
    assert!(doc["domain"]["parquet"]["verified_roundtrip"]
        .as_bool()
        .unwrap());
    assert_eq!(count_parquet(dir.path()), 3);
    assert!(doc["domain"]["run"]["nutrient"].is_string());
    assert!(shm.exists(), "frame NSH deve existir em {}", shm.display());

    let before: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    let out = Command::new(BIN)
        .args(["--status", "--state-dir"])
        .arg(dir.path())
        .output()
        .expect("executar --status");
    assert!(out.status.success());
    let status: Value = serde_json::from_slice(&out.stdout).expect("status JSON");
    assert_eq!(status["read_only"], true);
    assert_eq!(status["writes"], 0);
    assert_eq!(status["db"]["tables"]["shadow_ticks"], 3);
    assert_eq!(status["db"]["journal_mode"], "wal");
    assert_eq!(status["cycles_total"], 3);
    assert_eq!(status["db"]["aggregate"]["ticks"], 3);
    assert!(status["daemon_store"]["sqlite"]["exists"].as_bool().unwrap());
    assert_eq!(status["db"]["last_tick"]["cycle"], 3);
    let after: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(before.len(), after.len(), "--status criou arquivos");
}

#[test]
fn status_on_empty_dir_is_absent_without_writing() {
    let dir = tempfile::tempdir().unwrap();
    let out = Command::new(BIN)
        .args(["--status", "--state-dir"])
        .arg(dir.path())
        .output()
        .expect("executar --status");
    assert!(out.status.success());
    let status: Value = serde_json::from_slice(&out.stdout).expect("status JSON");
    assert_eq!(status["status"], "absent");
    assert_eq!(status["read_only"], true);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn sigterm_shuts_down_gracefully_with_exit_zero() {
    let dir = tempfile::tempdir().unwrap();
    let shm = dir.path().join("gemelo_nsh.bin");
    let mut child = Command::new(BIN)
        .args(["--ticks", "0", "--interval-ms", "30", "--mode", "observer"])
        .arg("--state-dir")
        .arg(dir.path())
        .arg("--project-root")
        .arg(dir.path())
        .arg("--shm-path")
        .arg(&shm)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn infinito");
    for _ in 0..60 {
        sleep(Duration::from_millis(50));
        if let Ok(doc) = serde_json::from_str::<Value>(
            &fs::read_to_string(dir.path().join("metrics.json")).unwrap_or_default(),
        ) {
            if doc["cycles_total"].as_u64().unwrap_or(0) >= 2 {
                break;
            }
        }
    }
    let killed = Command::new("kill")
        .args(["-TERM", &child.id().to_string()])
        .status()
        .expect("kill -TERM");
    assert!(killed.success());

    let deadline = std::time::Instant::now() + Duration::from_secs(15);
    let exit = loop {
        if let Some(status) = child.try_wait().expect("try_wait") {
            break status;
        }
        if std::time::Instant::now() > deadline {
            let _ = child.kill();
            panic!("serviço não encerrou após SIGTERM");
        }
        sleep(Duration::from_millis(50));
    };
    assert_eq!(exit.code(), Some(0), "SIGTERM deve sair com 0");
    let doc = metrics(dir.path());
    assert_eq!(doc["domain"]["run"]["stopped_by_signal"], true);
    assert_eq!(doc["domain"]["run"]["status"], "stopped");
    // Deglutição executada também na parada por sinal.
    assert!(doc["domain"]["run"]["nutrient"].is_string());
}

#[test]
fn once_runs_a_single_tick() {
    let dir = tempfile::tempdir().unwrap();
    let shm = dir.path().join("gemelo_nsh.bin");
    let out = Command::new(BIN)
        .args(["--once", "--mode", "observer"])
        .arg("--state-dir")
        .arg(dir.path())
        .arg("--project-root")
        .arg(dir.path())
        .arg("--shm-path")
        .arg(&shm)
        .output()
        .expect("executar --once");
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let doc = metrics(dir.path());
    assert_eq!(doc["cycles_total"], 1);
    assert_eq!(doc["domain"]["run"]["mode"], "observer_only");
    assert_eq!(doc["last_cycle"], 1);
}
