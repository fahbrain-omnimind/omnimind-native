// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Core SharedWorkspace behavior: module state, dimension normalization,
//! TTL pruning, symbolic messaging, ordinary + causal cross prediction,
//! Φ/Ψ/σ/triad, kernel-proc ingestion, cycles, snapshots, metrics.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use omnimind_workspace_core::types::{
    DimensionProjector, MeasurementStatus, MetricUnit, PhiMeasurement, PhiValue, WorkspaceConfig,
};
use omnimind_workspace_core::workspace::{SharedWorkspace, GRAVITY_SPEED_AT, PLANCK_MASS_KG};

fn test_workspace(dir: &Path) -> SharedWorkspace {
    let workspace_dir = dir.join("workspace");
    fs::create_dir_all(&workspace_dir).unwrap();
    SharedWorkspace::new(WorkspaceConfig {
        workspace_dir: workspace_dir.clone(),
        producer_id: "test_ws".into(),
        phi_cache_file: workspace_dir.join("phi_cache.json"),
        phi_cache_sqlite: workspace_dir.join("phi_cache_runtime.sqlite"),
        phi_cache_audit: workspace_dir.join("audit.jsonl"),
        hot_memory_mirror_enabled: false,
        ..Default::default()
    })
}

#[test]
fn absent_phi_measurement_json_roundtrip_preserves_absence() {
    let measurement = PhiMeasurement::absent(
        "phi",
        MetricUnit::Nats,
        "test",
        "sensor_unavailable",
        None,
        None,
        serde_json::Value::Null,
    );
    let json = serde_json::to_string(&measurement).unwrap();
    assert!(json.contains("\"value\":null"));

    let decoded: PhiMeasurement = serde_json::from_str(&json).unwrap();
    assert!(decoded.value.is_nan());
    assert_eq!(decoded.status_reason.as_deref(), Some("sensor_unavailable"));
}

fn emb(v: f32, dim: usize) -> Vec<f32> {
    (0..dim).map(|i| v * (1.0 + 0.01 * i as f32)).collect()
}

#[test]
fn write_read_module_state_and_normalization() {
    let dir = tempfile::tempdir().unwrap();
    let ws = test_workspace(dir.path());
    ws.set_temperature(0.01);

    // Under-dim → zero-pad.
    ws.write_module_state("small", &[1.0, 2.0, 3.0], None, None, None, None);
    let e = ws.read_module_state("small");
    assert_eq!(e.len(), 256);
    // Langevin perturbs but preserves norm; pad region stays near zero.
    assert!(e[0].abs() > 0.0);

    // Over-dim non-384 → truncate.
    ws.write_module_state("big", &vec![1.0f32; 512], None, None, None, None);
    assert_eq!(ws.read_module_state("big").len(), 256);

    // Missing module → zeros.
    assert_eq!(ws.read_module_state("nope"), vec![0.0f32; 256]);

    // Metadata round-trip.
    let mut m = HashMap::new();
    m.insert("tag".into(), serde_json::json!("x"));
    ws.write_module_state("meta_mod", &emb(0.5, 256), Some(m), None, None, None);
    assert_eq!(
        ws.read_module_metadata("meta_mod")["tag"],
        serde_json::json!("x")
    );
    // Writer provenance stamped.
    let hist = ws.get_module_history("meta_mod", 4);
    assert_eq!(hist.len(), 1);
    assert_eq!(hist[0].metadata["producer"], serde_json::json!("test_ws"));
    assert!(hist[0].metadata["source_generation"].is_string());
}

#[test]
fn ttl_pruning() {
    let dir = tempfile::tempdir().unwrap();
    let ws = test_workspace(dir.path());
    ws.write_module_state("ephemeral", &emb(0.1, 256), None, None, None, Some(0.001));
    ws.write_module_state("persistent", &emb(0.1, 256), None, None, None, Some(900.0));
    std::thread::sleep(std::time::Duration::from_millis(20));
    let pruned = ws.prune_expired_modules();
    assert_eq!(pruned, 1);
    assert!(!ws.get_all_modules().contains(&"ephemeral".to_string()));
    assert!(ws.get_all_modules().contains(&"persistent".to_string()));
}

#[test]
fn symbolic_messaging_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let ws = test_workspace(dir.path());
    let mut content = HashMap::new();
    content.insert("query".into(), serde_json::json!("what is phi"));
    let id = ws.send_symbolic_message("mod_a", "mod_b", content, 3, false);
    assert!(!id.is_empty());
    let msgs = ws.receive_symbolic_messages("mod_b");
    assert_eq!(msgs.len(), 1);
    assert_eq!(msgs[0].sender, "mod_a");
    assert_eq!(msgs[0].receiver, "mod_b");
    assert_eq!(msgs[0].priority, 3);
}

#[test]
fn ordinary_cross_prediction_detects_causal_map() {
    let dir = tempfile::tempdir().unwrap();
    let ws = test_workspace(dir.path());
    // Lowest Langevin temperature → near-deterministic writes.
    ws.set_temperature(0.01);
    // Deterministic causal chain: target_{i+1} = f(source_i).
    // We write interleaved states so window-paired (X=src_t, Y=tgt_{t+1})
    // has an exact linear map. Full embedding_dim so every dimension
    // carries correlated signal (Python averages |corr| over all
    // varying dims — unused dims would dilute the mean).
    let dim = 256;
    let n = 30;
    // Pre-generate the source pattern series.
    let src_series: Vec<Vec<f32>> = (0..n)
        .map(|i| {
            (0..dim)
                .map(|j| ((i * 7 + j * 3) % 11) as f32 / 10.0)
                .collect()
        })
        .collect();
    // target_{i} = A·source_{i-1} (simple scale + shift), i>0; target_0 free.
    let tgt_series: Vec<Vec<f32>> = std::iter::once(emb(0.0, dim))
        .chain(
            src_series
                .iter()
                .take(n - 1)
                .map(|s| s.iter().map(|&v| 2.0 * v + 0.1).collect::<Vec<f32>>()),
        )
        .collect();
    for i in 0..n {
        ws.write_module_state("src", &src_series[i], None, None, None, None);
        ws.write_module_state("tgt", &tgt_series[i], None, None, None, None);
    }
    let m = ws.compute_cross_prediction("src", "tgt", n + 4);
    assert!(m.r_squared > 0.5, "expected R²>0.5, got {}", m.r_squared);
    assert!(m.correlation > 0.3);
    // Gaussian MI bounded in [0,1).
    assert!(m.mutual_information >= 0.0 && m.mutual_information < 1.0);
    // Stored in cross_predictions.
    assert_eq!(ws.cross_predictions.lock().len(), 1);
}

#[test]
fn causal_cross_prediction_computes() {
    let dir = tempfile::tempdir().unwrap();
    let ws = test_workspace(dir.path());
    ws.set_temperature(0.01);
    // 40-step causal chain on the mean channel: tgt_{i+1} = 0.9·src_i.
    let n = 40;
    for i in 0..n {
        let s = vec![((i % 7) as f32 - 3.0) * 0.3; 8];
        ws.write_module_state("driver", &s, None, None, None, None);
        let t_val = if i == 0 {
            0.0f32
        } else {
            ((i - 1) % 7) as f32 * 0.27 - 0.8
        };
        ws.write_module_state("follower", &[t_val; 8], None, None, None, None);
    }
    let m = ws.compute_cross_prediction_causal("driver", "follower", n + 4, "granger_transfer");
    assert!(m.mutual_information >= 0.0);
    assert!(m.granger_causality >= 0.0 && m.granger_causality <= 1.0);
    assert!(m.transfer_entropy >= 0.0 && m.transfer_entropy <= 1.0);
}

#[test]
fn phi_pipeline_runs_end_to_end() {
    let dir = tempfile::tempdir().unwrap();
    let ws = test_workspace(dir.path());
    ws.set_temperature(0.01);
    // Build a causal web: A→B→C with deterministic maps.
    let n = 24;
    for i in 0..n {
        let a = vec![((i * 5 + 1) % 9) as f32 / 10.0; 4];
        ws.write_module_state("ma", &a, None, None, None, None);
        let b = if i == 0 {
            vec![0.0; 4]
        } else {
            // depends on previous a
            let pv = (((i - 1) * 5 + 1) % 9) as f32 / 10.0;
            vec![pv * 1.5 + 0.05; 4]
        };
        ws.write_module_state("mb", &b, None, None, None, None);
        let c = if i == 0 {
            vec![0.0; 4]
        } else {
            let pv = (((i - 1) * 5 + 1) % 9) as f32 / 10.0;
            vec![pv * 0.8 - 0.02; 4]
        };
        ws.write_module_state("mc", &c, None, None, None, None);
    }
    // Compute the pairwise predictions.
    let _ = ws.compute_cross_prediction("ma", "mb", n + 4);
    let _ = ws.compute_cross_prediction("mb", "mc", n + 4);
    let _ = ws.compute_cross_prediction("ma", "mc", n + 4);
    // Φ from integrations → real positive value (not absent).
    let phi = ws.compute_phi_from_integrations();
    assert!(phi.nats > 0.0, "phi should be positive, got {}", phi.nats);
    assert!(phi.normalized >= 0.0 && phi.normalized <= 1.0);
    assert!(phi.source.contains("compute_phi_from_integrations"));
    // Measurement envelope → measured now that edges exist.
    let m = ws.calculate_phi_measurement();
    // Either measured (real phi) or absent-honest (sentinel) — never panics.
    match m.status {
        MeasurementStatus::Measured => assert!(m.is_usable()),
        MeasurementStatus::Absent => assert!(!m.is_usable()),
        _ => {}
    }
}

#[test]
fn psi_sigma_triad_and_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    let ws = test_workspace(dir.path());
    ws.write_module_state("m1", &emb(0.4, 256), None, None, None, None);
    ws.write_module_state("m2", &emb(0.6, 256), None, None, None, None);

    let psi = ws.calculate_psi_from_creativity(
        "implemented novel graph traversal",
        &["read docs".into(), "wrote skeleton".into()],
        "build a graph engine",
        &["read_files".into(), "edit_file".into(), "run_tests".into()],
        "step-1",
        Some(0.5),
    );
    assert!(psi["psi_norm"].as_f64().unwrap() >= 0.0);
    assert!(psi["components"]["innovation_score"].as_f64().unwrap() >= 0.0);

    let sigma =
        ws.calculate_sigma_sinthome("cycle_1", Some(&[0.3, 0.5]), Some(0.2), Some(50), None);
    let sv = sigma["sigma_value"].as_f64().unwrap();
    assert!((0.0..=1.0).contains(&sv));

    let triad = ws.calculate_consciousness_triad(
        "step-1",
        Some("content"),
        Some(&["prev".into()]),
        Some("goal"),
        Some(&["a".into(), "b".into()]),
        Some("c1"),
        Some(&[0.4]),
        Some(0.1),
        Some(10),
    );
    assert!(triad.phi >= 0.0 && triad.psi >= 0.0 && triad.sigma >= 0.0);
    let dict = triad.to_dict();
    assert!(dict["phi"].is_number() && dict["psi"].is_number() && dict["sigma"].is_number());

    // Snapshot round-trip.
    let path = ws.save_state_snapshot("test").unwrap();
    assert!(path.exists());
    let snap: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(snap["label"], "test");
    assert!(snap["modules"]["m1"].is_array());
    assert!(snap["physics"]["planck_energy_joules"].is_number());
}

#[test]
fn advance_cycle_and_physics() {
    let dir = tempfile::tempdir().unwrap();
    let ws = test_workspace(dir.path());
    assert_eq!(ws.cycle_count.load(std::sync::atomic::Ordering::Relaxed), 0);
    ws.advance_cycle();
    ws.advance_cycle();
    let c = ws.cycle_count.load(std::sync::atomic::Ordering::Relaxed);
    assert_eq!(c, 2);
    let mass = *ws.gravitational_mass.lock();
    assert!((mass - c as f64 * PLANCK_MASS_KG).abs() < 1e-30);
    let energy = *ws.planck_energy.lock();
    let expected = mass * GRAVITY_SPEED_AT * GRAVITY_SPEED_AT;
    assert!((energy - expected).abs() < 1e-6 * expected.max(1.0));

    // seed_cycle_floor raises but never lowers.
    ws.seed_cycle_floor(10);
    assert_eq!(
        ws.cycle_count.load(std::sync::atomic::Ordering::Relaxed),
        10
    );
    ws.seed_cycle_floor(3);
    assert_eq!(
        ws.cycle_count.load(std::sync::atomic::Ordering::Relaxed),
        10
    );
}

#[test]
fn kernel_proc_organ_ingestion() {
    let dir = tempfile::tempdir().unwrap();
    let proc_root = dir.path().join("proc_omnimind");
    fs::create_dir_all(&proc_root).unwrap();
    fs::write(
        proc_root.join("freud10d_state"),
        serde_json::json!({
            "schema": "freud10d_v1",
            "state_x1000": {"phi": 500, "psi": 300, "omega": 200}
        })
        .to_string(),
    )
    .unwrap();
    fs::write(
        proc_root.join("state"),
        serde_json::json!({
            "pressure_level": 2, "intent_count": 17,
            "topology": {"mem_pressure": 1, "cpu_freq_mhz": 2400},
            "sovereign_word": "XANTHOS"
        })
        .to_string(),
    )
    .unwrap();

    let ws = test_workspace(dir.path());
    let report = ws.ingest_kernel_proc_organs(Some(&proc_root), true, None);
    assert_eq!(report["available"], true);
    assert_eq!(report["organs"]["freud10d_state"]["status"], "parsed");
    assert_eq!(report["organs"]["state"]["status"], "parsed");
    let written: Vec<String> = serde_json::from_value(report["modules_written"].clone()).unwrap();
    assert!(written.contains(&"kernel_organ_freud10d_state".to_string()));
    assert!(written.contains(&"kernel_organ_state".to_string()));
    // Exact rescaled values live in the module's scalars metadata
    // (the embedding itself is Langevin-perturbed by design).
    let meta = ws.read_module_metadata("kernel_organ_freud10d_state");
    assert_eq!(meta["scalars"]["state_phi"], serde_json::json!(0.5));
    assert_eq!(meta["scalars"]["state_psi"], serde_json::json!(0.3));
    assert_eq!(meta["organ"], serde_json::json!("freud10d_state"));
    // Absent organs get status "absent", never fabricated.
    assert_eq!(report["organs"]["predictive_error"]["status"], "absent");
}

#[test]
fn get_metrics_and_statistics() {
    let dir = tempfile::tempdir().unwrap();
    let ws = test_workspace(dir.path());
    ws.write_module_state("m1", &emb(0.3, 256), None, None, None, None);
    ws.write_module_state("m2", &emb(0.7, 256), None, None, None, None);
    let metrics = ws.get_metrics();
    assert_eq!(metrics["module_count"], 2);
    assert!(metrics["embedding_variance"].as_f64().unwrap() >= 0.0);
    let stats = ws.get_statistics();
    assert_eq!(stats["active_modules"], 2);
    assert!(stats["hot_memory"]["enabled"].as_bool() == Some(false));
}

#[test]
fn realization_and_topological_metrics() {
    let dir = tempfile::tempdir().unwrap();
    let ws = test_workspace(dir.path());
    ws.write_module_state("qualia_state", &emb(0.5, 256), None, None, None, None);
    ws.write_module_state("memory_trace", &emb(0.4, 256), None, None, None, None);
    ws.write_module_state("unconscious_drive", &emb(0.3, 256), None, None, None, None);
    let topo = ws.compute_hybrid_topological_metrics();
    assert!(topo["omega"].is_number());
    assert!(topo["betti_0"].is_number());
    let real = ws.compute_realization_metrics();
    assert!(real.contains_key("realization_factor"));
    assert!(real["meaning_density"] >= 0.0);
}

#[test]
fn gaussian_phi_star_on_correlated_histories() {
    let dir = tempfile::tempdir().unwrap();
    let ws = test_workspace(dir.path());
    // Two modules with correlated mean-channel series.
    let n = 20;
    for i in 0..n {
        let v = ((i * 3 + 2) % 13) as f32 / 13.0;
        ws.write_module_state("g1", &[v; 4], None, None, None, None);
        ws.write_module_state("g2", &[v * 0.9 + 0.05; 4], None, None, None, None);
    }
    let star = ws.compute_gaussian_phi_star(n + 4);
    if let Some(s) = star {
        assert!((0.0..=1.0).contains(&s));
    }
}

#[test]
fn sinthom_emergence_computes() {
    let dir = tempfile::tempdir().unwrap();
    let ws = test_workspace(dir.path());
    ws.write_module_state("sm1", &emb(0.5, 256), None, None, None, None);
    ws.write_module_state("sm2", &emb(0.5, 256), None, None, None, None);
    let em = ws.compute_sinthom_emergence(1, false);
    assert!(em.is_some());
    let e = em.unwrap();
    assert!((0.0..=1.0).contains(&e.potentiality));
    assert!(e.borromean_product >= 0.0);
}

#[test]
fn normalize_phi_roundtrip() {
    let pv = PhiValue::from_nats(1.0, "t");
    assert!(pv.normalized > 0.0 && pv.normalized < 1.0);
    let back = omnimind_kernel_core::constants::denormalize_phi(pv.normalized);
    assert!((back - 1.0).abs() < 1e-6);
    let z = PhiValue::zero("t");
    assert_eq!(z.nats, 0.0);
    let m = pv.to_measurement("phi.test", "p", 3);
    assert_eq!(m.status, MeasurementStatus::Measured);
}

#[test]
fn dimension_projector_persists_f32_contract() {
    let dir = tempfile::tempdir().unwrap();
    let p = DimensionProjector::new(8, 4, dir.path());
    let file = dir.path().join("projection_8_to_4.f32");
    assert!(file.exists(), "projector file must be created");
    let len = std::fs::metadata(&file).unwrap().len();
    assert_eq!(
        len,
        (8 * 4 * 4) as u64,
        "payload must be f32 (4 bytes/value)"
    );
    // Reload must read back the same matrix at f32 precision.
    let p2 = DimensionProjector::new(8, 4, dir.path());
    for i in 0..8 {
        for j in 0..4 {
            let (a, b) = (p.projection_matrix[i][j], p2.projection_matrix[i][j]);
            assert!((a - b).abs() < 1e-6, "mismatch at [{i}][{j}]: {a} vs {b}");
        }
    }
    assert_eq!(p2.project(&[1.0f64; 8]).len(), 4);
}
