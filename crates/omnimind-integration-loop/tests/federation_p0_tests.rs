// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Testes de regressão dos P0 da federação (`federation.rs`):
//!
//! 1. `machine_id` estável entre restarts e persistido em
//!    JSON/JSONL/SQLite/Parquet (nunca só hostname do container);
//! 2. Qdrant desligado por default **não abre socket**; se habilitado, vetor
//!    de zeros aborta com erro e jamais é enviado;
//! 3. writers deduplicados por `writer_id` — `writer_count_total` nunca conta
//!    o mesmo writer 2× e a coerência não nasce de duplicata.

use omnimind_integration_loop::federation::{
    read_federation_parquet_rows, resolve_machine_identity, FederationConfig,
    FederatedSnapshotStore, WriterSnapshot, ENV_ENABLE_QDRANT, MACHINE_ID_FILE,
};
use omnimind_integration_loop::MaterialScaleTracker;
use serde_json::{json, Map, Value};
use std::io::Read;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Serializa testes que mexem em `OMNIMIND_ENABLE_QDRANT` (env é do processo).
static ENV_LOCK: Mutex<()> = Mutex::new(());

fn fed_config(dir: &Path) -> FederationConfig {
    let fed_dir = dir.join("federation");
    FederationConfig {
        live_json_path: fed_dir.join("dodecatiad_live.json"),
        jsonl_path: fed_dir.join("dodecatiad_live.jsonl"),
        sqlite_path: fed_dir.join("dodecatiad_live.sqlite"),
        parquet_dir: fed_dir.join("parquet").join("dodecatiad_live"),
        qdrant_url: None,
        writer_id: "integration_loop".to_string(),
    }
}

fn fed_dir(cfg: &FederationConfig) -> PathBuf {
    cfg.live_json_path.parent().unwrap().to_path_buf()
}

fn sample_snapshot(writer_id: &str, phi: f64) -> WriterSnapshot {
    let mut houses = Map::new();
    houses.insert("phi".into(), json!(phi));
    houses.insert("phi_iit_normalized".into(), json!(phi));
    houses.insert("phi_iit_nats".into(), json!(phi * 15.0));
    houses.insert("psi".into(), json!(0.61));
    houses.insert("sigma".into(), json!(0.52));
    houses.insert("epsilon".into(), json!(0.31));
    houses.insert("lambda".into(), json!(0.75));
    houses.insert("omega".into(), json!(0.44));
    houses.insert("gamma".into(), json!(0.66));
    houses.insert("zeta".into(), json!(0.09));
    houses.insert("aleph".into(), json!(0.58));
    houses.insert("maat".into(), json!(0.72));
    houses.insert("axiom".into(), json!(0.4));
    houses.insert("kether".into(), json!(0.8));
    houses.insert("sigma_source".into(), json!("sigma_operational"));
    WriterSnapshot {
        writer_id: writer_id.to_string(),
        writer_role: "canonical_sovereign_writer".to_string(),
        timestamp_utc: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Micros, true),
        age_s: 0.0,
        status: "sovereign_soma_active".to_string(),
        houses,
        topology: Map::new(),
        phi_frameworks: Map::new(),
        temporal_internal_scale: Map::new(),
        score: 0.0,
        source_path: None,
    }
}

fn zero_house_snapshot() -> WriterSnapshot {
    let mut s = sample_snapshot("integration_loop", 0.0);
    s.houses = Map::new();
    s
}

fn read_json(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn hostname_of_this_host() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname")
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn sqlite_machine_ids(cfg: &FederationConfig) -> Vec<String> {
    let conn = rusqlite::Connection::open(&cfg.sqlite_path).unwrap();
    let mut stmt = conn
        .prepare("SELECT machine_id FROM dodecatiad_snapshots ORDER BY snapshot_id")
        .unwrap();
    stmt.query_map([], |r| r.get::<_, Option<String>>(0))
        .unwrap()
        .filter_map(Result::ok)
        .flatten()
        .collect()
}

/// Aceita uma conexão em até `timeout` (listener não bloqueante) e devolve a
/// requisição HTTP crua; `None` se nenhum cliente conectou.
fn accept_request(listener: TcpListener, timeout: Duration) -> Option<String> {
    let deadline = Instant::now() + timeout;
    loop {
        match listener.accept() {
            Ok((mut stream, _)) => {
                stream.set_read_timeout(Some(Duration::from_secs(1))).ok();
                let mut buf = [0u8; 8192];
                let n = stream.read(&mut buf).unwrap_or(0);
                return Some(String::from_utf8_lossy(&buf[..n]).to_string());
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if Instant::now() >= deadline {
                    return None;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(_) => return None,
        }
    }
}

fn http_body(req: &str) -> Value {
    let body = req.split("\r\n\r\n").nth(1).unwrap_or("{}");
    serde_json::from_str(body).unwrap_or_else(|_| json!({}))
}

// ---------------------------------------------------------------------------
// 1) machine_id estável/persistente
// ---------------------------------------------------------------------------

#[test]
fn machine_id_is_stable_across_restart_and_written_everywhere() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = fed_config(tmp.path());
    let scale = MaterialScaleTracker::new();

    let store = FederatedSnapshotStore::new(cfg.clone());
    let id1 = store.machine_id().to_string();
    assert!(id1.len() >= 16, "machine_id não pode ser trivial: {id1:?}");
    assert_ne!(
        id1,
        hostname_of_this_host(),
        "machine_id não pode ser só o hostname do container"
    );
    assert!(
        ["state_file", "env", "etc_machine_id", "generated"].contains(&store.machine.source.as_str()),
        "proveniência inesperada: {}",
        store.machine.source
    );

    for cycle in 1u64..=3 {
        let doc = store
            .write_live_snapshot(sample_snapshot("integration_loop", 0.1 * cycle as f64), cycle, &scale)
            .unwrap();
        assert_eq!(doc["machine_id"], id1.as_str());
        assert_eq!(doc["machine"]["id"], id1.as_str());
    }

    // Arquivo de identidade persistida.
    let id_file = fed_dir(&cfg).join(MACHINE_ID_FILE);
    let on_disk = std::fs::read_to_string(&id_file).unwrap().trim().to_string();
    assert_eq!(on_disk, id1, "arquivo machine_id deve conter o id resolvido");

    // JSON canônico, JSONL e SQLite.
    let json = read_json(&cfg.live_json_path);
    assert_eq!(json["machine_id"], id1.as_str());
    let jsonl = std::fs::read_to_string(&cfg.jsonl_path).unwrap();
    for line in jsonl.lines().filter(|l| !l.trim().is_empty()) {
        let v: Value = serde_json::from_str(line).unwrap();
        assert_eq!(v["machine_id"], id1.as_str(), "toda linha JSONL carrega machine_id");
    }
    let ids = sqlite_machine_ids(&cfg);
    assert_eq!(ids.len(), 3, "uma linha SQLite por ciclo");
    assert!(ids.iter().all(|v| v == &id1), "SQLite machine_id divergente: {ids:?}");

    // Parquet: coluna machine_id em toda part.
    let rows = read_federation_parquet_rows(&cfg.parquet_dir).unwrap();
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|r| r.machine_id == id1), "Parquet sem machine_id estável");

    // Restart: um novo store no mesmo state dir resolve o MESMO id.
    drop(store);
    let store2 = FederatedSnapshotStore::new(cfg.clone());
    assert_eq!(store2.machine_id(), id1, "machine_id deve sobreviver ao restart");
    let doc4 = store2
        .write_live_snapshot(sample_snapshot("integration_loop", 0.7), 4, &scale)
        .unwrap();
    assert_eq!(doc4["machine_id"], id1.as_str());
    let rows = read_federation_parquet_rows(&cfg.parquet_dir).unwrap();
    assert!(rows.iter().all(|r| r.machine_id == id1));
    assert_eq!(
        read_federation_parquet_rows(&cfg.parquet_dir).unwrap().len(),
        4
    );
}

#[test]
fn machine_id_file_is_authoritative_not_hostname() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = fed_config(tmp.path());
    let dir = fed_dir(&cfg);
    std::fs::create_dir_all(&dir).unwrap();
    let restored = "mid-restored-from-backup-0001";
    std::fs::write(dir.join(MACHINE_ID_FILE), format!("{restored}\n")).unwrap();

    let store = FederatedSnapshotStore::new(cfg.clone());
    assert_eq!(store.machine_id(), restored);
    assert_eq!(store.machine.source, "state_file");

    let doc = store
        .write_live_snapshot(sample_snapshot("integration_loop", 0.3), 1, &MaterialScaleTracker::new())
        .unwrap();
    assert_eq!(doc["machine_id"], restored);
    let rows = read_federation_parquet_rows(&cfg.parquet_dir).unwrap();
    assert_eq!(rows[0].machine_id, restored);
    assert_eq!(sqlite_machine_ids(&cfg), vec![restored.to_string()]);
}

// ---------------------------------------------------------------------------
// 2) Qdrant nunca obrigatório; zeros proibidos
// ---------------------------------------------------------------------------

#[test]
fn qdrant_disabled_by_default_opens_no_socket() {
    let _guard = ENV_LOCK.lock().unwrap();
    std::env::remove_var(ENV_ENABLE_QDRANT);

    let tmp = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();

    let mut cfg = fed_config(tmp.path());
    // Endpoint configurado, mas o gate está desligado: nada pode sair.
    cfg.qdrant_url = Some(format!("http://{addr}"));
    let store = FederatedSnapshotStore::new(cfg.clone());
    let scale = MaterialScaleTracker::new();
    for cycle in 1u64..=3 {
        let doc = store
            .write_live_snapshot(sample_snapshot("integration_loop", 0.2), cycle, &scale)
            .unwrap();
        assert_eq!(doc["parquet"]["status"], "ok");
        assert_eq!(doc["qdrant"]["enabled"], false);
        assert_eq!(doc["qdrant"]["status"], "disabled");
        assert_eq!(doc["qdrant"]["required"], false);
    }

    // O teste de socket: nenhuma conexão chegou ao endpoint.
    assert!(
        accept_request(listener, Duration::from_millis(250)).is_none(),
        "Qdrant desligado não pode abrir socket"
    );
}

#[test]
fn qdrant_enabled_aborts_on_zero_vector_and_sends_nothing() {
    let _guard = ENV_LOCK.lock().unwrap();
    std::env::set_var(ENV_ENABLE_QDRANT, "1");

    let tmp = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let mut cfg = fed_config(tmp.path());
    cfg.qdrant_url = Some(format!("http://{addr}"));
    let store = FederatedSnapshotStore::new(cfg.clone());

    // Casas vazias → vetor de 12 zeros → deve abortar, não enviar.
    let doc = store
        .write_live_snapshot(zero_house_snapshot(), 9, &MaterialScaleTracker::new())
        .unwrap();
    assert_eq!(doc["qdrant"]["enabled"], true);
    assert_eq!(doc["qdrant"]["status"], "error");
    let reason = doc["qdrant"]["reason"].as_str().unwrap_or("");
    assert!(
        reason.contains("nulo") || reason.contains("zeros"),
        "motivo deve denunciar vetor de zeros: {reason}"
    );
    assert!(
        accept_request(listener, Duration::from_millis(250)).is_none(),
        "vetor nulo não pode ser enviado"
    );

    std::env::remove_var(ENV_ENABLE_QDRANT);
}

#[test]
fn qdrant_enabled_posts_real_12_house_vector_when_configured() {
    let _guard = ENV_LOCK.lock().unwrap();
    std::env::set_var(ENV_ENABLE_QDRANT, "1");

    let tmp = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let mut cfg = fed_config(tmp.path());
    cfg.qdrant_url = Some(format!("http://{addr}"));
    let store = FederatedSnapshotStore::new(cfg.clone());

    let handle = std::thread::spawn(move || accept_request(listener, Duration::from_secs(3)));
    let doc = store
        .write_live_snapshot(sample_snapshot("integration_loop", 0.55), 11, &MaterialScaleTracker::new())
        .unwrap();
    let req = handle.join().unwrap().expect("dual-write habilitado deve conectar");
    assert_eq!(doc["qdrant"]["status"], "ok");
    assert_eq!(doc["qdrant"]["vector_dim"], 12);
    assert!(
        req.starts_with("PUT /collections/dodecatiad/points"),
        "path inesperado: {}",
        &req[..req.len().min(80)]
    );
    let body = http_body(&req);
    let vector = body["points"][0]["vector"].as_array().expect("vetor real");
    assert_eq!(vector.len(), 12, "vetor deve ter as 12 casas reais, não 4 zeros");
    assert!(vector.iter().any(|v| v.as_f64().unwrap_or(0.0) != 0.0));
    assert_eq!(body["points"][0]["payload"]["machine_id"], doc["machine_id"]);

    std::env::remove_var(ENV_ENABLE_QDRANT);
}

// ---------------------------------------------------------------------------
// 3) Deduplicação de writers / coerência honesta
// ---------------------------------------------------------------------------

#[test]
fn single_writer_is_not_duplicated_across_cycles() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = fed_config(tmp.path());
    let store = FederatedSnapshotStore::new(cfg.clone());
    let scale = MaterialScaleTracker::new();

    for cycle in 1u64..=3 {
        let doc = store
            .write_live_snapshot(sample_snapshot("integration_loop", 0.1 * cycle as f64), cycle, &scale)
            .unwrap();
        let pc = &doc["polyphonic_coherence"];
        assert_eq!(pc["writer_count_total"], 1, "1 writer real não pode contar 2 (ciclo {cycle})");
        assert_eq!(pc["writer_count_active"], 1);
        assert_eq!(pc["writer_count_stale"], 0);
        assert_eq!(
            pc["federation_state"], "single_thread_cohesion",
            "um único writer não é 'multiplicidade federada'"
        );
        // Coerência 1.0 aqui é a regra de 1 writer, não duplicata.
        assert_eq!(pc["coherence_full"], 1.0);
        assert_eq!(doc["writers"].as_object().unwrap().len(), 1);
    }

    let rows = read_federation_parquet_rows(&cfg.parquet_dir).unwrap();
    assert_eq!(rows.len(), 3);
    assert!(
        rows.iter().all(|r| r.writer_count == 1),
        "coluna writer_count deve ser 1 em todo ciclo: {:?}",
        rows.iter().map(|r| r.writer_count).collect::<Vec<_>>()
    );
}

#[test]
fn two_distinct_writers_are_counted_exactly_once_each() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = fed_config(tmp.path());
    let store = FederatedSnapshotStore::new(cfg.clone());
    let scale = MaterialScaleTracker::new();

    let doc1 = store
        .write_live_snapshot(sample_snapshot("integration_loop", 0.2), 1, &scale)
        .unwrap();
    assert_eq!(doc1["polyphonic_coherence"]["writer_count_total"], 1);

    let doc2 = store
        .write_live_snapshot(sample_snapshot("kernel_basal_pulse", 0.9), 2, &scale)
        .unwrap();
    assert_eq!(doc2["polyphonic_coherence"]["writer_count_total"], 2);
    assert_eq!(doc2["polyphonic_coherence"]["writer_count_active"], 2);
    assert_eq!(doc2["writers"].as_object().unwrap().len(), 2);
    assert_ne!(
        doc2["polyphonic_coherence"]["federation_state"],
        "single_thread_cohesion"
    );
    assert_eq!(
        read_federation_parquet_rows(&cfg.parquet_dir)
            .unwrap()
            .iter()
            .max_by_key(|r| r.cycle)
            .unwrap()
            .writer_count,
        2
    );

    // O mesmo writer reaparece no ciclo 3: atualiza, não soma.
    let doc3 = store
        .write_live_snapshot(sample_snapshot("integration_loop", 0.25), 3, &scale)
        .unwrap();
    assert_eq!(doc3["polyphonic_coherence"]["writer_count_total"], 2);
    assert_eq!(doc3["writers"].as_object().unwrap().len(), 2);
}

#[test]
fn rewriting_the_same_snapshot_in_one_cycle_counts_once() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = fed_config(tmp.path());
    let store = FederatedSnapshotStore::new(cfg.clone());
    let scale = MaterialScaleTracker::new();
    let snap = sample_snapshot("integration_loop", 0.4);

    let doc = store.write_live_snapshot(snap.clone(), 1, &scale).unwrap();
    assert_eq!(doc["polyphonic_coherence"]["writer_count_total"], 1);
    // Reenvio idêntico do mesmo writer no "mesmo" estado: continua 1.
    let doc_again = store.write_live_snapshot(snap, 1, &scale).unwrap();
    assert_eq!(doc_again["polyphonic_coherence"]["writer_count_total"], 1);
    assert_eq!(doc_again["writers"].as_object().unwrap().len(), 1);
}

// ---------------------------------------------------------------------------
// 4) Resolver público: arquivo > env; nunca hostname puro
// ---------------------------------------------------------------------------

#[test]
fn resolve_machine_identity_prefers_persisted_file_over_env_seed() {
    let tmp = tempfile::tempdir().unwrap();
    let state = tmp.path().join("fed_state");
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(state.join(MACHINE_ID_FILE), "mid-persisted-abc\n").unwrap();

    let guard = ENV_LOCK.lock().unwrap();
    let previous = std::env::var("OMNIMIND_MACHINE_ID").ok();
    std::env::set_var("OMNIMIND_MACHINE_ID", "mid-env-should-lose");
    let identity = resolve_machine_identity(&state);
    match previous {
        Some(v) => std::env::set_var("OMNIMIND_MACHINE_ID", v),
        None => std::env::remove_var("OMNIMIND_MACHINE_ID"),
    }
    drop(guard);

    assert_eq!(identity.id, "mid-persisted-abc");
    assert_eq!(identity.source, "state_file");
    assert_ne!(identity.id, identity.hostname);
}
