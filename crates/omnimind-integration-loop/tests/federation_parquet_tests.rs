// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Testes da escrita Parquet da federação Dodecatíade no IntegrationLoop.
//!
//! Cobrem: 3 ciclos → ≥3 parts `.parquet` no state dir; schema estável e
//! versionado; round-trip completo (leitura de volta por
//! `read_live_cache_parquet_first` e por `read_federation_parquet_rows`);
//! `provenance=machine`; degradação com motivo quando a escrita falha; e
//! Qdrant opcional (`qdrant_url=None` nunca é requisito).

use omnimind_integration_loop as il;
use il::federation::{
    federation_parquet_files, federation_parquet_schema, read_federation_parquet_rows,
    FederationConfig, FederationParquetRow, FederatedSnapshotStore, WriterSnapshot,
    FEDERATION_PARQUET_COLLECTION, FEDERATION_PARQUET_PROVENANCE,
    FEDERATION_PARQUET_SCHEMA_VERSION, FEDERATION_PARQUET_VECTOR_DIM,
};
use il::loop_engine::{IntegrationLoop, IntegrationLoopConfig};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

fn fed_config(dir: &Path) -> FederationConfig {
    let fed_dir = dir.join("federation");
    FederationConfig {
        live_json_path: fed_dir.join("dodecatiad_live.json"),
        jsonl_path: fed_dir.join("dodecatiad_live.jsonl"),
        sqlite_path: fed_dir.join("dodecatiad_live.sqlite"),
        parquet_dir: fed_dir.join("parquet").join(FEDERATION_PARQUET_COLLECTION),
        qdrant_url: None,
        writer_id: "integration_loop".to_string(),
    }
}

fn sample_snapshot(phi: f64) -> WriterSnapshot {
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
        writer_id: "integration_loop".to_string(),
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

fn parquet_file_count(dir: &Path) -> usize {
    federation_parquet_files(dir)
        .into_iter()
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("parquet"))
        .count()
}

/// Abre uma part e devolve o schema Arrow persistido (nomes, tipos, nulidade).
fn persisted_schema(path: &Path) -> arrow::datatypes::Schema {
    let file = std::fs::File::open(path).unwrap();
    let builder =
        parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder::try_new(file).unwrap();
    builder.schema().as_ref().clone()
}

#[test]
fn three_cycles_write_three_parquet_parts_with_stable_schema() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = fed_config(tmp.path());
    let store = FederatedSnapshotStore::new(cfg.clone());
    let scale = il::MaterialScaleTracker::new();

    for cycle in 1u64..=3 {
        let doc = store
            .write_live_snapshot(sample_snapshot(0.1 * cycle as f64), cycle, &scale)
            .unwrap();
        assert_eq!(doc["parquet"]["status"], "ok", "ciclo {cycle} deve gravar parquet");
        let path = doc["parquet"]["path"].as_str().unwrap();
        assert!(Path::new(path).is_file(), "part do ciclo {cycle} deve existir");
    }

    let files = federation_parquet_files(&cfg.parquet_dir);
    assert!(files.len() >= 3, "3 ciclos devem gerar >=3 parts (got {})", files.len());
    assert_eq!(parquet_file_count(&cfg.parquet_dir), files.len());
    for f in &files {
        assert_eq!(f.extension().and_then(|e| e.to_str()), Some("parquet"));
        assert!(
            f.parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with("dt="))
                .unwrap_or(false),
            "part deve estar em partição dt=: {}",
            f.display()
        );
    }

    // Schema estável: colunas obrigatórias, tipos e nulidade.
    let schema = persisted_schema(&files[0]);
    let expected = federation_parquet_schema();
    assert_eq!(
        schema.fields().iter().map(|f| f.name().clone()).collect::<Vec<_>>(),
        expected.fields().iter().map(|f| f.name().clone()).collect::<Vec<_>>(),
        "ordem e nomes das colunas devem ser estáveis"
    );
    for name in [
        "cycle",
        "ts",
        "houses_json",
        "writer_id",
        "build",
        "provenance",
        "schema_version",
    ] {
        assert!(schema.index_of(name).is_ok(), "coluna obrigatória ausente: {name}");
    }
    let phi = schema.field_with_name("phi").unwrap();
    assert_eq!(phi.data_type(), &arrow::datatypes::DataType::Float64);
    assert!(phi.is_nullable(), "phi é opcional ('quando houver')");
    assert_eq!(
        schema.field_with_name("cycle").unwrap().data_type(),
        &arrow::datatypes::DataType::Int64
    );
    assert!(!schema.field_with_name("provenance").unwrap().is_nullable());

    // Round-trip pela leitura nativa (schema da federação).
    let rows = read_federation_parquet_rows(&cfg.parquet_dir).unwrap();
    assert_eq!(rows.len(), 3, "uma linha por ciclo");
    for (i, row) in rows.iter().enumerate() {
        let cycle = (i + 1) as u64;
        assert_eq!(row.cycle, cycle);
        assert_eq!(row.schema_version, FEDERATION_PARQUET_SCHEMA_VERSION);
        assert_eq!(row.provenance, FEDERATION_PARQUET_PROVENANCE);
        assert_eq!(row.provenance, "machine");
        assert_eq!(row.writer_id, "integration_loop");
        assert_eq!(row.canonical_source, "integration_loop");
        assert!(row.canonical);
        assert!(!row.build.is_empty());
        assert_eq!(row.vector.len(), FEDERATION_PARQUET_VECTOR_DIM);
        assert!((row.phi.unwrap() - 0.1 * cycle as f64).abs() < 1e-12);
        assert!((row.sigma.unwrap() - 0.52).abs() < 1e-12);
        assert!((row.epsilon.unwrap() - 0.31).abs() < 1e-12);
        let houses: Value = serde_json::from_str(&row.houses_json).unwrap();
        assert!(houses["phi_iit_nats"].as_f64().unwrap() > 0.0);
        assert_eq!(row.houses_count as usize, houses.as_object().unwrap().len());
        assert!(!row.ts.is_empty(), "ts sempre preenchido");
    }

    // Cada part tem exatamente 1 linha (partição por ciclo).
    for f in &files {
        let file = std::fs::File::open(f).unwrap();
        let builder =
            parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder::try_new(file).unwrap();
        assert_eq!(builder.metadata().file_metadata().num_rows(), 1);
    }
}

#[test]
fn read_live_cache_parquet_first_reads_back_federation_lake() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = fed_config(tmp.path());
    let store = FederatedSnapshotStore::new(cfg.clone());
    let scale = il::MaterialScaleTracker::new();

    // Antes de qualquer ciclo: sem part → None (não inventa dado).
    assert!(store.read_live_cache_parquet_first().is_none());

    for cycle in 1u64..=3 {
        store
            .write_live_snapshot(sample_snapshot(0.2), cycle, &scale)
            .unwrap();
    }

    let loaded = store
        .read_live_cache_parquet_first()
        .expect("leitura parquet-first deve carregar o lake da federação");
    assert_eq!(loaded.len(), 3);
    let mut cycles: Vec<u64> = loaded
        .records()
        .iter()
        .map(|r| r.payload["cycle"].as_u64().unwrap())
        .collect();
    cycles.sort_unstable();
    assert_eq!(cycles, vec![1, 2, 3]);
    assert!(loaded
        .records()
        .iter()
        .all(|r| r.collection == FEDERATION_PARQUET_COLLECTION));
    assert!(loaded
        .records()
        .iter()
        .all(|r| r.payload["provenance"] == "machine"));
    assert!(loaded
        .records()
        .iter()
        .all(|r| r.vector.len() == FEDERATION_PARQUET_VECTOR_DIM));

    let last = store.read_last_live_parquet_row().unwrap();
    assert_eq!(last.cycle, 3);
    assert_eq!(last.schema_version, FEDERATION_PARQUET_SCHEMA_VERSION);
}

#[test]
fn loop_writes_one_parquet_part_per_cycle_end_to_end() {
    let tmp = tempfile::tempdir().unwrap();
    let mut loop_cfg = IntegrationLoopConfig::default();
    loop_cfg.state_dir = tmp.path().join("loop");
    loop_cfg.federation = fed_config(tmp.path());
    loop_cfg.basal_pulse_paths.clear();
    let parquet_dir = loop_cfg.federation.parquet_dir.clone();
    let live_json = loop_cfg.federation.live_json_path.clone();

    let mut lp = IntegrationLoop::new(loop_cfg);
    let results = lp.run_n_cycles(3);
    assert_eq!(results.len(), 3);
    assert!(results.iter().all(|r| r.success));

    let files = federation_parquet_files(&parquet_dir);
    assert!(
        files.len() >= 3,
        "o loop deve gravar uma part por ciclo (got {})",
        files.len()
    );

    let rows = read_federation_parquet_rows(&parquet_dir).unwrap();
    assert!(rows.len() >= 3);
    let cycles: Vec<u64> = rows.iter().map(|r| r.cycle).collect();
    assert!(cycles.contains(&1) && cycles.contains(&2) && cycles.contains(&3));
    assert!(rows.iter().all(|r| r.provenance == "machine"));
    assert!(rows.iter().all(|r| r.houses_count >= 12));
    // Casas reais da máquina: sigma_source presente no houses_json do loop.
    let last = rows.iter().max_by_key(|r| r.cycle).unwrap();
    let houses = last.houses();
    assert!(houses.get("sigma_source").is_some());
    assert!(houses["phi_iit_nats"].as_f64().unwrap().is_finite());

    let doc: Value =
        serde_json::from_str(&std::fs::read_to_string(&live_json).unwrap()).unwrap();
    assert_eq!(doc["parquet"]["status"], "ok");
    assert_eq!(doc["parquet"]["qdrant_required"], false);
    let doc_path = PathBuf::from(doc["parquet"]["path"].as_str().unwrap());
    assert!(doc_path.is_file());
}

#[test]
fn parquet_write_failure_marks_degraded_with_reason() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = fed_config(tmp.path());
    // Um arquivo regular no lugar do diretório força a falha de escrita.
    std::fs::create_dir_all(cfg.parquet_dir.parent().unwrap()).unwrap();
    std::fs::write(&cfg.parquet_dir, b"not-a-directory").unwrap();
    let store = FederatedSnapshotStore::new(cfg.clone());
    let scale = il::MaterialScaleTracker::new();

    let doc = store.write_live_snapshot(sample_snapshot(0.3), 7, &scale).unwrap();
    assert_eq!(doc["parquet"]["status"], "degraded");
    assert!(
        doc["parquet"]["reason"].as_str().unwrap_or("").len() > 4,
        "motivo da degradação deve ser explícito"
    );
    assert_eq!(doc["parquet"]["rows_written"], 0);
    // O caminho canônico (JSON) continua íntegro.
    assert!(cfg.live_json_path.is_file());
    assert_eq!(doc["canonical_source"], "integration_loop");
    assert!(store.read_live_cache_parquet_first().is_none());
}

#[test]
fn qdrant_is_optional_and_never_required() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = fed_config(tmp.path());
    assert!(cfg.qdrant_url.is_none());
    assert!(
        FederationConfig::default().qdrant_url.is_none(),
        "default nativo nunca exige Qdrant"
    );
    let store = FederatedSnapshotStore::new(cfg.clone());
    let scale = il::MaterialScaleTracker::new();
    for cycle in 1u64..=3 {
        let doc = store
            .write_live_snapshot(sample_snapshot(0.4), cycle, &scale)
            .unwrap();
        assert_eq!(doc["parquet"]["status"], "ok");
        assert_eq!(doc["parquet"]["qdrant_required"], false);
    }
    assert!(parquet_file_count(&cfg.parquet_dir) >= 3);
}

/// Evidência de leitura de volta sobre um state dir vivo (smoke):
///
/// ```text
/// OMNIMIND_FEDERATION_STATE_DIR=/tmp/omnimind/run/integration-loop \
///   cargo test -p omnimind-integration-loop --test federation_parquet_tests \
///   -- --ignored --nocapture read_back_live_state_dir
/// ```
#[test]
#[ignore = "lê um state dir vivo; rodado explicitamente no smoke"]
fn read_back_live_state_dir() {
    let state_dir = std::env::var("OMNIMIND_FEDERATION_STATE_DIR")
        .expect("defina OMNIMIND_FEDERATION_STATE_DIR para o smoke");
    let parquet_dir = PathBuf::from(&state_dir)
        .join("federation")
        .join("parquet")
        .join(FEDERATION_PARQUET_COLLECTION);
    let files = federation_parquet_files(&parquet_dir);
    println!("lake_dir={} parts={}", parquet_dir.display(), files.len());
    for f in &files {
        println!("part={} bytes={}", f.display(), std::fs::metadata(f).unwrap().len());
    }
    assert!(!files.is_empty(), "smoke exige parts parquet no state dir");

    // Schema real persistido na part do state dir vivo.
    {
        let file = std::fs::File::open(&files[0]).unwrap();
        let builder =
            parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder::try_new(file).unwrap();
        let meta = builder.metadata().file_metadata();
        println!("rows_in_part={}", meta.num_rows());
        for field in builder.schema().fields() {
            println!(
                "col={} type={:?} nullable={}",
                field.name(),
                field.data_type(),
                field.is_nullable()
            );
        }
    }

    let cfg = fed_config(Path::new(&state_dir));
    let store = FederatedSnapshotStore::new(cfg);
    let rows = store.read_live_parquet_rows().unwrap();
    println!("rows={}", rows.len());
    for r in &rows {
        println!(
            "cycle={} ts={} phi={:?} psi={:?} sigma={:?} epsilon={:?} writer_id={} build={} machine_id={} provenance={}",
            r.cycle, r.ts, r.phi, r.psi, r.sigma, r.epsilon, r.writer_id, r.build, r.machine_id, r.provenance
        );
    }
    assert!(rows.len() >= 3, "smoke de 3 ciclos exige >=3 linhas");
    assert!(rows.iter().all(|r| r.provenance == "machine"));
    assert!(rows.iter().all(|r| !r.machine_id.is_empty() && r.machine_id != "unknown"));
    assert!(rows.iter().all(|r| !r.ts.is_empty()));
    assert!(rows.iter().any(|r| r.phi.is_some()));

    let loaded = store
        .read_live_cache_parquet_first()
        .expect("read_live_cache_parquet_first deve ler o lake vivo");
    println!("parquet_first_records={}", loaded.len());
    assert!(loaded.len() >= 3);
}

/// Garante que a linha também sobrevive a serialização JSON (`payload`).
#[test]
fn row_payload_roundtrips_through_json() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = fed_config(tmp.path());
    let store = FederatedSnapshotStore::new(cfg.clone());
    let scale = il::MaterialScaleTracker::new();
    store.write_live_snapshot(sample_snapshot(0.5), 1, &scale).unwrap();
    let row: FederationParquetRow = store.read_live_parquet_rows().unwrap().remove(0);
    let encoded = serde_json::to_string(&row).unwrap();
    let decoded: FederationParquetRow = serde_json::from_str(&encoded).unwrap();
    assert_eq!(decoded, row);
    let payload = row.payload();
    assert_eq!(payload["cycle"], 1);
    assert!(payload["houses"]["sigma"].as_f64().is_some());
}
