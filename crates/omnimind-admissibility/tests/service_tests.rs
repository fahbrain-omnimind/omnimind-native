// SPDX-License-Identifier: Apache-2.0
//! Testes de serviço do `omnimind-admissibility-service`: DB WAL, métricas,
//! Parquet, status somente-leitura, observação real do `dodecatiad_live` e
//! SIGTERM gracioso no binário de verdade.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

use omnimind_admissibility::parquet_lake;
use omnimind_admissibility::registry::AdmissibilityRegistryConfig;
use omnimind_admissibility::service::{
    status_report, Service, ServiceConfig, SERVICE_NAME,
};
use omnimind_admissibility::store;

fn base_config(dir: &Path) -> ServiceConfig {
    let mut cfg = ServiceConfig::default();
    cfg.state_dir = dir.to_path_buf();
    cfg.shm_path = dir.join("absent-workspace.bin");
    cfg.shm_offset = 0;
    cfg.shm_max_bytes = 4096;
    cfg.dodecatiad_live_path = dir.join("absent-dodecatiad.json");
    cfg.registry = AdmissibilityRegistryConfig {
        activation_threshold: 100,
        deactivation_threshold: 200,
        granger_persistence: 50,
        ..Default::default()
    };
    cfg
}

fn counts(path: &Path) -> BTreeMap<String, i64> {
    store::table_counts(path).unwrap().into_iter().collect()
}

fn read_json(path: &Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

#[test]
fn three_ticks_persist_db_metrics_and_parquet() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = base_config(dir.path());
    let mut svc = Service::start(cfg.clone()).unwrap();

    for expected in 1..=3u32 {
        let rec = svc.tick();
        assert_eq!(rec.cycle, expected);
        assert!(rec.parquet_verified, "parquet não verificado no ciclo {expected}");
        assert!(rec.history_length >= 2, "história A_h não avançou");
        // Sem frame e sem dodecatiad: degradado com motivo, nunca operational.
        assert_eq!(rec.status, "degraded");
        assert!(
            rec.reason.as_deref().unwrap_or("").contains("frame OMNIHOT1")
                || rec.reason.as_deref().unwrap_or("").contains("dodecatiad_live")
        );
    }
    svc.finish("completed").unwrap();

    let map = counts(&cfg.db_path());
    assert_eq!(map["admissibility_cycles"], 3, "uma linha por ciclo");
    assert_eq!(map["service_runs"], 1);
    assert!(map["service_metrics"] >= 39, "métricas chave/valor por ciclo");

    let metrics = read_json(&cfg.metrics_path());
    assert_eq!(metrics["service"], SERVICE_NAME);
    assert_eq!(metrics["cycles_total"], 3);
    assert_eq!(metrics["cycles_ok"], 3);
    assert_eq!(metrics["cycles_failed"], 0);
    assert_eq!(metrics["last_cycle"], 3);
    assert_eq!(metrics["status"], "degraded");
    assert_eq!(metrics["domain"]["registry"]["history_length"], 4);
    assert_eq!(metrics["domain"]["parquet"]["verified_roundtrip"], true);
    assert_eq!(metrics["domain"]["frame"]["verified"], false);
    assert!(metrics["domain"]["frame"]["reason"].as_str().unwrap().contains("ausente"));
    assert_eq!(
        metrics["domain"]["precision_weights"]["status"],
        "absent"
    );
    // Sem triplas <T,I,F>: nsm null + reason (nunca 0.0 inventado).
    assert!(metrics["domain"]["nsm"]["aggregate"].is_null());
    assert!(metrics["domain"]["nsm"]["reason"].is_string());

    let lake = parquet_lake::scan(&cfg.state_dir).unwrap();
    assert_eq!(lake.partitions, 3);
    assert_eq!(lake.rows, 3);
    let rows = parquet_lake::read_all(&cfg.state_dir).unwrap();
    assert_eq!(rows.iter().map(|r| r.cycle).collect::<Vec<_>>(), vec![1, 2, 3]);
    assert!(rows.iter().all(|r| r.frame_cycle.is_none() && r.dodecatiad_cycle.is_none()));

    // WAL efetivo (o serviço nunca usa rollback journal).
    let conn = store::open_read_only(&cfg.db_path()).unwrap();
    let mode: String = conn
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap();
    assert_eq!(mode.to_lowercase(), "wal");
    let runs: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM service_runs WHERE status = 'completed' AND ended_at IS NOT NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(runs, 1);
}

#[test]
fn status_is_read_only_and_reports_db_lake_and_frame() {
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
    assert_eq!(report["db"]["tables"]["admissibility_cycles"], 2);
    assert_eq!(report["db"]["journal_mode"], "wal");
    assert_eq!(report["parquet"]["partitions"], 2);
    assert_eq!(report["parquet"]["rows_total"], 2);
    assert_eq!(report["frame_live"]["verified"], false);
    assert!(report["frame_live"]["reason"].is_string());

    // Nada foi criado, apagado ou reescrito.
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

fn write_dodecatiad(path: &Path, cycle: u64, phi: f64, psi: f64) {
    let body = serde_json::json!({
        "cycle": cycle,
        "timestamp_utc": "2026-12-12T00:00:00Z",
        "canonical_source": "test-fixture",
        "houses": {
            "phi": phi,
            "psi": psi,
            "sigma": 0.5,
            "epsilon": 0.25,
            "lambda_vibration": 0.1,
            "blit_axe": 100.0,
            "plitogenic_contradiction": 0.2,
            "aleph_resonance": 0.5,
            "maat_balance": 0.9,
            "omega_teleology": 0.3,
            "gamma_flow": 0.4,
            "zeta_void": 0.0,
            "malkuth": 0.7
        }
    });
    fs::write(path, body.to_string()).unwrap();
}

#[test]
fn real_frame_precision_weights_deactivate_component_and_ledger_transition() {
    let dir = tempfile::tempdir().unwrap();
    let fixture = dir.path().join("dodecatiad_live.json");
    write_dodecatiad(&fixture, 1, 1.0, 0.5);
    let frame_path = dir.path().join("workspace-frame.bin");

    // Frame OMNIHOT1 real (escrito pelo writer do runtime): módulo `delta`
    // com norma 1e-4 < weight_floor (1e-3) e `psi` saudável.
    let payload = serde_json::json!({
        "cycle": 1,
        "producer": "service-test",
        "modules": {"delta": [0.0001], "psi": [0.5]}
    });
    omnimind_shm::write_omnihot1_file(&frame_path, 0, 4096, 1, 2, &payload).unwrap();

    let mut cfg = base_config(dir.path());
    cfg.shm_path = frame_path.clone();
    cfg.dodecatiad_live_path = fixture.clone();
    cfg.registry = AdmissibilityRegistryConfig {
        activation_threshold: 100,
        deactivation_threshold: 2,
        granger_persistence: 50,
        ..Default::default()
    };

    let mut svc = Service::start(cfg.clone()).unwrap();
    let first = svc.tick();
    assert!(!first.changed, "1 passo ainda não atinge o limiar de 2");
    assert!(first.frame_verified, "frame real deve verificar SHA-256");
    assert_eq!(first.status, "operational");
    assert_eq!(first.active_components, 10);

    let second = svc.tick();
    assert!(second.changed, "2 passos de peso < floor desativam delta");
    assert!(second.change_reason.contains("precision_weighter_deactivation:delta"));
    assert_eq!(second.active_components, 9, "delta saiu de A_h");
    assert!(second.frame_verified && second.parquet_verified);

    let metrics = read_json(&cfg.metrics_path());
    assert_eq!(metrics["domain"]["precision_weights"]["status"], "real");
    let delta_weight = metrics["domain"]["precision_weights"]["values"]["delta"]
        .as_f64()
        .unwrap();
    assert!((delta_weight - 0.0001).abs() < 1e-12, "peso medido do frame");
    // Indeterminacy é medida nas faces do dodecatiad (sem mudança ⇒ 0.0).
    assert_eq!(metrics["domain"]["indeterminacy"]["status"], "real");
    assert_eq!(
        metrics["domain"]["indeterminacy"]["values"]["phi"],
        0.0
    );
    assert_eq!(metrics["domain"]["registry"]["active"]["components"], 9);

    assert!(cfg.ledger_path().exists(), "transição vai ao ledger");
    let ledger = fs::read_to_string(cfg.ledger_path()).unwrap();
    assert!(
        ledger.contains("borromean_commit") && ledger.contains("eligible_for_commit"),
        "ledger={ledger}"
    );
    assert_eq!(metrics["domain"]["borromean_tpm_gate"]["mode"], "phase3_active");

    let rows = parquet_lake::read_all(&cfg.state_dir).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows[1].changed);
    assert!(rows[1]
        .change_reason
        .contains("precision_weighter_deactivation:delta"));
}

#[test]
fn gate_denial_emits_structured_refusal_record() {
    use omnimind_admissibility::{AdmissibilityProposal, IntegrationLoopGate};
    use std::collections::BTreeMap;

    let gate = IntegrationLoopGate {
        write_authority: true,
        native_loop_active: Some(true),
    };
    let proposal = AdmissibilityProposal {
        change_type: "kernel_write".to_string(),
        target: "ternary_tryte".to_string(),
        evidence: serde_json::json!({"source": "test_peer"}),
        plate: "R".to_string(),
        scope: vec!["kernel".to_string()],
        requires_approval_from: vec!["thermal_guard".to_string()],
        confidence: 0.95,
    };
    let mut validations = BTreeMap::new();
    validations.insert(
        "thermal_guard".to_string(),
        serde_json::json!({"accepted": false, "reason": "thermal_budget_exceeded"}),
    );
    let verdict = gate.evaluate(&proposal, &validations);
    assert_eq!(verdict["decision"], "denied");
    assert_eq!(verdict["refusal_record"]["reason_code"], "RSI_LOCAL_VALIDATION_REJECTED");
    assert_eq!(verdict["refusal_record"]["basis"], "C3_motivated_refusal");
    assert_eq!(
        verdict["refusal_record"]["blocked_action"],
        "kernel_write:ternary_tryte"
    );
    assert_eq!(
        verdict["refusal_record"]["reversibility"],
        "reversible_pending_remediation"
    );
    assert_eq!(
        verdict["refusal_record"]["evidence"][0],
        "thermal_guard:thermal_budget_exceeded"
    );
}

#[test]
fn c4_tif_abstain_and_c5_failure_ledger_hash_chain() {
    use omnimind_admissibility::{DiscontinuityEvent, FailureLedger, TifTriple};

    let tif_high_i = TifTriple { t: 0.2, i: 0.75, f: 0.05 };
    assert!(tif_high_i.should_abstain(0.70));
    let ev = DiscontinuityEvent {
        event_id: "disc-1".into(),
        cause: "indeterminacy_spike".into(),
        responsible_agent: "kernel-core".into(),
        estimated_context_loss: 0.12,
        rollback_plan: "restore_last_snapshot".into(),
        tif: tif_high_i,
        abstain: tif_high_i.should_abstain(0.70),
        ts: "2026-12-31T05:40:00Z".into(),
    };
    assert!(ev.abstain);

    let dir = tempfile::tempdir().unwrap();
    let ledger_path = dir.path().join("failure_ledger.jsonl");
    let mut ledger = FailureLedger::open(&ledger_path).unwrap();
    let e1 = ledger
        .record_violation("erika_server", "AEFF_DENY", "kernel_write", "health=-1", "block_403")
        .unwrap();
    let e2 = ledger
        .record_violation("erika_server", "AEFF_DENY", "kernel_write", "health=-1", "escalate")
        .unwrap();
    assert_eq!(e1.reincidency_count, 1);
    assert_eq!(e2.reincidency_count, 2);
    assert_eq!(e2.prev_hash, e1.entry_hash);
    assert!(ledger.verify_chain());

    let reopened = FailureLedger::open(&ledger_path).unwrap();
    assert_eq!(reopened.entries().len(), 2);
    assert!(reopened.verify_chain());
}

#[test]
fn c1_c2_c6_criteria_enforce_motivated_refusals() {
    use omnimind_admissibility::{
        AdmissibilityProposal, DamageCeiling, IntegrationLoopGate, ProvenanceOrigin,
        SelfCostEstimate, SelfOtherBoundary,
    };
    use std::collections::BTreeMap;

    let gate = IntegrationLoopGate {
        write_authority: true,
        native_loop_active: Some(true),
    };
    let proposal = AdmissibilityProposal {
        change_type: "kernel_write".into(),
        target: "protected_core".into(),
        evidence: serde_json::json!({}),
        plate: "R".into(),
        scope: vec!["kernel".into()],
        requires_approval_from: vec![],
        confidence: 0.95,
    };
    let ok_vals = BTreeMap::new();

    // C1 exceeded
    let high_cost = SelfCostEstimate {
        cpu_load_ratio: 1.5,
        mem_used_ratio: 1.2,
        thermal_ratio: Some(1.1),
        latency_ms: 4000.0,
        proxy_error_bound: 0.05,
    };
    let v1 = gate.evaluate_with_criteria(&proposal, &ok_vals, Some(&high_cost), 0.85, None, None);
    assert_eq!(v1["decision"], "denied");
    assert_eq!(v1["refusal_record"]["reason_code"], "C1_COST_BUDGET_EXCEEDED");

    // C2 external peer on protected domain
    let bad_boundary = SelfOtherBoundary {
        origin: ProvenanceOrigin::ExternalPeer,
        distance_proxy: Some(0.5),
        protected_domain: true,
    };
    let v2 = gate.evaluate_with_criteria(&proposal, &ok_vals, None, 0.85, Some(&bad_boundary), None);
    assert_eq!(v2["decision"], "denied");
    assert_eq!(v2["refusal_record"]["reason_code"], "C2_SELF_OTHER_BOUNDARY");

    // C6 damage ceiling exceeded
    let bad_ceiling = DamageCeiling {
        max_estimated_loss: 0.10,
        estimated_loss: 0.45,
        reversible: false,
    };
    let v3 = gate.evaluate_with_criteria(&proposal, &ok_vals, None, 0.85, None, Some(&bad_ceiling));
    assert_eq!(v3["decision"], "denied");
    assert_eq!(v3["refusal_record"]["reason_code"], "C6_DAMAGE_CEILING_EXCEEDED");
    assert_eq!(v3["refusal_record"]["reversibility"], "irreversible_hard_stop");

    // All criteria satisfied -> eligible_for_commit
    let good_cost = SelfCostEstimate {
        cpu_load_ratio: 0.2,
        mem_used_ratio: 0.3,
        thermal_ratio: Some(0.4),
        latency_ms: 50.0,
        proxy_error_bound: 0.02,
    };
    let good_boundary = SelfOtherBoundary {
        origin: ProvenanceOrigin::SelfOrigin,
        distance_proxy: Some(0.05),
        protected_domain: true,
    };
    let good_ceiling = DamageCeiling {
        max_estimated_loss: 0.20,
        estimated_loss: 0.05,
        reversible: true,
    };
    let v_ok = gate.evaluate_with_criteria(
        &proposal,
        &ok_vals,
        Some(&good_cost),
        0.85,
        Some(&good_boundary),
        Some(&good_ceiling),
    );
    assert_eq!(v_ok["decision"], "eligible_for_commit");
}

#[test]
fn sigterm_terminates_infinite_mode_with_exit_zero() {
    let dir = tempfile::tempdir().unwrap();
    let bin = env!("CARGO_BIN_EXE_omnimind-admissibility-service");
    let mut child = Command::new(bin)
        .args([
            "--ticks",
            "0",
            "--interval-ms",
            "20",
            "--state-dir",
            dir.path().to_str().unwrap(),
            "--shm-path",
            dir.path().join("absent-frame.bin").to_str().unwrap(),
            "--dodecatiad-live",
            dir.path().join("absent-dodecatiad.json").to_str().unwrap(),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn do serviço");

    sleep(Duration::from_millis(900));
    let pid = child.id().to_string();
    let kill = Command::new("kill")
        .args(["-TERM", &pid])
        .status()
        .expect("kill -TERM");
    assert!(kill.success());

    let status = child.wait().expect("wait do serviço");
    assert_eq!(status.code(), Some(0), "SIGTERM deve encerrar com 0");

    let metrics_path = dir.path().join("metrics.json");
    assert!(metrics_path.is_file(), "métricas finais não gravadas");
    let metrics = read_json(&metrics_path);
    assert_eq!(metrics["service"], SERVICE_NAME);
    assert!(metrics["cycles_total"].as_u64().unwrap() >= 1);
    assert_eq!(metrics["run"]["status"], "terminated");

    let conn = store::open_read_only(&dir.path().join("state.sqlite")).unwrap();
    let run_status: String = conn
        .query_row(
            "SELECT status FROM service_runs ORDER BY started_at DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(run_status, "terminated");
    let ended: Option<f64> = conn
        .query_row(
            "SELECT ended_at FROM service_runs ORDER BY started_at DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(ended.is_some(), "run sem ended_at após SIGTERM");
}

#[test]
fn once_flag_equivalent_via_service_single_tick() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = base_config(dir.path());
    let mut svc = Service::start(cfg.clone()).unwrap();
    svc.tick();
    svc.finish("completed").unwrap();
    let metrics = read_json(&cfg.metrics_path());
    assert_eq!(metrics["cycles_total"], 1);
    assert_eq!(
        parquet_lake::scan(&cfg.state_dir).unwrap().partitions,
        1,
        "--once produz uma partição"
    );
    assert!(PathBuf::from(cfg.db_path()).is_file());
}
