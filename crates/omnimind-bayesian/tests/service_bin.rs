// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Smoke de processo real do `omnimind-bayesian-service`: binário de verdade,
//! 3 ciclos (com aquecimento de janela), `--status` somente leitura e SIGTERM
//! gracioso (código 0).

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

use serde_json::Value;

const BIN: &str = env!("CARGO_BIN_EXE_omnimind-bayesian-service");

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
fn binary_runs_three_cycles_and_publishes_contract_metrics() {
    let dir = tempfile::tempdir().unwrap();
    let out = Command::new(BIN)
        .args([
            "--ticks", "3",
            "--interval-ms", "50",
            "--warmup-samples", "24",
            "--warmup-interval-ms", "25",
            "--state-dir",
        ])
        .arg(dir.path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("executar binário");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "exit={:?}\nstdout={stdout}\nstderr={}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout.contains("cycles=3"), "stdout: {stdout}");

    let doc = metrics(dir.path());
    assert_eq!(doc["service"], "omnimind-bayesian-service");
    assert_eq!(doc["cycles_total"], 3);
    assert_eq!(doc["last_cycle"], 3);
    assert!(doc["status"] == "operational" || doc["status"] == "degraded");
    assert!(doc["pid"].as_u64().unwrap() > 0);
    assert!(doc["build"].is_string());
    assert_eq!(doc["domain"]["window"]["channels"], 8);
    assert!(doc["domain"]["pca"]["k"].as_u64().unwrap() >= 1);
    assert!(doc["domain"]["elbo"]["elbo"]["value"].is_number());
    assert!(doc["domain"]["evidence"]["log_evidence_exact"]["value"].is_number());
    assert!(doc["domain"]["phi_star"]["gaussian_nats"]["value"].is_number());
    assert!(doc["domain"]["risk"]["action_name"].is_string());
    assert_eq!(doc["domain"]["parquet"]["partitions"], 3);
    assert_eq!(count_parquet(dir.path()), 3);
    assert_eq!(doc["domain"]["run"]["warmup_rows"], 24);
    if doc["status"] == "operational" {
        assert_eq!(
            doc["domain"]["degraded_reasons"]
                .as_array()
                .expect("degraded_reasons")
                .len(),
            0
        );
        assert_eq!(doc["domain"]["invariants"]["elbo_le_evidence"], true);
    }

    let db = dir.path().join("state.sqlite");
    assert!(db.is_file());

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
    assert_eq!(status["db"]["tables"]["bayesian_cycles"], 3);
    assert_eq!(status["db"]["journal_mode"], "wal");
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
    let mut child = Command::new(BIN)
        .args([
            "--ticks", "0",
            "--interval-ms", "50",
            "--warmup-samples", "8",
            "--warmup-interval-ms", "25",
            "--state-dir",
        ])
        .arg(dir.path())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn infinito");
    for _ in 0..60 {
        sleep(Duration::from_millis(50));
        if dir.path().join("metrics.json").exists() {
            if let Ok(doc) = serde_json::from_str::<Value>(
                &fs::read_to_string(dir.path().join("metrics.json")).unwrap_or_default(),
            ) {
                if doc["cycles_total"].as_u64().unwrap_or(0) >= 2 {
                    break;
                }
            }
        }
    }
    let killed = Command::new("kill")
        .args(["-TERM", &child.id().to_string()])
        .status()
        .expect("kill -TERM");
    assert!(killed.success(), "kill falhou");

    let deadline = std::time::Instant::now() + Duration::from_secs(10);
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
    assert!(doc["cycles_total"].as_u64().unwrap() >= 1);
    assert_eq!(doc["domain"]["run"]["stopped_by_signal"], true);
    assert_eq!(doc["domain"]["run"]["status"], "stopped");
}

#[test]
fn once_runs_a_single_cycle() {
    let dir = tempfile::tempdir().unwrap();
    let out = Command::new(BIN)
        .args([
            "--once",
            "--warmup-samples", "20",
            "--warmup-interval-ms", "25",
            "--state-dir",
        ])
        .arg(dir.path())
        .output()
        .expect("executar --once");
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let doc = metrics(dir.path());
    assert_eq!(doc["cycles_total"], 1);
    assert_eq!(count_parquet(dir.path()), 1);
}
