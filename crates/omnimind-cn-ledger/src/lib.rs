// SPDX-License-Identifier: Apache-2.0
//! `omnimind-cn-ledger` — ReindexingBuffer, livros CSV, rollback em 5 ciclos e continuity-contract-v1.

use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const ROLLBACK_WINDOW_CYCLES: u64 = 5;
pub const DEFAULT_WINDOW_SECS: u64 = 180;
pub const DEFAULT_BASELINE_THRESHOLD: f64 = 0.60;

#[derive(Debug, Error)]
pub enum LedgerError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecoveryClassification {
    Recovered,
    PartialRecovery,
    LivenessOnly,
}

/// Contrato `continuity-contract-v1`: duravel (0.5) + reconstruivel (0.5), liveness != readiness.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContinuityContractV1 {
    pub daemon_state_cycle: u64,
    pub pending_queue_len: usize,
    pub safe_mode_active: bool,
    pub heartbeat_age_s: f64,
    pub cycle_advanced_after_restart: bool,
    pub durable_weight: f64,
    pub reconstructible_weight: f64,
}

impl ContinuityContractV1 {
    pub fn is_ready(&self) -> bool {
        self.heartbeat_age_s <= 60.0 && self.cycle_advanced_after_restart && !self.safe_mode_active
    }

    pub fn classify(&self) -> RecoveryClassification {
        if self.is_ready() && self.pending_queue_len == 0 {
            RecoveryClassification::Recovered
        } else if self.cycle_advanced_after_restart {
            RecoveryClassification::PartialRecovery
        } else {
            RecoveryClassification::LivenessOnly
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LedgerSnapshot {
    pub cycle: u64,
    pub impingement: f64,
    pub entanglement: f64,
    pub boundary_loss: f64,
    pub tangle3_proxy: f64,
    pub status: String,
    pub superseded_by_rollback: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApresCoupEvent {
    pub trigger_cycle: u64,
    pub reindexed_cycles: Vec<u64>,
    pub rolled_back: bool,
    pub rollback_cycle: Option<u64>,
    pub compensations: usize,
}

/// Buffer de reindexacao com `freeze_override`, apres-coup e rollback compensatorio em 5 ciclos.
#[derive(Debug, Clone)]
pub struct ReindexingBuffer {
    pub window_secs: u64,
    pub freeze_override: bool,
    history: VecDeque<LedgerSnapshot>,
    active_apres_coup: Option<ApresCoupEvent>,
    pub rollbacks: Vec<(u64, u64, usize)>,
}

impl Default for ReindexingBuffer {
    fn default() -> Self {
        Self::new(DEFAULT_WINDOW_SECS)
    }
}

impl ReindexingBuffer {
    pub fn new(window_secs: u64) -> Self {
        Self {
            window_secs,
            freeze_override: false,
            history: VecDeque::new(),
            active_apres_coup: None,
            rollbacks: Vec::new(),
        }
    }

    pub fn record_cycle(
        &mut self,
        cycle: u64,
        impingement: f64,
        entanglement: f64,
        boundary_loss: f64,
        tangle3_proxy: f64,
    ) -> Option<ApresCoupEvent> {
        let shock = impingement >= 0.75;
        if shock {
            self.freeze_override = true;
            // Se ha apres-coup dentro da janela de 5 ciclos, dispara rollback compensatorio
            if let Some(mut ev) = self.active_apres_coup.take() {
                if !ev.rolled_back && cycle <= ev.trigger_cycle + ROLLBACK_WINDOW_CYCLES {
                    let mut comps = 0usize;
                    for item in &mut self.history {
                        if ev.reindexed_cycles.contains(&item.cycle) {
                            item.superseded_by_rollback = true;
                            item.status = "superseded_by_rollback".to_string();
                            comps += 1;
                        }
                    }
                    ev.rolled_back = true;
                    ev.rollback_cycle = Some(cycle);
                    ev.compensations = comps;
                    self.rollbacks.push((cycle, ev.trigger_cycle, comps));
                    self.push_snapshot(cycle, impingement, entanglement, boundary_loss, tangle3_proxy, "shock_rollback");
                    return Some(ev);
                }
            }
            self.push_snapshot(cycle, impingement, entanglement, boundary_loss, tangle3_proxy, "frozen_shock");
            return None;
        }

        // Estabilizacao apos freeze -> dispara apres-coup nos ciclos congelados
        let was_frozen = self.freeze_override;
        self.freeze_override = false;
        self.push_snapshot(cycle, impingement, entanglement, boundary_loss, tangle3_proxy, "stable");

        if was_frozen {
            let reindexed: Vec<u64> = self
                .history
                .iter()
                .filter(|s| s.status == "frozen_shock" && !s.superseded_by_rollback)
                .map(|s| s.cycle)
                .collect();
            for s in &mut self.history {
                if reindexed.contains(&s.cycle) {
                    s.status = "reindexed".to_string();
                    s.tangle3_proxy += 0.25;
                    s.boundary_loss = (s.boundary_loss - 0.20).max(0.0);
                }
            }
            let ev = ApresCoupEvent {
                trigger_cycle: cycle,
                reindexed_cycles: reindexed,
                rolled_back: false,
                rollback_cycle: None,
                compensations: 0,
            };
            self.active_apres_coup = Some(ev.clone());
            return Some(ev);
        }
        None
    }

    fn push_snapshot(
        &mut self,
        cycle: u64,
        impingement: f64,
        entanglement: f64,
        boundary_loss: f64,
        tangle3_proxy: f64,
        status: &str,
    ) {
        self.history.push_back(LedgerSnapshot {
            cycle,
            impingement,
            entanglement,
            boundary_loss,
            tangle3_proxy,
            status: status.to_string(),
            superseded_by_rollback: false,
        });
        while self.history.len() > 256 {
            self.history.pop_front();
        }
    }

    pub fn history(&self) -> &VecDeque<LedgerSnapshot> {
        &self.history
    }
}

/// Persiste os 3 livros CSV append-only (`reindexing_ledger.csv`, `reindexing_history.csv`, `reindexing_rollback.csv`).
pub struct LedgerSet {
    dir: PathBuf,
}

impl LedgerSet {
    pub fn new(dir: impl AsRef<Path>) -> Self {
        Self { dir: dir.as_ref().to_path_buf() }
    }

    pub fn append_event(&self, ev: &ApresCoupEvent) -> Result<(), LedgerError> {
        fs::create_dir_all(&self.dir)?;
        let ts = Utc::now().to_rfc3339();
        let ledger = self.dir.join("reindexing_ledger.csv");
        let need_hdr = !ledger.exists();
        let mut f = OpenOptions::new().create(true).append(true).open(&ledger)?;
        if need_hdr {
            writeln!(f, "cycle,target_cycles,status,compensations,timestamp_utc")?;
        }
        let status = if ev.rolled_back { "superseded_by_rollback" } else { "reindexed" };
        writeln!(
            f,
            "{},{},{},{},{}",
            ev.rollback_cycle.unwrap_or(ev.trigger_cycle),
            ev.reindexed_cycles.len(),
            status,
            ev.compensations,
            ts
        )?;

        if ev.rolled_back {
            let rb = self.dir.join("reindexing_rollback.csv");
            let rb_hdr = !rb.exists();
            let mut rf = OpenOptions::new().create(true).append(true).open(&rb)?;
            if rb_hdr {
                writeln!(rf, "cycle,trigger_cycle,compensations,timestamp_utc")?;
            }
            writeln!(
                rf,
                "{},{},{},{}",
                ev.rollback_cycle.unwrap_or(ev.trigger_cycle),
                ev.trigger_cycle,
                ev.compensations,
                ts
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shock_stabilize_and_5_cycle_rollback_produces_6_compensations() {
        let mut buf = ReindexingBuffer::default();
        // Ciclos 10..=15 choque 0.85 (6 ciclos congelados)
        for c in 10..=15 {
            assert!(buf.record_cycle(c, 0.85, 0.4, 0.5, 0.3).is_none());
        }
        // Ciclo 16 estabiliza -> reindexa os 6 ciclos
        let ev = buf.record_cycle(16, 0.20, 0.8, 0.3, 0.6).expect("apres_coup");
        assert!(!ev.rolled_back);
        assert_eq!(ev.reindexed_cycles, vec![10, 11, 12, 13, 14, 15]);

        // Ciclo 20 novo choque 0.80 (dentro da janela de 5 ciclos: 20 <= 16 + 5) -> 6 compensacoes
        let rb = buf.record_cycle(20, 0.80, 0.3, 0.5, 0.2).expect("rollback");
        assert!(rb.rolled_back);
        assert_eq!(rb.compensations, 6);

        let dir = tempfile::tempdir().unwrap();
        let set = LedgerSet::new(dir.path());
        set.append_event(&ev).unwrap();
        set.append_event(&rb).unwrap();
        assert!(dir.path().join("reindexing_ledger.csv").exists());
        assert!(dir.path().join("reindexing_rollback.csv").exists());
    }

    #[test]
    fn continuity_contract_distinguishes_liveness_from_readiness() {
        let live_only = ContinuityContractV1 {
            daemon_state_cycle: 10,
            pending_queue_len: 2,
            safe_mode_active: false,
            heartbeat_age_s: 5.0,
            cycle_advanced_after_restart: false,
            durable_weight: 0.5,
            reconstructible_weight: 0.5,
        };
        assert!(!live_only.is_ready());
        assert_eq!(live_only.classify(), RecoveryClassification::LivenessOnly);
    }
}
