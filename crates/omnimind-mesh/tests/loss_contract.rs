// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Contrato de loss/falso self no caminho real do serviço: SQLite
//! (`mesh_cycles` + `service_metrics`), Parquet v3, `metrics.json`
//! (`domain.loss`) e metadado do artefato `z_464`.
//!
//! Nada aqui fabrica telemetria: o serviço roda com `/proc`/`nvidia-smi` da
//! máquina e o loss é calculado do estado que o ciclo realmente evoluiu.

use std::fs;

use omnimind_mesh::loss::{self, DOMINANCE_CAP, LOSS_MAX, REGIME_COLLAPSE, REGIME_STABLE};
use omnimind_mesh::parquet_lake;
use omnimind_mesh::service::{self, ServiceConfig};
use omnimind_mesh::store;
use omnimind_mesh::vector;

fn run(dir: &std::path::Path, ticks: u64) -> service::RunSummary {
    std::env::remove_var("OMNI_MESH_ANCHOR_DB");
    let cfg = ServiceConfig {
        ticks,
        interval_ms: 5,
        state_dir: dir.to_path_buf(),
        ..Default::default()
    };
    service::run(&cfg).expect("serviço deve completar os ciclos")
}

#[test]
fn loss_contract_is_persisted_coherently_across_all_surfaces() {
    let dir = tempfile::tempdir().unwrap();
    let summary = run(dir.path(), 3);
    assert_eq!(summary.cycles_total, 3);

    // 1. SQLite: uma linha por ciclo, loss em [0,1], dominância clampada.
    let conn = store::open_read_only(&summary.db_path).unwrap();
    let rows: Vec<(
        i64,
        f64,
        f64,
        f64,
        f64,
        f64,
        f64,
        f64,
        f64,
        f64,
        String,
        f64,
        String,
        String,
    )> = conn
        .prepare(
            "SELECT cycle, loss_local, loss_max, loss_normalized, loss_total,
                    loss_val, loss_inv, false_self_dominance, false_self_alpha,
                    false_self_beta, loss_regime, operational_confidence,
                    loss_components_json, loss_warnings_json
             FROM mesh_cycles ORDER BY cycle",
        )
        .unwrap()
        .query_map([], |r| {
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
                r.get(9)?,
                r.get(10)?,
                r.get(11)?,
                r.get(12)?,
                r.get(13)?,
            ))
        })
        .unwrap()
        .flatten()
        .collect();
    assert_eq!(rows.len(), 3);
    for (cycle, local, max, normalized, total, val, inv, dominance, alpha, beta, regime, conf, components, warnings) in
        &rows
    {
        assert_eq!(*max, LOSS_MAX, "loss_max do ciclo {cycle}");
        assert!(
            (0.0..=*max).contains(local),
            "loss_local fora do orçamento no ciclo {cycle}: {local}"
        );
        assert!(
            (0.0..=1.0).contains(normalized),
            "loss_normalized fora de [0,1] no ciclo {cycle}: {normalized}"
        );
        assert!((0.0..=1.0).contains(total), "loss_total no ciclo {cycle}");
        assert!(*val >= 0.0 && *val <= loss::LOSS_VAL_MAX, "loss_val ciclo {cycle}: {val}");
        assert!(*inv >= 0.0 && *inv <= 1.0, "loss_inv ciclo {cycle}: {inv}");
        assert!(
            (0.0..=DOMINANCE_CAP).contains(dominance),
            "dominance no ciclo {cycle}: {dominance}"
        );
        assert!(
            *dominance < 1_000.0,
            "dominance não pode ser 1.000.000 (kilombo) no ciclo {cycle}: {dominance}"
        );
        assert!((alpha + beta - 1.0).abs() < 1e-12, "alpha+beta≠1 no ciclo {cycle}");
        assert!(
            [REGIME_STABLE, REGIME_COLLAPSE].contains(&regime.as_str()),
            "regime incoerente no ciclo {cycle}: {regime}"
        );
        assert!((0.0..=1.0).contains(conf), "confiança no ciclo {cycle}: {conf}");
        // A fórmula do contrato é reconstruível da linha persistida.
        let expected = loss::normalize_loss(*local, *max);
        assert!(
            (normalized - expected).abs() < 1e-12,
            "loss_normalized != normalize_loss no ciclo {cycle}"
        );
        let parsed: serde_json::Value = serde_json::from_str(components).unwrap();
        assert_eq!(parsed.as_object().unwrap().len(), 10);
        assert!(warnings.starts_with('['), "warnings não é array JSON");
    }

    // 2. `service_metrics`: as 12 chaves de loss por ciclo.
    for key in [
        "loss_local",
        "loss_max",
        "loss_normalized",
        "loss_total",
        "loss_val",
        "loss_inv",
        "false_self_dominance",
        "false_self_alpha",
        "false_self_beta",
        "operational_confidence",
        "loss_regime",
        "loss_warnings",
    ] {
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM service_metrics WHERE key = ?1 AND run_id = ?2",
                rusqlite::params![key, summary.run_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 3, "chave {key} por ciclo");
    }
    drop(conn);

    // 3. Parquet v3: mesma linha de loss, bit-exata.
    let partitions = parquet_lake::read_all(dir.path()).unwrap();
    assert_eq!(partitions.len(), 3);
    for (row, (cycle, local, max, normalized, total, _, _, dominance, _, _, regime, conf, _, _)) in
        partitions.iter().zip(rows.iter())
    {
        assert_eq!(i64::from(row.cycle), *cycle);
        assert_eq!(row.loss_local.to_bits(), local.to_bits());
        assert_eq!(row.loss_max.to_bits(), max.to_bits());
        assert_eq!(row.loss_normalized.to_bits(), normalized.to_bits());
        assert_eq!(row.loss_total.to_bits(), total.to_bits());
        assert_eq!(row.false_self_dominance.to_bits(), dominance.to_bits());
        assert_eq!(&row.loss_regime, regime);
        assert_eq!(row.operational_confidence.to_bits(), conf.to_bits());
        assert!(row.loss_components_json.starts_with('{'));
    }

    // 4. metrics.json → domain.loss.
    let metrics: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&summary.metrics_path).unwrap()).unwrap();
    let domain_loss = &metrics["domain"]["loss"];
    let last = rows.last().unwrap();
    assert_eq!(
        domain_loss["loss_normalized"]["value"].as_f64().unwrap().to_bits(),
        last.3.to_bits()
    );
    assert_eq!(
        domain_loss["false_self_dominance"]["value"].as_f64().unwrap().to_bits(),
        last.7.to_bits()
    );
    assert_eq!(domain_loss["regime"]["value"], last.10.as_str());
    assert_eq!(
        domain_loss["operational_confidence"]["value"].as_f64().unwrap().to_bits(),
        last.11.to_bits()
    );
    assert_eq!(domain_loss["loss_max"]["value"].as_f64().unwrap(), LOSS_MAX);
    assert_eq!(domain_loss["constants"]["dominance_cap"], DOMINANCE_CAP);

    // 5. Metadado do `z_464` publicado no mesmo ciclo.
    let artifact = vector::PublishedVector::read(&vector::vector_path(dir.path())).unwrap();
    let artifact_loss = artifact.loss.clone().expect("artefato z_464 sem metadado loss");
    assert_eq!(
        artifact_loss["loss_normalized"]["value"].as_f64().unwrap().to_bits(),
        last.3.to_bits()
    );
    assert_eq!(artifact_loss["regime"]["value"], last.10.as_str());
    assert_eq!(artifact_loss["false_self_dominance"]["value"].as_f64().unwrap().to_bits(), last.7.to_bits());
    artifact.verify().expect("artefato continua verificável");
}

#[test]
fn vector_sha_reports_the_loss_metadata() {
    let dir = tempfile::tempdir().unwrap();
    run(dir.path(), 1);
    let path = vector::vector_path(dir.path());
    let doc = service::read_vector_hash(&path).unwrap();
    assert_eq!(doc["verified"], true);
    assert_eq!(doc["read_only"], true);
    assert_eq!(doc["writes"], 0);
    let loss = &doc["loss"];
    assert_eq!(loss["constants"]["dominance_cap"], DOMINANCE_CAP);
    let normalized = loss["loss_normalized"]["value"].as_f64().unwrap();
    assert!((0.0..=1.0).contains(&normalized));
}

#[test]
fn legacy_database_is_migrated_idempotently_with_loss_columns() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("state.sqlite");
    {
        let conn = store::init_db(&db).unwrap();
        // Simula banco anterior ao contrato: remove as colunas de loss.
        for column in [
            "loss_local",
            "loss_max",
            "loss_normalized",
            "loss_total",
            "loss_val",
            "loss_inv",
            "false_self_dominance",
            "false_self_alpha",
            "false_self_beta",
            "loss_regime",
            "operational_confidence",
            "loss_components_json",
            "loss_warnings_json",
        ] {
            conn.execute_batch(&format!("ALTER TABLE mesh_cycles DROP COLUMN {column}"))
                .unwrap();
        }
        store::start_run(&conn, "legacy", 1.0, "test").unwrap();
    }
    // Reabrir roda as migrações idempotentes.
    let conn = store::init_db(&db).unwrap();
    let mut stmt = conn.prepare("PRAGMA table_info(mesh_cycles)").unwrap();
    let cols: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(1))
        .unwrap()
        .flatten()
        .collect();
    for column in [
        "loss_local",
        "loss_normalized",
        "false_self_dominance",
        "loss_regime",
        "loss_warnings_json",
    ] {
        assert!(cols.iter().any(|c| c == column), "coluna {column} não migrada");
    }
    // E o insert do ciclo continua funcionando com os defaults do contrato.
    let rec = store::CycleRecord {
        run_id: "legacy".into(),
        cycle: 1,
        ts: 2.0,
        ..Default::default()
    };
    store::insert_cycle(&conn, &rec, None).unwrap();
    let (local, max, regime): (f64, f64, String) = conn
        .query_row(
            "SELECT loss_local, loss_max, loss_regime FROM mesh_cycles WHERE run_id='legacy'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(local, 0.0);
    assert_eq!(max, LOSS_MAX);
    assert_eq!(regime, REGIME_STABLE);
}
