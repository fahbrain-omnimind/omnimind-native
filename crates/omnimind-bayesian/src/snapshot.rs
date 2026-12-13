// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Snapshot Parquet do serviço bayesiano: **uma partição por ciclo**.
//!
//! Layout `parquet/bayesian_cycles/dt=YYYY-MM-DD/run=<run>/part-<cycle>.parquet`,
//! escrita atômica (`.tmp` + rename) e leitura de volta no mesmo ciclo para
//! verificar round-trip. Parquet é o caminho nativo de troca; não há Qdrant.
//!
//! A lógica comum (escrita atômica, leitura/round-trip e varredura do lake) vive
//! em `omnimind_snapshot`; este módulo expõe o par `CycleSnapshot`/schema do
//! serviço bayesiano e as funções históricas (`partition_path`,
//! `write_cycle_partition`, `read_rows`, `scan`, `LakeSummary`), preservando o
//! contrato público. Os testes de round-trip permanecem aqui.

pub mod shared {
    pub use crate::snapshot_impl::*;
}

pub use shared::{
    partition_path, read_rows, scan, write_cycle_partition, CycleSnapshot, LakeSummary, LAKE,
    SCHEMA_VERSION,
};

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(cycle: u32) -> CycleSnapshot {
        CycleSnapshot {
            run_id: "run/test".into(),
            cycle,
            ts: 1_767_000_000.0 + f64::from(cycle),
            status: "operational".into(),
            window_rows: 32,
            channels_used: 8,
            pca_k: Some(3),
            pca_var_explained: Some(0.91),
            elbo: Some(-12.5),
            neg_elbo: Some(12.5),
            expected_recon_nll: Some(8.0),
            likelihood_norm_const: Some(3.5),
            kl_to_prior: Some(1.0),
            log_evidence: Some(-11.0),
            phi_star_nats: Some(0.7),
            oizumi_phi_nats: Some(0.6),
            granger_pairs_ok: Some(4),
            granger_max_log_ratio: Some(1.2),
            granger_min_p: Some(0.01),
            te_max_nats: Some(0.3),
            risk_action: Some(1),
            risk_action_name: Some("reduzir_amostragem".into()),
            risk_margin: Some(0.2),
            embedding_var: Some(0.25),
            estimates_json: "{\"elbo\":-12.5}".into(),
            duration_ms: 0.5,
            reason: None,
        }
    }

    #[test]
    fn roundtrip_is_exact() {
        let dir = tempfile::tempdir().unwrap();
        let snap = sample(1);
        let path = write_cycle_partition(dir.path(), &snap).unwrap();
        assert!(path.exists());
        let rows = read_rows(&path).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0], snap);

        let mut sparse = sample(2);
        sparse.elbo = None;
        sparse.log_evidence = None;
        sparse.risk_action = None;
        sparse.risk_action_name = None;
        sparse.reason = Some("janela insuficiente".into());
        let path2 = write_cycle_partition(dir.path(), &sparse).unwrap();
        assert_eq!(read_rows(&path2).unwrap()[0], sparse);
    }

    #[test]
    fn scan_counts_partitions() {
        let dir = tempfile::tempdir().unwrap();
        for c in 1..=3 {
            write_cycle_partition(dir.path(), &sample(c)).unwrap();
        }
        let summary = scan(dir.path());
        assert_eq!(summary.partitions, 3);
        assert_eq!(summary.rows, 3);
        assert!(summary
            .last_file
            .unwrap()
            .to_string_lossy()
            .ends_with("part-000003.parquet"));
    }
}
