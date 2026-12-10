// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Integration tests for the OS-Layer Feedback Loop (`os_feedback`):
//! dual telemetry provenance (bare-metal / VM / QEMU), vagus sedative
//! modulation, JouleUnifier Landauer + RAPL/VM energy accounting, and
//! non-binary Trit/Tryte + Hamming `[7,4]`/`[15,11]` + Septenary feedback
//! injection into `IntegrationLoop` and `FullSharedWorkspaceLoopAdapter`.

use il::loop_engine::{IntegrationLoop, IntegrationLoopConfig};
use il::os_feedback::*;
use omnimind_integration_loop as il;
use omnimind_workspace_core::{SharedWorkspace, WorkspaceConfig};
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;

fn test_config(dir: &std::path::Path) -> IntegrationLoopConfig {
    IntegrationLoopConfig {
        embedding_dim: 64,
        enable_extended_results: true,
        state_dir: dir.to_path_buf(),
        federation: il::federation::FederationConfig {
            live_json_path: dir.join("fed/live.json"),
            jsonl_path: dir.join("fed/live.jsonl"),
            sqlite_path: dir.join("fed/live.sqlite"),
            parquet_dir: dir.join("fed/parquet"),
            qdrant_url: None,
            writer_id: "integration_loop".to_string(),
        },
        ..Default::default()
    }
}

fn tmp_paths(tmp: &tempfile::TempDir) -> SomaticPlumbingPaths {
    SomaticPlumbingPaths {
        proc_root: PathBuf::from("/proc"),
        sys_root: PathBuf::from("/sys"),
        sedative_path: tmp.path().join("inputs/sedative.txt"),
    }
}

#[test]
fn os_feedback_injected_into_integration_loop_cycle() {
    let tmp = tempfile::tempdir().unwrap();
    let mut lp = IntegrationLoop::new(test_config(tmp.path()));
    lp.os_feedback = OsLayerFeedbackHub::new(tmp_paths(&tmp));

    let r = lp.execute_cycle_sync(true);
    assert!(r.success);
    assert_eq!(r.modules_executed.len(), 7);

    // complexity_metrics carries the OS feedback report.
    let osf = r
        .complexity_metrics
        .get("os_feedback")
        .expect("os_feedback metric");
    assert!(osf.get("provenance").and_then(|v| v.as_str()).is_some());
    assert!(osf.get("is_qemu_simulated").is_some());
    assert!(
        osf.get("landauer_j_per_bit")
            .and_then(|v| v.as_f64())
            .unwrap()
            > 0.0
    );
    assert!(osf.get("syndrome_7").is_some());
    assert!(osf.get("septenary_action").is_some());

    // Both feedback modules are written into the loop workspace.
    let emb = lp
        .workspace
        .read_module_state(OS_SOMATIC_MODULE)
        .expect("os_somatic_feedback embedding");
    assert_eq!(emb.len(), lp.config.embedding_dim);
    let meta = lp
        .workspace
        .metadata(OS_SOMATIC_MODULE)
        .expect("os_somatic_feedback metadata");
    assert!(meta.contains_key("provenance"));
    assert!(meta.contains_key("is_qemu_simulated"));
    assert!(meta.contains_key("vagus_active"));
    assert!(meta.contains_key("metabolic_efficiency"));

    let memb = lp
        .workspace
        .read_module_state(NONBINARY_MEMBRANE_MODULE)
        .expect("nonbinary_membrane_feedback embedding");
    assert_eq!(memb.len(), lp.config.embedding_dim);
    // Balanced-ternary membrane: every slot is a scaled trit {-1,0,+1}.
    let norm: f64 = memb.iter().map(|v| v * v).sum::<f64>().sqrt();
    assert!(norm > 0.0 && norm <= 1.0 + 1e-6);
    let meta2 = lp
        .workspace
        .metadata(NONBINARY_MEMBRANE_MODULE)
        .expect("nonbinary metadata");
    assert_eq!(
        meta2.get("encoding").and_then(|v| v.as_str()),
        Some("balanced_ternary_trits_l2")
    );
    assert!(meta2.get("trytes").and_then(|v| v.as_array()).is_some());

    // The seven modules see the injected feedback in their input pool.
    assert!(lp.last_os_feedback.is_some());
    let report = lp.last_os_feedback.as_ref().unwrap();
    assert!(!report.trit_projection.is_empty());
    assert!(!report.trytes.is_empty());

    // Second cycle: cumulative joule accounting + septenary continuity.
    let r2 = lp.execute_cycle_sync(true);
    assert!(r2.success);
    assert!(
        r2.complexity_metrics
            .get("os_feedback")
            .and_then(|v| v.get("cycle"))
            .and_then(|v| v.as_u64())
            .unwrap()
            >= 2
    );
}

#[test]
#[allow(clippy::field_reassign_with_default)] // test fixture: start from defaults then isolate paths
fn os_feedback_full_shared_workspace_adapter() {
    let tmp = tempfile::tempdir().unwrap();
    let mut ws_cfg = WorkspaceConfig::default();
    ws_cfg.workspace_dir = tmp.path().join("ws");
    ws_cfg.hot_memory_channel_path = tmp.path().join("ws_hot.bin");
    ws_cfg.phi_cache_sqlite = tmp.path().join("phi.sqlite");
    ws_cfg.phi_cache_file = tmp.path().join("phi.json");
    ws_cfg.phi_cache_audit = tmp.path().join("phi_audit.jsonl");
    let shared_ws = Arc::new(SharedWorkspace::new(ws_cfg));

    let mut cfg = test_config(tmp.path());
    cfg.embedding_dim = shared_ws.config.embedding_dim;
    let mut lp = IntegrationLoop::with_shared_workspace(cfg, Arc::clone(&shared_ws));
    lp.os_feedback = OsLayerFeedbackHub::new(tmp_paths(&tmp));

    let results = lp.run_n_cycles(3);
    assert_eq!(results.len(), 3);
    assert!(results.iter().all(|r| r.success));

    // Shared workspace contains both feedback modules after injection.
    let modules = shared_ws.get_all_modules();
    assert!(modules.iter().any(|m| m == OS_SOMATIC_MODULE));
    assert!(modules.iter().any(|m| m == NONBINARY_MEMBRANE_MODULE));

    // Metadata carries dual provenance through the full adapter.
    let meta = shared_ws.read_module_metadata(OS_SOMATIC_MODULE);
    assert!(meta.contains_key("provenance"));
    assert!(meta.contains_key("is_qemu_simulated"));

    // Every cycle recorded the os_feedback complexity metric.
    for r in &results {
        assert!(r.complexity_metrics.contains_key("os_feedback"));
    }
}

#[test]
fn os_feedback_vagus_sedative_end_to_end() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = tmp_paths(&tmp);
    std::fs::create_dir_all(paths.sedative_path.parent().unwrap()).unwrap();
    // Fresh sedative (~30 s old) → active modulation in the cycle.
    let ts = chrono::Utc::now() - chrono::Duration::seconds(30);
    std::fs::write(
        &paths.sedative_path,
        format!(
            "[SYSTEM MESSAGE]\nSTATUS: RECOVERY_MODE\nTIMESTAMP: {}\nREASON: rss_delta_critical\n",
            ts.format("%Y-%m-%dT%H:%M:%S")
        ),
    )
    .unwrap();

    let mut lp = IntegrationLoop::new(test_config(tmp.path()));
    lp.os_feedback = OsLayerFeedbackHub::new(paths);
    let r = lp.execute_cycle_sync(true);
    assert!(r.success);
    let osf = r.complexity_metrics.get("os_feedback").unwrap();
    assert_eq!(
        osf.get("vagus_active").and_then(|v| v.as_bool()),
        Some(true)
    );
    assert!(
        osf.get("vagus_stress_damping")
            .and_then(|v| v.as_f64())
            .unwrap()
            > 0.0
    );
    let meta = lp.workspace.metadata(OS_SOMATIC_MODULE).unwrap();
    assert_eq!(
        meta.get("vagus_active").and_then(|v| v.as_bool()),
        Some(true)
    );

    // Expire it (>600 s) → next cycle is no longer vagus-active.
    let stale = chrono::Utc::now() - chrono::Duration::seconds(700);
    std::fs::write(
        lp.os_feedback.vagus.sedative_path.clone(),
        format!(
            "[SYSTEM MESSAGE]\nSTATUS: RECOVERY_MODE\nTIMESTAMP: {}\nREASON: old\n",
            stale.format("%Y-%m-%dT%H:%M:%S")
        ),
    )
    .unwrap();
    let r2 = lp.execute_cycle_sync(true);
    let osf2 = r2.complexity_metrics.get("os_feedback").unwrap();
    assert_eq!(
        osf2.get("vagus_active").and_then(|v| v.as_bool()),
        Some(false)
    );
}

#[test]
fn os_feedback_provenance_live_detection() {
    // Live detection must return a valid variant and keep the QEMU flag
    // consistent with the enum (no fabrication either way).
    let paths = SomaticPlumbingPaths::default();
    let sig = read_provenance_signals(&paths);
    let prov = sig.detect();
    match prov {
        OsTelemetryProvenance::BareMetalSilicon
        | OsTelemetryProvenance::VmHostCapture
        | OsTelemetryProvenance::QemuSimulated => {}
    }
    assert_eq!(prov.is_qemu_simulated(), sig.qemu_detected());
    let mut hub = OsLayerFeedbackHub::new(paths);
    let mut ws = il::loop_engine::DefaultLoopWorkspace::new(64, 64);
    let rep = hub.collect_and_inject(&mut ws, 64, 1);
    assert_eq!(rep.provenance, prov);
    assert_eq!(rep.is_qemu_simulated, sig.qemu_detected());
    // Energy accounting always carries an honest source.
    assert!(matches!(
        rep.joule.energy_source.as_str(),
        "rapl_sysfs" | "tdp_load_estimate_vm" | "tdp_load_estimate_qemu"
    ));
    if rep.provenance == OsTelemetryProvenance::QemuSimulated {
        assert!(rep.is_qemu_simulated);
        assert_eq!(rep.joule.energy_source, "tdp_load_estimate_qemu");
    }
}

#[test]
fn os_feedback_septenary_and_nonbinary_channel_metrics() {
    let tmp = tempfile::tempdir().unwrap();
    let mut lp = IntegrationLoop::new(test_config(tmp.path()));
    lp.os_feedback = OsLayerFeedbackHub::new(tmp_paths(&tmp));
    let _ = lp.run_n_cycles(2);

    let report = lp.last_os_feedback.clone().unwrap();
    // Septenary 3+4=7 shadow: exactly 7 trits (3 RSI + 4 Thermo).
    assert_eq!(report.rhizome.septenary_shadow.len(), 7);
    // Non-binary membrane trits: 32 features + 6 status tryte + 7 shadow + 3 modulators.
    assert_eq!(report.trit_projection.len(), SOMATIC_FEATURE_DIM + 16);
    // Tryte packing: ceil(48/6) = 8.
    assert_eq!(report.trytes.len(), 8);
    // Hamming syndromes were produced this cycle.
    let _ = report.rhizome.diagnosis_7.syndrome;
    let _ = report.rhizome.diagnosis_15.syndrome;
    assert!((0.0..=1.0).contains(&report.rhizome.immune_integrity));
    // 28D affect host map feeds the canonical affect engine.
    assert_eq!(report.affect_28d.len(), 28);
    assert!(!report.dominant_affect.is_empty());

    // Module metadata exposes the full non-binary channel.
    let meta2 = lp
        .workspace
        .metadata(NONBINARY_MEMBRANE_MODULE)
        .unwrap()
        .clone();
    let trit_str = meta2
        .get("trit_projection")
        .and_then(|v| v.as_str())
        .unwrap();
    assert_eq!(trit_str.len(), SOMATIC_FEATURE_DIM + 16);
    assert!(trit_str.chars().all(|c| matches!(c, '+' | '0' | '-')));
    assert_eq!(
        meta2.get("is_qemu_simulated"),
        Some(&json!(report.is_qemu_simulated))
    );
}
