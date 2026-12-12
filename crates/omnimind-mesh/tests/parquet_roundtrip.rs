// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Round-trip Parquet de partições de ciclo (escrita → leitura), nulos,
//! layout `dt=.../run=...` e varredura por footers.

use omnimind_mesh::parquet_lake::{self, mesh_cycle_schema, mesh_cycle_schema_v2};
use omnimind_mesh::store::CycleRecord;

/// Vetor 464 determinístico por ciclo (mesmos bytes em qualquer execução).
fn vector_464(cycle: u32) -> Vec<f64> {
    (0..464)
        .map(|i| {
            let x = (i as f64 + 1.0) / 464.0;
            ((cycle as f64) * x).sin() * 0.5 + 0.1 * x
        })
        .collect()
}

fn record(cycle: u32) -> CycleRecord {
    CycleRecord {
        run_id: "run/lake".into(),
        cycle,
        ts: 1_767_225_600.0 + cycle as f64,
        status: "operational".into(),
        dim: 464,
        proj_dim: 64,
        norm_s: 1.0000000000000002,
        norm_r: 1.0,
        norm_c: 1.0,
        norm_proj64: 0.3713906763541037,
        norm_lift: 0.3713906763541037,
        projection_residual: 0.9293401217393173,
        res_n2: 0.0,
        res_rc: 0.0,
        w_orth: 1.1102230246251565e-15,
        norm_ratio: 1.0,
        anchor_source: "none".into(),
        state_source: "machine_telemetry".into(),
        anchor_norm: None,
        anchor_nodes: None,
        cpu_busy: Some(0.03125),
        ram_used_fraction: Some(0.0771),
        ram_total_mb: Some(52_000.0),
        gpu_util_pct: Some(0.0),
        gpu_mem_used_mb: Some(16_224.0),
        gpu_mem_total_mb: Some(23_034.0),
        gpu_temp_c: Some(47.0),
        duration_ms: 0.842,
        contracts_ok: true,
        parquet_path: None,
        vector: Some(vector_464(cycle)),
        vector_sha256: Some(omnimind_mesh::vector::sha256_vector(&vector_464(cycle))),
        vector_path: None,
        reason: None,
        ..CycleRecord::default()
    }
}

#[test]
fn three_partitions_roundtrip_with_schema() {
    let dir = tempfile::tempdir().unwrap();
    let schema = mesh_cycle_schema();
    assert_eq!(schema.fields().len(), 54, "schema v3 tem 54 campos");
    assert_eq!(mesh_cycle_schema_v2().fields().len(), 41, "schema v2 legado");
    assert_eq!(
        parquet_lake::mesh_cycle_schema_v1().fields().len(),
        40,
        "schema v1 legado"
    );
    let vector_field = schema.field_with_name("vector").expect("coluna vector");
    match vector_field.data_type() {
        arrow::datatypes::DataType::FixedSizeList(item, len) => {
            assert_eq!(*len, 464, "fixed_size_list de 464");
            assert_eq!(item.data_type(), &arrow::datatypes::DataType::Float64);
        }
        other => panic!("vector não é fixed_size_list: {other:?}"),
    }
    // Contrato de loss presente no schema v3.
    for name in [
        "loss_local",
        "loss_max",
        "loss_normalized",
        "loss_total",
        "false_self_dominance",
        "false_self_alpha",
        "false_self_beta",
        "loss_regime",
        "operational_confidence",
        "loss_components_json",
        "loss_warnings_json",
    ] {
        assert!(schema.field_with_name(name).is_ok(), "coluna {name} ausente");
    }
    for cycle in 1..=3 {
        let mut rec = record(cycle);
        rec.loss_local = 0.42 + cycle as f64 * 0.01;
        rec.loss_max = omnimind_mesh::loss::LOSS_MAX;
        rec.loss_normalized = rec.loss_local / rec.loss_max;
        rec.loss_total = 0.31;
        rec.loss_val = 0.5;
        rec.loss_inv = 4.4e-16;
        rec.false_self_dominance = 0.25;
        rec.false_self_alpha = 0.8;
        rec.false_self_beta = 0.2;
        rec.loss_regime = "estavel".into();
        rec.operational_confidence = 0.79;
        rec.loss_components_json = r#"{"freud":0.1,"ferenczi":0.0}"#.into();
        rec.loss_warnings_json = r#"["aviso"]"#.into();
        let path = parquet_lake::write_cycle_partition(dir.path(), &rec).unwrap();
        assert!(path.exists(), "partição ausente");
        assert!(path.to_string_lossy().contains("mesh_cycles/dt="));
        let rows = parquet_lake::read_rows(&path).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].cycle, cycle);
        assert_eq!(rows[0].run_id, "run/lake");
        assert_eq!(rows[0].res_n2.to_bits(), 0.0f64.to_bits());
        assert_eq!(rows[0].w_orth.to_bits(), record(cycle).w_orth.to_bits());
        assert_eq!(rows[0].gpu_temp_c, Some(47.0));
        assert!(rows[0].contracts_ok);
        // Loss: round-trip bit-exato no Parquet v3.
        assert_eq!(rows[0].loss_local.to_bits(), rec.loss_local.to_bits());
        assert_eq!(rows[0].loss_max.to_bits(), rec.loss_max.to_bits());
        assert_eq!(
            rows[0].loss_normalized.to_bits(),
            rec.loss_normalized.to_bits()
        );
        assert_eq!(rows[0].loss_total.to_bits(), rec.loss_total.to_bits());
        assert_eq!(
            rows[0].false_self_dominance.to_bits(),
            rec.false_self_dominance.to_bits()
        );
        assert_eq!(rows[0].loss_regime, rec.loss_regime);
        assert_eq!(rows[0].loss_components_json, rec.loss_components_json);
        assert_eq!(rows[0].loss_warnings_json, rec.loss_warnings_json);
        // Vetor 464: presente e bit-exato no round-trip Parquet.
        let expected = vector_464(cycle);
        let got = rows[0].vector.as_ref().expect("vetor na partição");
        assert_eq!(got.len(), 464);
        for (a, b) in got.iter().zip(expected.iter()) {
            assert_eq!(a.to_bits(), b.to_bits(), "float do vetor divergiu no Parquet");
        }
        assert_eq!(
            rows[0].vector_sha256.as_deref(),
            Some(omnimind_mesh::vector::sha256_vector(&expected).as_str())
        );
    }
    let summary = parquet_lake::scan(dir.path()).unwrap();
    assert_eq!(summary.partitions, 3);
    assert_eq!(summary.rows, 3);
    assert!(summary
        .last_file
        .as_ref()
        .unwrap()
        .to_string_lossy()
        .ends_with("part-000003.parquet"));
    let all = parquet_lake::read_all(dir.path()).unwrap();
    assert_eq!(all.len(), 3);
    assert!(all.iter().all(|r| r.dim == 464 && r.proj_dim == 64));
}

#[test]
fn v1_partitions_without_vector_stay_readable() {
    let dir = tempfile::tempdir().unwrap();
    let mut rec = record(1);
    rec.vector = None;
    rec.vector_sha256 = None;
    let path = parquet_lake::write_cycle_partition_v1(dir.path(), &rec).unwrap();
    // Schema v1: 40 campos, sem a coluna do vetor.
    let rows = parquet_lake::read_rows(&path).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].cycle, 1);
    assert!(rows[0].vector.is_none(), "partição v1 não tem vetor");
    assert_eq!(rows[0].norm_s.to_bits(), rec.norm_s.to_bits());
    assert_eq!(parquet_lake::SCHEMA_VERSION, "omnimind-mesh-cycle/v3");
    assert_eq!(parquet_lake::SCHEMA_VERSION_V2, "omnimind-mesh-cycle/v2");
    assert_eq!(parquet_lake::SCHEMA_VERSION_V1, "omnimind-mesh-cycle/v1");
}

#[test]
fn null_vector_is_preserved_as_absent() {
    let dir = tempfile::tempdir().unwrap();
    let mut rec = record(2);
    rec.vector = None;
    rec.vector_sha256 = None;
    let path = parquet_lake::write_cycle_partition(dir.path(), &rec).unwrap();
    let rows = parquet_lake::read_rows(&path).unwrap();
    assert!(rows[0].vector.is_none(), "vetor nulo virou zeros");
    assert_eq!(rows[0].cycle, 2);
}

#[test]
fn degraded_record_preserves_nulls_and_reason() {
    let dir = tempfile::tempdir().unwrap();
    let mut rec = record(1);
    rec.status = "degraded".into();
    rec.cpu_busy = None;
    rec.gpu_util_pct = None;
    rec.gpu_mem_used_mb = None;
    rec.gpu_mem_total_mb = None;
    rec.gpu_temp_c = None;
    rec.anchor_norm = None;
    rec.anchor_nodes = None;
    rec.reason = Some("GPU ausente: nvidia-smi indisponível".into());
    let path = parquet_lake::write_cycle_partition(dir.path(), &rec).unwrap();
    let rows = parquet_lake::read_rows(&path).unwrap();
    let got = &rows[0];
    assert_eq!(got.status, "degraded");
    assert_eq!(got.cpu_busy, None);
    assert_eq!(got.gpu_util_pct, None);
    assert_eq!(got.ram_used_fraction, Some(0.0771));
    assert_eq!(got.reason.as_deref(), Some("GPU ausente: nvidia-smi indisponível"));
}

#[test]
fn partition_has_no_temp_files_left() {
    let dir = tempfile::tempdir().unwrap();
    parquet_lake::write_cycle_partition(dir.path(), &record(1)).unwrap();
    let mut count = 0;
    for entry in walkdir(dir.path()) {
        assert!(!entry.ends_with(".tmp"), "arquivo temporário vazado: {entry}");
        count += 1;
    }
    assert_eq!(count, 1);
}

fn walkdir(dir: &std::path::Path) -> Vec<String> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let p = entry.path();
        if p.is_dir() {
            out.extend(walkdir(&p));
        } else {
            out.push(p.display().to_string());
        }
    }
    out
}
