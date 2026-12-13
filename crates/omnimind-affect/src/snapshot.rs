// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Snapshot Parquet do substrato psicoafetivo: **uma partição por ciclo**.
//!
//! Layout `parquet/affect_cycles/dt=YYYY-MM-DD/run=<run>/part-<cycle>.parquet`,
//! escrita atômica (`.tmp` + rename) e leitura de volta no mesmo ciclo para
//! verificar round-trip. Parquet é o caminho nativo de troca; não há Qdrant.
//!
//! A lógica comum (escrita atômica, leitura/round-trip e varredura do lake) vive
//! em `omnimind_snapshot`; este módulo expõe o par `CycleSnapshot`/schema do
//! substrato afetivo e as funções históricas (`partition_path`,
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
            channels_seen: 20,
            basal_neg: 12,
            basal_zero: 3,
            basal_pos: 3,
            soler_neg: 8,
            soler_zero: 1,
            soler_pos: 3,
            panksepp_syndrome: 2,
            faulty_systems: 1,
            frame28_norm: 2.5,
            frame28_entropy: 4.1,
            membrane_norm: 1.0,
            roundtrip_fidelity: 1.0,
            kleene_ok: true,
            tryte_sum: -42,
            basal_trits: "+0-+0-+0-+0-+0-+0-".into(),
            soler_trits: "+-0+-0".into(),
            header_trits: "+-0+-0".into(),
            frame28_json: "[0.1,0.2]".into(),
            panksepp_json: "{\"SEEKING\":0.5}".into(),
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

        let mut with_reason = sample(2);
        with_reason.reason = Some("baseline aquecendo".into());
        let path2 = write_cycle_partition(dir.path(), &with_reason).unwrap();
        assert_eq!(
            read_rows(&path2).unwrap()[0].reason.as_deref(),
            Some("baseline aquecendo")
        );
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
