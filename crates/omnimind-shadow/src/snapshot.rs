// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Partição Parquet por tick do serviço de contrato do gêmeo
//! (`shadow_ticks`).
//!
//! Layout `parquet/shadow_ticks/dt=YYYY-MM-DD/run=<run>/part-<cycle>.parquet`.
//! Uma linha por tick do **daemon de verdade** ([`crate::daemon`]), com o
//! veredito ternário, o contrato de persistência e a leitura da máquina.
//! Escrita atômica e relida no mesmo ciclo para verificar o round-trip.
//!
//! A lógica comum (escrita atômica, leitura/round-trip e varredura do lake) vive
//! em `omnimind_snapshot`; este módulo expõe o par `ShadowSnapshot`/schema e as
//! funções históricas (`partition_path`, `write_cycle_partition`, `read_rows`,
//! `scan`, `LakeSummary`), preservando o contrato público. Os testes de
//! round-trip permanecem aqui.

pub mod shared {
    pub use crate::snapshot_impl::*;
}

pub use shared::{
    partition_path, read_rows, scan, write_cycle_partition, LakeSummary, ShadowSnapshot, LAKE,
    SCHEMA_VERSION,
};

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(cycle: u32) -> ShadowSnapshot {
        ShadowSnapshot {
            run_id: "run/shadow".into(),
            cycle,
            ts: 1_767_000_000.0 + f64::from(cycle),
            status: "operational".into(),
            mode: "observer_only".into(),
            kind: "observer".into(),
            failover_engaged: false,
            kleene: 1,
            syndrome_7: 0,
            faulty_channel: None,
            advisory_hold: false,
            tryte: 1234,
            nsh_published: true,
            nsh_frame_bytes: 2048,
            contract_fresh_enough: Some(1),
            contract_decoupled_but_linked: Some(1),
            contract_writer_visible_in_live: None,
            primary_age_s: None,
            sigma: Some(0.5),
            maat: Some(0.5),
            phi: None,
            psi: Some(0.4),
            epsilon: Some(0.1),
            pressure_level: "nominal".into(),
            mem_used_pct: 42.0,
            load1: 0.7,
            max_cpu_temp_c: 0.0,
            duration_ms: 1.5,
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
    fn roundtrip_preserves_nulls_and_reason() {
        let dir = tempfile::tempdir().unwrap();
        let mut snap = sample(2);
        snap.phi = None;
        snap.contract_fresh_enough = None;
        snap.reason = Some("primário ausente".into());
        let path = write_cycle_partition(dir.path(), &snap).unwrap();
        let rows = read_rows(&path).unwrap();
        assert_eq!(rows[0].phi, None);
        assert_eq!(rows[0].contract_fresh_enough, None);
        assert_eq!(rows[0].reason.as_deref(), Some("primário ausente"));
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
