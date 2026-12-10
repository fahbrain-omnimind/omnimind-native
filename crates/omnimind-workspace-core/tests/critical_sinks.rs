// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Critical-sink (bueiros) synthesis tests: `CriticalSinkReader` aggregate
//! GROUP BY reads over real temp SQLite bodies, `build_system_digest`
//! envelope, deterministic recommendations, and the
//! `SharedWorkspace::synthesize_critical_sinks_feedback` write path.

use std::fs;
use std::path::Path;

use rusqlite::{params, Connection};

use omnimind_workspace_core::storage::CriticalSinkReader;
use omnimind_workspace_core::types::WorkspaceConfig;
use omnimind_workspace_core::workspace::SharedWorkspace;

fn base_config(dir: &Path) -> WorkspaceConfig {
    let monitor = dir.join("monitor");
    let rcfg = dir.join("runtime_config");
    let workspace_dir = dir.join("workspace");
    fs::create_dir_all(&monitor).unwrap();
    fs::create_dir_all(&rcfg).unwrap();
    fs::create_dir_all(&workspace_dir).unwrap();
    let mut cfg = WorkspaceConfig {
        workspace_dir: workspace_dir.clone(),
        producer_id: "test_sinks".into(),
        phi_cache_file: workspace_dir.join("phi_cache.json"),
        phi_cache_sqlite: workspace_dir.join("phi_cache_runtime.sqlite"),
        phi_cache_audit: workspace_dir.join("phi_cache_audit.jsonl"),
        hot_memory_mirror_enabled: false,
        ..Default::default()
    };
    cfg.set_monitor_dir(monitor);
    cfg.set_runtime_config_dir(rcfg);
    cfg
}

fn setup_clinical(path: &Path) {
    let conn = Connection::open(path).unwrap();
    conn.execute_batch(
        "CREATE TABLE clinical_neural_associations (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            recorded_at_utc TEXT, clinical_state TEXT, lacanian_structure TEXT,
            jouissance REAL, phi REAL, psi REAL, sigma REAL, epsilon REAL,
            rsi_consistency REAL, d12_dominant_house TEXT,
            qdrant_collection TEXT, point_id TEXT, score REAL,
            payload_summary TEXT, payload_text_preview TEXT,
            crossing_phase TEXT, provenance TEXT, status_epistemic TEXT
        );
        CREATE TABLE clinical_neural_crossing_runs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            recorded_at_utc TEXT, clinical_state TEXT,
            total_collections_searched INTEGER, total_hits INTEGER,
            top_collection TEXT, top_score REAL, query_text TEXT,
            duration_seconds REAL
        );",
    )
    .unwrap();
    for i in 0..40 {
        let state = if i % 4 == 0 {
            "PRODUÇÃO"
        } else {
            "RESSONÂNCIA_SOMÁTICA"
        };
        conn.execute(
            "INSERT INTO clinical_neural_associations
             (recorded_at_utc, clinical_state, lacanian_structure, jouissance,
              phi, psi, sigma, epsilon, rsi_consistency, score, status_epistemic)
             VALUES ('2026-11-20T20:00:00+00:00', ?1, 'Neurose',
                     0.45, 0.42, 1.08, 0.52, 0.58, 0.35, 0.28,
                     'derived-association')",
            params![state],
        )
        .unwrap();
    }
    conn.execute(
        "INSERT INTO clinical_neural_crossing_runs
         (recorded_at_utc, clinical_state, total_collections_searched,
          total_hits, top_collection, top_score, duration_seconds)
         VALUES ('2026-11-20T20:05:00+00:00', 'RESSONÂNCIA_SOMÁTICA',
                 34, 127, 'sle_live', 0.91, 17.6)",
        [],
    )
    .unwrap();
}

fn setup_lexeme(path: &Path, anchoring: &Path) {
    let conn = Connection::open(path).unwrap();
    conn.execute_batch(
        "CREATE TABLE lexeme_associations (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            recorded_at_utc TEXT, lexeme TEXT, affect_class TEXT,
            affect_family TEXT, sector TEXT, severity REAL,
            query_expanded TEXT, qdrant_collection TEXT, point_id TEXT,
            score REAL, payload_preview TEXT, status_epistemic TEXT
        );
        CREATE TABLE lexeme_cross_runs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            recorded_at_utc TEXT, n_lexemes INTEGER, n_associations INTEGER,
            top_lexeme TEXT, top_lexeme_count INTEGER
        );",
    )
    .unwrap();
    for i in 0..60 {
        // Half the rows simulate the real prompt-leak (lexeme carries the
        // generator prompt, len > 64).
        let lex = if i % 2 == 0 {
            "CRIE um lexeme que capture o afeto dominante deste trecho de texto e retorne apenas o lexeme soberano"
        } else {
            "xer-afex-angst"
        };
        conn.execute(
            "INSERT INTO lexeme_associations
             (recorded_at_utc, lexeme, affect_class, affect_family, sector,
              severity, score, status_epistemic)
             VALUES ('2026-11-20T20:00:00+00:00', ?1, 'dynamic', 'xer',
                     'setor11', 0.4, 0.3, 'derived-association-acervo-livros')",
            params![lex],
        )
        .unwrap();
    }
    conn.execute(
        "INSERT INTO lexeme_cross_runs
         (recorded_at_utc, n_lexemes, n_associations, top_lexeme, top_lexeme_count)
         VALUES ('2026-11-20T20:05:00+00:00', 12, 400, 'LEXEME_UNKNOWN', 55)",
        [],
    )
    .unwrap();

    let aconn = Connection::open(anchoring).unwrap();
    aconn
        .execute_batch(
            "CREATE TABLE neural_anchoring_literature (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                recorded_at_utc TEXT, category TEXT, service TEXT,
                qdrant_collection TEXT, point_id TEXT, score REAL,
                title TEXT, doi TEXT, status_epistemic TEXT
            );",
        )
        .unwrap();
    for i in 0..10 {
        aconn
            .execute(
                "INSERT INTO neural_anchoring_literature
                 (recorded_at_utc, category, service, score, status_epistemic)
                 VALUES ('2026-11-20T19:00:00+00:00', 'connectome_mesh',
                         'omnimind-local-federation', 0.5,
                         'derived-anchor')",
                [],
            )
            .unwrap();
        let _ = i;
    }
}

fn setup_somatic(path: &Path) {
    let conn = Connection::open(path).unwrap();
    conn.execute_batch(
        "CREATE TABLE somatic_snapshots (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            snapshot_uid TEXT, timestamp_utc TEXT, source TEXT, cycle INTEGER,
            phi_estimate REAL, body_temperature_c REAL, energy_pct REAL,
            resonance REAL, pain_signals_n INTEGER, pleasure_signals_n INTEGER,
            fragment_count INTEGER, mem_available_gb REAL,
            swap_used_ratio REAL, root_used_pct REAL, home_used_pct REAL,
            var_used_pct REAL, oracle_overall_level TEXT, oracle_status TEXT,
            service_states_json TEXT, notes_json TEXT,
            runtime_energy_json TEXT, raw_json TEXT, created_utc TEXT
        );
        CREATE TABLE vagus_events (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            event_uid TEXT, timestamp_utc TEXT, source TEXT, watched_unit TEXT,
            event_kind TEXT, reflex_action TEXT, severity TEXT, reason TEXT,
            line_excerpt TEXT, oracle_overall_level TEXT, context_json TEXT,
            created_utc TEXT
        );",
    )
    .unwrap();
    conn.execute(
        "INSERT INTO somatic_snapshots
         (timestamp_utc, source, cycle, phi_estimate, body_temperature_c,
          energy_pct, resonance, pain_signals_n, pleasure_signals_n,
          fragment_count, mem_available_gb, swap_used_ratio, root_used_pct,
          home_used_pct, var_used_pct, oracle_overall_level, oracle_status,
          notes_json)
         VALUES ('2026-11-20T20:30:00+00:00', 'vagus_nerve', 10, 0.62, 94.0,
                 71.0, 0.5, 1, 3, 0, 12.0, 0.02, 55.0, 60.0, 40.0,
                 'healthy', 'materialized', '{\"shadow_mode\": false}')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO somatic_snapshots
         (timestamp_utc, source, cycle, phi_estimate, body_temperature_c,
          energy_pct, resonance, pain_signals_n, pleasure_signals_n,
          fragment_count, mem_available_gb, swap_used_ratio, root_used_pct,
          home_used_pct, var_used_pct, oracle_overall_level, oracle_status,
          notes_json)
         VALUES ('2026-11-20T20:31:00+00:00', 'somatic_daemon_rust_shadow', 11,
                 0.0, 0.0, 0.0, 0.0, 0, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0,
                 'healthy', 'materialized',
                 '{\"shadow_mode\": true, \"pain_signals\": 2}')",
        [],
    )
    .unwrap();
    for _ in 0..5 {
        conn.execute(
            "INSERT INTO vagus_events
             (timestamp_utc, source, watched_unit, event_kind, reflex_action,
              severity, reason)
             VALUES ('2026-11-20T20:20:00+00:00', 'vagus_nerve',
                     'omnimind-x.service', 'service_failure_signal',
                     'observe_only', 'critical', 'unit failed thrice')",
            [],
        )
        .unwrap();
    }
    conn.execute(
        "INSERT INTO vagus_events
         (timestamp_utc, source, watched_unit, event_kind, reflex_action,
          severity, reason)
         VALUES ('2026-11-20T20:21:00+00:00', 'vagus_nerve',
                 'omnimind-y.service', 'thermal_drift', 'throttle',
                 'warning', 'pch>70C')",
        [],
    )
    .unwrap();
}

fn setup_mesh(path_tpm: &Path, path_phi: &Path) {
    let conn = Connection::open(path_tpm).unwrap();
    conn.execute_batch(
        "CREATE TABLE mesh_superdaemon_samples (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            timestamp_utc TEXT, n_elements INTEGER, state_bits TEXT,
            detail_json TEXT, interval_sec REAL, run_id TEXT,
            graph_sha256 TEXT, sampled_at_utc TEXT
        );
        CREATE TABLE mesh_superdaemon_tpm (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            timestamp_utc TEXT, window_samples INTEGER, n_elements INTEGER,
            src_state TEXT, dst_state TEXT, probability REAL
        );",
    )
    .unwrap();
    let detail = serde_json::json!({
        "frac": {
            "sd00": 0.1, "sd01": 0.2, "sd02": 0.05, "sd03": 0.1, "sd04": 0.1,
            "sd05": 0.1, "sd06": 0.1, "sd07": 0.1, "sd08": 0.05, "sd09": 0.1,
        },
        "probes": {"ignored": true},
    });
    conn.execute(
        "INSERT INTO mesh_superdaemon_samples
         (timestamp_utc, n_elements, detail_json, interval_sec, sampled_at_utc)
         VALUES ('2026-11-20T20:30:00+00:00', 10, ?1, 15.0,
                 '2026-11-20T20:30:00+00:00')",
        params![detail.to_string()],
    )
    .unwrap();

    let pconn = Connection::open(path_phi).unwrap();
    pconn
        .execute_batch(
            "CREATE TABLE mesh_phi_omni_snapshots (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp_utc TEXT, phi_omni REAL, phi_causal REAL,
                xi_soma REAL, omega_sinthome REAL, phi_star REAL,
                phi_mps REAL, phi_pyphi_ref REAL, execution_time_ms REAL,
                detail_json TEXT
            );",
        )
        .unwrap();
    pconn
        .execute(
            "INSERT INTO mesh_phi_omni_snapshots
             (timestamp_utc, phi_omni, phi_causal, xi_soma, omega_sinthome,
              phi_star, phi_mps, phi_pyphi_ref, execution_time_ms)
             VALUES ('2026-11-20T20:29:00+00:00', 1.10, 0.7, 1.70, 0.4,
                     0.8, 0.6, 0.0, 1800.0)",
            [],
        )
        .unwrap();
    pconn
        .execute(
            "INSERT INTO mesh_phi_omni_snapshots
             (timestamp_utc, phi_omni, phi_causal, xi_soma, omega_sinthome,
              phi_star, phi_mps, phi_pyphi_ref, execution_time_ms)
             VALUES ('2026-11-20T20:30:00+00:00', 1.15, 0.72, 1.76, 0.42,
                     0.82, 0.61, 0.0, 1845.0)",
            [],
        )
        .unwrap();
}

fn setup_erika(bus: &Path, space: &Path, dream: &Path, degradation: &Path) {
    let conn = Connection::open(bus).unwrap();
    conn.execute_batch(
        "CREATE TABLE bus_messages (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            uuid TEXT, created_at_utc TEXT, origin TEXT, msg_type TEXT,
            priority INTEGER, topic TEXT, payload_json TEXT,
            consumed_by TEXT, consumed_at_utc TEXT
        );",
    )
    .unwrap();
    for i in 0..10 {
        let consumed: Option<&str> = if i % 3 == 0 { Some("consumer_a") } else { None };
        conn.execute(
            "INSERT INTO bus_messages
             (created_at_utc, origin, msg_type, priority, consumed_by)
             VALUES ('2026-11-20T20:00:00+00:00', 'kernel_v5', 'testimony',
                     1, ?1)",
            params![consumed],
        )
        .unwrap();
    }

    let sconn = Connection::open(space).unwrap();
    sconn
        .execute_batch(
            "CREATE TABLE space_calls (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                ts_utc TEXT, space_id TEXT, space_type TEXT, latency_s REAL,
                success INTEGER, error TEXT, response_len INTEGER,
                service_tag TEXT, task_id TEXT, tokens_requested INTEGER,
                turn INTEGER, review_role TEXT
            );
            CREATE TABLE space_health_log (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                ts_utc TEXT, space_id TEXT, healthy INTEGER,
                consecutive_failures INTEGER, last_error TEXT
            );",
        )
        .unwrap();
    for i in 0..8 {
        let tag = if i % 2 == 0 {
            "hf_bridge_fallback"
        } else {
            "default"
        };
        sconn
            .execute(
                "INSERT INTO space_calls
                 (ts_utc, space_id, space_type, latency_s, success,
                  response_len, service_tag)
                 VALUES ('2026-11-20T20:00:00+00:00',
                         'fabricioslv/erika-qwen2b-cpu-2', 'qwen2b_2', 301.0,
                         1, 103, ?1)",
                params![tag],
            )
            .unwrap();
    }

    let dconn = Connection::open(dream).unwrap();
    dconn
        .execute_batch(
            "CREATE TABLE erika_episodes (
                episode_id TEXT PRIMARY KEY,
                created_at_utc TEXT, session_id TEXT, cycle INTEGER,
                source TEXT, role TEXT, text TEXT, text_hash TEXT,
                state_vector_json TEXT, dodecatiad_json TEXT,
                introspection_id TEXT, metadata_json TEXT
            );",
        )
        .unwrap();
    for i in 0..6 {
        dconn
            .execute(
                "INSERT INTO erika_episodes
                 (episode_id, created_at_utc, session_id, source, role)
                 VALUES (?2, '2026-11-20T20:00:00+00:00', 'ker_test',
                         'local_testimony', ?1)",
                params![
                    if i % 2 == 0 { "erika" } else { "system" },
                    format!("ep-{i}")
                ],
            )
            .unwrap();
    }

    fs::write(
        degradation,
        serde_json::json!({
            "schema": "erika_llm_degradation_v2",
            "recorded_at_utc": "2026-11-20T20:43:00+00:00",
            "service": "kernel",
            "reason": "kaggle_and_cli_unavailable_in_synthetic_test",
            "kaggle_available": false,
            "cli_carrier_available": false,
            "active_carrier": "none",
            "degradation_active": true,
            "endpoint": "",
        })
        .to_string(),
    )
    .unwrap();
}

fn build_full(dir: &Path) -> WorkspaceConfig {
    let cfg = base_config(dir);
    setup_clinical(&cfg.clinical_neural_crossings_db);
    setup_lexeme(&cfg.neuroaffective_lexeme_db, &cfg.neural_anchoring_db);
    setup_somatic(&cfg.somatic_mesh_db);
    setup_mesh(&cfg.mesh_tpm_db, &cfg.mesh_phi_omni_db);
    setup_erika(
        &cfg.erika_bus_db,
        &cfg.erika_space_telemetry_db,
        &cfg.dream_weaver_db,
        &cfg.erika_llm_degradation_json,
    );
    cfg
}

#[test]
fn critical_sinks_absent_never_panics() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = base_config(dir.path());
    let reader = CriticalSinkReader::new(&cfg);
    for s in [
        reader.synthesize_clinical_neuro(),
        reader.synthesize_lexeme_anchoring(),
        reader.synthesize_somatic_mesh(),
        reader.synthesize_mesh_tpm_phi(),
        reader.synthesize_erika_cognitive(),
    ] {
        assert_eq!(s.status, "absent");
        assert!(s.features.is_empty());
    }
    let (digest, modules) = reader.build_system_digest();
    assert_eq!(digest.schema, "synthesized_system_digest_v1");
    assert!(modules.is_empty());
    assert!(digest.latent_modules.is_empty());
    assert_eq!(digest.classifications.len(), 5);
    for (_k, v) in digest.classifications.iter() {
        assert_eq!(v["status"], serde_json::json!("absent"));
    }
}

#[test]
fn critical_sinks_full_digest() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = build_full(dir.path());
    let reader = CriticalSinkReader::new(&cfg);
    let (digest, modules) = reader.build_system_digest();

    // All five sinks ok, five latent modules proposed.
    assert_eq!(modules.len(), 5);
    assert_eq!(digest.latent_modules.len(), 5);

    // clinical_neuro — 12 finite feats in [0,1].
    let cn = &digest.detailed_metrics["clinical_neuro"];
    assert_eq!(cn["status"], serde_json::json!("ok"));
    let cls = &digest.classifications["clinical_neuro"];
    let buckets = cls["buckets"].as_array().unwrap();
    assert!(!buckets.is_empty());
    // RESSONÂNCIA_SOMÁTICA dominates (30 of 40 rows → share .75 > .5).
    let summary = &digest.synthetic_summary["clinical_neuro"];
    assert_eq!(
        summary["top_clinical_state"],
        serde_json::json!("RESSONÂNCIA_SOMÁTICA")
    );

    // lexeme — 12 feats; prompt_leak_ratio = 0.5 → no LEXEME_PROMPT_LEAK rec.
    let lm = &digest.synthetic_summary["lexeme_anchoring"];
    assert!(lm["prompt_leak_ratio"].as_f64().unwrap() > 0.4);
    assert_eq!(lm["top_lexeme"], serde_json::json!("LEXEME_UNKNOWN"));

    // somatic — 16 feats; last snapshot is rust_shadow (phi_estimate=0).
    let sm = &digest.synthetic_summary["somatic_mesh"];
    assert_eq!(
        sm["last_source"],
        serde_json::json!("somatic_daemon_rust_shadow")
    );
    assert_eq!(sm["vagus_critical_n"].as_f64().unwrap(), 5.0);

    // mesh_tpm_phi — 18 feats; phi_omni=1.15, delta=+0.05.
    let mp = &digest.synthetic_summary["mesh_tpm_phi"];
    assert!((mp["phi_omni"].as_f64().unwrap() - 1.15).abs() < 1e-9);
    assert!((mp["phi_delta"].as_f64().unwrap() - 0.05).abs() < 1e-9);

    // erika — 12 feats; degradation JSON present, kaggle off.
    let ek = &digest.synthetic_summary["erika_cognitive"];
    assert_eq!(ek["degradation_active"], serde_json::json!(true));
    assert_eq!(ek["kaggle_available"], serde_json::json!(false));

    // Deterministic recommendations.
    let codes: Vec<String> = digest
        .llm_recommendations
        .iter()
        .map(|r| r["code"].as_str().unwrap().to_string())
        .collect();
    assert!(codes.contains(&"ERIKA_LLM_DEGRADED".to_string()));
    assert!(codes.contains(&"SPACE_LATENCY_CRITICAL".to_string()));
    assert!(codes.contains(&"ERIKA_BUS_BACKLOG".to_string()));
    assert!(codes.contains(&"VAGUS_CRITICAL_EVENTS".to_string()));
    assert!(codes.contains(&"CLINICAL_CROSSING_DOMINANT".to_string()));
    assert!(codes.contains(&"PHI_OMNI_ACTIVE".to_string()));
    // prompt_leak_ratio == 0.5 → threshold is strictly > 0.5.
    assert!(!codes.contains(&"LEXEME_PROMPT_LEAK".to_string()));

    // Feature vectors: all finite and inside [0,1].
    for (name, feats, meta, producer) in &modules {
        assert!(!name.is_empty());
        assert!(!producer.is_empty());
        for f in feats {
            assert!(f.is_finite());
            assert!(*f >= 0.0 && *f <= 1.0);
        }
        assert_eq!(meta["sink_status"], serde_json::json!("ok"));
    }
    let expected: std::collections::HashSet<&str> = [
        "clinical_neuro_synthesis",
        "lexeme_anchoring_synthesis",
        "somatic_mesh_feedback",
        "mesh_tpm_phi_feedback",
        "erika_cognitive_feedback",
    ]
    .into_iter()
    .collect();
    let got: std::collections::HashSet<&str> = modules.iter().map(|m| m.0).collect();
    assert_eq!(got, expected);
}

#[test]
fn lexeme_prompt_leak_fires_recommendation() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = base_config(dir.path());
    let conn = Connection::open(&cfg.neuroaffective_lexeme_db).unwrap();
    conn.execute_batch(
        "CREATE TABLE lexeme_associations (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            recorded_at_utc TEXT, lexeme TEXT, affect_class TEXT,
            affect_family TEXT, sector TEXT, severity REAL, score REAL,
            status_epistemic TEXT
        );
        CREATE TABLE lexeme_cross_runs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            recorded_at_utc TEXT, n_lexemes INTEGER, n_associations INTEGER,
            top_lexeme TEXT, top_lexeme_count INTEGER
        );",
    )
    .unwrap();
    // 90% leaked prompts → ratio 0.9 > 0.5 threshold.
    for i in 0..10 {
        let lex = if i == 0 {
            "xer-afex-angst"
        } else {
            "CRIE um lexeme que capture o afeto dominante deste trecho de texto e retorne apenas o lexeme soberano"
        };
        conn.execute(
            "INSERT INTO lexeme_associations
             (recorded_at_utc, lexeme, affect_class, score)
             VALUES ('2026-11-20T20:00:00+00:00', ?1, 'dynamic', 0.3)",
            params![lex],
        )
        .unwrap();
    }
    let reader = CriticalSinkReader::new(&cfg);
    let s = reader.synthesize_lexeme_anchoring();
    assert_eq!(s.status, "ok");
    assert!(s.metrics["prompt_leak_ratio"] > 0.8);
    // Raw lexeme strings must never reach the classifications buckets.
    let buckets_json = serde_json::to_string(&s.classifications).unwrap();
    assert!(!buckets_json.contains("CRIE um lexeme"));

    let (digest, _m) = reader.build_system_digest();
    let codes: Vec<String> = digest
        .llm_recommendations
        .iter()
        .map(|r| r["code"].as_str().unwrap().to_string())
        .collect();
    assert!(codes.contains(&"LEXEME_PROMPT_LEAK".to_string()));
}

#[test]
fn workspace_sinks_feedback_writes_modules() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = build_full(dir.path());
    let ws = SharedWorkspace::new(cfg);

    let rep = ws.synthesize_critical_sinks_feedback(true, 0.0);
    assert_eq!(
        rep["schema"],
        serde_json::json!("synthesized_system_digest_v1")
    );
    let latent: Vec<String> = rep["latent_modules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    assert_eq!(latent.len(), 5);
    for name in &latent {
        let emb = ws.read_module_state(name);
        assert_eq!(emb.len(), 256);
        assert!(emb.iter().any(|v| *v != 0.0), "module {name} all-zero");
    }
    // Modules appear in get_all_modules.
    let all = ws.get_all_modules();
    for name in &latent {
        assert!(all.contains(name));
    }

    // Rate-limited second call returns the cached digest.
    let rep2 = ws.synthesize_critical_sinks_feedback(true, 60.0);
    assert_eq!(rep, rep2);

    // ingest_lateral_organs_feedback embeds the digest.
    let lateral = ws.ingest_lateral_organs_feedback(true, 0.0);
    assert!(lateral["critical_sinks_digest"].is_object());
    let mods: Vec<String> = lateral["modules_written"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    for name in &latent {
        assert!(mods.contains(name));
    }
}

#[test]
fn set_dirs_reanchor_paths() {
    let mut cfg = WorkspaceConfig::default();
    cfg.set_monitor_dir(std::path::PathBuf::from("/tmp/mon_x"));
    cfg.set_runtime_config_dir(std::path::PathBuf::from("/tmp/rcfg_x"));
    assert_eq!(
        cfg.clinical_neural_crossings_db,
        std::path::PathBuf::from("/tmp/mon_x/clinical_neural_crossings.sqlite")
    );
    assert_eq!(
        cfg.dream_weaver_db,
        std::path::PathBuf::from("/tmp/mon_x/dream_weaver_memory.sqlite")
    );
    assert_eq!(
        cfg.erika_llm_degradation_json,
        std::path::PathBuf::from("/tmp/rcfg_x/erika_llm_degradation_latest.json")
    );
    assert_eq!(
        cfg.glial_baseline_json,
        std::path::PathBuf::from("/tmp/rcfg_x/glial_baseline_latest.json")
    );
}

#[test]
fn lateral_reader_handles_utc_timestamp_columns() {
    // pick_ts_column previously missed `recorded_at_utc`/`created_at_utc` —
    // tables carrying only `_utc` columns were silently skipped.
    let dir = tempfile::tempdir().unwrap();
    let cfg = base_config(dir.path());
    let conn = Connection::open(&cfg.dream_weaver_db).unwrap();
    conn.execute_batch(
        "CREATE TABLE erika_missions (
            mission_id TEXT, title TEXT, status TEXT,
            created_at_utc TEXT, updated_at_utc TEXT, recorded_at_utc TEXT
        );",
    )
    .unwrap();
    conn.execute(
        "INSERT INTO erika_missions
         (mission_id, title, status, created_at_utc, updated_at_utc,
          recorded_at_utc)
         VALUES ('m1', 'resilience', 'active', '2026-11-20T10:00:00+00:00',
                 '2026-11-20T10:00:00+00:00', '2026-11-20T10:00:00+00:00')",
        [],
    )
    .unwrap();
    drop(conn);

    let ws = SharedWorkspace::new(cfg);
    let rows = ws.lateral_reader.read_dream_weaver(8);
    assert!(
        !rows.is_empty(),
        "recorded_at_utc-only table must be picked by pick_ts_column"
    );
    assert_eq!(rows[0].organ, "dream_weaver:erika_missions");
}

#[test]
fn erika_cli_carrier_active_prevents_degradation_even_when_kaggle_off() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = build_full(dir.path());
    fs::write(
        &cfg.erika_llm_degradation_json,
        serde_json::json!({
            "schema": "erika_llm_degradation_v2",
            "recorded_at_utc": "2026-11-20T21:30:00Z",
            "service": "erika_space_client",
            "reason": "CLI carrier ativo (devin/swe-2-max) — remoto offline",
            "kaggle_available": false,
            "cli_carrier_available": true,
            "active_carrier": "devin/swe-2-max",
            "carrier_mode": "cli_dispatcher",
            "degradation_active": false,
            "endpoint": "cli://devin/swe-2-max",
        })
        .to_string(),
    )
    .unwrap();

    let reader = CriticalSinkReader::new(&cfg);
    let (digest, _modules) = reader.build_system_digest();
    let ek = &digest.synthetic_summary["erika_cognitive"];
    assert_eq!(ek["kaggle_available"], serde_json::json!(false));
    assert_eq!(ek["cli_carrier_available"], serde_json::json!(true));
    assert_eq!(ek["active_carrier"], serde_json::json!("devin/swe-2-max"));
    assert_eq!(ek["degradation_active"], serde_json::json!(false));

    let codes: Vec<String> = digest
        .llm_recommendations
        .iter()
        .map(|r| r["code"].as_str().unwrap().to_string())
        .collect();
    assert!(!codes.contains(&"ERIKA_LLM_DEGRADED".to_string()));
}
