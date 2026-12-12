// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Smoke de processo real do `omnimind-vector-service`: 3 ciclos com corpus
//! Parquet crescendo, `--status` somente leitura e SIGTERM gracioso.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

use serde_json::Value;

const BIN: &str = env!("CARGO_BIN_EXE_omnimind-vector-service");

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
fn binary_runs_three_cycles_and_grows_corpus() {
    let dir = tempfile::tempdir().unwrap();
    let out = Command::new(BIN)
        .args(["--ticks", "3", "--interval-ms", "50", "--state-dir"])
        .arg(dir.path())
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
    let doc = metrics(dir.path());
    assert_eq!(doc["service"], "omnimind-vector-service");
    assert_eq!(doc["cycles_total"], 3);
    assert_eq!(doc["domain"]["corpus"]["size"], 3);
    assert_eq!(doc["domain"]["storage"]["parts"], 3);
    assert_eq!(doc["domain"]["storage"]["qdrant"], "not_used");
    assert_eq!(count_parquet(dir.path()), 3);
    assert!(doc["domain"]["search"]["recall_at_k"]["value"].is_number());
    if doc["status"] == "operational" {
        assert_eq!(
            doc["domain"]["degraded_reasons"]
                .as_array()
                .expect("reasons")
                .len(),
            0
        );
    }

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
    assert_eq!(status["db"]["tables"]["vector_cycles"], 3);
    assert_eq!(status["db"]["tables"]["vector_records"], 3);
    assert_eq!(status["db"]["journal_mode"], "wal");
    let after: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(before.len(), after.len(), "--status criou arquivos");
}

#[test]
fn second_run_reloads_corpus_from_lake() {
    let dir = tempfile::tempdir().unwrap();
    let first = Command::new(BIN)
        .args(["--ticks", "2", "--interval-ms", "50", "--state-dir"])
        .arg(dir.path())
        .output()
        .expect("run 1");
    assert!(first.status.success());
    let second = Command::new(BIN)
        .args(["--ticks", "1", "--interval-ms", "50", "--state-dir"])
        .arg(dir.path())
        .output()
        .expect("run 2");
    assert!(second.status.success());
    let doc = metrics(dir.path());
    assert_eq!(doc["cycles_total"], 1, "contador é do run atual");
    assert_eq!(doc["domain"]["corpus"]["size"], 3, "corpus persistiu no lake");
    assert_eq!(count_parquet(dir.path()), 3);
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
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn sigterm_shuts_down_gracefully_with_exit_zero() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = Command::new(BIN)
        .args(["--ticks", "0", "--interval-ms", "50", "--state-dir"])
        .arg(dir.path())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn infinito");
    for _ in 0..40 {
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
    assert_eq!(doc["domain"]["run"]["stopped_by_signal"], true);
    assert_eq!(doc["domain"]["run"]["status"], "stopped");
}

#[test]
fn once_inserts_a_single_vector() {
    let dir = tempfile::tempdir().unwrap();
    let out = Command::new(BIN)
        .args(["--once", "--dim", "24", "--state-dir"])
        .arg(dir.path())
        .output()
        .expect("executar --once");
    assert!(out.status.success());
    let doc = metrics(dir.path());
    assert_eq!(doc["cycles_total"], 1);
    assert_eq!(doc["domain"]["corpus"]["size"], 1);
    assert_eq!(doc["domain"]["corpus"]["dim"], 24);
    assert_eq!(count_parquet(dir.path()), 1);
}
