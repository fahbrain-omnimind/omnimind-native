// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Snapshot Parquet do ciclo septenário (3+4=7): uma partição por ciclo.
//!
//! Layout `parquet/septenary_cycles/dt=YYYY-MM-DD/run=<run>/part-<cycle>.parquet`,
//! escrita atômica e relida no mesmo ciclo para verificar round-trip.
//!
//! A lógica comum (escrita atômica, leitura/round-trip e varredura do lake) vive
//! em `omnimind_snapshot`; este módulo expõe o par `CycleSnapshot`/schema do
//! ciclo septenário e as funções históricas (`partition_path`,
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
            run_id: "run/sept".into(),
            cycle,
            ts: 1_767_000_000.0 + f64::from(cycle),
            status: "operational".into(),
            input_signal: 0.25,
            action: "SYMBOLIC_ARTICULATION".into(),
            cycle_type: "MICRO".into(),
            rsi_0: 0.1,
            rsi_1: 0.9,
            rsi_2: 0.3,
            thermo_0: 0.8,
            thermo_1: 0.4,
            thermo_2: 0.2,
            thermo_3: 0.1,
            rsi_entropy_bits: 1.2,
            thermo_entropy_bits: 1.4,
            born_max: 0.61,
            shadow: "+0-+0-+".into(),
            membrane_norm: 1.0,
            ternary_membrane_norm: 1.0,
            batch_actions: "WAIT_FOR_INPUT,SYMBOLIC_ARTICULATION".into(),
            invariants_ok: true,
            duration_ms: 0.4,
            reason: None,
        }
    }

    #[test]
    fn roundtrip_is_exact() {
        let dir = tempfile::tempdir().unwrap();
        let snap = sample(1);
        let path = write_cycle_partition(dir.path(), &snap).unwrap();
        let rows = read_rows(&path).unwrap();
        assert_eq!(rows, vec![snap]);
        let mut with_reason = sample(2);
        with_reason.reason = Some("sem máquina".into());
        let p2 = write_cycle_partition(dir.path(), &with_reason).unwrap();
        assert_eq!(
            read_rows(&p2).unwrap()[0].reason.as_deref(),
            Some("sem máquina")
        );
    }

    #[test]
    fn scan_counts_partitions() {
        let dir = tempfile::tempdir().unwrap();
        for c in 1..=2 {
            write_cycle_partition(dir.path(), &sample(c)).unwrap();
        }
        let s = scan(dir.path());
        assert_eq!(s.partitions, 2);
        assert_eq!(s.rows, 2);
    }
}
