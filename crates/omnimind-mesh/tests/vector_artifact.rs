// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Vetor interno `z_464` publicado por ciclo: artefato JSON atômico, SQLite
//! (`mesh_vectors`), Parquet (`fixed_size_list<f64,464>`) e `metrics.json`.
//!
//! Cobre o contrato inteiro:
//!
//! - 464 valores finitos e não nulos, 15 normas de bloco, contratos fechados;
//! - `sha256.vector`/`sha256.payload` recalculados de forma independente
//!   (prefixo literal do workspace) batem com o publicado;
//! - round-trip JSON ↔ SQLite ↔ Parquet bit-exato;
//! - `sha256` estável depois de reinício de processo (`--once` e
//!   `--vector-sha` em processos separados);
//! - o artefato é aceito pela leitura que o workspace faz (ciclo + 464
//!   valores finitos) e o ciclo coincide com o de `mesh_cycles` — o que faz o
//!   workspace publicar `mesh.464d` com `is_mesh_internal_z=true`/`real`;
//! - `--status` expõe o vetor sem escrever nada.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use omnimind_mesh::parquet_lake;
use omnimind_mesh::service::{self, ServiceConfig};
use omnimind_mesh::store::{self, CycleRecord};
use omnimind_mesh::vector::{self, PublishedVector, VectorPayload};

/// Prefixos literais que o `omnimind-workspace-core` usa (contrato cruzado).
const WS_VECTOR_DOMAIN: &[u8] = b"omnimind-mesh-464d/vector/v1\0";
const WS_PAYLOAD_DOMAIN: &[u8] = b"omnimind-mesh-464d/payload/v1\0";

/// SHA-256 independente do vetor (prefixo literal do workspace).
fn ws_sha256_vector(v: &[f64]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(WS_VECTOR_DOMAIN);
    for x in v {
        h.update(x.to_le_bytes());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// SHA-256 independente de `cycle + vetor` (prefixo literal do workspace).
fn ws_sha256_payload(cycle: u64, v: &[f64]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(WS_PAYLOAD_DOMAIN);
    h.update(cycle.to_le_bytes());
    for x in v {
        h.update(x.to_le_bytes());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn run_service(dir: &Path, ticks: u64) -> service::RunSummary {
    std::env::remove_var("OMNI_MESH_ANCHOR_DB");
    let cfg = ServiceConfig {
        ticks,
        interval_ms: 5,
        state_dir: dir.to_path_buf(),
        ..Default::default()
    };
    service::run(&cfg).expect("serviço deve completar os ciclos")
}

fn artifact_path(dir: &Path) -> PathBuf {
    dir.join("mesh_z_464.json")
}

fn read_artifact(dir: &Path) -> PublishedVector {
    PublishedVector::read(&artifact_path(dir)).expect("artefato z_464 legível")
}

fn db_conn(dir: &Path) -> rusqlite::Connection {
    store::open_read_only(&dir.join("state.sqlite")).expect("DB read-only")
}

fn db_last_cycle(conn: &rusqlite::Connection) -> (String, u32, i64) {
    conn.query_row(
        "SELECT run_id, cycle, id FROM mesh_cycles ORDER BY id DESC LIMIT 1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .expect("mesh_cycles com linha")
}

fn assert_bitwise(a: &[f64], b: &[f64], what: &str) {
    assert_eq!(a.len(), b.len(), "{what}: dimensão");
    for (i, (x, y)) in a.iter().zip(b.iter()).enumerate() {
        assert_eq!(x.to_bits(), y.to_bits(), "{what}: índice {i} divergiu ({x} != {y})");
    }
}

// ---------------------------------------------------------------------------
// 1. Artefato real do ciclo
// ---------------------------------------------------------------------------

#[test]
fn cycle_publishes_real_464_vector_with_blocks_and_contracts() {
    let dir = tempfile::tempdir().unwrap();
    let summary = run_service(dir.path(), 1);
    assert_eq!(summary.cycles_total, 1);
    assert_eq!(summary.cycles_ok + summary.cycles_failed, 1);

    let art = read_artifact(dir.path());
    assert_eq!(art.schema.as_deref(), Some(vector::VECTOR_SCHEMA));
    assert_eq!(art.cycle, 1);
    assert_eq!(art.vector.len(), 464, "464 = 368 clínicos + 96 regulatórios");
    assert!(art.vector.iter().all(|v| v.is_finite()), "vetor com NaN/inf");
    let l2 = art.vector.iter().map(|x| x * x).sum::<f64>().sqrt();
    assert!(l2 > 0.0, "vetor todo zero não é estado real");
    // 368 + 96: as duas metades do vetor carregam energia.
    let clinical: f64 = art.vector[..368].iter().map(|x| x * x).sum::<f64>().sqrt();
    let regulatory: f64 = art.vector[368..].iter().map(|x| x * x).sum::<f64>().sqrt();
    assert!(clinical > 0.0, "blocos clínicos zerados");
    assert!(regulatory > 0.0, "blocos regulatórios zerados");

    // 15 normas por bloco, na ordem canônica.
    let canonical: Vec<&str> = omnimind_mesh::structure::blocks().iter().map(|b| b.name).collect();
    assert_eq!(canonical.len(), 15);
    let keys: Vec<&String> = art.block_norms.keys().collect();
    assert_eq!(keys.len(), 15, "normas por bloco incompletas");
    for name in &canonical {
        let got = art.block_norms.get(*name).copied().unwrap_or(f64::NAN);
        assert!(got.is_finite() && got >= 0.0, "norma do bloco {name} inválida");
    }

    // Contratos publicados e fechados.
    let contracts = art.contracts.expect("contratos no artefato");
    assert!(contracts.ok, "contratos do ciclo violados: {contracts:?}");
    assert!(contracts.res_n2 <= 1e-9);
    assert!(contracts.res_rc <= 1e-9);
    assert!(contracts.w_orth <= 1e-9);
    assert!(contracts.c_lipschitz <= 0.7 + 1e-12);

    // SHA-256 recalculado de forma independente.
    art.verify().expect("sha256 publicado confere");
    assert_eq!(art.sha256_vector.as_deref(), Some(ws_sha256_vector(&art.vector).as_str()));
    assert_eq!(
        art.sha256_payload.as_deref(),
        Some(ws_sha256_payload(art.cycle, &art.vector).as_str())
    );
    assert_eq!(vector::HASH_DOMAIN_VECTOR, WS_VECTOR_DOMAIN);
    assert_eq!(vector::HASH_DOMAIN_PAYLOAD, WS_PAYLOAD_DOMAIN);

    // Identidade byte a byte independente do parser de f64.
    assert!(art.vector_le_hex.is_some(), "artefato sem vector_f64_le_hex");
    assert!(art.hex_matches_values(), "hex não é o f64 LE dos valores");
    assert_eq!(art.vector_le_hex.as_ref().unwrap().len(), 464 * 16);
    assert_eq!(
        art.sha256_from_le_hex().as_deref(),
        art.sha256_vector.as_deref(),
        "sha256 dos bytes exatos ≠ sha256 publicado"
    );

    // O artefato é coerente com a linha de mesh_cycles e com mesh_vectors.
    let conn = db_conn(dir.path());
    let (run_id, cycle, cycle_id) = db_last_cycle(&conn);
    assert_eq!(u64::from(cycle), art.cycle);
    assert_eq!(art.cycle_id, Some(cycle_id as u64));
    assert_eq!(art.run_id.as_deref(), Some(run_id.as_str()));

    let (norm_s, blocks_json, vector_sha, vector_path): (f64, String, String, String) = conn
        .query_row(
            "SELECT norm_s, blocks_json, vector_sha256, vector_path
             FROM mesh_cycles ORDER BY id DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert!((l2 - norm_s).abs() <= 1e-9, "norm_s publicada ≠ ‖z‖ do artefato");
    assert_eq!(vector_sha, ws_sha256_vector(&art.vector));
    assert_eq!(vector_path, artifact_path(dir.path()).display().to_string());
    let blocks: BTreeMap<String, f64> = serde_json::from_str(&blocks_json).unwrap();
    for (name, published) in &blocks {
        let from_vector = art.block_norms.get(name).expect("bloco no artefato");
        assert!(
            (from_vector - published).abs() <= 1e-12,
            "norma do bloco {name}: artefato {from_vector} ≠ mesh_cycles {published}"
        );
    }

    // machine_id é identidade de hardware, não hostname.
    let machine_id = art.machine_id.clone().expect("machine_id");
    assert!(machine_id.starts_with("omnimind-machine-v1:"), "machine_id: {machine_id}");
    assert_eq!(machine_id.len(), "omnimind-machine-v1:".len() + 32);

    // metrics.json → domain.vector.
    let metrics: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(summary.metrics_path).unwrap()).unwrap();
    let v = &metrics["domain"]["vector"];
    assert_eq!(v["published"], true);
    assert_eq!(v["cycle"], 1);
    assert_eq!(v["dim"], 464);
    assert_eq!(v["path"], artifact_path(dir.path()).display().to_string());
    assert_eq!(v["sha256"]["vector"], ws_sha256_vector(&art.vector));
    assert_eq!(v["sha256"]["payload"], ws_sha256_payload(1, &art.vector));
    assert_eq!(v["norms"]["l2"].as_f64().unwrap().to_bits(), l2.to_bits());
    assert!(
        metrics["status"] == "operational" || metrics["status"] == "degraded",
        "status inesperado: {}",
        metrics["status"]
    );
}

// ---------------------------------------------------------------------------
// 2. Round-trip JSON ↔ SQLite ↔ Parquet
// ---------------------------------------------------------------------------

#[test]
fn vector_roundtrips_through_sqlite_and_parquet_bit_exact() {
    let dir = tempfile::tempdir().unwrap();
    run_service(dir.path(), 1);
    let art = read_artifact(dir.path());
    let conn = db_conn(dir.path());

    // SQLite: mesh_vectors guarda o mesmo vetor e o mesmo sha.
    let stored = store::latest_vector(&conn).unwrap().expect("linha em mesh_vectors");
    assert_eq!(stored.dim, 464);
    assert_eq!(stored.vector.len(), 464);
    assert_bitwise(&stored.vector, &art.vector, "SQLite ↔ JSON");
    assert_eq!(stored.sha256, ws_sha256_vector(&art.vector));
    assert_eq!(stored.payload_sha256, ws_sha256_payload(art.cycle, &art.vector));
    assert!(stored.sha_matches(), "sha gravado não é o do vetor gravado");
    assert_eq!(u64::from(stored.cycle), art.cycle);
    assert_eq!(stored.cycle_id, art.cycle_id.unwrap() as i64);
    assert_eq!(stored.blocks.len(), 15);
    assert_eq!(stored.contracts["ok"], true);
    assert_eq!(stored.machine_id, art.machine_id.clone().unwrap());
    assert_eq!(stored.artifact_path, artifact_path(dir.path()).display().to_string());

    // Parquet: coluna fixed_size_list<f64,464>, bit-exata e com o mesmo sha.
    let partitions = parquet_lake::read_all(dir.path()).unwrap();
    let last: &CycleRecord = partitions.last().expect("partição do ciclo");
    let parquet_vector = last.vector.as_ref().expect("coluna vector na partição");
    assert_eq!(parquet_vector.len(), 464);
    assert_bitwise(parquet_vector, &art.vector, "Parquet ↔ JSON");
    assert_eq!(
        last.vector_sha256.as_deref(),
        Some(ws_sha256_vector(&art.vector).as_str())
    );
}

// ---------------------------------------------------------------------------
// 3. sha256 estável em reinício de processo
// ---------------------------------------------------------------------------

#[test]
fn sha256_is_stable_across_process_restart() {
    let dir = tempfile::tempdir().unwrap();
    let bin = env!("CARGO_BIN_EXE_omnimind-mesh-service");
    let state = dir.path();

    // Processo 1: um ciclo real.
    let out1 = Command::new(bin)
        .args(["--once", "--state-dir"])
        .arg(state)
        .output()
        .expect("binário do serviço");
    assert!(
        out1.status.success(),
        "primeiro --once falhou: {}",
        String::from_utf8_lossy(&out1.stderr)
    );
    let art1 = read_artifact(state);
    let sha1 = art1.sha256_vector.clone().unwrap();
    let (run1, cycle1, _) = db_last_cycle(&db_conn(state));
    assert_eq!(art1.cycle, u64::from(cycle1));

    // `--vector-sha` num processo novo: mesmo sha, sem escrever.
    let out_hash = Command::new(bin)
        .args(["--vector-sha"])
        .arg(artifact_path(state))
        .output()
        .expect("binário do serviço");
    assert!(out_hash.status.success());
    let hash_doc: serde_json::Value =
        serde_json::from_slice(&out_hash.stdout).expect("JSON do --vector-sha");
    assert_eq!(hash_doc["sha256"]["vector"], sha1);
    assert_eq!(hash_doc["sha256"]["payload"], art1.sha256_payload.clone().unwrap());
    assert_eq!(hash_doc["dim"], 464);
    assert_eq!(hash_doc["cycle"], art1.cycle);
    assert_eq!(hash_doc["verified"], true);
    assert_eq!(hash_doc["writes"], 0);

    // Processo 2: novo run (ciclo volta a 1); o vetor do run 1 continua
    // íntegro no banco e no Parquet, com o mesmo sha256.
    let out2 = Command::new(bin)
        .args(["--once", "--state-dir"])
        .arg(state)
        .output()
        .expect("binário do serviço");
    assert!(out2.status.success());
    let art2 = read_artifact(state);
    let (run2, cycle2, _) = db_last_cycle(&db_conn(state));
    assert_ne!(run1, run2, "o segundo --once tem de ser um run novo");
    assert_eq!(art2.cycle, u64::from(cycle2));
    art2.verify().expect("artefato do segundo run confere");

    // O run 1 gravado antes do restart continua verificável byte a byte.
    let conn = db_conn(state);
    let stored1 = store::vector_for_cycle(&conn, &run1, cycle1)
        .unwrap()
        .expect("vetor do run 1 preservado");
    assert_eq!(stored1.sha256, sha1, "sha256 mudou após restart");
    assert!(stored1.sha_matches());
    assert_eq!(ws_sha256_vector(&stored1.vector), sha1);
    assert_eq!(stored1.cycle_id, art1.cycle_id.unwrap() as i64);
    let partitions = parquet_lake::read_all(state).unwrap();
    let partition1 = partitions
        .iter()
        .find(|r| r.run_id == run1 && r.cycle == cycle1)
        .expect("partição do run 1");
    assert_bitwise(
        partition1.vector.as_ref().expect("vetor do run 1"),
        &stored1.vector,
        "Parquet do run 1 ↔ SQLite",
    );

    // Dois vetores diferentes (ciclos diferentes) ⇒ hashes diferentes.
    assert_ne!(art2.sha256_vector.clone().unwrap(), sha1);
}

// ---------------------------------------------------------------------------
// 4. Contrato de leitura do workspace (`is_mesh_internal_z=true`)
// ---------------------------------------------------------------------------

/// Reproduz `mesh_read_published_vector` do workspace (objeto com `cycle` e
/// `vector`, 464 f64 finitos).
fn workspace_read_vector(path: &Path) -> Result<(Vec<f64>, Option<u64>), String> {
    let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let root: serde_json::Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let obj = root.as_object().ok_or("não é objeto")?;
    let cycle = obj.get("cycle").and_then(|v| v.as_u64());
    let arr = obj
        .get("vector")
        .or_else(|| obj.get("z"))
        .or_else(|| obj.get("values"))
        .and_then(|v| v.as_array())
        .ok_or("sem vector")?;
    let mut values = Vec::with_capacity(arr.len());
    for (i, v) in arr.iter().enumerate() {
        let x = v.as_f64().ok_or_else(|| format!("índice {i} não é número"))?;
        if !x.is_finite() {
            return Err(format!("índice {i} não finito"));
        }
        values.push(x);
    }
    if values.len() != 464 {
        return Err(format!("{} dimensões", values.len()));
    }
    Ok((values, cycle))
}

#[test]
fn workspace_reader_accepts_artifact_for_current_cycle() {
    let dir = tempfile::tempdir().unwrap();
    run_service(dir.path(), 2);

    // O que o workspace lê: último ciclo do banco (não o metrics.json).
    let conn = db_conn(dir.path());
    let (_, db_cycle, _) = db_last_cycle(&conn);

    // Descoberta do artefato como o workspace faz: <mesh_dir>/mesh_z_464.json.
    let path = dir.path().join("mesh_z_464.json");
    assert!(path.is_file(), "workspace não acharia o artefato");
    let (values, artifact_cycle) = workspace_read_vector(&path).expect("leitura do workspace");
    assert_eq!(values.len(), 464);

    // Sem staleness: ciclo do artefato == ciclo da DB ⇒ vetor interno aceito.
    assert_eq!(artifact_cycle, Some(u64::from(db_cycle)));
    assert_eq!(
        ws_sha256_vector(&values),
        read_artifact(dir.path()).sha256_vector.unwrap(),
        "workspace recalcularia outro sha256"
    );

    // É este o critério que publica `is_mesh_internal_z=true`/`status=real`:
    // artefato presente, 464 valores, ciclo corrente, malha operational.
    let status: String = conn
        .query_row(
            "SELECT status FROM mesh_cycles ORDER BY id DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let contracts_ok: i64 = conn
        .query_row(
            "SELECT contracts_ok FROM mesh_cycles ORDER BY id DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(
        status == "operational" || status == "degraded",
        "status inesperado: {status}"
    );
    assert_eq!(contracts_ok, 1);
    let is_internal_z = artifact_cycle == Some(u64::from(db_cycle)) && values.len() == 464;
    assert!(is_internal_z, "workspace marcaria is_mesh_internal_z=false");
}

// ---------------------------------------------------------------------------
// 5. `--status` expõe o vetor sem escrever
// ---------------------------------------------------------------------------

#[test]
fn status_reports_vector_and_is_read_only() {
    let dir = tempfile::tempdir().unwrap();
    let summary = run_service(dir.path(), 2);
    let art = read_artifact(dir.path());
    let db = dir.path().join("state.sqlite");

    let mtime_db = fs::metadata(&db).unwrap().modified().unwrap();
    let mtime_art = fs::metadata(artifact_path(dir.path())).unwrap().modified().unwrap();
    let entries_before: Vec<String> = {
        let mut v: Vec<String> = fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        v.sort();
        v
    };

    let status = service::read_status(dir.path());
    assert_eq!(status["read_only"], true);
    assert_eq!(status["writes"], 0);
    let v = &status["vector"];
    assert_eq!(v["published"], true, "status: {v}");
    assert_eq!(v["dim"], 464);
    assert_eq!(v["cycle"], art.cycle);
    assert_eq!(v["sha256"]["artifact"], art.sha256_vector.clone().unwrap());
    assert_eq!(v["sha256"]["db"], art.sha256_vector.clone().unwrap());
    assert_eq!(v["sha256"]["artifact_self_verified"], true);
    assert_eq!(v["sha256"]["db_matches_artifact"], true);
    assert_eq!(v["cycles"]["artifact_matches_db"], true);
    assert_eq!(v["blocks"], 15);
    assert_eq!(status["db"]["tables"]["mesh_vectors"], 2);

    // Nada foi escrito nem tocado.
    let entries_after: Vec<String> = {
        let mut v: Vec<String> = fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        v.sort();
        v
    };
    assert_eq!(entries_before, entries_after, "--status criou/apagou arquivo");
    assert_eq!(fs::metadata(&db).unwrap().modified().unwrap(), mtime_db);
    assert_eq!(
        fs::metadata(artifact_path(dir.path())).unwrap().modified().unwrap(),
        mtime_art
    );
    assert!(!dir.path().join("state.sqlite-wal").exists());
    assert!(!dir.path().join("state.sqlite-shm").exists());
    assert_eq!(summary.cycles_total, 2);
}

// ---------------------------------------------------------------------------
// 6. Validação do payload (nada de vetor inventado)
// ---------------------------------------------------------------------------

#[test]
fn payload_validation_rejects_wrong_vectors() {
    let mut blocks = BTreeMap::new();
    for spec in omnimind_mesh::structure::blocks() {
        blocks.insert(spec.name.to_string(), 1.0);
    }
    let machine = vector::machine_identity();
    let dir = tempfile::tempdir().unwrap();
    let contracts = vector::VectorContracts {
        res_n2: 0.0,
        res_rc: 0.0,
        w_orth: 1e-15,
        norm_ratio: 1.0,
        n2_dev: 0.0,
        r2_dev: 0.0,
        c_fixed_point: 0.0,
        c_lipschitz: 0.7,
        ok: true,
    };
    // 463 valores é rejeitado.
    assert!(VectorPayload::new(
        1,
        "run",
        1.0,
        &machine,
        "R",
        vec![0.1; 463],
        blocks.clone(),
        1.0,
        1.0,
        contracts,
        omnimind_mesh::loss::neutral(),
        dir.path(),
    )
    .is_err());
    // NaN é rejeitado.
    let mut with_nan = vec![0.1; 464];
    with_nan[7] = f64::NAN;
    assert!(VectorPayload::new(
        1, "run", 1.0, &machine, "R", with_nan, blocks.clone(), 1.0, 1.0, contracts,
        omnimind_mesh::loss::neutral(), dir.path(),
    )
    .is_err());
    // Bloco faltando é rejeitado.
    let mut missing = blocks.clone();
    missing.remove("lacan");
    assert!(VectorPayload::new(
        1,
        "run",
        1.0,
        &machine,
        "R",
        vec![0.1; 464],
        missing,
        1.0,
        1.0,
        contracts,
        omnimind_mesh::loss::neutral(),
        dir.path(),
    )
    .is_err());
    // 464 valores finitos passam e publicam atomicamente.
    let payload = VectorPayload::new(
        1,
        "run",
        1.0,
        &machine,
        "R",
        vec![0.1; 464],
        blocks,
        1.0,
        1.0,
        contracts,
        omnimind_mesh::loss::neutral(),
        dir.path(),
    )
    .expect("payload válido");
    let path = payload.write(dir.path()).unwrap();
    let back = PublishedVector::read(&path).unwrap();
    assert_eq!(back.vector.len(), 464);
    back.verify().unwrap();
    assert_eq!(back.sha256_vector.unwrap(), ws_sha256_vector(&vec![0.1; 464]));
    assert!(!dir.path().join("mesh_z_464.json.tmp").exists());
}
