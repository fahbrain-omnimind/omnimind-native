// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Partição Parquet por ciclo de Φ* (`iit_cycles`).
//!
//! Layout `parquet/iit_cycles/dt=YYYY-MM-DD/run=<run>/part-<cycle>.parquet`.
//! Uma linha por ciclo, com o valor de Φ*, o teto (ou `null`), a MIP e a
//! assinatura da série (canais + estatística por canal em JSON). Escrita
//! atômica (`.tmp` + rename) e relida no mesmo ciclo para verificar o
//! round-trip.
//!
//! A lógica comum (escrita atômica, leitura/round-trip e varredura do lake) vive
//! em `omnimind_snapshot`; este módulo expõe o par `IitSnapshot`/schema e as
//! funções históricas (`partition_path`, `write_cycle_partition`, `read_rows`,
//! `scan`, `LakeSummary`), preservando o contrato público. Os testes de
//! round-trip permanecem aqui.

pub mod shared {
    pub use crate::snapshot_impl::*;
}

pub use shared::{
    partition_path, read_rows, scan, write_cycle_partition, IitSnapshot, LakeSummary, LAKE,
    SCHEMA_VERSION,
};

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(cycle: u32) -> IitSnapshot {
        IitSnapshot {
            run_id: "run/iit".into(),
            cycle,
            ts: 1_767_000_000.0 + f64::from(cycle),
            status: "operational".into(),
            source: "/proc/stat deltas".into(),
            n_vars: 6,
            n_samples: 192,
            sample_interval_ms: 10,
            tau: 1,
            method: "brute_force".into(),
            phi_star: Some(0.021),
            phi_normalized: Some(0.31),
            mi_full: Some(0.068),
            ceiling_value: Some(0.068),
            ceiling_hit: false,
            mip_m1: "[0, 3]".into(),
            mip_m2: "[1, 2, 4, 5]".into(),
            mip_phi: Some(0.021),
            partitions_evaluated: 31,
            spectral_lambda_2: None,
            reg_used: Some(1e-8),
            var1_spectral_radius: Some(0.87),
            var1_stationary: true,
            exact: true,
            channels: "[\"cpu0\"]".into(),
            channel_stats: "[{\"mean\":0.2}]".into(),
            duration_ms: 12.5,
            reason: None,
        }
    }

    #[test]
    fn roundtrip_is_exact() {
        let dir = tempfile::tempdir().unwrap();
        let snap = sample(1);
        let path = write_cycle_partition(dir.path(), &snap).unwrap();
        assert_eq!(read_rows(&path).unwrap(), vec![snap]);
    }

    #[test]
    fn roundtrip_preserves_nulls() {
        let dir = tempfile::tempdir().unwrap();
        let mut snap = sample(2);
        snap.phi_star = None;
        snap.ceiling_value = None;
        snap.reason = Some("sem /proc/stat".into());
        let path = write_cycle_partition(dir.path(), &snap).unwrap();
        let rows = read_rows(&path).unwrap();
        assert_eq!(rows[0].phi_star, None);
        assert_eq!(rows[0].ceiling_value, None);
        assert_eq!(rows[0].reason.as_deref(), Some("sem /proc/stat"));
    }

    #[test]
    fn scan_counts_partitions() {
        let dir = tempfile::tempdir().unwrap();
        for c in 1..=3 {
            write_cycle_partition(dir.path(), &sample(c)).unwrap();
        }
        let s = scan(dir.path());
        assert_eq!(s.partitions, 3);
        assert_eq!(s.rows, 3);
    }
}
