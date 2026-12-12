// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Malha 464D (`omnimind-mesh`) → `SharedWorkspace` ingestion tests.
//!
//! They exercise the real binary path (`WorkspaceService::start` → `tick` →
//! `finish`) against fixture mesh state (a `state.sqlite` with a `mesh_cycles`
//! row + `blocks_json`, and/or the sibling `metrics.json`) and a published
//! `mesh_z_464.json` artefact with 464 values. The three required sinks are
//! verified every time:
//!
//! 1. the workspace module `mesh.464d` (dim `embedding_dim`, metadata with
//!    cycle/machine_id/sinthoma/norms/contracts/sha256/projection);
//! 2. the `OMNIHOT1` frame (`payload.modules["mesh.464d"]`);
//! 3. `service_metrics` (mesh_cycle/mesh_dim/mesh_sha256/mesh_status),
//!    `workspace_snapshots.mesh_json` and `metrics.json` → `domain.mesh_464d`.
//!
//! Honesty paths are covered too: missing mesh, stale vector artefact and
//! `metrics.json`-only sources must come out `degraded` with an explicit
//! reason and **no invented vector**.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use omnimind_workspace_core::service::{
    mesh_embedding_sha256, mesh_expand_block_norms, mesh_payload_sha256, mesh_project_vector,
    mesh_projector, mesh_vector_sha256, read_mesh_state, status_report, ServiceConfig,
    WorkspaceService, MESH_BLOCKS, MESH_MODULE_NAME, MESH_VECTOR_DIM, OMNI_MESH_STATE_ENV,
    SERVICE_NAME,
};
use rusqlite::{params, Connection};
use serde_json::{json, Map, Value};

const MESH_SCHEMA: &str = "
CREATE TABLE mesh_cycles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id TEXT NOT NULL DEFAULT '', cycle INTEGER NOT NULL, ts REAL NOT NULL,
    status TEXT NOT NULL, dim INTEGER NOT NULL, proj_dim INTEGER NOT NULL,
    norm_s REAL NOT NULL, norm_r REAL NOT NULL, norm_c REAL NOT NULL,
    norm_proj64 REAL NOT NULL, norm_lift REAL NOT NULL,
    projection_residual REAL NOT NULL, res_n2 REAL NOT NULL, res_rc REAL NOT NULL,
    w_orth REAL NOT NULL, norm_ratio REAL NOT NULL,
    operator TEXT NOT NULL DEFAULT '', clinical_norm REAL NOT NULL DEFAULT 0,
    regulatory_norm REAL NOT NULL DEFAULT 0, n2_dev REAL NOT NULL DEFAULT 0,
    r2_dev REAL NOT NULL DEFAULT 0, c_fixed_point REAL NOT NULL DEFAULT 0,
    c_lipschitz REAL NOT NULL DEFAULT 0, blocks_json TEXT NOT NULL DEFAULT '{}',
    map10d_json TEXT NOT NULL DEFAULT '[]', anchor_source TEXT NOT NULL,
    state_source TEXT NOT NULL, anchor_norm REAL, anchor_nodes INTEGER,
    cpu_busy REAL, ram_used_fraction REAL, ram_total_mb REAL,
    gpu_util_pct REAL, gpu_mem_used_mb REAL, gpu_mem_total_mb REAL, gpu_temp_c REAL,
    duration_ms REAL NOT NULL, contracts_ok INTEGER NOT NULL,
    parquet_path TEXT, reason TEXT
);
";

/// The 15 canonical blocks with fixed fixture norms (all > 0).
fn fixture_blocks() -> BTreeMap<String, f64> {
    let mut m = BTreeMap::new();
    for (i, spec) in MESH_BLOCKS.iter().enumerate() {
        // Deterministic, distinct, strictly positive norms.
        m.insert(spec.name.to_string(), 0.25 + 0.37 * (i as f64 + 1.0));
    }
    m
}

fn blocks_json(blocks: &BTreeMap<String, f64>) -> String {
    serde_json::to_string(blocks).expect("blocks json")
}

fn l2(v: &[f64]) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

fn class_norm(blocks: &BTreeMap<String, f64>, clinical: bool) -> f64 {
    MESH_BLOCKS
        .iter()
        .filter(|s| s.clinical == clinical)
        .filter_map(|s| blocks.get(s.name))
        .map(|n| n * n)
        .sum::<f64>()
        .sqrt()
}

fn write_mesh_db(path: &Path, cycle: u64, blocks: &BTreeMap<String, f64>) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("mesh dir");
    }
    let conn = Connection::open(path).expect("mesh db");
    conn.execute_batch(MESH_SCHEMA).expect("mesh schema");
    let norm_s = l2(&blocks.values().copied().collect::<Vec<_>>());
    conn.execute(
        "INSERT INTO mesh_cycles (
            run_id, cycle, ts, status, dim, proj_dim,
            norm_s, norm_r, norm_c, norm_proj64, norm_lift, projection_residual,
            res_n2, res_rc, w_orth, norm_ratio, operator,
            clinical_norm, regulatory_norm, n2_dev, r2_dev, c_fixed_point, c_lipschitz,
            blocks_json, map10d_json, anchor_source, state_source,
            anchor_norm, anchor_nodes, cpu_busy, ram_used_fraction, ram_total_mb,
            gpu_util_pct, gpu_mem_used_mb, gpu_mem_total_mb, gpu_temp_c,
            duration_ms, contracts_ok, parquet_path, reason
         ) VALUES (
            ?1, ?2, ?3, 'operational', 464, 64,
            ?4, ?4, ?4, 0.5, 0.5, 0.5,
            0.0, 0.0, 4.6e-15, 0.9999999999999, 'R',
            ?5, ?6, 5.5e-17, 0.0, 0.0, 0.7,
            ?7, ?8, 'none', 'structured_kilombo',
            NULL, NULL, 0.21, 0.25, 54229.0,
            91.0, 18082.0, 23034.0, 74.0,
            12.5, 1, ?9, NULL
         )",
        params![
            "mesh-fixture-run",
            cycle as i64,
            1_797_000_000.0,
            norm_s,
            class_norm(blocks, true),
            class_norm(blocks, false),
            blocks_json(blocks),
            serde_json::to_string(&[0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0]).unwrap(),
            "/tmp/omnimind/run/mesh/parquet/mesh_cycles/part-000001.parquet",
        ],
    )
    .expect("mesh insert");
}

/// A 464-value vector fixture (deterministic, finite, non-zero per block).
fn fixture_vector_464(seed: f64) -> Vec<f64> {
    (0..MESH_VECTOR_DIM)
        .map(|i| ((i as f64) * 0.017 + seed).sin() * 0.35 + 0.02 * ((i % 7) as f64))
        .collect()
}

fn write_vector_artifact(path: &Path, cycle: u64, vector: &[f64]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("artifact dir");
    }
    let body = json!({"cycle": cycle, "vector": vector});
    fs::write(path, serde_json::to_string(&body).unwrap()).expect("vector artifact");
}

/// Minimal `dodecatiad_live.json` so the Sinthoma (13th house) is available.
fn write_dodecatiad_live(path: &Path, cycle: u64) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("dodeca dir");
    }
    let mut houses = Map::new();
    for h in [
        "phi", "psi", "sigma", "epsilon", "lambda", "axiom", "kether", "aleph", "mu", "omega",
        "gamma", "zeta",
    ] {
        houses.insert(h.to_string(), json!(0.5));
    }
    houses.insert("malkuth".into(), json!(0.667));
    let body = json!({
        "canonical_source": "omnimind-integration-loop-service",
        "cycle": cycle,
        "houses": houses,
        "machine": "vm-l4-fixture",
        "writers": {
            "omnimind-integration-loop-service": {
                "writer_id": "omnimind-integration-loop-service",
                "houses": houses,
            }
        },
    });
    fs::write(path, serde_json::to_string(&body).unwrap()).expect("dodeca live");
}

fn test_config(dir: &Path, mesh_state: PathBuf, live: PathBuf) -> ServiceConfig {
    ServiceConfig {
        state_dir: dir.join("state"),
        embedding_dim: 256,
        shm_path: dir.join("omnimind_workspace.bin"),
        shm_offset: 0,
        shm_max_bytes: 4 * 1024 * 1024,
        proc_organs_root: dir.join("no_proc_omnimind"),
        monitor_dir: dir.join("no_monitor"),
        runtime_config_dir: dir.join("no_runtime_config"),
        hf_data_root: dir.join("no_hf_data"),
        producer_id: SERVICE_NAME.to_string(),
        dodecatiad_live_path: live,
        mesh_state_path: mesh_state,
    }
}

fn count(conn: &Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .expect("count")
}

fn projection_out_sha(projected: &[f32]) -> String {
    mesh_embedding_sha256(projected)
}

fn metrics_of(cfg: &ServiceConfig) -> Value {
    serde_json::from_str(&fs::read_to_string(cfg.metrics_path()).expect("metrics.json"))
        .expect("metrics json")
}

// ---------------------------------------------------------------------------
// Structure / projection units
// ---------------------------------------------------------------------------

#[test]
fn block_table_matches_the_464_kilombo_partition() {
    let sum: usize = MESH_BLOCKS.iter().map(|b| b.dim).sum();
    assert_eq!(sum, MESH_VECTOR_DIM);
    let clinical: usize = MESH_BLOCKS.iter().filter(|b| b.clinical).map(|b| b.dim).sum();
    let regulatory: usize = MESH_BLOCKS.iter().filter(|b| !b.clinical).map(|b| b.dim).sum();
    assert_eq!(clinical, 368);
    assert_eq!(regulatory, 96);
    let mut off = 0usize;
    for b in MESH_BLOCKS.iter() {
        assert_eq!(b.offset, off, "offset de {} fora de ordem", b.name);
        off += b.dim;
    }
    assert_eq!(off, MESH_VECTOR_DIM);
}

#[test]
fn two_pass_gram_schmidt_gives_orthonormal_rows() {
    let p = mesh_projector(256).expect("projector");
    assert_eq!(p.in_dim, 464);
    assert_eq!(p.out_dim, 256);
    assert!(
        p.orthogonality_error < 1e-9,
        "linhas não ortonormais: {}",
        p.orthogonality_error
    );
    // Determinism: same matrix on rebuild, same output on reprojection.
    let p2 = mesh_projector(256).expect("projector 2");
    assert_eq!(p.matrix_sha256(), p2.matrix_sha256());
    let v = fixture_vector_464(0.3);
    let a = mesh_project_vector(&v, 256).unwrap();
    let b = mesh_project_vector(&v, 256).unwrap();
    assert_eq!(a, b, "projeção não determinística");
    assert_eq!(a.len(), 256);
    // Orthonormal rows: 464→256 is a contraction (‖Px‖ ≤ ‖x‖).
    assert!(l2(&a) <= l2(&v) * (1.0 + 1e-12));
    assert!(l2(&a) > 0.3 * l2(&v), "projeção degenerada: {}", l2(&a));
}

#[test]
fn block_norm_expansion_preserves_every_published_norm() {
    let blocks = fixture_blocks();
    let v = mesh_expand_block_norms(&blocks).expect("expansion");
    assert_eq!(v.len(), 464);
    let got = omnimind_workspace_core::service::mesh_block_norms(&v);
    for spec in MESH_BLOCKS.iter() {
        let want = blocks[spec.name];
        let have = got[spec.name];
        assert!(
            (want - have).abs() < 1e-12,
            "bloco {}: norma publicada {want} ≠ reconstruída {have}",
            spec.name
        );
    }
    let want_total = l2(&blocks.values().copied().collect::<Vec<_>>());
    assert!((l2(&v) - want_total).abs() < 1e-12);
}

// ---------------------------------------------------------------------------
// DB-only mesh (no z_464 published): representative vector + degraded status
// ---------------------------------------------------------------------------

#[test]
fn mesh_db_publishes_module_rows_and_metrics_without_inventing_z() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let mesh_dir = tmp.path().join("mesh");
    let mesh_db = mesh_dir.join("state.sqlite");
    write_mesh_db(&mesh_db, 900, &fixture_blocks());
    let live = tmp.path().join("federation/dodecatiad_live.json");
    write_dodecatiad_live(&live, 900);

    let cfg = test_config(tmp.path(), mesh_db.clone(), live);
    let mut svc = WorkspaceService::start(cfg.clone()).expect("start");

    let mut expected_sha = String::new();
    for _ in 0..3 {
        let out = svc.tick();
        assert!(out.ok, "tick falhou: {:?}", out.error);
        assert!(out.frame_verified);
        let m = &out.mesh_464d;
        assert_eq!(m["module"], MESH_MODULE_NAME);
        assert_eq!(m["published"], true, "{}", m);
        assert_eq!(m["cycle"], 900);
        assert_eq!(m["dim"], 464);
        assert_eq!(m["embedding_dim"], 256);
        assert_eq!(m["vector_source"], "mesh_cycles_block_norm_expansion");
        assert_eq!(m["is_mesh_internal_z"], false);
        assert_eq!(m["status"], "degraded");
        assert!(m["reason"].as_str().unwrap().contains("z_464"));
        // The 13th house travels into the mesh metadata.
        assert_eq!(m["sinthoma"]["value"], 0.667);
        assert_eq!(m["sinthoma"]["published"], false);
        // sha256 of the full 464 vector + cycle is present and self-consistent.
        let vector_sha = m["sha256"]["vector"].as_str().unwrap().to_string();
        let payload_sha = m["sha256"]["payload"].as_str().unwrap().to_string();
        assert_eq!(vector_sha.len(), 64);
        assert_eq!(payload_sha.len(), 64);
        assert_ne!(vector_sha, payload_sha);
        // Reconstruction matches the published norms (no invented magnitudes).
        let residual = m["norms"]["reconstructed"]["block_norms_max_abs_residual"]
            .as_f64()
            .unwrap();
        assert!(residual < 1e-12, "normas por bloco divergiram: {residual}");
        let delta = m["norms"]["reconstructed"]["norm_s_abs_delta"].as_f64().unwrap();
        assert!(delta < 1e-9, "‖v‖ ≠ norm_s publicada: {delta}");
        if expected_sha.is_empty() {
            expected_sha = payload_sha;
        } else {
            assert_eq!(payload_sha, expected_sha, "sha do payload mudou sem o ciclo mudar");
        }
    }
    svc.finish("completed").expect("finish");

    // ------------------------------------------------------------- workspace
    let modules = svc.ws.get_all_modules();
    assert!(modules.contains(&MESH_MODULE_NAME.to_string()), "{modules:?}");
    let emb = svc
        .ws
        .embeddings
        .lock()
        .get(MESH_MODULE_NAME)
        .cloned()
        .expect("embedding do mesh.464d");
    assert_eq!(emb.len(), 256);
    let meta = svc.ws.read_module_metadata(MESH_MODULE_NAME);
    assert_eq!(meta["source"], "mesh_state");
    assert_eq!(meta["cycle"], 900);
    assert_eq!(meta["mesh_cycle"], 900);
    assert_eq!(meta["is_mesh_internal_z"], false);
    assert_eq!(meta["dim"], 464);
    assert_eq!(meta["embedding_dim"], 256);
    assert_eq!(meta["machine_id"], json!(svc.machine.id));
    assert_eq!(meta["sha256"]["payload"], expected_sha);
    assert_eq!(meta["projection"]["in_dim"], 464);
    assert_eq!(meta["projection"]["out_dim"], 256);
    assert_eq!(meta["projection"]["seed"], "0x2026111246400256");
    assert_eq!(meta["projection"]["deterministic"], true);
    assert!(meta["projection"]["matrix_sha256"].as_str().unwrap().len() == 64);
    assert_eq!(meta["contracts"]["ok"], true);
    assert!(meta["contracts"]["w_orth"].as_f64().unwrap() < 1e-12);
    assert_eq!(meta["blocks"].as_object().unwrap().len(), 15);
    assert_eq!(meta["map10d"].as_array().unwrap().len(), 10);
    assert_eq!(meta["provenance"]["source"], "mesh_cycles");
    assert_eq!(meta["provenance"]["table"], "mesh_cycles");
    assert_eq!(meta["provenance"]["run_id"], "mesh-fixture-run");
    assert_eq!(meta["provenance"]["read_ok"], true);
    // Projection output identity: recompute from the documented expansion of
    // the state as *read* (JSON float parsing is what the sha256 identifies).
    let state = read_mesh_state(&mesh_db).expect("mesh state");
    let expanded = mesh_expand_block_norms(&state.blocks).unwrap();
    let projected = mesh_project_vector(&expanded, 256).unwrap();
    let projected_f32: Vec<f32> = projected.iter().map(|&x| x as f32).collect();
    assert_eq!(
        meta["projection"]["output_sha256"],
        projection_out_sha(&projected_f32)
    );
    assert_eq!(meta["sha256"]["vector"], mesh_vector_sha256(&expanded));
    assert_eq!(meta["sha256"]["payload"], mesh_payload_sha256(900, &expanded));

    // ----------------------------------------------------------------- frame
    let snap = omnimind_shm::read_omnihot1_file(
        &cfg.shm_path,
        cfg.shm_offset as usize,
        cfg.shm_max_bytes,
    )
    .expect("frame");
    let frame_module = snap.payload_json["modules"][MESH_MODULE_NAME]
        .as_array()
        .unwrap_or_else(|| panic!("módulo ausente do frame: {}", snap.payload_json));
    assert_eq!(frame_module.len(), 256);
    assert!(snap.header.module_count.unwrap_or(0) >= 15);

    // ---------------------------------------------------------------- SQLite
    let conn = Connection::open(cfg.db_path()).expect("workspace db");
    assert_eq!(count(&conn, "service_metrics"), 3);
    assert_eq!(count(&conn, "workspace_snapshots"), 3);
    let rows: Vec<(i64, Option<i64>, Option<i64>, Option<String>, Option<String>)> = conn
        .prepare(
            "SELECT cycle, mesh_cycle, mesh_dim, mesh_sha256, mesh_status
             FROM service_metrics ORDER BY ts",
        )
        .unwrap()
        .query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    for (cycle, mcycle, mdim, msha, mstatus) in &rows {
        assert_eq!(*mcycle, Some(900), "ciclo {cycle} sem mesh_cycle");
        assert_eq!(*mdim, Some(464));
        assert_eq!(msha.as_deref(), Some(expected_sha.as_str()));
        assert_eq!(mstatus.as_deref(), Some("degraded"));
    }
    let mesh_json: String = conn
        .query_row(
            "SELECT mesh_json FROM workspace_snapshots WHERE cycle = 3 AND mesh_json IS NOT NULL",
            [],
            |r| r.get(0),
        )
        .expect("mesh_json");
    let stored: Value = serde_json::from_str(&mesh_json).unwrap();
    assert_eq!(stored["cycle"], 900);
    assert_eq!(stored["sha256"]["payload"], expected_sha.as_str());
    assert_eq!(stored["is_mesh_internal_z"], false);

    // --------------------------------------------------------------- metrics
    let metrics = metrics_of(&cfg);
    let d = &metrics["domain"]["mesh_464d"];
    assert_eq!(d["module"], MESH_MODULE_NAME);
    assert_eq!(d["status"], "degraded");
    assert_eq!(d["cycle"], 900);
    assert_eq!(d["dim"], 464);
    assert_eq!(d["embedding_dim"], 256);
    assert_eq!(d["published"], true);
    assert_eq!(d["is_mesh_internal_z"], false);
    assert_eq!(d["sha256"]["payload"], expected_sha.as_str());
    assert_eq!(d["projection"]["in_dim"], 464);
    assert_eq!(d["projection"]["out_dim"], 256);
    assert_eq!(d["projection"]["deterministic"], true);
    assert_eq!(d["origin"]["source"], "mesh_cycles");
    assert!(d["reason"].as_str().unwrap().contains("z_464"));

    // ------------------------------------------------- read-only status view
    let report = status_report(&test_config(
        tmp.path(),
        mesh_db,
        tmp.path().join("federation/dodecatiad_live.json"),
    ));
    assert_eq!(report["read_only"], true);
    assert_eq!(report["mesh_464d"]["cycle"], 900);
    assert_eq!(report["mesh_464d"]["sha256"]["payload"], expected_sha.as_str());
}

// ---------------------------------------------------------------------------
// Published z_464 artefact: real vector, projection preserved byte-for-byte
// ---------------------------------------------------------------------------

#[test]
fn published_z_464_is_used_and_projected_deterministically() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let mesh_dir = tmp.path().join("mesh");
    let mesh_db = mesh_dir.join("state.sqlite");
    write_mesh_db(&mesh_db, 1234, &fixture_blocks());
    let vector = fixture_vector_464(1.7);
    let artifact = mesh_dir.join("mesh_z_464.json");
    write_vector_artifact(&artifact, 1234, &vector);
    // The on-disk artefact is the source of truth: re-read it with the same
    // reader the service uses (serde_json float parsing is what the published
    // sha256 identifies).
    let (vector, _artifact_cycle) =
        omnimind_workspace_core::service::mesh_read_published_vector(&artifact).unwrap();
    let live = tmp.path().join("federation/dodecatiad_live.json");
    write_dodecatiad_live(&live, 1234);

    let cfg = test_config(tmp.path(), mesh_db, live);
    let mut svc = WorkspaceService::start(cfg.clone()).expect("start");

    let projected = mesh_project_vector(&vector, 256).unwrap();
    let projected_f32: Vec<f32> = projected.iter().map(|&x| x as f32).collect();
    let out = svc.tick();
    assert!(out.ok, "tick: {:?}", out.error);
    let m = &out.mesh_464d;
    assert_eq!(m["status"], "real", "{}", m);
    assert_eq!(m["published"], true);
    assert_eq!(m["vector_source"], "mesh_published_z_464");
    assert_eq!(m["is_mesh_internal_z"], true);
    assert_eq!(m["cycle"], 1234);
    assert_eq!(m["sha256"]["vector"], mesh_vector_sha256(&vector));
    assert_eq!(m["sha256"]["payload"], mesh_payload_sha256(1234, &vector));
    assert_eq!(
        m["sha256"]["embedding"],
        mesh_embedding_sha256(&projected_f32)
    );
    assert_eq!(m["origin"]["artifact_path"], artifact.display().to_string());
    assert_eq!(m["origin"]["artifact_cycle"], 1234);
    assert_eq!(m["sinthoma"]["value"], 0.667);

    // Metadata carries the same byte identities.
    let meta = svc.ws.read_module_metadata(MESH_MODULE_NAME);
    assert_eq!(meta["is_mesh_internal_z"], true);
    assert_eq!(meta["sha256"]["vector"], mesh_vector_sha256(&vector));
    assert_eq!(
        meta["projection"]["output_sha256"],
        mesh_embedding_sha256(&projected_f32)
    );
    // Two independent ticks on the same artefact produce the same bytes.
    let out2 = svc.tick();
    assert_eq!(out2.mesh_464d["sha256"], out.mesh_464d["sha256"]);
    drop(svc);

    let conn = Connection::open(cfg.db_path()).expect("db");
    let (msha, mstatus): (Option<String>, Option<String>) = conn
        .query_row(
            "SELECT mesh_sha256, mesh_status FROM service_metrics
             ORDER BY ts DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(msha.as_deref(), Some(mesh_payload_sha256(1234, &vector).as_str()));
    assert_eq!(mstatus.as_deref(), Some("real"));

    let metrics = metrics_of(&cfg);
    assert_eq!(metrics["domain"]["mesh_464d"]["status"], "real");
    assert_eq!(
        metrics["domain"]["mesh_464d"]["sha256"]["vector"],
        mesh_vector_sha256(&vector)
    );
}

#[test]
fn stale_vector_artifact_is_ignored_with_an_explicit_note() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let mesh_dir = tmp.path().join("mesh");
    let mesh_db = mesh_dir.join("state.sqlite");
    write_mesh_db(&mesh_db, 555, &fixture_blocks());
    // Artefact from a previous cycle: must not be projected as if current.
    write_vector_artifact(&mesh_dir.join("mesh_z_464.json"), 400, &fixture_vector_464(0.9));
    let live = tmp.path().join("federation/dodecatiad_live.json");
    write_dodecatiad_live(&live, 555);

    let cfg = test_config(tmp.path(), mesh_db, live);
    let mut svc = WorkspaceService::start(cfg).expect("start");
    let out = svc.tick();
    let m = &out.mesh_464d;
    assert_eq!(m["cycle"], 555);
    assert_eq!(m["is_mesh_internal_z"], false);
    assert_eq!(m["vector_source"], "mesh_cycles_block_norm_expansion");
    let notes = m["notes"].as_array().unwrap();
    assert!(
        notes
            .iter()
            .any(|n| n.as_str().unwrap_or("").contains("stale")),
        "nota de staleness ausente: {notes:?}"
    );
    assert!(out.ok);
}

// ---------------------------------------------------------------------------
// Honesty paths
// ---------------------------------------------------------------------------

#[test]
fn absent_mesh_is_degraded_with_reason_and_publishes_no_module() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let mesh_db = tmp.path().join("absent_mesh/state.sqlite");
    let live = tmp.path().join("federation/dodecatiad_live.json");
    write_dodecatiad_live(&live, 42);
    let cfg = test_config(tmp.path(), mesh_db.clone(), live);
    let mut svc = WorkspaceService::start(cfg.clone()).expect("start");

    let out = svc.tick();
    assert!(out.ok, "o frame do workspace continua válido: {:?}", out.error);
    assert!(out.frame_verified);
    let m = &out.mesh_464d;
    assert_eq!(m["status"], "degraded");
    assert_eq!(m["published"], false);
    assert_eq!(m["cycle"], Value::Null);
    assert_eq!(m["sha256"]["vector"], Value::Null);
    assert_eq!(m["is_mesh_internal_z"], false);
    let reason = m["reason"].as_str().unwrap_or("");
    assert!(
        reason.contains(&mesh_db.display().to_string()),
        "motivo deve citar o caminho: {reason:?}"
    );
    assert!(out
        .degraded_reasons
        .iter()
        .any(|r| r.contains("mesh_state")));
    assert_eq!(out.status, "degraded");
    // No invented vector: the module must simply not exist.
    assert!(!svc
        .ws
        .get_all_modules()
        .contains(&MESH_MODULE_NAME.to_string()));
    svc.finish("completed").expect("finish");
    drop(svc);

    let metrics = metrics_of(&cfg);
    let d = &metrics["domain"]["mesh_464d"];
    assert_eq!(d["status"], "degraded");
    assert_eq!(d["published"], false);
    assert_eq!(d["cycle"], Value::Null);
    assert_eq!(d["origin"]["read_ok"], false);

    let conn = Connection::open(cfg.db_path()).expect("db");
    let (mcycle, mdim, msha, mstatus): (Option<i64>, Option<i64>, Option<String>, Option<String>) =
        conn.query_row(
            "SELECT mesh_cycle, mesh_dim, mesh_sha256, mesh_status
             FROM service_metrics ORDER BY ts DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert_eq!(mcycle, None);
    assert_eq!(mdim, Some(464));
    assert_eq!(msha, None);
    assert_eq!(mstatus.as_deref(), Some("degraded"));

    let snap = omnimind_shm::read_omnihot1_file(
        &cfg.shm_path,
        cfg.shm_offset as usize,
        cfg.shm_max_bytes,
    )
    .expect("frame");
    assert!(snap.payload_json["modules"].get(MESH_MODULE_NAME).is_none());
}

#[test]
fn metrics_json_only_source_is_read_as_documented_fallback() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let mesh_dir = tmp.path().join("mesh");
    fs::create_dir_all(&mesh_dir).unwrap();
    let blocks = fixture_blocks();
    let metrics_body = json!({
        "service": "omnimind-mesh-service",
        "status": "operational",
        "last_cycle": 777,
        "updated_at": 1_797_000_000.0,
        "domain": {
            "dim": {"value": 464},
            "proj_dim": {"value": 64},
            "norm_s": {"value": l2(&blocks.values().copied().collect::<Vec<_>>())},
            "norm_R": {"value": 1.0},
            "norm_C": {"value": 1.0},
            "norm_proj64": {"value": 0.5},
            "norm_lift": {"value": 0.5},
            "projection_residual": {"value": 0.5},
            "res_N2": {"value": 0.0},
            "res_RC": {"value": 0.0},
            "w_orth": {"value": 4.6e-15},
            "norm_ratio": {"value": 1.0},
            "structure": {
                "per_block": blocks,
                "map_10d": [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0],
                "operator": {"value": "N"},
                "n2_dev": {"value": 5.5e-17},
                "r2_dev": {"value": 0.0},
                "c_fixed_point": {"value": 0.0},
                "c_lipschitz": {"value": 0.7},
                "clinical_norm": {"value": class_norm(&blocks, true)},
                "regulatory_norm": {"value": class_norm(&blocks, false)},
            },
            "contracts": {"ok": true},
            "anchor_source": {"value": "none", "state_source": "structured_kilombo"},
            "parquet": {"last_file": "/tmp/omnimind/run/mesh/parquet/x.parquet"},
            "run": {"run_id": "mesh-metrics-only", "status": "running"},
        }
    });
    fs::write(mesh_dir.join("metrics.json"), metrics_body.to_string()).unwrap();
    let live = tmp.path().join("federation/dodecatiad_live.json");
    write_dodecatiad_live(&live, 777);

    // Only metrics.json exists: no state.sqlite at all.
    let cfg = test_config(tmp.path(), mesh_dir.join("state.sqlite"), live);
    let state = read_mesh_state(&mesh_dir.join("state.sqlite")).expect("metrics fallback");
    assert_eq!(state.source, "metrics.json");
    assert_eq!(state.cycle, 777);
    assert_eq!(state.blocks.len(), 15);

    let mut svc = WorkspaceService::start(cfg.clone()).expect("start");
    let out = svc.tick();
    assert!(out.ok);
    let m = &out.mesh_464d;
    assert_eq!(m["published"], true);
    assert_eq!(m["cycle"], 777);
    assert_eq!(m["origin"]["source"], "metrics.json");
    assert_eq!(m["origin"]["read_ok"], true);
    assert_eq!(m["mesh"]["run_id"], "mesh-metrics-only");
    assert_eq!(m["vector_source"], "mesh_cycles_block_norm_expansion");
    assert!(svc
        .ws
        .get_all_modules()
        .contains(&MESH_MODULE_NAME.to_string()));
    let metrics = metrics_of(&cfg);
    assert_eq!(metrics["domain"]["mesh_464d"]["cycle"], 777);
    assert_eq!(metrics["domain"]["mesh_464d"]["origin"]["source"], "metrics.json");
}

#[test]
fn env_var_overrides_the_default_mesh_state_path() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let mesh_db = tmp.path().join("mesh_env/state.sqlite");
    write_mesh_db(&mesh_db, 314, &fixture_blocks());
    // The resolution helper must honour OMNI_MESH_STATE.
    std::env::set_var(OMNI_MESH_STATE_ENV, mesh_db.display().to_string());
    let resolved = omnimind_workspace_core::service::mesh_state_path_from_env();
    std::env::remove_var(OMNI_MESH_STATE_ENV);
    assert_eq!(resolved, mesh_db);
}
