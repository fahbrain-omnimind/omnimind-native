// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Dodecatíade → `SharedWorkspace` ingestion tests.
//!
//! These exercise the exact binary path (`WorkspaceService::start` → `tick` →
//! `finish`) against a fixture `dodecatiad_live.json` with the 12 canonical
//! houses, and verify the three required sinks:
//! 1. workspace modules (`dodeca.<house>`) with machine/cycle/writer/provenance
//!    metadata + Φ/Ψ/σ;
//! 2. `workspace_snapshots` / `service_metrics` rows in `state.sqlite`;
//! 3. `metrics.json` → `domain.dodecatiad` (cycle/houses_count/origin).
//!
//! The honesty path is covered too: missing / malformed / partial sources must
//! come out `degraded` with an explicit reason and zero invented houses.

use std::fs;
use std::path::{Path, PathBuf};

use omnimind_workspace_core::service::{
    DODECATIAD_HOUSES, ServiceConfig, WorkspaceService, OMNI_DODECATIAD_LIVE_ENV, SERVICE_NAME,
};
use rusqlite::Connection;
use serde_json::{json, Map, Value};

const FIXTURE_WRITER: &str = "omnimind-integration-loop-service";
const FIXTURE_MACHINE: &str = "vm-l4-fixture";
const FIXTURE_TS: &str = "2026-12-12T13:58:01.487331Z";

/// The 12 canonical house values used by the fixture (Φ is in nats).
fn fixture_house_values() -> Vec<(&'static str, f64)> {
    vec![
        ("phi", 6.25),
        ("psi", 0.611),
        ("sigma", 0.523),
        ("epsilon", 0.334),
        ("lambda", 0.609),
        ("axiom", 0.742),
        ("kether", 0.553),
        ("aleph", 0.531),
        ("mu", 0.874),
        ("omega", 0.751),
        ("gamma", 0.938),
        ("zeta", 0.104),
    ]
}

/// Build a `dodecatiad_live.json` body with the federation layout the loop
/// writes (top-level `houses` copy + `writers` + `polyphonic_coherence`).
fn fixture_json(cycle: u64, drop_house: Option<&str>) -> String {
    let mut houses = Map::new();
    for (house, value) in fixture_house_values() {
        if Some(house) == drop_house {
            continue;
        }
        houses.insert(house.to_string(), json!(value));
    }
    // Aggregate signals the loop publishes alongside the houses.
    houses.insert("phi_iit_nats".into(), json!(6.25));
    houses.insert("phi_iit_normalized".into(), json!(6.25 / 15.0));
    houses.insert("sigma_raw".into(), json!(0.523));
    houses.insert("topology_sigma".into(), json!(0.523));
    houses.insert("topology_omega".into(), json!(0.751));
    houses.insert("omega_teleology".into(), json!(0.751));
    houses.insert("epsilon_effective".into(), json!(0.334));
    houses.insert("source_layer".into(), json!("canonical"));
    // 13th axis: Sinthoma — must never be published as a dodeca.* module.
    houses.insert("malkuth".into(), json!(0.667));

    let body = json!({
        "canonical_source": FIXTURE_WRITER,
        "cycle": cycle,
        "houses": houses,
        "machine": FIXTURE_MACHINE,
        "timestamp_utc": FIXTURE_TS,
        "polyphonic_coherence": {
            "coherence_full": 0.999,
            "federation_state": "federated_multiplicity_operational",
            "writer_count_active": 1,
            "writer_count_stale": 0,
            "writer_count_total": 1,
        },
        "writers": {
            FIXTURE_WRITER: {
                "age_s": 0.0,
                "writer_id": FIXTURE_WRITER,
                "writer_role": "canonical",
                "status": "sovereign_soma_active",
                "score": 1.0,
                "houses": {"phi": 6.25, "psi": 0.611, "sigma": 0.523},
            }
        },
    });
    serde_json::to_string_pretty(&body).expect("fixture json")
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn write_fixture(path: &Path, body: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("fixture dir");
    }
    fs::write(path, body).expect("write fixture");
}

fn test_config(dir: &Path, live_path: PathBuf) -> ServiceConfig {
    ServiceConfig {
        state_dir: dir.join("state"),
        embedding_dim: 32,
        shm_path: dir.join("omnimind_workspace.bin"),
        shm_offset: 0,
        shm_max_bytes: 4 * 1024 * 1024,
        proc_organs_root: dir.join("no_proc_omnimind"),
        monitor_dir: dir.join("no_monitor"),
        runtime_config_dir: dir.join("no_runtime_config"),
        hf_data_root: dir.join("no_hf_data"),
        producer_id: SERVICE_NAME.to_string(),
        dodecatiad_live_path: live_path,
        mesh_state_path: dir.join("no_mesh").join("state.sqlite"),
    }
}

fn db(path: &Path) -> Connection {
    Connection::open(path).expect("open db")
}

fn count(conn: &Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .expect("count")
}

fn dodeca_modules(svc: &WorkspaceService) -> Vec<String> {
    let mut names: Vec<String> = svc
        .ws
        .get_all_modules()
        .into_iter()
        .filter(|m| m.starts_with("dodeca."))
        .collect();
    names.sort();
    names
}

#[test]
fn fixture_12_houses_become_modules_db_rows_and_metrics() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let live_path = tmp.path().join("federation/dodecatiad_live.json");
    let body = fixture_json(700, None);
    write_fixture(&live_path, &body);
    let expected_sha = sha256_hex(body.as_bytes());

    let cfg = test_config(tmp.path(), live_path.clone());
    let mut svc = WorkspaceService::start(cfg.clone()).expect("start");

    for _ in 0..3 {
        let out = svc.tick();
        assert!(out.ok, "tick falhou: {:?}", out.error);
        assert!(out.frame_verified, "frame não verificado");
        assert_eq!(out.dodecatiad["status"], "real", "summary: {}", out.dodecatiad);
        assert_eq!(out.dodecatiad["cycle"], 700);
        assert_eq!(out.dodecatiad["houses_count"], 12);
        assert_eq!(out.dodecatiad["modules_written"], 12);
        assert_eq!(out.dodecatiad["origin"]["sha256"], expected_sha);
        assert_eq!(out.dodecatiad["origin"]["machine"], FIXTURE_MACHINE);
        assert_eq!(out.dodecatiad["origin"]["writer_id"], FIXTURE_WRITER);
        assert_eq!(out.dodecatiad["phi"]["nats"], 6.25);
        assert_eq!(out.dodecatiad["psi"]["value"], 0.611);
        assert_eq!(out.dodecatiad["sigma"]["value"], 0.523);
        // Sinthoma is reported, never published as one of the 12 houses.
        assert_eq!(out.dodecatiad["sinthoma"]["value"], 0.667);
        assert_eq!(out.dodecatiad["sinthoma"]["published"], false);
    }
    svc.finish("completed").expect("finish");

    // ---------------------------------------------------------------- modules
    // (checked while the service is alive: module state is in-memory + mirrored)
    let modules = dodeca_modules(&svc);
    assert_eq!(modules.len(), 12, "módulos: {modules:?}");
    let mut expected: Vec<String> = DODECATIAD_HOUSES
        .iter()
        .map(|h| format!("dodeca.{h}"))
        .collect();
    expected.sort();
    assert_eq!(modules, expected);
    assert!(!modules.contains(&"dodeca.malkuth".to_string()));

    let meta = svc.ws.read_module_metadata("dodeca.phi");
    assert_eq!(meta["source"], "dodecatiad_live");
    assert_eq!(meta["house"], "phi");
    assert_eq!(meta["cycle"], 700);
    assert_eq!(meta["machine"], FIXTURE_MACHINE);
    assert_eq!(meta["dodecatiad_writer_id"], FIXTURE_WRITER);
    assert_eq!(meta["writer_id"], FIXTURE_WRITER);
    assert_eq!(meta["producer"], SERVICE_NAME);
    assert_eq!(meta["value"], 6.25);
    assert_eq!(meta["value_units"], "nats");
    assert_eq!(meta["phi"]["nats"], 6.25);
    assert_eq!(meta["psi"]["value"], 0.611);
    assert_eq!(meta["sigma"]["value"], 0.523);
    assert_eq!(meta["provenance"]["sha256"], expected_sha);
    assert_eq!(meta["provenance"]["format"], "json");
    assert_eq!(meta["provenance"]["timestamp_utc"], FIXTURE_TS);
    assert_eq!(meta["provenance"]["canonical_source"], FIXTURE_WRITER);
    assert_eq!(meta["provenance"]["writer_id"], FIXTURE_WRITER);
    assert!(meta["provenance"]["writers"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w == FIXTURE_WRITER));
    // The workspace's own writer stamp lives on the historical state (the live
    // metadata map holds exactly what the producer supplied).
    let hist = svc.ws.get_module_history("dodeca.phi", 1);
    let last = hist.last().expect("history de dodeca.phi");
    assert_eq!(
        last.metadata.get("writer_id").and_then(|v| v.as_str()),
        Some(SERVICE_NAME)
    );

    // The frame carries the 12 house vectors.
    let snap = omnimind_shm::read_omnihot1_file(
        &cfg.shm_path,
        cfg.shm_offset as usize,
        cfg.shm_max_bytes,
    )
    .expect("frame");
    assert_eq!(snap.header.cycle, Some(3));
    assert!(snap.payload_json["modules"]["dodeca.omega"].is_array());
    assert!(snap.header.module_count.unwrap_or(0) >= 14);

    // -------------------------------------------------------------- SQLite
    let conn = db(&cfg.db_path());
    assert_eq!(count(&conn, "service_metrics"), 3);
    assert_eq!(count(&conn, "workspace_snapshots"), 3);

    let metrics_rows: Vec<(i64, Option<i64>, Option<i64>, Option<String>)> = conn
        .prepare(
            "SELECT cycle, dodecatiad_cycle, dodecatiad_houses, dodecatiad_status
             FROM service_metrics ORDER BY ts",
        )
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    for (cycle, dcycle, dhouses, dstatus) in &metrics_rows {
        assert!(dcycle.is_some(), "linha do ciclo {cycle} sem dodecatiad_cycle");
        assert_eq!(*dcycle, Some(700));
        assert_eq!(*dhouses, Some(12));
        assert_eq!(dstatus.as_deref(), Some("real"));
    }

    let dodec_json: String = conn
        .query_row(
            "SELECT dodecatiad_json FROM workspace_snapshots
             WHERE cycle = 3 AND dodecatiad_json IS NOT NULL",
            [],
            |r| r.get(0),
        )
        .expect("dodecatiad_json");
    let dodec: Value = serde_json::from_str(&dodec_json).unwrap();
    assert_eq!(dodec["cycle"], 700);
    assert_eq!(dodec["houses_count"], 12);
    assert_eq!(dodec["origin"]["sha256"], expected_sha);
    assert_eq!(dodec["origin"]["path"], live_path.display().to_string());
    assert_eq!(dodec["houses"]["aleph"], 0.531);

    // ------------------------------------------------------------- metrics
    let metrics: Value =
        serde_json::from_str(&fs::read_to_string(cfg.metrics_path()).unwrap()).unwrap();
    let d = &metrics["domain"]["dodecatiad"];
    assert_eq!(d["status"], "real");
    assert_eq!(d["cycle"], 700);
    assert_eq!(d["houses_count"], 12);
    assert_eq!(d["expected_houses"], 12);
    assert_eq!(d["origin"]["path"], live_path.display().to_string());
    assert_eq!(d["origin"]["sha256"], expected_sha);
    assert_eq!(d["origin"]["read_ok"], true);
    assert_eq!(d["origin"]["env_var"], OMNI_DODECATIAD_LIVE_ENV);
    assert_eq!(d["phi"]["nats"], 6.25);
    assert!(d["modules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m == "dodeca.kether"));
    assert!(metrics["domain"]["modules"].as_u64().unwrap() >= 14);
    // A real dodecatiad source never invents a reason (and never hides one):
    // status must stay consistent with the published reasons.
    let reasons = metrics["domain"]["degraded_reasons"].as_array().unwrap();
    assert_eq!(
        metrics["status"],
        if reasons.is_empty() { "operational" } else { "degraded" }
    );
    assert!(reasons
        .iter()
        .all(|r| !r.as_str().unwrap_or("").contains("dodecatiad_live")));

    // Status report (read-only) exposes the persisted snapshot.
    let report =
        omnimind_workspace_core::service::status_report(&test_config(tmp.path(), live_path));
    assert_eq!(report["dodecatiad"]["cycle"], 700);
    assert_eq!(report["dodecatiad"]["houses_count"], 12);
    assert_eq!(report["read_only"], true);
}

#[test]
fn absent_source_is_degraded_with_reason_and_no_invented_houses() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let live_path = tmp.path().join("federation/does_not_exist.json");
    let cfg = test_config(tmp.path(), live_path.clone());
    let mut svc = WorkspaceService::start(cfg.clone()).expect("start");

    let out = svc.tick();
    assert!(out.ok, "frame deve continuar válido: {:?}", out.error);
    assert!(out.frame_verified);
    assert_eq!(out.dodecatiad["status"], "degraded");
    assert_eq!(out.dodecatiad["houses_count"], 0);
    assert_eq!(out.dodecatiad["modules"].as_array().unwrap().len(), 0);
    assert_eq!(out.dodecatiad["origin"]["read_ok"], false);
    assert_eq!(out.dodecatiad["origin"]["path"], live_path.display().to_string());
    let reason = out.dodecatiad["reason"].as_str().unwrap_or("");
    assert!(
        reason.contains("arquivo não existe"),
        "motivo explícito esperado, veio: {reason:?}"
    );
    assert!(out
        .degraded_reasons
        .iter()
        .any(|r| r.contains("dodecatiad_live")));
    assert_eq!(out.status, "degraded");
    assert!(dodeca_modules(&svc).is_empty(), "casas inventadas no workspace");

    svc.finish("completed").expect("finish");
    drop(svc);

    let metrics: Value =
        serde_json::from_str(&fs::read_to_string(cfg.metrics_path()).unwrap()).unwrap();
    let d = &metrics["domain"]["dodecatiad"];
    assert_eq!(d["status"], "degraded");
    assert_eq!(d["houses_count"], 0);
    assert!(d["reason"].as_str().unwrap().contains("arquivo não existe"));

    let conn = db(&cfg.db_path());
    let (dcycle, dhouses, dstatus): (Option<i64>, Option<i64>, Option<String>) = conn
        .query_row(
            "SELECT dodecatiad_cycle, dodecatiad_houses, dodecatiad_status
             FROM service_metrics ORDER BY ts DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(dcycle, None);
    assert_eq!(dhouses, Some(0));
    assert_eq!(dstatus.as_deref(), Some("degraded"));
}

#[test]
fn malformed_source_is_degraded_and_publishes_nothing() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let live_path = tmp.path().join("federation/dodecatiad_live.json");
    write_fixture(&live_path, "{ not valid json ]");
    let cfg = test_config(tmp.path(), live_path);
    let mut svc = WorkspaceService::start(cfg).expect("start");

    let out = svc.tick();
    assert!(out.ok);
    assert_eq!(out.dodecatiad["status"], "degraded");
    assert_eq!(out.dodecatiad["houses_count"], 0);
    let reason = out.dodecatiad["reason"].as_str().unwrap_or("");
    assert!(reason.contains("JSON inválido"), "motivo: {reason:?}");
    assert!(dodeca_modules(&svc).is_empty());
}

#[test]
fn partial_source_publishes_present_houses_and_names_the_missing_one() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let live_path = tmp.path().join("federation/dodecatiad_live.json");
    write_fixture(&live_path, &fixture_json(701, Some("gamma")));
    let cfg = test_config(tmp.path(), live_path);
    let mut svc = WorkspaceService::start(cfg).expect("start");

    let out = svc.tick();
    assert!(out.ok);
    assert_eq!(out.dodecatiad["status"], "degraded");
    assert_eq!(out.dodecatiad["houses_count"], 11);
    let missing = out.dodecatiad["missing_houses"].as_array().unwrap();
    assert!(missing.iter().any(|m| m
        .as_str()
        .unwrap()
        .contains("gamma")));
    assert!(out
        .degraded_reasons
        .iter()
        .any(|r| r.contains("gamma")));
    let modules = dodeca_modules(&svc);
    assert_eq!(modules.len(), 11);
    assert!(!modules.contains(&"dodeca.gamma".to_string()));
}

#[test]
fn new_snapshot_cycle_replaces_module_state() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let live_path = tmp.path().join("federation/dodecatiad_live.json");
    write_fixture(&live_path, &fixture_json(710, None));
    let cfg = test_config(tmp.path(), live_path.clone());
    let mut svc = WorkspaceService::start(cfg).expect("start");

    assert_eq!(svc.tick().dodecatiad["cycle"], 710);

    let mut next = fixture_json(711, None);
    // Change one house value to prove the module follows the manyfold source.
    next = next.replace("\"psi\": 0.611", "\"psi\": 0.222");
    write_fixture(&live_path, &next);

    let out = svc.tick();
    assert_eq!(out.dodecatiad["cycle"], 711);
    assert_eq!(out.dodecatiad["psi"]["value"], 0.222);
    let meta = svc.ws.read_module_metadata("dodeca.psi");
    assert_eq!(meta["cycle"], 711);
    assert_eq!(meta["value"], 0.222);
}

#[test]
fn parquet_lake_is_read_when_json_is_missing() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let fed = tmp.path().join("federation");
    let part = fed.join("parquet/dodecatiad_live/dt=2026-12-12/part-1-1-0000.parquet");

    let mut doc: Value = serde_json::from_str(&fixture_json(702, None)).unwrap();
    doc["writer_id"] = json!(FIXTURE_WRITER);
    let record = omnimind_vector::VectorRecord::new(
        format!("dodecatiad:702:{FIXTURE_WRITER}"),
        vec![0.1f32; 12],
        doc,
        "dodecatiad",
        "dodecatiad_live",
    );
    omnimind_vector::ParquetVectorStore::write_parquet(&part, &[record]).expect("write parquet");
    let sha = sha256_hex(&fs::read(&part).expect("part bytes"));

    // JSON mirror absent; only the federation Parquet lake exists.
    let cfg = test_config(tmp.path(), fed.join("dodecatiad_live.json"));
    let mut svc = WorkspaceService::start(cfg).expect("start");

    let out = svc.tick();
    assert!(out.ok, "tick: {:?}", out.error);
    assert_eq!(out.dodecatiad["status"], "real", "{}", out.dodecatiad);
    assert_eq!(out.dodecatiad["cycle"], 702);
    assert_eq!(out.dodecatiad["houses_count"], 12);
    assert_eq!(out.dodecatiad["origin"]["format"], "parquet");
    assert_eq!(out.dodecatiad["origin"]["sha256"], sha);
    assert_eq!(out.dodecatiad["origin"]["path"], part.display().to_string());
    assert_eq!(out.dodecatiad["origin"]["machine"], FIXTURE_MACHINE);
    assert_eq!(out.dodecatiad["origin"]["writer_id"], FIXTURE_WRITER);
    assert_eq!(out.dodecatiad["phi"]["nats"], 6.25);
    assert_eq!(out.dodecatiad["psi"]["value"], 0.611);
    assert_eq!(out.dodecatiad["sigma"]["value"], 0.523);
    assert_eq!(dodeca_modules(&svc).len(), 12);

    let meta = svc.ws.read_module_metadata("dodeca.sigma");
    assert_eq!(meta["provenance"]["format"], "parquet");
    assert_eq!(meta["provenance"]["sha256"], sha);
    drop(svc);

    // Env may point straight at the lake directory — same real part.
    let lake_dir = fed.join("parquet/dodecatiad_live");
    let mut cfg2 = test_config(tmp.path(), lake_dir.clone());
    cfg2.state_dir = tmp.path().join("state_lake_dir");
    cfg2.shm_path = tmp.path().join("shm_lake_dir.bin");
    let mut svc2 = WorkspaceService::start(cfg2).expect("start lake-dir");
    let out2 = svc2.tick();
    assert_eq!(out2.dodecatiad["origin"]["format"], "parquet");
    assert_eq!(out2.dodecatiad["origin"]["path"], part.display().to_string());
    assert_eq!(out2.dodecatiad["cycle"], 702);
    assert_eq!(dodeca_modules(&svc2).len(), 12);
}

#[test]
fn parquet_only_request_degrades_with_explicit_reason() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let pq = tmp.path().join("federation/dodecatiad_live.parquet");
    fs::create_dir_all(pq.parent().unwrap()).unwrap();
    fs::write(&pq, b"PAR1-not-parquet").unwrap();
    let cfg = test_config(tmp.path(), pq.clone());
    let mut svc = WorkspaceService::start(cfg).expect("start");

    let out = svc.tick();
    assert!(out.ok);
    assert_eq!(out.dodecatiad["status"], "degraded");
    assert_eq!(out.dodecatiad["houses_count"], 0);
    let reason = out.dodecatiad["reason"].as_str().unwrap_or("");
    assert!(
        reason.contains("Parquet"),
        "motivo deveria citar Parquet: {reason:?}"
    );
    assert!(dodeca_modules(&svc).is_empty());
}
