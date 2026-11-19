// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Integration tests for the native Daemon 54 Gêmeo — exercises the public
//! crate API end-to-end: observer tick artifacts, contract invariants,
//! `OMNIHOT1` round-trip via `omnimind_shm`, auto-failover promotion to
//! native full-twin cycles, SQLite WAL persistence and deglutition.

use omnimind_shadow::{
    atomic_write_json, DaemonTickKind, GemeloConfig, GemeloContractReport,
    GemeloOperatingMode, SovereignGemelo54Daemon,
};
use serde_json::{json, Value};
use std::fs;

fn tmp_config(mode: GemeloOperatingMode) -> (tempfile::TempDir, GemeloConfig) {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = GemeloConfig::for_project_root(dir.path());
    cfg.nsh_shm_path = dir.path().join("nsh.bin");
    cfg.kernel_basal_path = dir.path().join("kernel_basal.json");
    cfg.kernel_basal_candidates = vec![];
    cfg.mode = mode;
    cfg.tick_interval_ms = 10;
    (dir, cfg)
}

fn write_fixtures(cfg: &GemeloConfig, primary_age_s: f64) {
    atomic_write_json(
        &cfg.dodecatiad_live_path,
        &json!({
            "canonical_source": "sovereign_primary",
            "writers": {},
            "houses": {
                "phi": 12.4, "psi": 1.1, "sigma": 0.92, "epsilon": 0.31,
                "maat": 0.77, "lambda": 0.5,
            },
            "frameworks": {
                "phi_iit_normalized": 0.5, "phi_iit_nats": 7.5,
                "phi_transcendent": 60.0,
            },
        }),
    )
    .unwrap();
    let ts = omnimind_shadow::epoch_now() - primary_age_s;
    let iso = chrono::DateTime::from_timestamp(ts as i64, 0)
        .unwrap()
        .to_rfc3339();
    atomic_write_json(
        &cfg.primary_state_path,
        &json!({
            "timestamp": iso,
            "writer_source": "sovereign_primary",
            "phi": 12.4, "psi": 1.1, "sigma": 0.92, "epsilon": 0.31,
            "maat": 0.77,
        }),
    )
    .unwrap();
    atomic_write_json(
        &cfg.kernel_basal_path,
        &json!({"runtime_summary": {"pressure_level": "low", "swap_used_percent": 0.5}}),
    )
    .unwrap();
}

#[test]
fn end_to_end_observer_run() {
    let (_dir, cfg) = tmp_config(GemeloOperatingMode::ObserverOnly);
    write_fixtures(&cfg, 5.0);

    let mut daemon = SovereignGemelo54Daemon::new(cfg.clone());
    let out = daemon.tick_once().unwrap();
    assert_eq!(out.kind, DaemonTickKind::Observer);
    assert!(out.nsh_published);

    // Exported gemelo state carries the full writer metadata.
    let state: Value =
        serde_json::from_str(&fs::read_to_string(&cfg.gemelo_state_path).unwrap()).unwrap();
    assert_eq!(state["writer_source"], "sovereign_gemelo_54");
    assert_eq!(state["runtime_id"], "sovereign_gemelo_54q");
    assert_eq!(state["transport_law"], "lexeme-first");
    assert_eq!(state["active_lexemes_n"], 48);

    // OMNIHOT1 round-trip through the canonical reader crate.
    let snap =
        omnimind_shm::read_omnihot1_file(&cfg.nsh_shm_path, 0, cfg.nsh_max_bytes).unwrap();
    assert_eq!(snap.payload_json["producer"], "sovereign_gemelo_54");
    assert!(snap.payload_json["modules"]["gemelo_observer"].is_array());

    // All five contract invariants verified.
    let contract = out.contract.as_ref().expect("contract report");
    assert!(contract.status.decoupled_but_linked);
    assert!(contract.status.fresh_enough);
    assert!(contract.status.writer_visible_in_live);
    assert!(contract.status.not_canonical_but_present);
    assert!(!contract.status.same_snapshot_collision);

    // Shutdown preserves an ancestral nutrient.
    let nutrient = daemon.shutdown_and_deglutition().unwrap();
    assert!(cfg.nutrients_dir.join(nutrient.file_name()).exists());
}

#[test]
fn auto_failover_full_path() {
    let (_dir, cfg) = tmp_config(GemeloOperatingMode::AutoFailover {
        primary_stale_threshold_s: 60.0,
    });
    write_fixtures(&cfg, 7200.0); // primary stale → failover engages

    let mut daemon = SovereignGemelo54Daemon::new(cfg.clone());
    let out = daemon.tick_once().unwrap();
    assert_eq!(out.kind, DaemonTickKind::NativeFullTwin);
    assert!(daemon.failover_engaged);
    assert!(out.loop_result.is_some());
    assert!(out.kernel_state.is_some());
    assert_eq!(out.payload["writer_role"], "federated_fallback");
    assert_eq!(out.payload["observer_mode"], false);

    // The full-twin writer is still a federated, non-canonical writer.
    let report = GemeloContractReport::verify_and_write(&cfg, omnimind_shadow::epoch_now())
        .unwrap();
    assert!(report.status.writer_visible_in_live);
    assert!(!report.status.same_snapshot_collision);

    // SQLite persisted both the snapshot and the telemetry row.
    let conn = daemon.storage.connect().unwrap();
    let snaps: i64 = conn
        .query_row("SELECT COUNT(*) FROM gemelo_snapshots", [], |r| r.get(0))
        .unwrap();
    let telem: i64 = conn
        .query_row("SELECT COUNT(*) FROM shadow_telemetry", [], |r| r.get(0))
        .unwrap();
    assert_eq!((snaps, telem), (1, 1));

    daemon.shutdown_and_deglutition().unwrap();
}
