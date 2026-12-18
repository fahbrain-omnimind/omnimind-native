// SPDX-License-Identifier: Apache-2.0
//! Testes do serviço `omnimind-integration-loop-service`: persistência em
//! `state.sqlite`, `metrics.json` atômico, `--status` somente leitura, CLI e
//! encerramento gracioso por SIGTERM no binário real.
//!
//! Nenhum teste usa mock: cada caso roda o `IntegrationLoop` completo acoplado
//! a um `SharedWorkspace` real, em diretório temporário isolado.

use std::collections::BTreeMap;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use omnimind_integration_loop::service::{self, ServiceCommand, ServiceConfig, SERVICE_NAME};
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;

fn cfg(dir: &Path, ticks: u64) -> ServiceConfig {
    ServiceConfig {
        ticks,
        interval_ms: 5,
        state_dir: dir.to_path_buf(),
        embedding_dim: 64,
        shadow_persist: true,
    }
}

fn read_json(path: &Path) -> Value {
    let body = fs::read_to_string(path).unwrap_or_else(|e| panic!("ler {}: {e}", path.display()));
    serde_json::from_str(&body).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()))
}

fn file_hash(path: &Path) -> u64 {
    let data = fs::read(path).unwrap_or_default();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    data.hash(&mut hasher);
    hasher.finish()
}

fn tree_hashes(root: &Path) -> BTreeMap<PathBuf, u64> {
    fn walk(dir: &Path, out: &mut BTreeMap<PathBuf, u64>) {
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(_) => return,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else {
                out.insert(path.clone(), file_hash(&path));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, &mut out);
    out
}

// ---------------------------------------------------------------------------
// Ciclos reais → DB + metrics.json
// ---------------------------------------------------------------------------

#[test]
fn ticks_persist_cycles_metrics_and_status() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = tmp.path().join("run");
    let summary = service::run(&cfg(&dir, 2)).expect("run do serviço");

    assert_eq!(summary.cycles_total, 2, "2 ticks devem gerar 2 ciclos");
    assert_eq!(summary.cycles_ok, 2);
    assert_eq!(summary.cycles_failed, 0);
    assert!(!summary.stopped_by_signal);
    assert_eq!(summary.run_status, "completed");
    assert_eq!(summary.status, "operational", "last_error={:?}", summary.last_error);
    assert!(summary.last_error.is_none());

    // Banco: 1 linha por ciclo em loop_cycles e service_metrics.
    let counts = service::db_counts(&dir.join(service::DB_FILE)).expect("contagens");
    assert_eq!(counts.loop_cycles, 2);
    assert_eq!(counts.service_metrics, 2);
    assert_eq!(counts.workspace_snapshots, 2);
    assert_eq!(counts.service_runs, 1);
    assert!(counts.engine_metrics >= 2, "engine_metrics={}", counts.engine_metrics);

    // metrics.json: schema do contrato.
    let metrics = read_json(&dir.join(service::METRICS_FILE));
    assert_eq!(metrics["service"], SERVICE_NAME);
    assert_eq!(metrics["status"], "operational");
    assert_eq!(metrics["cycles_total"], 2);
    assert_eq!(metrics["cycles_ok"], 2);
    assert_eq!(metrics["cycles_failed"], 0);
    assert_eq!(metrics["last_cycle"], 2);
    assert_eq!(metrics["last_success"], true);
    assert!(metrics["last_error"].is_null());
    assert!(metrics["pid"].as_u64().unwrap_or(0) > 0);
    assert!(metrics["started_at"].as_f64().unwrap_or(0.0) > 0.0);
    assert!(metrics["updated_at"].as_f64().unwrap_or(0.0) >= metrics["started_at"].as_f64().unwrap());
    assert!(!metrics["build"].as_str().unwrap_or("").is_empty());
    assert_eq!(metrics["state_dir"], dir.display().to_string());
    assert_eq!(metrics["db_path"], dir.join(service::DB_FILE).display().to_string());

    let domain = &metrics["domain"];
    assert!(domain["phi"]["value"].is_number(), "phi={:?}", domain["phi"]);
    assert!(domain["phi"]["source"].as_str().is_some());
    assert!(domain["phi"]["unit"].as_str().is_some());
    let modules = domain["modules_executed"]["value"].as_u64().unwrap_or(0);
    assert!(modules >= service::EXPECTED_MODULES as u64, "módulos={modules}");
    assert!(domain["workspace_modules"]["value"].as_u64().unwrap_or(0) >= service::EXPECTED_MODULES as u64);
    assert_eq!(domain["embedding_dim"]["value"], 64);
    assert_eq!(domain["run"]["cycles_total"], 2);
    assert!(domain["duration_ms"]["value"].as_f64().unwrap_or(-1.0) >= 0.0);

    // service_runs fechado com ended_at.
    let conn = rusqlite::Connection::open(dir.join(service::DB_FILE)).expect("abrir db");
    let (run_status, ended): (String, Option<f64>) = conn
        .query_row(
            "SELECT status, ended_at FROM service_runs ORDER BY started_at DESC LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("service_runs");
    assert_eq!(run_status, "completed");
    assert!(ended.is_some(), "ended_at deve ser gravado no shutdown");
}

#[test]
fn once_runs_exactly_one_cycle() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = tmp.path().join("once");
    let summary = service::run(&cfg(&dir, 1)).expect("run --once");
    assert_eq!(summary.cycles_total, 1);

    let counts = service::db_counts(&dir.join(service::DB_FILE)).expect("contagens");
    assert_eq!(counts.loop_cycles, 1);
    assert_eq!(counts.service_metrics, 1);

    let metrics = read_json(&dir.join(service::METRICS_FILE));
    assert_eq!(metrics["cycles_total"], 1);
    assert_eq!(metrics["last_cycle"], 1);
}

#[test]
fn repeated_runs_append_without_overwriting() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = tmp.path().join("multi");
    service::run(&cfg(&dir, 1)).expect("run 1");
    service::run(&cfg(&dir, 1)).expect("run 2");

    let counts = service::db_counts(&dir.join(service::DB_FILE)).expect("contagens");
    assert_eq!(counts.service_runs, 2, "duas execuções → duas linhas em service_runs");
    assert_eq!(counts.loop_cycles, 2, "ciclos de runs distintos não podem colidir");
    assert_eq!(counts.service_metrics, 2);
    assert_eq!(counts.workspace_snapshots, 2);

    // métricas refletem a última execução.
    let metrics = read_json(&dir.join(service::METRICS_FILE));
    assert_eq!(metrics["cycles_total"], 1);
    let status = service::read_status(&dir);
    assert_eq!(status["cycles_total"], 1);
    assert_eq!(status["domain"]["run"]["run_status"], "completed");
}

// ---------------------------------------------------------------------------
// metrics.json atômico
// ---------------------------------------------------------------------------

#[test]
fn metrics_file_is_atomic_and_leaves_no_tmp() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = tmp.path().join("atomic");
    service::run(&cfg(&dir, 1)).expect("run");

    let leftover: Vec<PathBuf> = fs::read_dir(&dir)
        .expect("read_dir")
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.ends_with(".tmp"))
                .unwrap_or(false)
        })
        .collect();
    assert!(leftover.is_empty(), "arquivos .tmp remanescentes: {leftover:?}");
    // Conteúdo final é JSON válido e completo.
    let metrics = read_json(&dir.join(service::METRICS_FILE));
    assert!(metrics.get("domain").is_some());
}

// ---------------------------------------------------------------------------
// --status (somente leitura)
// ---------------------------------------------------------------------------

#[test]
fn status_reads_db_without_writing_anything() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = tmp.path().join("status");
    service::run(&cfg(&dir, 2)).expect("run");

    let before = tree_hashes(&dir);
    let status = service::read_status(&dir);
    let after = tree_hashes(&dir);

    assert_eq!(before, after, "--status não pode escrever nem criar arquivos");
    assert_eq!(status["service"], SERVICE_NAME);
    assert_eq!(status["read_only"], true);
    assert!(
        status["source"].as_str().unwrap_or("").contains("sqlite"),
        "source={:?}",
        status["source"]
    );
    assert_eq!(status["status"], "operational");
    assert_eq!(status["cycles_total"], 2);
    assert_eq!(status["cycles_ok"], 2);
    assert_eq!(status["cycles_failed"], 0);
    assert_eq!(status["last_cycle"], 2);
    assert_eq!(status["last_success"], true);
    assert!(status["last_error"].is_null());
    assert!(status["domain"]["phi"]["value"].is_number());
    assert_eq!(status["domain"]["modules_executed"]["value"], 7);
    assert_eq!(status["domain"]["run"]["cycles_total"], 2);
}

#[test]
fn status_on_empty_state_is_degraded_and_read_only() {
    let tmp = tempfile::tempdir().expect("tempdir");

    // Diretório inexistente: nem cria.
    let missing = tmp.path().join("does-not-exist");
    let status = service::read_status(&missing);
    assert_eq!(status["status"], "degraded");
    assert_eq!(status["cycles_total"], 0);
    assert_eq!(status["read_only"], true);
    let reason = status["last_error"].as_str().unwrap_or("");
    assert!(reason.contains("inexistente"), "reason={reason}");
    assert!(!missing.exists(), "--status não pode criar o state-dir");

    // Diretório existente mas sem DB: continua somente leitura.
    let empty = tmp.path().join("empty");
    fs::create_dir_all(&empty).unwrap();
    let status = service::read_status(&empty);
    assert_eq!(status["status"], "degraded");
    assert_eq!(status["cycles_total"], 0);
    let entries: Vec<_> = fs::read_dir(&empty).unwrap().flatten().collect();
    assert!(entries.is_empty(), "--status criou {} arquivos", entries.len());
    assert!(status["last_error"]
        .as_str()
        .unwrap_or("")
        .contains("state.sqlite"));
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

#[test]
fn cli_parsing_contract() {
    match service::parse_args(["--ticks", "3", "--interval-ms", "50", "--state-dir", "/tmp/x"]).unwrap() {
        ServiceCommand::Run(cfg) => {
            assert_eq!(cfg.ticks, 3);
            assert_eq!(cfg.interval_ms, 50);
            assert_eq!(cfg.state_dir, PathBuf::from("/tmp/x"));
        }
        other => panic!("esperava Run, veio {other:?}"),
    }

    match service::parse_args(["--once"]).unwrap() {
        ServiceCommand::Run(cfg) => assert_eq!(cfg.ticks, 1),
        other => panic!("esperava Run(once), veio {other:?}"),
    }

    match service::parse_args(["--status"]).unwrap() {
        ServiceCommand::Status { state_dir } => {
            assert_eq!(state_dir, service::default_state_dir())
        }
        other => panic!("esperava Status, veio {other:?}"),
    }

    assert!(matches!(
        service::parse_args(["--help"]).unwrap(),
        ServiceCommand::Help
    ));
    assert!(service::parse_args(["--status", "--ticks", "1"]).is_err());
    assert!(service::parse_args(["--bogus"]).is_err());
    assert!(service::parse_args(["--ticks"]).is_err());
    assert!(service::parse_args(["--embedding-dim", "0"]).is_err());
}

// ---------------------------------------------------------------------------
// Degradação explícita
// ---------------------------------------------------------------------------

#[test]
fn degraded_reasons_are_explicit() {
    use omnimind_integration_loop::service::CycleSnapshot;
    use omnimind_integration_loop::LoopCycleResult;

    // Ciclo que falhou: motivo cita o ciclo e o erro real.
    let mut failed = LoopCycleResult::new(4);
    failed.success = false;
    failed.errors = vec!["module qualia failed".to_string()];
    let snap = CycleSnapshot::from_result(&failed, None, 0, 0);
    let reason = snap.degradation_reason().expect("deve degradar");
    assert!(reason.contains("ciclo 4 falhou"), "reason={reason}");
    assert!(reason.contains("qualia"), "reason={reason}");

    // Ciclo "ok" mas com menos de 7 módulos: motivo cita a contagem.
    let mut short = LoopCycleResult::new(5);
    short.success = true;
    short.modules_executed = vec!["sensory_input".to_string()];
    let snap = CycleSnapshot::from_result(&short, None, 0, 0);
    let reason = snap.degradation_reason().expect("deve degradar");
    assert!(reason.contains("1/7"), "reason={reason}");

    // Ciclo completo e limpo: sem motivo.
    let mut healthy = LoopCycleResult::new(6);
    healthy.success = true;
    healthy.modules_executed = (0..7).map(|i| format!("m{i}")).collect();
    let snap = CycleSnapshot::from_result(&healthy, None, 0, 0);
    assert!(snap.degradation_reason().is_none());
}

// ---------------------------------------------------------------------------
// Binário real: --once, --status e SIGTERM
// ---------------------------------------------------------------------------

const BIN: &str = env!("CARGO_BIN_EXE_omnimind-integration-loop-service");

fn run_bin(args: &[&str]) -> std::process::Output {
    Command::new(BIN)
        .args(args)
        .output()
        .expect("executar binário do serviço")
}

#[test]
fn binary_once_status_and_sigterm() {
    let tmp = tempfile::tempdir().expect("tempdir");

    // --once: um ciclo e saída 0.
    let once_dir = tmp.path().join("once-cli");
    let out = run_bin(&["--once", "--state-dir", once_dir.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "--once falhou: status={:?} stderr={}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    let metrics = read_json(&once_dir.join(service::METRICS_FILE));
    assert_eq!(metrics["cycles_total"], 1);
    assert_eq!(metrics["status"], "operational");

    // --status: JSON válido, exit 0.
    let out = run_bin(&["--status", "--state-dir", once_dir.to_str().unwrap()]);
    assert!(out.status.success(), "--status exit={:?}", out.status.code());
    let status: Value =
        serde_json::from_slice(&out.stdout).expect("--status deve imprimir JSON válido");
    assert_eq!(status["read_only"], true);
    assert_eq!(status["cycles_total"], 1);
    assert_eq!(status["status"], "operational");

    // Modo infinito + SIGTERM → código 0 e run marcado como stopped.
    let daemon_dir = tmp.path().join("daemon");
    let mut child = Command::new(BIN)
        .args([
            "--ticks",
            "0",
            "--interval-ms",
            "20",
            "--state-dir",
            daemon_dir.to_str().unwrap(),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn daemon");

    let metrics_path = daemon_dir.join(service::METRICS_FILE);
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut cycles = 0u64;
    while Instant::now() < deadline {
        if let Ok(body) = fs::read_to_string(&metrics_path) {
            if let Ok(doc) = serde_json::from_str::<Value>(&body) {
                cycles = doc["cycles_total"].as_u64().unwrap_or(0);
                if cycles >= 1 {
                    break;
                }
            }
        }
        if let Ok(Some(st)) = child.try_wait() {
            panic!("daemon morreu cedo: {:?}", st.code());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(cycles >= 1, "daemon não executou nenhum ciclo a tempo");

    unsafe {
        libc::kill(child.id() as libc::pid_t, libc::SIGTERM);
    }

    let wait_deadline = Instant::now() + Duration::from_secs(60);
    let exit = loop {
        if let Some(status) = child.try_wait().expect("try_wait") {
            break status;
        }
        if Instant::now() > wait_deadline {
            let _ = child.kill();
            panic!("SIGTERM não encerrou o serviço no prazo");
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(exit.code(), Some(0), "SIGTERM deve sair com código 0");

    let out = run_bin(&["--status", "--state-dir", daemon_dir.to_str().unwrap()]);
    assert!(out.status.success());
    let status: Value = serde_json::from_slice(&out.stdout).expect("status JSON");
    let run_status = status["domain"]["run"]["run_status"].as_str().unwrap_or("");
    assert_eq!(run_status, "stopped", "status={status}");
    assert!(status["cycles_total"].as_u64().unwrap_or(0) >= 1);
}

// ---------------------------------------------------------------------------
// Resume pos-restart (P2)
// ---------------------------------------------------------------------------

/// Espera até o `state.sqlite` ter ao menos `minimum` ciclos e devolve o
/// maior ciclo persistido (fonte da verdade, independente do metrics.json).
fn wait_for_db_cycles(dir: &Path, minimum: i64) -> i64 {
    let db = dir.join(service::DB_FILE);
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        if let Ok(conn) = Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY) {
            if let Ok(max) = conn.query_row::<i64, _, _>(
                "SELECT COALESCE(MAX(cycle), 0) FROM loop_cycles",
                [],
                |row| row.get(0),
            ) {
                if max >= minimum {
                    return max;
                }
            }
        }
        if Instant::now() > deadline {
            panic!("timeout esperando ciclos >= {minimum} em {}", db.display());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn resume_interrupted_run_continues_and_keeps_run() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = tmp.path().join("interrupted");

    // Primeira execução infinita morta com SIGKILL: o run fica sem ended_at,
    // exatamente o cenário de crash/restart.
    let mut child = Command::new(BIN)
        .args([
            "--ticks",
            "0",
            "--interval-ms",
            "10",
            "--state-dir",
            dir.to_str().unwrap(),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn daemon");

    let max_before = wait_for_db_cycles(&dir, 2);
    unsafe {
        libc::kill(child.id() as libc::pid_t, libc::SIGKILL);
    }
    let _ = child.wait();

    // Restart: retoma a run interrompida e continua a numeração (não volta a 1).
    let summary = service::run(&cfg(&dir, 2)).expect("run de retomada");
    assert_eq!(
        summary.cycles_total,
        (max_before + 2) as u64,
        "run retomada deve acumular os ciclos anteriores"
    );

    let metrics = read_json(&dir.join(service::METRICS_FILE));
    assert_eq!(metrics["last_cycle"], max_before + 2);
    assert_eq!(
        metrics["cycles_total"],
        max_before + 2,
        "run retomada deve acumular no metrics"
    );

    let counts = service::db_counts(&dir.join(service::DB_FILE)).expect("contagens");
    assert_eq!(counts.loop_cycles, max_before + 2);

    let conn = Connection::open(dir.join(service::DB_FILE)).expect("abrir db");
    let (min_cycle, max_cycle, n): (i64, i64, i64) = conn
        .query_row(
            "SELECT MIN(cycle), MAX(cycle), COUNT(*) FROM loop_cycles
             GROUP BY run_id ORDER BY MAX(cycle) DESC LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .expect("última run");
    assert_eq!(min_cycle, 1, "a run retomada não deve reiniciar em 1");
    assert_eq!(max_cycle, max_before + 2);
    assert_eq!(n, max_before + 2, "não pode haver ciclos duplicados/sobrescritos");
}

#[test]
fn resume_after_completed_run_continues_cycle_counter() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = tmp.path().join("completed");

    service::run(&cfg(&dir, 2)).expect("run 1");
    let summary = service::run(&cfg(&dir, 2)).expect("run 2");
    assert_eq!(summary.cycles_total, 2, "run nova executa 2 ciclos");

    let metrics = read_json(&dir.join(service::METRICS_FILE));
    assert_eq!(
        metrics["last_cycle"], 4,
        "contador histórico deve continuar após restart"
    );
    assert_eq!(metrics["cycles_total"], 2, "métricas da run nova");

    let counts = service::db_counts(&dir.join(service::DB_FILE)).expect("contagens");
    assert_eq!(counts.loop_cycles, 4, "ciclos históricos não podem ser sobrescritos");

    let conn = Connection::open(dir.join(service::DB_FILE)).expect("abrir db");
    let (min_cycle, max_cycle, n): (i64, i64, i64) = conn
        .query_row(
            "SELECT MIN(cycle), MAX(cycle), COUNT(*) FROM loop_cycles
             WHERE run_id = (SELECT run_id FROM service_runs
                             ORDER BY started_at DESC, rowid DESC LIMIT 1)",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .expect("última run");
    assert_eq!(min_cycle, 3);
    assert_eq!(max_cycle, 4);
    assert_eq!(n, 2);
}

#[test]
fn shadow_cycles_persists_per_tick_and_respects_no_shadow_persist_flag() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir_on = tmp.path().join("shadow_on");
    service::run(&cfg(&dir_on, 3)).expect("run shadow on");
    let conn_on = Connection::open(dir_on.join(service::DB_FILE)).expect("open db on");
    let (n_on, non_null_q_eta, non_null_music): (i64, i64, i64) = conn_on
        .query_row(
            "SELECT COUNT(*), COUNT(spiking_q_eta), COUNT(music_resonance_score) FROM shadow_cycles",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .expect("query shadow_cycles");
    assert_eq!(n_on, 3);
    assert_eq!(non_null_q_eta, 3);
    assert_eq!(non_null_music, 3);

    let dir_off = tmp.path().join("shadow_off");
    let mut cfg_off = cfg(&dir_off, 2);
    cfg_off.shadow_persist = false;
    service::run(&cfg_off).expect("run shadow off");
    let conn_off = Connection::open(dir_off.join(service::DB_FILE)).expect("open db off");
    let n_off: i64 = conn_off
        .query_row("SELECT COUNT(*) FROM shadow_cycles", [], |row| row.get(0))
        .expect("query shadow_cycles off");
    assert_eq!(n_off, 0);
}
