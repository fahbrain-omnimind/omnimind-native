// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Snapshot Parquet do serviço de consciência: **uma partição por ciclo**.
//!
//! Layout `parquet/consciousness_cycles/dt=YYYY-MM-DD/run=<run>/part-<cycle>.parquet`,
//! escrita atômica (`.tmp` + rename) e leitura de volta no mesmo ciclo para
//! verificar round-trip. Parquet é o caminho nativo de troca; não há Qdrant.
//!
//! A lógica comum (escrita atômica, leitura/round-trip e varredura do lake) vive
//! em `omnimind_snapshot`; este módulo expõe o par `CycleSnapshot`/schema do
//! serviço de consciência e as funções históricas (`partition_path`,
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
            channels_seen: 12,
            window_rows: 24,
            phi_nats: Some(0.42),
            phi_normalized: Some(0.028),
            phi_envelope: "measured".into(),
            phi_trit: "POS".into(),
            phi_zscore: Some(0.7),
            coherence_full: Some(0.81),
            coherence_sovereign: Some(0.77),
            federation_state: Some("federated_multiplicity_operational".into()),
            meaning_density: Some(0.44),
            production_entropy: Some(0.91),
            negative_synergy: Some(0.05),
            realization_factor: Some(0.63),
            complexity_mean: Some(3.1),
            active_ratio_mean: Some(0.8),
            calibration_ece: Some(0.12),
            calibration_passed: Some(true),
            potency_alpha: Some(0.15),
            workspace_modules: 12,
            modules_json: "[{\"module\":\"cpu_busy\"}]".into(),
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

        // Nulos preservados.
        let mut sparse = sample(2);
        sparse.phi_nats = None;
        sparse.calibration_ece = None;
        sparse.calibration_passed = None;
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
