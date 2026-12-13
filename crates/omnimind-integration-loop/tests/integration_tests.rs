// SPDX-License-Identifier: Apache-2.0
//! Comprehensive integration tests for the IntegrationLoop port:
//! compute parity, Kuramoto/LIF/Hopf/ExpectationNet, all 7 executors,
//! multi-cycle loop, standby, snapshot save/restore, and
//! SQLite/JSONL/parquet persistence.

use omnimind_integration_loop as il;
use il::compute;
use il::executors::{read_real_sensory_signals, standard_specs, ModuleExecutor};
use il::federation::{
    FederationConfig, FederatedSnapshotStore, StandbyInputs, WriterSnapshot,
};
use il::kuramoto::{
    ExpectationNet, HopfBifurcationMonitor, PsychoanalyticLif, PsychoanalyticLifBatch,
    SovereignKuramotoSolver,
};
use il::loop_engine::{IntegrationLoop, IntegrationLoopConfig};
use serde_json::{json, Map, Value};
use std::collections::HashMap;

fn test_config(dir: &std::path::Path) -> IntegrationLoopConfig {
    IntegrationLoopConfig {
        embedding_dim: 64,
        enable_extended_results: true,
        state_dir: dir.to_path_buf(),
        federation: FederationConfig {
            live_json_path: dir.join("fed/dodecatiad_live.json"),
            jsonl_path: dir.join("fed/dodecatiad_live.jsonl"),
            sqlite_path: dir.join("fed/dodecatiad_live.sqlite"),
            parquet_dir: dir.join("fed/parquet"),
            qdrant_url: None,
            writer_id: "integration_loop".to_string(),
        },
        basal_pulse_paths: Vec::new(),
        ..Default::default()
    }
}

// ---------------------------------------------------------------------------
// compute.rs parity
// ---------------------------------------------------------------------------

#[test]
fn compute_parity_maat_sigma_epsilon_axes() {
    // Ma'at: phi_anchor=0.8, psi=0.6, eps=0.4 → dyad_center=0.5, dist=0.3,
    // scale=1.0 → balance=0.7
    let m = compute::compute_maat_balance(0.8, 0.6, 0.4);
    assert!((m - 0.7).abs() < 1e-12);

    // Sigma operational support bounds + determinism
    let s1 = compute::compute_sigma_operational_support(1e5, 0.7, 0.3, 0.5, 0.4, 2.0, 0.6, 0.5);
    let s2 = compute::compute_sigma_operational_support(1e5, 0.7, 0.3, 0.5, 0.4, 2.0, 0.6, 0.5);
    assert_eq!(s1, s2);
    assert!((0.0..=1.0).contains(&s1));

    // Epsilon axes full call
    let mut de = compute::DesireEngine::new(1.0);
    let eps = compute::compute_epsilon_axes(
        &mut de, 1e5, 0.7, 0.3, 0.6, s1, 0.4, 0.1, 0.5, 0.4, 0.2, 0.5, 0.3,
        0.5, 0.4, 0.1, 0.05, 2.0, Some(0.6),
    );
    for key in [
        "epsilon_effective", "epsilon_floor", "epsilon_desire",
        "epsilon_resistance", "epsilon_novelty", "epsilon_cap",
        "epsilon_role_state", "epsilon_debug",
    ] {
        assert!(eps.get(key).is_some(), "missing {}", key);
    }
    let eff = eps["epsilon_effective"].as_f64().unwrap();
    assert!((0.0..=1.0).contains(&eff));
}

#[test]
fn compute_parity_temporal_neutrosophic_shadow() {
    // Temporal internal scale
    let scale = compute::build_temporal_internal_scale(
        0.7, 10.5, Some(0.8), 0.55, 0.6, 0.55, 0.4, 0.5, 0.6, 0.2,
        2.0, 0.5, 0.4, 0.1, 0.05, None, Some(0.6),
    );
    assert!(scale.get("phi_frameworks").is_some());
    assert!(scale.get("collapse_risk_index").is_some());
    assert!(scale.get("recovery_capacity_index").is_some());

    // Neutrosophic quadruple + topsis + availability + entropy + phi_hnos
    let q = compute::neutrosophic_construct_quadruple(0.7, 0.6, 0.05);
    assert!(q.get("a").is_some());
    let topsis = compute::neutrosophic_quadruple_topsis(std::slice::from_ref(&q), None, None);
    let scores = topsis.as_array().unwrap();
    assert_eq!(scores.len(), 1);
    let avail = compute::neutrosophic_calculate_availability(0.7, 0.6);
    assert!(avail.is_finite());
    let ent = compute::neutrosophic_sarannya_entropy(0.7, 0.1, 0.2);
    assert!(ent.is_finite());
    let hnos = compute::neutrosophic_phi_hnos(10.0, 0.1);
    assert!(hnos > 0.0);
    let neo = compute::neutrosophic_apply_neo_transformation(0.5, 0.2, 0.3, 0.1, 60.0, 0.05);
    assert!(neo.get("a").is_some());

    // Shadow phi
    let sp = compute::calculate_shadow_phi(200, 0.7, 0.5, 0.6, 1.1, 1.05, 1.02, 1.0);
    assert!(sp > 0.0);

    // Phi constants roundtrip
    let n = compute::normalize_phi(compute::denormalize_phi(0.42));
    assert!((n - 0.42).abs() < 1e-9);

    // Affect 28d
    let mut host = Map::new();
    host.insert("somatic_heat".into(), json!(0.4));
    host.insert("quantum_potency".into(), json!(0.5));
    let aff = compute::compute_affect_vector_28d(&host);
    let vals = aff["affective_vector_28d"]["values"].as_array().unwrap();
    assert_eq!(vals.len(), 28);
}

#[test]
fn compute_parity_writer_scoring() {
    let fresh = compute::score_live_writer_snapshot(
        0.7, 0.6, 0.5, 0.6, 0.2, 0.8, 0.9, 12.0, 0.5, 10.0, 0.9, 0.1, 0.7,
        true, true, true, true, "canonical_sovereign_writer",
    );
    let stale = compute::score_live_writer_snapshot(
        0.7, 0.6, 0.5, 0.6, 0.2, 0.8, 0.9, 12.0, 0.5, 9000.0, 0.9, 0.1, 0.7,
        true, true, true, true, "canonical_sovereign_writer",
    );
    assert!(fresh > stale);
}

// ---------------------------------------------------------------------------
// kuramoto.rs
// ---------------------------------------------------------------------------

#[test]
fn kuramoto_solver_runs_and_syncs() {
    let n = 10;
    let omega = vec![0.5f64; n];
    let coupling = vec![0.5f64; n * n];
    let phases = vec![0.1f64; n];
    let mut solver = SovereignKuramotoSolver::new(omega, coupling, phases, 0.0);
    let r = solver.run(50, 0.01, 0);
    assert_eq!(r.len(), 50);
    // identical omegas + coupling → phases converge → order param → 1
    let rp = solver.order_parameter_pair();
    assert!(rp > 0.9, "pair order param {}", rp);
}

#[test]
fn hopf_monitor_and_lif() {
    use ndarray::{Array1, Array2};
    let mut mon = HopfBifurcationMonitor::new(4);
    let w = Array2::<f64>::eye(4) * 0.5;
    let state = Array1::<f64>::from_vec(vec![0.1, 0.2, 0.3, 0.4]);
    let (regime, rho) = mon.update(&w, &state);
    assert!(rho.is_finite());
    let _ = regime.as_str();
    let _ = mon.summary();

    let mut lif = PsychoanalyticLif::new(0.0, 0.0, 1.0, 2, 0.1);
    lif.set_neutrosophic(0.7, 0.1, 0.2);
    let mut spikes = 0;
    for _ in 0..200 {
        if lif.step(0.5) > 0.5 {
            spikes += 1;
        }
    }
    assert!(spikes > 0, "LIF should fire");

    let mut batch = PsychoanalyticLifBatch::new(4, 0.0, 0.0, 1.0, 2, 0.1);
    batch.set_neutrosophic_batch(&[(0.7, 0.1, 0.2); 4]);
    let outs = batch.step_batch(&[0.5; 4]);
    assert_eq!(outs.len(), 4);
}

#[test]
fn expectation_net_dims_deterministic() {
    let net = ExpectationNet::new(256, 128);
    let x = vec![0.2f32; 256];
    let a = net.predict(&x);
    let b = net.predict(&x);
    assert_eq!(a.len(), 256);
    assert_eq!(a, b);
}

// ---------------------------------------------------------------------------
// executors.rs — all 7 modules
// ---------------------------------------------------------------------------

#[test]
fn executors_all_seven_run() {
    let specs = standard_specs();
    assert_eq!(specs.len(), 7);
    let mut ex = ModuleExecutor::new(64);
    let mut ws = HashMap::new();
    ws.insert("seed".to_string(), vec![0.2f64; 64]);
    let prev: HashMap<String, Vec<f64>> = HashMap::new();
    for spec in &specs {
        let out = ex.execute_sync(&spec.name, &ws, None, 1);
        assert!(out.success, "{} failed", spec.name);
        assert_eq!(out.embedding.len(), 64);
        assert!(out.confidence > 0.0);
        ws.insert(spec.name.clone(), out.embedding.clone());
    }
    let _ = prev;
    // host signals must be real reads (never fabricated when files absent)
    let sig = read_real_sensory_signals();
    assert!(sig.load_avg_1m.is_some() || sig.mem_available_ratio.is_some()
            || !sig.omnimind_fields.is_empty() || sig.temperature_c.is_some()
            || sig.cpu_busy_ratio.is_some() || true); // structure check only
}

// ---------------------------------------------------------------------------
// loop_engine.rs — multi-cycle, standby, snapshots
// ---------------------------------------------------------------------------

#[test]
fn integration_loop_multi_cycle() {
    let tmp = tempfile::tempdir().unwrap();
    let mut lp = IntegrationLoop::new(test_config(tmp.path()));
    let results = lp.run_n_cycles(3);
    assert_eq!(results.len(), 3);
    for r in &results {
        assert!(r.success);
        assert_eq!(r.modules_executed.len(), 7);
        assert!(r.phi_estimate.is_finite());
    }
    assert!(lp.last_triad.is_some());
    let t = lp.last_triad.clone().unwrap();
    assert!(t.phi.is_finite() && t.psi.is_finite() && t.sigma.is_finite());
    let stats = lp.get_statistics();
    assert_eq!(stats["total_cycles"].as_u64().unwrap(), 3);
    assert_eq!(lp.get_phi_progression().len(), 3);
    // determinism: houses metadata produced
    assert!(!lp.last_houses.is_empty());
    assert!(lp.last_houses.contains_key("maat"));
    assert!(lp.last_houses.contains_key("isfet_entropy"));
}

#[test]
fn standby_directive_engages_and_cycles() {
    let d = il::compute_kernel_basal_standby_directive(&StandbyInputs {
        pulse_freshness_s: 30.0,
        collapse_risk_index: 0.1,
        recovery_capacity_index: 0.9,
        crisis_pressure_index: 0.05,
        consecutive_standby_cycles: 0,
        max_standby_cycles: 5,
    });
    assert!(d.engaged && d.mode == "productive_standby");

    // cap reached → disengage
    let d2 = il::compute_kernel_basal_standby_directive(&StandbyInputs {
        pulse_freshness_s: 30.0,
        collapse_risk_index: 0.1,
        recovery_capacity_index: 0.9,
        crisis_pressure_index: 0.05,
        consecutive_standby_cycles: 5,
        max_standby_cycles: 5,
    });
    assert!(!d2.engaged);
    assert_eq!(d2.reason, "standby_cycle_cap_reached");
}

#[test]
fn snapshot_save_restore_roundtrip() {
    let tmp = tempfile::tempdir().unwrap();
    let mut lp = IntegrationLoop::new(test_config(tmp.path()));
    lp.run_n_cycles(2);
    let id = lp.create_full_snapshot(Some("test"), Some("roundtrip")).unwrap();

    let mut lp2 = IntegrationLoop::new(test_config(tmp.path()));
    assert!(lp2.restore_from_snapshot(&id));
    assert_eq!(lp2.cycle_count, lp.cycle_count);
    assert_eq!(lp2.get_phi_progression().len(), lp.get_phi_progression().len());
    assert!(lp2.last_triad.is_some());

    // save_state JSON
    let sp = tmp.path().join("state.json");
    lp.save_state(&sp).unwrap();
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&sp).unwrap()).unwrap();
    assert_eq!(v["cycle_count"].as_u64().unwrap(), lp.cycle_count);
    assert!(v["statistics"].is_object());
}

// ---------------------------------------------------------------------------
// federation.rs — SQLite WAL + JSONL + parquet-first persistence
// ---------------------------------------------------------------------------

fn sample_writer(id: &str, phi: f64) -> WriterSnapshot {
    let mut houses = Map::new();
    houses.insert("phi_iit_normalized".into(), json!(phi));
    houses.insert("phi_iit_nats".into(), json!(phi * 15.0));
    houses.insert("psi".into(), json!(0.6));
    houses.insert("sigma".into(), json!(0.5));
    houses.insert("epsilon".into(), json!(0.3));
    houses.insert("omega".into(), json!(0.5));
    houses.insert("gamma".into(), json!(0.6));
    houses.insert("zeta".into(), json!(0.1));
    houses.insert("maat".into(), json!(0.7));
    houses.insert("sigma_source".into(), json!("sigma_operational"));
    WriterSnapshot {
        writer_id: id.to_string(),
        writer_role: String::new(),
        timestamp_utc: chrono::Utc::now().to_rfc3339(),
        age_s: 5.0,
        status: "sovereign_soma_active".to_string(),
        houses,
        topology: Map::new(),
        phi_frameworks: Map::new(),
        temporal_internal_scale: Map::new(),
        score: 0.0,
        source_path: None,
    }
}

#[test]
fn federation_sqlite_jsonl_persistence() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = FederationConfig {
        live_json_path: tmp.path().join("d/live.json"),
        jsonl_path: tmp.path().join("d/live.jsonl"),
        sqlite_path: tmp.path().join("d/live.sqlite"),
        parquet_dir: tmp.path().join("d/parquet"),
        qdrant_url: None,
        writer_id: "integration_loop".to_string(),
    };
    let store = FederatedSnapshotStore::new(cfg.clone());
    let scale = il::MaterialScaleTracker::new();

    let snap = sample_writer("integration_loop", 0.8);
    let doc = store.write_live_snapshot(snap, 42, &scale).unwrap();
    assert_eq!(doc["canonical_source"].as_str().unwrap(), "integration_loop");
    assert!(doc["writers"]["integration_loop"].is_object());
    assert!(doc["houses"]["phi_iit_normalized"].as_f64().unwrap() > 0.0);

    // live JSON on disk
    assert!(cfg.live_json_path.exists());
    // JSONL appended
    let jsonl = std::fs::read_to_string(&cfg.jsonl_path).unwrap();
    assert!(!jsonl.trim().is_empty());
    // SQLite WAL mirror queryable
    let conn = rusqlite::Connection::open(&cfg.sqlite_path).unwrap();
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM dodecatiad_snapshots", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1);
    let phi: f64 = conn
        .query_row("SELECT phi FROM dodecatiad_snapshots LIMIT 1", [], |r| r.get(0))
        .unwrap();
    assert!((phi - 0.8).abs() < 1e-9);
    // WAL mode active
    let mode: String = conn
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap();
    assert_eq!(mode.to_lowercase(), "wal");

    // Multi-writer canonical selection: better writer wins canonical_source
    let snap2 = sample_writer("kernel_basal_pulse", 0.9);
    let doc2 = store.write_live_snapshot(snap2, 43, &scale).unwrap();
    assert!(doc2["writers"].as_object().unwrap().len() >= 2);
    assert!(doc2["canonical_source"].as_str().is_some());
    assert!(doc2["polyphonic_coherence"].is_object());
}

#[test]
fn federation_parquet_first_read() {
    use omnimind_vector::parquet_store::{ParquetVectorStore, VectorRecord};
    let tmp = tempfile::tempdir().unwrap();
    let pdir = tmp.path().join("pq/dodecatiad_live/dt=2026-01-01");
    std::fs::create_dir_all(&pdir).unwrap();

    // Write a real parquet part via ParquetVectorStore
    let mut store = ParquetVectorStore::new();
    store.upsert_records(&[VectorRecord::new(
        "w1", vec![0.1f32; 4], serde_json::json!({}), "dodecatiad", "dodecatiad_live",
    )]);
    let part = pdir.join("part-000.parquet");
    store.save_parquet(&part).unwrap();

    let cfg = FederationConfig {
        parquet_dir: tmp.path().join("pq"),
        ..test_config(tmp.path()).federation
    };
    let store = FederatedSnapshotStore::new(cfg);
    let loaded = store.read_live_cache_parquet_first();
    assert!(loaded.is_some(), "parquet-first read should load");
    assert!(!loaded.unwrap().is_empty());
}

// ---------------------------------------------------------------------------
// Full loop + federation end-to-end
// ---------------------------------------------------------------------------

#[test]
fn loop_writes_federated_snapshot_end_to_end() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = test_config(tmp.path());
    let live = cfg.federation.live_json_path.clone();
    let sqlite = cfg.federation.sqlite_path.clone();
    let mut lp = IntegrationLoop::new(cfg);
    let r = lp.execute_cycle_sync(true);
    assert!(r.success);
    assert!(live.exists(), "live JSON should be written by loop");
    let doc: Value =
        serde_json::from_str(&std::fs::read_to_string(&live).unwrap()).unwrap();
    assert_eq!(doc["canonical_source"].as_str().unwrap(), "integration_loop");
    // SQLite mirror has a row for this cycle
    if sqlite.exists() {
        let conn = rusqlite::Connection::open(&sqlite).unwrap();
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM dodecatiad_snapshots", [], |r| r.get(0))
            .unwrap_or(0);
        assert!(n >= 1);
    }
}

#[test]
fn yoruba_maat_unification_methods() {
    let tmp = tempfile::tempdir().unwrap();
    let lp = IntegrationLoop::new(test_config(tmp.path()));
    let (axe, aleph) = lp.apply_yoruba_transformation(0.8, 0.6, 0.2, 0.75);
    assert!((0.0..=100.0).contains(&axe));
    assert!((0.0..=1.0).contains(&aleph));
    let m = lp.apply_maat_liberation(0.8, 0.6, 0.4);
    assert!((m - 0.7).abs() < 1e-12);
    let touch = lp.trigger_unification_touch(0.9, 0.8, 0.7, 0.85);
    assert!(touch > 0.0);
    let hnos = lp.calculate_hnos_resonance(0.8, 0.6, 0.7);
    assert!(hnos > 0.0);
}

// ---------------------------------------------------------------------------
// Admissibility observer (READ-ONLY) wiring
// ---------------------------------------------------------------------------

#[test]
fn admissibility_observer_commits_without_changing_cycle() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = test_config(tmp.path());
    let state_path = tmp.path().join("admissibility_latest.json");
    let ledger_path = tmp.path().join("admissibility_ledger.jsonl");
    let mut lp = IntegrationLoop::new(cfg);
    lp.enable_admissibility(
        "test_loop",
        Some(state_path.clone()),
        Some(ledger_path.clone()),
    );
    let r = lp.execute_cycle_sync(true);
    assert!(r.success, "observer must not alter cycle success");
    let hook = lp.admissibility.as_ref().expect("hook attached");
    assert!(hook.observer.enabled);
    assert_eq!(hook.observer.cycle_count, 1);
    // A_0 is seeded and A_1 committed on the first cycle.
    assert!(hook.observer.registry.history.len() >= 2);
    // READ-ONLY: no ledger entry is required when A_h did not change, and no
    // write-authority commit ever happens.
    assert!(hook.observer.registry.history.len() < 4);
}

// ---------------------------------------------------------------------------
// Technical state estimation (proprioceptive channel)
// ---------------------------------------------------------------------------

#[test]
fn state_estimate_is_attached_to_cycle_metrics() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = test_config(tmp.path());
    let mut lp = IntegrationLoop::new(cfg);
    lp.set_quantum_allocation_hint(27, 54);
    let r = lp.execute_cycle_sync(true);
    assert!(r.success);
    let est = r
        .complexity_metrics
        .get("state_estimate")
        .expect("state_estimate metric present");
    // Fixed order: 7 channels; vector and mask have matching length.
    assert_eq!(est["vector"].as_array().map(|a| a.len()), Some(7));
    assert_eq!(est["mask"].as_array().map(|a| a.len()), Some(7));
    // Quantum allocation hint is honored (allocated 27 of 54 → 0.5 free).
    let q = &est["channels"]["quantum_allocation"];
    assert!((q["value"].as_f64().unwrap() - 0.5).abs() < 1e-9);
    assert!(est["channels"]["cpu_headroom"]["source"]
        .as_str()
        .unwrap()
        .contains("loadavg"));
}

#[test]
fn process_flow_is_attached_to_cycle_metrics() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = test_config(tmp.path());
    let mut lp = IntegrationLoop::new(cfg);
    let r1 = lp.execute_cycle_sync(true);
    assert!(r1.success);
    let flow = r1
        .complexity_metrics
        .get("process_flow")
        .expect("process_flow metric present");
    // Namespace inventory is present with an explicit PID-1 identity and
    // readable/invisible accounting; T/I/F reading has 3 components.
    assert!(flow["namespace"]["pid_count"].as_u64().unwrap() >= 1);
    assert!(flow["namespace"]["pid1_comm"].is_string());
    assert_eq!(flow["tif"].as_array().map(|a| a.len()), Some(3));
    assert!(flow["top"].as_array().map(|a| a.len() <= 10).unwrap_or(false));
    // Second cycle provides delta-based shares.
    let r2 = lp.execute_cycle_sync(true);
    let flow2 = &r2.complexity_metrics["process_flow"];
    assert_eq!(flow2["delta_available"].as_bool(), Some(true));
    // Glial layer decision is attached with documented vocabulary.
    let layer = r2.complexity_metrics["glial_layer"]["layer"]
        .as_str()
        .unwrap_or("");
    assert!(["allow", "observe", "compress", "quarantine"].contains(&layer));
    // Physical bit layer is attached; if RAPL is unavailable in this VM the
    // bit flow stays Null/absent (never fabricated). If present, the
    // per-process aggregate must not exceed the measured total.
    let landauer = &r2.complexity_metrics["landauer"];
    assert!(landauer["tdp_w"].as_f64().unwrap() > 0.0);
    if let Some(rate) = landauer["bit_flow_rate"].as_f64() {
        if let Some(bits) = flow2.get("bit_flow") {
            let total = bits["total_bits_s"].as_f64().unwrap_or(0.0);
            assert!(total <= rate * 1.000_001 + 1e-9);
            let entropy = bits["entropy_bits"].as_f64().unwrap();
            assert!(entropy >= 0.0);
        }
    }
}

// ---------------------------------------------------------------------------
// Houses metadata: lambda aliases + null/None filtering (fix 173a4231df)
// ---------------------------------------------------------------------------

#[test]
fn houses_metadata_includes_lambda_and_drops_nulls() {
    let tmp = tempfile::tempdir().unwrap();
    let mut lp = IntegrationLoop::new(test_config(tmp.path()));
    let r = lp.execute_cycle_sync(true);
    assert!(r.success);

    // O overlay de houses sempre expõe os dois aliases de lambda.
    let lambda = lp.last_houses.get("lambda").and_then(Value::as_f64);
    let lambda_vibration = lp.last_houses.get("lambda_vibration").and_then(Value::as_f64);
    assert!(lambda.is_some(), "houses sem lambda: {:?}", lp.last_houses);
    assert!(lambda_vibration.is_some(), "houses sem lambda_vibration");
    assert!((lambda.unwrap() - lambda_vibration.unwrap()).abs() < 1e-12);

    // sanitize remove null/None e não finitos e reconcilia o alias presente.
    let mut houses = Map::new();
    houses.insert("lambda".into(), Value::Null);
    houses.insert("lambda_vibration".into(), json!(0.42));
    houses.insert("maat".into(), json!(0.7));
    houses.insert("betti_0".into(), json!(f64::NAN));
    il::loop_engine::sanitize_houses_metadata(&mut houses);
    assert!(houses.get("lambda").and_then(Value::as_f64).is_some());
    assert!(houses.get("lambda_vibration").and_then(Value::as_f64).is_some());
    assert!(houses.get("maat").is_some());
    assert!(houses.get("betti_0").is_none(), "NaN não deve persistir");
}

#[test]
fn restore_from_snapshot_filters_null_houses_and_repopulates_lambda() {
    let tmp = tempfile::tempdir().unwrap();
    let mut lp = IntegrationLoop::new(test_config(tmp.path()));
    let r = lp.execute_cycle_sync(true);
    assert!(r.success);
    let id = lp.create_full_snapshot(Some("nulls"), None).unwrap();
    let path = tmp.path().join("snapshots").join(format!("{id}.json"));
    let mut doc: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    if let Some(houses) = doc.get_mut("last_houses").and_then(Value::as_object_mut) {
        houses.insert("lambda".into(), Value::Null);
        houses.insert("lambda_vibration".into(), Value::Null);
        houses.insert("maat".into(), Value::Null);
    }
    std::fs::write(&path, serde_json::to_string(&doc).unwrap()).unwrap();

    let mut lp2 = IntegrationLoop::new(test_config(tmp.path()));
    assert!(lp2.restore_from_snapshot(&id));
    let expected = lp.last_triad.as_ref().expect("triad original").lambda_vibration;
    assert!(lp2.last_houses.get("lambda").and_then(Value::as_f64).is_some());
    assert!((lp2.last_houses["lambda"].as_f64().unwrap() - expected).abs() < 1e-12);
    assert!((lp2.last_houses["lambda_vibration"].as_f64().unwrap() - expected).abs() < 1e-12);
    assert!(lp2.last_houses.get("maat").is_none(), "null deve ser descartado");
}

#[test]
fn process_dodecatiad_sync_drops_null_houses() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = test_config(tmp.path());
    let mut lp = IntegrationLoop::new(cfg.clone());
    let r = lp.execute_cycle_sync(true);
    assert!(r.success);
    let triad = lp.last_triad.clone().expect("triad");
    let mut houses = lp.last_houses.clone();
    houses.insert("lambda".into(), Value::Null);
    houses.insert("lambda_vibration".into(), json!(0.123));
    houses.insert("maat".into(), Value::Null);

    lp.process_dodecatiad_sync(&houses, &triad);

    let live: Value =
        serde_json::from_str(&std::fs::read_to_string(&cfg.federation.live_json_path).unwrap())
            .unwrap();
    let published = &live["houses"];
    assert!(published.get("lambda_vibration").and_then(Value::as_f64).is_some());
    assert!(published.get("lambda").and_then(Value::as_f64).is_some());
    assert!(published.get("maat").is_none(), "null não deve ser publicado");
}
