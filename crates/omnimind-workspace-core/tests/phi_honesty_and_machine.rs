// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Φ honesty + machine provenance tests (see `docs/RUNTIME_PHI_HONESTY.md`).
//!
//! Covered here:
//! 1. `ceiling_hit`/`saturated` are derived from the value (true at/above the
//!    15-nat scale, false below) — never a hardcoded `false`;
//! 2. every Φ carries `metric_id`/`canonical`/`unit` and the workspace Φ and
//!    the federated Dodecatíade Φ are declared as different estimators that
//!    must not be mixed;
//! 3. `machine_id` comes from the federated document when it declares one and
//!    otherwise from a stable hardware identity — the container hostname is
//!    never the machine identity;
//! 4. the snapshot table and the module metadata carry both.

use std::fs;
use std::path::{Path, PathBuf};

use omnimind_workspace_core::service::{
    local_machine_identity, phi_honesty, phi_precedence, ServiceConfig, WorkspaceService,
    PHI_FEDERATED_METRIC_ID, PHI_NATS_SCALE, PHI_WORKSPACE_METRIC_ID, SERVICE_NAME,
};
use rusqlite::Connection;
use serde_json::{json, Map, Value};

const FIXTURE_WRITER: &str = "omnimind-integration-loop-service";
const FIXTURE_MACHINE_ID: &str = "omnimind-machine-v1:fixture-doc-0001";
const FIXTURE_MACHINE_LABEL: &str = "vm-l4-fixture";

fn fixture_json(cycle: u64, phi_nats: f64, declared_saturated: bool, machine_id: Option<&str>) -> String {
    let mut houses = Map::new();
    for (house, value) in [
        ("phi", phi_nats),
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
    ] {
        houses.insert(house.to_string(), json!(value));
    }
    houses.insert("phi_iit_nats".into(), json!(phi_nats));
    houses.insert("phi_iit_normalized".into(), json!(phi_nats / 15.0));
    houses.insert("phi_iit_nats_ceiling".into(), json!(15.0));
    houses.insert(
        "phi_iit_nats_capped_saturated".into(),
        json!(declared_saturated),
    );
    houses.insert("phi_source".into(), json!("integration_loop_phi_iit"));
    houses.insert("malkuth".into(), json!(0.667));

    let mut root = Map::new();
    root.insert("canonical_source".into(), json!(FIXTURE_WRITER));
    root.insert("cycle".into(), json!(cycle));
    root.insert("houses".into(), Value::Object(houses));
    root.insert("machine".into(), json!(FIXTURE_MACHINE_LABEL));
    if let Some(id) = machine_id {
        root.insert("machine_id".into(), json!(id));
    }
    root.insert("timestamp_utc".into(), json!("2026-12-12T15:00:00Z"));
    root.insert(
        "writers".into(),
        json!({ FIXTURE_WRITER: {
            "age_s": 0.0,
            "writer_id": FIXTURE_WRITER,
            "writer_role": "canonical",
            "houses": {"phi": phi_nats, "psi": 0.611, "sigma": 0.523},
        }}),
    );
    serde_json::to_string_pretty(&Value::Object(root)).expect("fixture json")
}

fn write_fixture(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().expect("parent")).expect("fixture dir");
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

fn metrics(cfg: &ServiceConfig) -> Value {
    serde_json::from_str(&fs::read_to_string(cfg.metrics_path()).expect("metrics.json"))
        .expect("metrics json")
}

// ---------------------------------------------------------------------------
// 1) ceiling_hit / saturated derived from the value
// ---------------------------------------------------------------------------

#[test]
fn ceiling_hit_is_true_at_and_above_the_15_nat_scale() {
    assert_eq!(PHI_NATS_SCALE, 15.0);
    for nats in [15.0, 15.000_000_1, 41.3, 276.2] {
        let doc = phi_honesty(
            Some(nats),
            Some(nats / 15.0),
            PHI_NATS_SCALE,
            PHI_WORKSPACE_METRIC_ID,
            PHI_FEDERATED_METRIC_ID,
            false,
            "measured",
            None,
            "test",
        );
        assert_eq!(doc["ceiling_hit"], true, "nats={nats} deve saturar");
        assert_eq!(doc["saturated"], true, "nats={nats} deve saturar");
        assert_eq!(doc["ceiling_nats"], 15.0);
    }
}

#[test]
fn ceiling_hit_is_false_below_the_scale_and_null_without_a_value() {
    for nats in [14.9999, 11.57, 6.25, 0.0] {
        let doc = phi_honesty(
            Some(nats),
            Some(nats / 15.0),
            PHI_NATS_SCALE,
            PHI_WORKSPACE_METRIC_ID,
            PHI_FEDERATED_METRIC_ID,
            false,
            "measured",
            None,
            "test",
        );
        assert_eq!(doc["ceiling_hit"], false, "nats={nats} não satura");
        assert_eq!(doc["saturated"], false);
    }
    let absent = phi_honesty(
        None,
        None,
        PHI_NATS_SCALE,
        PHI_WORKSPACE_METRIC_ID,
        PHI_FEDERATED_METRIC_ID,
        false,
        "absent",
        Some("no_causal_edges"),
        "test",
    );
    // Unknown is not "false": no value means no ceiling claim.
    assert!(absent["ceiling_hit"].is_null());
    assert!(absent["saturated"].is_null());
    assert_eq!(absent["reason"], "no_causal_edges");
}

// ---------------------------------------------------------------------------
// 2) metric identity / precedence
// ---------------------------------------------------------------------------

#[test]
fn phi_documents_declare_metric_identity_unit_and_canonical() {
    let ws = phi_honesty(
        Some(11.5),
        Some(0.766),
        PHI_NATS_SCALE,
        PHI_WORKSPACE_METRIC_ID,
        PHI_FEDERATED_METRIC_ID,
        false,
        "measured",
        None,
        "workspace causal",
    );
    assert_eq!(ws["metric_id"], PHI_WORKSPACE_METRIC_ID);
    assert_eq!(ws["canonical_metric_id"], PHI_FEDERATED_METRIC_ID);
    assert_eq!(ws["canonical"], PHI_FEDERATED_METRIC_ID);
    assert_eq!(ws["is_canonical"], false);
    assert_eq!(ws["unit"], "nats");
    assert_eq!(ws["scale"], "nats[0,15]");

    let fed = phi_honesty(
        Some(6.9),
        Some(0.46),
        PHI_NATS_SCALE,
        PHI_FEDERATED_METRIC_ID,
        PHI_FEDERATED_METRIC_ID,
        true,
        "real",
        None,
        "federated",
    );
    assert_eq!(fed["metric_id"], PHI_FEDERATED_METRIC_ID);
    assert_eq!(fed["is_canonical"], true);

    // Different estimators, never comparable by value.
    assert_ne!(ws["metric_id"], fed["metric_id"]);

    let precedence = phi_precedence(Some(false), Some(true));
    assert_eq!(precedence["canonical_metric_id"], PHI_FEDERATED_METRIC_ID);
    assert_eq!(precedence["mixing_allowed"], false);
    assert_eq!(precedence["saturated"][PHI_FEDERATED_METRIC_ID], true);
    assert_eq!(precedence["saturated"][PHI_WORKSPACE_METRIC_ID], false);
}

// ---------------------------------------------------------------------------
// 3) service-level: federated Φ saturation and identity
// ---------------------------------------------------------------------------

fn run_ticks(dir: &Path, body: &str, ticks: usize) -> (ServiceConfig, Value) {
    let live_path = dir.join("federation/dodecatiad_live.json");
    write_fixture(&live_path, body);
    let cfg = test_config(dir, live_path);
    let mut svc = WorkspaceService::start(cfg.clone()).expect("start");
    for _ in 0..ticks {
        let out = svc.tick();
        assert!(out.ok, "tick falhou: {:?}", out.error);
    }
    svc.finish("completed").expect("finish");
    drop(svc);
    let m = metrics(&cfg);
    (cfg, m)
}

#[test]
fn federated_phi_saturation_is_propagated_from_the_producer_flag() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let body = fixture_json(810, 15.0, true, Some(FIXTURE_MACHINE_ID));
    let (cfg, m) = run_ticks(tmp.path(), &body, 3);

    let fed = &m["domain"]["dodecatiad"]["phi"];
    assert_eq!(fed["metric_id"], PHI_FEDERATED_METRIC_ID);
    assert_eq!(fed["is_canonical"], true);
    assert_eq!(fed["unit"], "nats");
    assert_eq!(fed["ceiling_nats"], 15.0);
    assert_eq!(fed["ceiling_hit"], true);
    assert_eq!(fed["saturated"], true);
    assert_eq!(fed["producer_declared_saturated"], true);
    assert_eq!(fed["producer_source"], "integration_loop_phi_iit");
    assert_eq!(
        m["domain"]["phi_precedence"]["saturated"][PHI_FEDERATED_METRIC_ID],
        true
    );

    // Module metadata of every dodeca.* carries the same Φ identity.
    let conn = Connection::open(cfg.db_path()).expect("db");
    let sources: String = conn
        .query_row(
            "SELECT sources_json FROM workspace_snapshots ORDER BY cycle DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .expect("sources_json");
    let sources: Value = serde_json::from_str(&sources).expect("sources json");
    assert_eq!(sources["dodecatiad_live"]["phi_saturated"], true);
    assert_eq!(
        sources["dodecatiad_live"]["phi_metric_id"],
        PHI_FEDERATED_METRIC_ID
    );
}

#[test]
fn federated_phi_below_ceiling_is_not_saturated() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let body = fixture_json(811, 6.25, false, None);
    let (_, m) = run_ticks(tmp.path(), &body, 1);
    let fed = &m["domain"]["dodecatiad"]["phi"];
    assert_eq!(fed["nats"], 6.25);
    assert_eq!(fed["ceiling_hit"], false);
    assert_eq!(fed["saturated"], false);
    assert_eq!(fed["producer_declared_saturated"], false);
}

#[test]
fn workspace_phi_publication_is_internally_consistent_and_labelled() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let body = fixture_json(812, 6.25, false, None);
    let (_, m) = run_ticks(tmp.path(), &body, 3);
    let phi = &m["domain"]["phi"];
    assert_eq!(phi["metric_id"], PHI_WORKSPACE_METRIC_ID);
    assert_eq!(phi["canonical_metric_id"], PHI_FEDERATED_METRIC_ID);
    assert_eq!(phi["is_canonical"], false);
    assert_eq!(phi["unit"], "nats");
    assert_eq!(phi["ceiling_nats"], 15.0);
    // Whatever the measured value is, the flag must agree with it: a Φ at the
    // ceiling may never be published with `ceiling_hit=false`.
    if let Some(nats) = phi["nats"].as_f64() {
        if phi["status"] == "measured" {
            assert_eq!(
                phi["ceiling_hit"].as_bool(),
                Some(nats >= PHI_NATS_SCALE),
                "phi.nats={nats} inconsistente com ceiling_hit"
            );
            assert_eq!(phi["saturated"].as_bool(), Some(nats >= PHI_NATS_SCALE));
        }
    }
    assert_eq!(phi["precedence"]["mixing_allowed"], false);
    assert_eq!(m["domain"]["phi_precedence"]["mixing_allowed"], false);
    assert_eq!(m["domain"]["phi_precedence"]["canonical_metric_id"], PHI_FEDERATED_METRIC_ID);
}

// ---------------------------------------------------------------------------
// 4) machine_id: document wins, container hostname never identifies a machine
// ---------------------------------------------------------------------------

fn container_hostname() -> Option<String> {
    fs::read_to_string("/proc/sys/kernel/hostname")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

#[test]
fn machine_id_is_the_federated_document_one() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let body = fixture_json(820, 6.25, false, Some(FIXTURE_MACHINE_ID));
    let (cfg, m) = run_ticks(tmp.path(), &body, 3);

    assert_eq!(m["machine_id"], FIXTURE_MACHINE_ID);
    assert_eq!(m["machine_id_source"], "federated_document");
    assert_eq!(m["domain"]["run"]["machine_id"], FIXTURE_MACHINE_ID);
    assert_eq!(
        m["domain"]["run"]["machine_id_source"],
        "federated_document"
    );
    let origin = &m["domain"]["dodecatiad"]["origin"];
    assert_eq!(origin["machine_id"], FIXTURE_MACHINE_ID);
    assert_eq!(origin["machine_id_source"], "federated_document");
    // Legacy label is kept as declared (never rewritten as an id).
    assert_eq!(origin["machine"], FIXTURE_MACHINE_LABEL);

    // Every snapshot row carries it, and no row mixes machines.
    let conn = Connection::open(cfg.db_path()).expect("db");
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(DISTINCT machine_id) FROM workspace_snapshots",
            [],
            |r| r.get(0),
        )
        .expect("distinct machine_id");
    assert_eq!(n, 1);
    let stored: String = conn
        .query_row(
            "SELECT machine_id FROM workspace_snapshots ORDER BY cycle DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .expect("machine_id column");
    assert_eq!(stored, FIXTURE_MACHINE_ID);

    // Module metadata (`dodeca.*`) carries the identity as well.
    let module_meta: String = conn
        .query_row(
            "SELECT modules_json FROM workspace_snapshots ORDER BY cycle DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .expect("modules_json");
    let modules: Value = serde_json::from_str(&module_meta).expect("modules json");
    assert!(modules.get("dodeca.phi").is_some());
}

#[test]
fn dodeca_module_metadata_carries_machine_id_and_phi_identity() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let live_path = tmp.path().join("federation/dodecatiad_live.json");
    write_fixture(&live_path, &fixture_json(825, 15.0, true, Some(FIXTURE_MACHINE_ID)));
    let cfg = test_config(tmp.path(), live_path);
    let mut svc = WorkspaceService::start(cfg).expect("start");
    assert!(svc.tick().ok);
    {
        let meta = svc.ws.metadata.lock();
        let phi = meta.get("dodeca.phi").expect("dodeca.phi metadata");
        assert_eq!(phi["machine_id"], FIXTURE_MACHINE_ID);
        assert_eq!(phi["machine_id_source"], "federated_document");
        assert_eq!(phi["machine"], FIXTURE_MACHINE_LABEL);
        assert_eq!(phi["phi"]["metric_id"], PHI_FEDERATED_METRIC_ID);
        assert_eq!(phi["phi"]["unit"], "nats");
        assert_eq!(phi["phi"]["ceiling_hit"], true);
        assert_eq!(phi["phi"]["saturated"], true);
        assert_eq!(phi["provenance"]["machine_id"], FIXTURE_MACHINE_ID);
        assert_eq!(
            phi["provenance"]["container_hostname"].as_str(),
            container_hostname().as_deref()
        );
    }
}

#[test]
fn machine_id_fallback_is_stable_hardware_not_container_hostname() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let body = fixture_json(821, 6.25, false, None); // document declares no machine_id
    let (_, m) = run_ticks(tmp.path(), &body, 1);

    let local = local_machine_identity();
    match &local.id {
        Some(id) => {
            assert_eq!(m["machine_id"], id.as_str());
            assert_eq!(m["machine_id_source"], "local_stable_dmi");
            assert!(
                id.starts_with("omnimind-machine-v1:"),
                "machine_id deve ser derivado do hardware: {id}"
            );
        }
        None => {
            assert!(m["machine_id"].is_null());
            assert_eq!(m["machine_id_source"], "unavailable");
        }
    }
    if let Some(host) = container_hostname() {
        assert_ne!(
            m["machine_id"].as_str(),
            Some(host.as_str()),
            "hostname do container não pode ser machine_id"
        );
        // But it is still visible as a diagnostic.
        assert_eq!(m["container_hostname"], host);
        assert_eq!(
            m["domain"]["dodecatiad"]["origin"]["container_hostname"],
            host
        );
    }
    // The document declared a legacy label but no `machine_id`: that absence
    // is labelled, not invented.
    assert_eq!(
        m["domain"]["dodecatiad"]["origin"]["machine_source"],
        "document"
    );
    assert_eq!(
        m["domain"]["dodecatiad"]["origin"]["machine_id_source"],
        m["machine_id_source"]
    );
}

#[test]
fn snapshot_rows_persist_honest_phi_fields() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let body = fixture_json(830, 15.0, true, Some(FIXTURE_MACHINE_ID));
    let (cfg, m) = run_ticks(tmp.path(), &body, 3);
    assert_eq!(m["cycles_total"], 3);
    let conn = Connection::open(cfg.db_path()).expect("db");
    let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM workspace_snapshots", [], |r| r.get(0))
        .expect("rows");
    assert_eq!(rows, 3);
    let text: String = conn
        .query_row(
            "SELECT text_value FROM service_metrics ORDER BY cycle DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .expect("text_value");
    let v: Value = serde_json::from_str(&text).expect("text json");
    assert_eq!(v["phi_metric_id"], PHI_WORKSPACE_METRIC_ID);
    assert!(v.get("phi_ceiling_hit").is_some());
    assert_eq!(v["machine_id"], FIXTURE_MACHINE_ID);
    assert_eq!(v["machine_id_source"], "federated_document");
}

#[test]
fn service_json_declares_the_machine_identity_used() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let body = fixture_json(840, 6.25, false, None);
    let (cfg, _) = run_ticks(tmp.path(), &body, 1);
    let svc_json: Value = serde_json::from_str(
        &fs::read_to_string(cfg.state_dir.join("service.json")).expect("service.json"),
    )
    .expect("service json");
    assert!(svc_json.get("machine_id").is_some());
    assert!(svc_json.get("machine_id_source").is_some());
    assert!(svc_json.get("machine_id_basis").is_some());
    assert!(svc_json.get("container_hostname").is_some());
}
