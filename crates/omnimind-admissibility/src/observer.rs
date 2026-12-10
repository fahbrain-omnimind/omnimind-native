// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `AdmissibilityObserver` — non-invasive runtime hook (READ-ONLY).
//!
//! Reads precision weights, Granger causality, neutrosophic indeterminacy/
//! triples and rhizomatic latencies without modifying runtime behaviour.
//! At cycle end it commits `A_h → A_{h+1}` and persists periodically.

use crate::registry::{AdmissibilityRegistry, AdmissibilityRegistryConfig, TifTriple};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Observer connecting the registry to the loop (i5 parity).
#[derive(Debug, Clone)]
pub struct AdmissibilityObserver {
    pub registry: AdmissibilityRegistry,
    pub cycle_count: u64,
    pub enabled: bool,
    pub writer_id: String,
    pub persist_every: u64,
    pub state_path: Option<PathBuf>,
}

impl Default for AdmissibilityObserver {
    fn default() -> Self {
        Self {
            registry: AdmissibilityRegistry::default(),
            cycle_count: 0,
            enabled: false,
            writer_id: "unknown".to_string(),
            persist_every: 10,
            state_path: None,
        }
    }
}

impl AdmissibilityObserver {
    /// Builds an enabled observer; loads a previous snapshot when present.
    pub fn new(
        writer_id: &str,
        state_path: Option<PathBuf>,
        config: AdmissibilityRegistryConfig,
    ) -> Self {
        let mut registry = AdmissibilityRegistry::new(config);
        registry.writer_id = Some(writer_id.to_string());
        registry.history_path = state_path.as_ref().map(|p| {
            p.with_file_name(format!(
                "admissibility_registry_history.{writer_id}.jsonl"
            ))
        });
        if let Some(path) = &state_path {
            if path.is_file() {
                // Fail-open: a corrupt snapshot starts a fresh registry.
                let _ = registry.load(path);
            }
        }
        Self {
            registry,
            cycle_count: 0,
            enabled: true,
            writer_id: writer_id.to_string(),
            persist_every: 10,
            state_path,
        }
    }

    pub fn observe_precision_weights(&mut self, weights: &BTreeMap<String, f64>) {
        if self.enabled {
            self.registry.update_from_precision_weighter(weights);
        }
    }

    /// `causality` keys use the `"source->target"` format.
    pub fn observe_granger_causality(&mut self, causality: &BTreeMap<String, f64>) {
        if !self.enabled {
            return;
        }
        let parsed: BTreeMap<(String, String), f64> = causality
            .iter()
            .filter_map(|(key, value)| {
                key.split_once("->")
                    .map(|(s, t)| ((s.to_string(), t.to_string()), *value))
            })
            .collect();
        self.registry.update_from_granger(&parsed);
    }

    pub fn observe_neutrosophic_indeterminacy(&mut self, indeterminacy: &BTreeMap<String, f64>) {
        if self.enabled {
            self.registry.update_from_neutrosophic_router(indeterminacy);
        }
    }

    pub fn observe_neutrosophic_triples(&mut self, triples: &BTreeMap<String, TifTriple>) {
        if self.enabled {
            self.registry.update_from_neutrosophic_triples(triples);
        }
    }

    /// Returns the rhizomatic z-score (`None` while the window is small).
    pub fn observe_rizomatic_latency(
        &mut self,
        latencies: &BTreeMap<String, f64>,
        rizo_gate_active: bool,
    ) -> Option<f64> {
        if !self.enabled {
            return None;
        }
        self.registry
            .update_from_rizomatic(latencies, rizo_gate_active)
    }

    /// Called at the end of each integration cycle.
    pub fn cycle_commit(&mut self) -> bool {
        if !self.enabled {
            return false;
        }
        self.cycle_count += 1;
        let changed = self.registry.commit();
        if changed || self.cycle_count.is_multiple_of(self.persist_every) {
            if let Some(path) = &self.state_path {
                if let Err(err) = self.registry.persist(path) {
                    // Never silent: persistence failure must be visible.
                    eprintln!("admissibility observer: persist failed: {err}");
                }
            }
        }
        changed
    }

    /// Registry summary (i5 `get_summary`).
    pub fn get_summary(&self) -> Value {
        if !self.enabled {
            return serde_json::json!({"enabled": false});
        }
        let mut summary = self.registry.summary();
        if let Some(obj) = summary.as_object_mut() {
            obj.insert("enabled".into(), Value::Bool(true));
            obj.insert("writer_id".into(), Value::String(self.writer_id.clone()));
        }
        summary
    }

    /// Summary plus the `admissible` compatibility flag
    /// (enabled AND (changed OR activation candidates present)).
    pub fn get_status(&self) -> Value {
        let mut summary = self.get_summary();
        let enabled = summary
            .get("enabled")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let has_changed = summary
            .get("has_changed")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let has_candidates = summary
            .get("activation_candidates")
            .and_then(Value::as_array)
            .map(|a| !a.is_empty())
            .unwrap_or(false);
        if let Some(obj) = summary.as_object_mut() {
            obj.insert(
                "admissible".into(),
                Value::Bool(enabled && (has_changed || has_candidates)),
            );
        }
        summary
    }

    pub fn health_check(&self) -> Value {
        serde_json::json!({
            "enabled": self.enabled,
            "cycle_count": self.cycle_count,
            "registry_history_len": self.registry.history.len(),
            "deactivation_counters": self.registry.deactivation_counters.len(),
            "activation_counters": self.registry.activation_counters.len(),
            "pathway_counters": self.registry.pathway_counters.len(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_disabled_observer_is_inert() {
        let mut obs = AdmissibilityObserver::default();
        obs.observe_precision_weights(&BTreeMap::from([("a".into(), 0.0)]));
        assert!(!obs.cycle_commit());
        assert_eq!(obs.registry.history.len(), 0);
    }

    #[test]
    fn test_cycle_commit_and_persist() {
        let dir = std::env::temp_dir().join(format!("adm_obs_{}", std::process::id()));
        let path = dir.join("latest.json");
        let mut obs = AdmissibilityObserver::new(
            "test_writer",
            Some(path.clone()),
            AdmissibilityRegistryConfig {
                activation_threshold: 1,
                ..Default::default()
            },
        );
        obs.observe_neutrosophic_indeterminacy(&BTreeMap::from([("f".into(), 0.9)]));
        assert!(obs.cycle_commit());
        assert!(path.is_file());
        assert_eq!(obs.health_check()["cycle_count"], 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
