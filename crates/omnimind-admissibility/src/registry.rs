// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `AdmissibilityRegistry` — history-dependent admissible space `A_h → A_{h+1}`.
//!
//! Faithful port of the i5 `admissibility_registry.py`: threshold counters over
//! precision weights (deactivation), neutrosophic indeterminacy/triples
//! (activation), Granger causality (new pathways) and a rhizomatic latency gate.
//! READ-ONLY w.r.t. the runtime: computes the next admissible space, never
//! applies changes to execution.

use crate::state::AdmissibilityState;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

/// NSM — Neutrosophic Stability Measure: `(T + (1−I) + (1−F)) / 3`.
pub fn compute_nsm(t: f64, i: f64, f: f64) -> f64 {
    (t + (1.0 - i) + (1.0 - f)) / 3.0
}

/// Observed neutrosophic triple per face.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
pub struct TifTriple {
    #[serde(rename = "T")]
    pub t: f64,
    #[serde(rename = "I")]
    pub i: f64,
    #[serde(rename = "F")]
    pub f: f64,
}

/// NSM per face plus aggregate.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NsmState {
    pub per_face: BTreeMap<String, f64>,
    pub aggregate: f64,
}

/// Registry thresholds (i5 constructor defaults).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdmissibilityRegistryConfig {
    pub activation_threshold: u64,
    pub deactivation_threshold: u64,
    pub granger_persistence: u64,
    pub weight_floor: f64,
    pub indeterminacy_high: f64,
    pub granger_strong: f64,
    pub rizo_z_threshold: f64,
}

impl Default for AdmissibilityRegistryConfig {
    fn default() -> Self {
        Self {
            activation_threshold: 100,
            deactivation_threshold: 200,
            granger_persistence: 50,
            weight_floor: 0.001,
            indeterminacy_high: 0.7,
            granger_strong: 0.7,
            rizo_z_threshold: 3.0,
        }
    }
}

/// Registry of the admissible operation space.
#[derive(Debug, Clone)]
pub struct AdmissibilityRegistry {
    pub config: AdmissibilityRegistryConfig,
    pub history: Vec<AdmissibilityState>,
    pub deactivation_counters: BTreeMap<String, u64>,
    pub activation_counters: BTreeMap<String, u64>,
    pub pathway_counters: BTreeMap<(String, String), u64>,
    signal_history: VecDeque<Value>,
    neutrosophic_triples: BTreeMap<String, TifTriple>,
    rizo_window: VecDeque<f64>,
    pub writer_id: Option<String>,
    pub history_path: Option<PathBuf>,
    initial_state: AdmissibilityState,
}

impl Default for AdmissibilityRegistry {
    fn default() -> Self {
        Self::new(AdmissibilityRegistryConfig::default())
    }
}

impl AdmissibilityRegistry {
    pub fn new(config: AdmissibilityRegistryConfig) -> Self {
        Self {
            config,
            history: Vec::new(),
            deactivation_counters: BTreeMap::new(),
            activation_counters: BTreeMap::new(),
            pathway_counters: BTreeMap::new(),
            signal_history: VecDeque::new(),
            neutrosophic_triples: BTreeMap::new(),
            rizo_window: VecDeque::new(),
            writer_id: None,
            history_path: None,
            initial_state: AdmissibilityState::initial(),
        }
    }

    fn push_signal(&mut self, signal: Value) {
        // Cap at 10_000 like the Python deque(maxlen=10_000).
        if self.signal_history.len() >= 10_000 {
            self.signal_history.pop_front();
        }
        self.signal_history.push_back(signal);
    }

    /// PrecisionWeighter → deactivation counters (weight < floor counts up).
    pub fn update_from_precision_weighter(&mut self, weights: &BTreeMap<String, f64>) {
        for (name, weight) in weights {
            let counter = self.deactivation_counters.entry(name.clone()).or_insert(0);
            if *weight < self.config.weight_floor {
                *counter += 1;
            } else {
                *counter = 0;
            }
        }
        self.push_signal(serde_json::json!({
            "source": "precision_weighter",
            "weights": weights,
        }));
    }

    /// Neutrosophic router → activation counters (I > high counts up).
    pub fn update_from_neutrosophic_router(&mut self, indeterminacy: &BTreeMap<String, f64>) {
        for (face, i) in indeterminacy {
            let counter = self.activation_counters.entry(face.clone()).or_insert(0);
            if *i > self.config.indeterminacy_high {
                *counter += 1;
            } else {
                *counter = 0;
            }
        }
        self.push_signal(serde_json::json!({
            "source": "neutrosophic_router",
            "indeterminacy": indeterminacy,
        }));
    }

    /// Full `<T,I,F>` triples → activation counters + NSM snapshot.
    pub fn update_from_neutrosophic_triples(&mut self, triples: &BTreeMap<String, TifTriple>) {
        for (face, tif) in triples {
            let counter = self.activation_counters.entry(face.clone()).or_insert(0);
            if tif.i > self.config.indeterminacy_high {
                *counter += 1;
            } else {
                *counter = 0;
            }
        }
        self.neutrosophic_triples = triples.clone();
        self.push_signal(serde_json::json!({
            "source": "neutrosophic_triples",
            "triples": triples,
        }));
    }

    /// NSM per face and aggregate; `None` when no triple was observed
    /// (absence is absence — never a synthetic NSM zero).
    pub fn compute_nsm_state(&self) -> Option<NsmState> {
        if self.neutrosophic_triples.is_empty() {
            return None;
        }
        let per_face: BTreeMap<String, f64> = self
            .neutrosophic_triples
            .iter()
            .map(|(face, t)| (face.clone(), compute_nsm(t.t, t.i, t.f)))
            .collect();
        let aggregate = per_face.values().sum::<f64>() / per_face.len() as f64;
        Some(NsmState {
            per_face,
            aggregate,
        })
    }

    /// Granger causality `(source,target) → g` → pathway counters.
    pub fn update_from_granger(&mut self, causality: &BTreeMap<(String, String), f64>) {
        let current: BTreeSet<String> = self
            .get_admissible_set()
            .active_pathways
            .iter()
            .cloned()
            .collect();
        for ((source, target), g) in causality {
            let pathway_key = format!("{source}->{target}");
            let counter = self
                .pathway_counters
                .entry((source.clone(), target.clone()))
                .or_insert(0);
            if *g > self.config.granger_strong && !current.contains(&pathway_key) {
                *counter += 1;
            } else {
                *counter = 0;
            }
        }
        let normalized: BTreeMap<String, f64> = causality
            .iter()
            .map(|((s, t), g)| (format!("{s}->{t}"), *g))
            .collect();
        self.push_signal(serde_json::json!({
            "source": "granger",
            "causality": normalized,
        }));
    }

    /// Rhizomatic latency gate: `log1p` L2 norm + z-score over a 64-sample
    /// window. Returns `None` until 8 samples exist (i5 parity).
    pub fn update_from_rizomatic(
        &mut self,
        latencies: &BTreeMap<String, f64>,
        rizo_gate_active: bool,
    ) -> Option<f64> {
        if latencies.is_empty() {
            return None;
        }
        // Audit D1 (i5 2026-11-15): log1p per channel balances the ordinal
        // scales before the L2 norm (l_kernel would dominate raw ms).
        let l_bus = latencies
            .values()
            .map(|v| (v.max(0.0) + 1.0).ln().powi(2))
            .sum::<f64>()
            .sqrt();
        if self.rizo_window.len() >= 64 {
            self.rizo_window.pop_front();
        }
        self.rizo_window.push_back(l_bus);
        self.push_signal(serde_json::json!({
            "source": "rizomatic",
            "l_bus": l_bus,
            "latencies": latencies,
        }));
        if self.rizo_window.len() < 8 {
            return None;
        }
        let n = self.rizo_window.len() as f64;
        let mean = self.rizo_window.iter().sum::<f64>() / n;
        // Sample standard deviation (n−1), like Python statistics.stdev.
        let var = self
            .rizo_window
            .iter()
            .map(|v| (v - mean).powi(2))
            .sum::<f64>()
            / (n - 1.0);
        // Identical samples: naive float mean leaves ~1e-33 fuzz; Python's
        // exact statistics.stdev returns 0.0. Floor tiny variance explicitly.
        let stdev = if var > 1e-24 { var.sqrt() } else { 1e-9 };
        let z = (l_bus - mean) / stdev;
        if rizo_gate_active && z.abs() > self.config.rizo_z_threshold {
            *self
                .pathway_counters
                .entry(("body_stress".into(), "reconfig".into()))
                .or_insert(0) += 1;
        } else if rizo_gate_active {
            self.pathway_counters
                .insert(("body_stress".into(), "reconfig".into()), 0);
        }
        Some(z)
    }

    /// Computes `A_{h+1}` from persistence counters (does not mutate runtime).
    pub fn compute_next_state(&mut self) -> AdmissibilityState {
        let current = self.get_admissible_set().clone();
        let mut next = AdmissibilityState {
            active_components: current.active_components.clone(),
            active_heads: current.active_heads.clone(),
            active_faces: current.active_faces.clone(),
            active_operators: current.active_operators.clone(),
            active_pathways: current.active_pathways.clone(),
            invariants: current.invariants.clone(),
            timestamp: crate::utc_now_iso8601(),
            history_hash: String::new(),
            change_reason: String::new(),
        };
        let mut reasons: Vec<String> = Vec::new();

        for (name, count) in &self.deactivation_counters {
            if *count >= self.config.deactivation_threshold
                && next.active_components.remove(name)
            {
                reasons.push(format!(
                    "precision_weighter_deactivation:{name}({count}steps)"
                ));
            }
        }
        for (face, count) in &self.activation_counters {
            if *count >= self.config.activation_threshold && next.active_faces.insert(face.clone())
            {
                reasons.push(format!("neutrosophic_activation:{face}({count}steps)"));
            }
        }
        for ((source, target), count) in &self.pathway_counters {
            if *count >= self.config.granger_persistence {
                let key = format!("{source}->{target}");
                if next.active_pathways.insert(key.clone()) {
                    reasons.push(format!("granger_new_pathway:{key}({count}steps)"));
                }
            }
        }

        next.change_reason = if reasons.is_empty() {
            "no_change".to_string()
        } else {
            reasons.join("; ")
        };
        next.history_hash = self.compute_history_hash();
        next
    }

    /// Appends one history line (JSONL) when a history path is configured.
    fn append_history_record(&self, state: &AdmissibilityState) {
        let Some(path) = &self.history_path else {
            return;
        };
        let record = serde_json::json!({
            "seq": self.history.len().saturating_sub(1),
            "ts": state.timestamp,
            "change_reason": state.change_reason,
            "state": state.to_dict(),
        });
        if let Err(err) = crate::append_ledger_line(path, &record) {
            // Never silent: surface through stderr (no logging crate here).
            eprintln!("admissibility: history append failed: {err}");
        }
    }

    /// Advances `A_h → A_{h+1}`; returns `true` when the admissible space changed.
    pub fn commit(&mut self) -> bool {
        if self.history.is_empty() {
            self.history.push(self.initial_state.clone());
        }
        let next = self.compute_next_state();
        self.history.push(next);
        let last = self.history.last().cloned().expect("just pushed");
        self.append_history_record(&last);
        self.has_admissibility_changed()
    }

    /// Current admissible space (`A_h`).
    pub fn get_admissible_set(&self) -> &AdmissibilityState {
        self.history.last().unwrap_or(&self.initial_state)
    }

    /// Yochanan test: did `A_h` change relative to `A_{h-1}`?
    pub fn has_admissibility_changed(&self) -> bool {
        if self.history.len() < 2 {
            return false;
        }
        let (last, prev) = (
            &self.history[self.history.len() - 1],
            &self.history[self.history.len() - 2],
        );
        last != prev
    }

    /// SHA-256 (first 16 hex) of the last 100 signals.
    pub fn compute_history_hash(&self) -> String {
        let recent: Vec<&Value> = self.signal_history.iter().rev().take(100).collect();
        let encoded = serde_json::to_string(&recent).unwrap_or_default();
        let digest = Sha256::digest(encoded.as_bytes());
        format!("{digest:x}")[..16].to_string()
    }

    /// Summary for observers/status payloads (i5 `summary()` parity).
    pub fn summary(&self) -> Value {
        let state = self.get_admissible_set();
        serde_json::json!({
            "history_length": self.history.len(),
            "has_changed": self.has_admissibility_changed(),
            "change_reason": state.change_reason,
            "current_state": state.to_dict(),
            "activation_candidates": self.activation_counters.iter()
                .filter(|(_, c)| **c > 0).map(|(k, _)| k.clone())
                .collect::<Vec<_>>(),
            "deactivation_candidates": self.deactivation_counters.iter()
                .filter(|(_, c)| **c > 0).map(|(k, _)| k.clone())
                .collect::<Vec<_>>(),
            "pathway_candidates": self.pathway_counters.iter()
                .filter(|(_, c)| **c > 0)
                .map(|((s, t), _)| format!("{s}->{t}"))
                .collect::<Vec<_>>(),
            "nsm": self.compute_nsm_state(),
            "config": self.config,
        })
    }

    /// Persists the current space + counters atomically (tmp+fsync+rename).
    pub fn persist(&self, path: &Path) -> std::io::Result<()> {
        let payload = serde_json::json!({
            "schema": "omnimind.admissibility.v1",
            "writer_id": self.writer_id,
            "state": self.get_admissible_set().to_dict(),
            "history_length": self.history.len(),
            "deactivation_counters": self.deactivation_counters,
            "activation_counters": self.activation_counters,
            "neutrosophic_triples": self.neutrosophic_triples,
        });
        crate::atomic_write_json(path, &payload)
    }

    /// Loads a persisted snapshot; keeps `A_h` as the latest history entry.
    pub fn load(&mut self, path: &Path) -> std::io::Result<()> {
        let raw = std::fs::read_to_string(path)?;
        let payload: Value = serde_json::from_str(&raw)?;
        if let Some(state) = payload.get("state") {
            let restored = AdmissibilityState::from_dict(state);
            self.history = vec![restored];
        }
        if let Some(counters) = payload.get("deactivation_counters") {
            self.deactivation_counters =
                serde_json::from_value(counters.clone()).unwrap_or_default();
        }
        if let Some(counters) = payload.get("activation_counters") {
            self.activation_counters =
                serde_json::from_value(counters.clone()).unwrap_or_default();
        }
        if let Some(triples) = payload.get("neutrosophic_triples") {
            self.neutrosophic_triples = serde_json::from_value(triples.clone()).unwrap_or_default();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(act: u64, deact: u64, pers: u64) -> AdmissibilityRegistryConfig {
        AdmissibilityRegistryConfig {
            activation_threshold: act,
            deactivation_threshold: deact,
            granger_persistence: pers,
            ..Default::default()
        }
    }

    #[test]
    fn test_nsm_measure() {
        assert!((compute_nsm(0.9, 0.1, 0.1) - 0.9).abs() < 1e-12);
        assert!((compute_nsm(0.0, 0.0, 0.0) - 2.0 / 3.0).abs() < 1e-12);
    }

    #[test]
    fn test_activation_after_threshold() {
        let mut reg = AdmissibilityRegistry::new(cfg(2, 200, 50));
        let ind = BTreeMap::from([("new_face".to_string(), 0.9)]);
        reg.update_from_neutrosophic_router(&ind);
        reg.update_from_neutrosophic_router(&ind);
        assert!(reg.commit());
        assert!(reg.get_admissible_set().active_faces.contains("new_face"));
        assert!(reg
            .get_admissible_set()
            .change_reason
            .contains("neutrosophic_activation:new_face"));
    }

    #[test]
    fn test_deactivation_after_threshold() {
        let mut reg = AdmissibilityRegistry::new(cfg(100, 2, 50));
        let weights = BTreeMap::from([("delta".to_string(), 0.0001)]);
        reg.update_from_precision_weighter(&weights);
        reg.update_from_precision_weighter(&weights);
        assert!(reg.commit());
        assert!(!reg.get_admissible_set().active_components.contains("delta"));
    }

    #[test]
    fn test_granger_new_pathway() {
        let mut reg = AdmissibilityRegistry::new(cfg(100, 200, 2));
        let causality = BTreeMap::from([(("a".to_string(), "b".to_string()), 0.95)]);
        reg.update_from_granger(&causality);
        reg.update_from_granger(&causality);
        assert!(reg.commit());
        assert!(reg.get_admissible_set().active_pathways.contains("a->b"));
    }

    #[test]
    fn test_rizomatic_gate_and_zscore() {
        let mut reg = AdmissibilityRegistry::new(cfg(100, 200, 1));
        let calm: BTreeMap<String, f64> = (0..8)
            .map(|i| (format!("l{i}"), 10.0))
            .collect();
        for _ in 0..7 {
            assert!(reg.update_from_rizomatic(&calm, false).is_none());
        }
        let z = reg.update_from_rizomatic(&calm, false).unwrap();
        // Identical samples: naive float mean leaves ~1e-15 fuzz (Python uses
        // exact arithmetic); the meaningful assertion is "effectively zero".
        assert!(z.abs() < 1e-3, "z={z}");
        // z_max for one outlier is (n−1)/√n; with the 64-sample window a
        // single spike yields |z| ≈ 7.9, so fill the window before spiking.
        for _ in 0..55 {
            let _ = reg.update_from_rizomatic(&calm, false);
        }
        let spike: BTreeMap<String, f64> = (0..8)
            .map(|i| (format!("l{i}"), 5000.0 + i as f64))
            .collect();
        let z2 = reg.update_from_rizomatic(&spike, true).unwrap();
        assert!(z2.abs() > 3.0, "z={z2}");
        assert!(reg.commit());
        assert!(reg
            .get_admissible_set()
            .active_pathways
            .contains("body_stress->reconfig"));
    }

    #[test]
    fn test_nsm_state_absent_and_present() {
        let mut reg = AdmissibilityRegistry::default();
        assert!(reg.compute_nsm_state().is_none());
        let triples = BTreeMap::from([(
            "phi".to_string(),
            TifTriple {
                t: 0.9,
                i: 0.1,
                f: 0.1,
            },
        )]);
        reg.update_from_neutrosophic_triples(&triples);
        let nsm = reg.compute_nsm_state().unwrap();
        assert!((nsm.aggregate - 0.9).abs() < 1e-12);
    }

    #[test]
    fn test_persist_and_load_roundtrip() {
        let dir = std::env::temp_dir().join(format!("adm_test_{}", std::process::id()));
        let path = dir.join("latest.json");
        let mut reg = AdmissibilityRegistry::new(cfg(1, 200, 50));
        reg.update_from_neutrosophic_router(&BTreeMap::from([("f".into(), 0.9)]));
        assert!(reg.commit());
        reg.persist(&path).unwrap();
        let mut loaded = AdmissibilityRegistry::default();
        loaded.load(&path).unwrap();
        assert!(loaded.get_admissible_set().active_faces.contains("f"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_history_hash_deterministic() {
        let mut reg = AdmissibilityRegistry::default();
        reg.update_from_precision_weighter(&BTreeMap::from([("a".into(), 0.5)]));
        let h1 = reg.compute_history_hash();
        let h2 = reg.compute_history_hash();
        assert_eq!(h1, h2);
        assert_eq!(h1.len(), 16);
    }
}
