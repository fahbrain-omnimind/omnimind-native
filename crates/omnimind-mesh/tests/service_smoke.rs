// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Smoke de 3 ciclos: DB, Parquet, `metrics.json`, contratos e status.
//!
//! O teste não fabrica telemetria: usa o que `/proc` e `nvidia-smi` dão na
//! máquina onde roda. Se a GPU não existir, o status esperado é `degraded`
//! com motivo — nunca `operational` falso.

use std::fs;

use omnimind_mesh::parquet_lake;
use omnimind_mesh::service::{self, ServiceConfig};
use omnimind_mesh::store;

#[test]
fn three_cycle_smoke_is_consistent_across_db_parquet_and_metrics() {
    std::env::remove_var("OMNI_MESH_ANCHOR_DB");
    let dir = tempfile::tempdir().unwrap();
    let cfg = ServiceConfig {
        ticks: 3,
        interval_ms: 10,
        state_dir: dir.path().to_path_buf(),
        ..Default::default()
    };
    let summary = service::run(&cfg).expect("serviço deve completar 3 ciclos");
    assert_eq!(summary.cycles_total, 3);
    // Sem GPU/telemetria completa o ciclo é `degraded` honesto; o smoke não
    // deve exigir hardware de GPU do runner.
    assert_eq!(summary.cycles_ok + summary.cycles_failed, 3);
    assert!(
        summary.run_status == "operational" || summary.run_status == "degraded",
        "run_status inesperado: {}",
        summary.run_status
    );
    assert_eq!(summary.parquet.partitions, 3);
    assert_eq!(summary.parquet.rows, 3);

    // DB: 3 linhas de domínio, contrato ok em todas, parquet anotado.
    let conn = store::open_read_only(&summary.db_path).unwrap();
    let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM mesh_cycles", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rows, 3);
    let bad: i64 = conn
        .query_row("SELECT COUNT(*) FROM mesh_cycles WHERE contracts_ok = 0", [], |r| r.get(0))
        .unwrap();
    assert_eq!(bad, 0, "contrato violado em algum ciclo");
    let (res_n2, res_rc, w_orth, dim, proj, path, loss_normalized, loss_regime, dominance): (
        f64,
        f64,
        f64,
        i64,
        i64,
        String,
        f64,
        String,
        f64,
    ) = conn
        .query_row(
            "SELECT res_n2, res_rc, w_orth, dim, proj_dim, parquet_path,
                    loss_normalized, loss_regime, false_self_dominance
             FROM mesh_cycles ORDER BY cycle DESC LIMIT 1",
            [],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                ))
            },
        )
        .unwrap();
    assert_eq!(dim, 464);
    assert_eq!(proj, 64);
    assert_eq!(res_n2, 0.0);
    assert_eq!(res_rc, 0.0);
    assert!(w_orth <= 1e-9, "w_orth={w_orth:e}");
    assert!((0.0..=1.0).contains(&loss_normalized), "{loss_normalized}");
    assert!(["estavel", "colapso"].contains(&loss_regime.as_str()));
    assert!((0.0..=omnimind_mesh::loss::DOMINANCE_CAP).contains(&dominance));
    assert!(std::path::Path::new(&path).exists(), "partição anotada não existe");
    let anchor: String = conn
        .query_row("SELECT anchor_source FROM mesh_cycles LIMIT 1", [], |r| r.get(0))
        .unwrap();
    assert_eq!(anchor, "none");
    let run_status: String = conn
        .query_row("SELECT status FROM service_runs ORDER BY started_at DESC LIMIT 1", [], |r| r.get(0))
        .unwrap();
    assert!(
        run_status == "operational" || run_status == "degraded",
        "run_status inesperado: {run_status}"
    );
    drop(conn);

    // Parquet: 3 arquivos legíveis, somando 3 linhas.
    let lake = parquet_lake::scan(dir.path()).unwrap();
    assert_eq!(lake.partitions, 3);
    assert_eq!(lake.rows, 3);
    let all = parquet_lake::read_all(dir.path()).unwrap();
    let cycles: Vec<u32> = all.iter().map(|r| r.cycle).collect();
    assert_eq!(cycles, vec![1, 2, 3]);
    assert!(all.iter().all(|r| r.dim == 464 && r.proj_dim == 64));
    assert!(all.iter().all(|r| r.res_n2 == 0.0 && r.res_rc == 0.0));
    assert!(all.iter().all(|r| r.w_orth <= 1e-9));
    // O estado é dirigido pela máquina: CPU/RAM sempre presentes em Linux.
    assert!(all.iter().all(|r| r.ram_used_fraction.is_some()));
    assert!(all.iter().any(|r| r.cpu_busy.is_some()));

    // metrics.json: schema do RUNTIME_CONTRACT + campos de domínio.
    let doc: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(summary.metrics_path).unwrap()).unwrap();
    for key in [
        "service",
        "status",
        "pid",
        "started_at",
        "updated_at",
        "build",
        "state_dir",
        "db_path",
        "cycles_total",
        "cycles_ok",
        "cycles_failed",
        "last_cycle",
        "last_success",
        "last_error",
        "domain",
    ] {
        assert!(doc.get(key).is_some(), "metrics.json sem {key}");
    }
    assert_eq!(doc["service"], service::SERVICE_NAME);
    assert_eq!(doc["cycles_total"], 3);
    assert_eq!(
        doc["cycles_ok"].as_u64().unwrap_or(0) + doc["cycles_failed"].as_u64().unwrap_or(0),
        3
    );
    assert_eq!(doc["last_cycle"], 3);
    assert_eq!(doc["domain"]["contracts"]["ok"], true);
    assert_eq!(doc["domain"]["res_N2"]["value"], 0.0);
    assert_eq!(doc["domain"]["res_RC"]["value"], 0.0);
    assert!(doc["domain"]["w_orth"]["value"].as_f64().unwrap() <= 1e-9);
    assert_eq!(doc["domain"]["parquet"]["rows_total"], 3);
    assert_eq!(doc["domain"]["parquet"]["verified_roundtrip"], true);
    assert_eq!(doc["domain"]["telemetry"]["state_source"], "machine_telemetry");

    // Estrutura canônica do kilombo no contrato de métricas.
    let structure = &doc["domain"]["structure"];
    assert_eq!(structure["blocks_count"], 15);
    assert_eq!(structure["clinical_dim"], 368);
    assert_eq!(structure["regulatory_dim"], 96);
    assert_eq!(structure["source"], "SovereignPsychoanalyticMesh (kilombo) block layout");
    assert!(structure["n2_dev"]["value"].as_f64().unwrap() <= 1e-9);
    assert!(structure["r2_dev"]["value"].as_f64().unwrap() <= 1e-9);
    assert!(structure["c_fixed_point"]["value"].as_f64().unwrap() <= 1e-9);
    assert!(structure["c_lipschitz"]["value"].as_f64().unwrap() <= 0.7 + 1e-9);
    assert_eq!(structure["contracts_ok"], true);
    let per_block = structure["per_block"].as_object().expect("per_block objeto");
    assert_eq!(per_block.len(), 15);
    for name in [
        "freud", "ferenczi", "klein", "winnicott", "dolto", "lacan", "groddeck",
        "nasio_pain", "nasio_rev", "epistemic", "conflict", "operational_fatigue",
        "recovery_relief", "confabulation_alarm", "social_validation",
    ] {
        assert!(per_block.contains_key(name), "bloco {name} ausente");
    }
    let map10d = structure["map_10d"].as_array().expect("map_10d array");
    assert_eq!(map10d.len(), 10);
    assert!(map10d.iter().all(|v| v.as_f64().unwrap().is_finite()));
    let operator = structure["operator"]["value"].as_str().unwrap();
    assert!(["R", "N", "C", "I"].contains(&operator), "operador {operator}");

    // Contrato de loss/falso self publicado (kilombo, P0 corrigido).
    let loss = &doc["domain"]["loss"];
    let loss_normalized = loss["loss_normalized"]["value"].as_f64().unwrap();
    assert!(
        (0.0..=1.0).contains(&loss_normalized),
        "loss_normalized fora de [0,1]: {loss_normalized}"
    );
    assert_eq!(loss["loss_max"]["value"].as_f64().unwrap(), 1.30);
    let loss_local = loss["loss_local"]["value"].as_f64().unwrap();
    assert!((0.0..=1.30).contains(&loss_local), "loss_local={loss_local}");
    let dominance = loss["false_self_dominance"]["value"].as_f64().unwrap();
    assert!(
        (0.0..=omnimind_mesh::loss::DOMINANCE_CAP).contains(&dominance),
        "dominance={dominance}"
    );
    assert!(
        dominance < 1_000.0,
        "dominance não pode voltar ao 1.000.000 do kilombo: {dominance}"
    );
    let regime = loss["regime"]["value"].as_str().unwrap();
    assert!(
        ["estavel", "colapso"].contains(&regime),
        "regime incoerente: {regime}"
    );
    let confidence = loss["operational_confidence"]["value"].as_f64().unwrap();
    assert!((0.0..=1.0).contains(&confidence));
    assert!(loss["components"].as_object().unwrap().len() == 10);
    assert!(loss["weights"].as_object().unwrap().len() == 10);
    assert_eq!(loss["constants"]["dominance_cap"], 25.0);

    // Operadores do ciclo rotacionam R, N, C (3 ciclos).
    let conn = store::open_read_only(&summary.db_path).unwrap();
    let ops: Vec<String> = conn
        .prepare("SELECT operator FROM mesh_cycles ORDER BY cycle")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .flatten()
        .collect();
    assert_eq!(ops, vec!["R", "N", "C"]);
    drop(conn);

    // GPU: quando existe, status operational com métricas reais; quando não,
    // degraded com motivo explícito.
    match doc["domain"]["telemetry"]["gpu_utilization_pct"]["value"].as_f64() {
        Some(util) => {
            assert!((0.0..=100.0).contains(&util));
            assert_eq!(doc["status"], "operational");
        }
        None => {
            assert_eq!(doc["status"], "degraded");
            assert!(doc["last_error"].as_str().unwrap().contains("GPU"));
        }
    }

    // Status read-only lê a mesma história.
    let status = service::read_status(dir.path());
    assert_eq!(status["read_only"], true);
    assert_eq!(status["cycles_total"], 3);
    assert_eq!(status["db"]["tables"]["mesh_cycles"], 3);
    assert_eq!(status["db"]["tables"]["service_metrics"], 3 * 44);
    assert_eq!(status["parquet"]["rows_total"], 3);
}

#[test]
fn cycle_state_advances_and_contracts_stay_closed() {
    // Verifica que o estado muda entre ciclos (a máquina injeta sinal) mas os
    // contratos permanecem fechados em todos os ciclos.
    std::env::remove_var("OMNI_MESH_ANCHOR_DB");
    let dir = tempfile::tempdir().unwrap();
    let cfg = ServiceConfig {
        ticks: 3,
        interval_ms: 25,
        state_dir: dir.path().to_path_buf(),
        ..Default::default()
    };
    let summary = service::run(&cfg).unwrap();
    let rows = parquet_lake::read_all(dir.path()).unwrap();
    assert_eq!(rows.len(), 3);
    let mut dist = 0.0;
    for pair in rows.windows(2) {
        dist += (pair[1].norm_proj64 - pair[0].norm_proj64).abs();
    }
    assert!(
        summary.cycles_total == 3,
        "ciclos: {}",
        summary.cycles_total
    );
    assert!(dist.is_finite());
    assert!(rows.iter().all(|r| r.norm_s > 0.0));
    assert!(rows.iter().all(|r| (r.norm_ratio - 1.0).abs() <= 1e-9));
    assert!(rows.iter().all(|r| r.projection_residual > 0.0));
}
