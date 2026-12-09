// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `AdmissibilityHook` — observer + federation wiring for runtime loops.
//!
//! The loop feeds per-module precision weights each cycle; the hook commits
//! `A_h → A_{h+1}` READ-ONLY and, when the admissible space changes, records a
//! shadow-mode `observe_only` proposal in the federation ledger.

use crate::federation::AdmissibilityFederation;
use crate::observer::AdmissibilityObserver;
use crate::registry::AdmissibilityRegistryConfig;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Composite hook: observer (registry) + federation (ledger/gate).
pub struct AdmissibilityHook {
    pub observer: AdmissibilityObserver,
    pub federation: AdmissibilityFederation,
}

impl AdmissibilityHook {
    /// Builds an enabled hook.
    ///
    /// `state_path` enables snapshot persistence (atomic tmp+rename);
    /// `ledger_path` enables the append-only federation ledger. Both are
    /// optional — with `None` the hook still computes and can be queried.
    pub fn new(
        writer_id: &str,
        state_path: Option<PathBuf>,
        ledger_path: Option<PathBuf>,
        config: AdmissibilityRegistryConfig,
    ) -> Self {
        Self {
            observer: AdmissibilityObserver::new(writer_id, state_path, config),
            federation: AdmissibilityFederation::with_ledger(ledger_path),
        }
    }

    /// One runtime step: observes precision weights, commits the admissible
    /// space and fires the shadow transition when it changed.
    pub fn cycle(&mut self, precision_weights: &BTreeMap<String, f64>) -> bool {
        if !self.observer.enabled {
            return false;
        }
        self.observer.observe_precision_weights(precision_weights);
        let changed = self.observer.cycle_commit();
        if changed {
            let state = self.observer.registry.get_admissible_set().clone();
            let admissibility = serde_json::json!({
                "history_length": self.observer.registry.history.len(),
                "admissibility": state.to_dict(),
            });
            let _ = self
                .federation
                .observe_transition(&state.change_reason, &admissibility);
        }
        changed
    }
}

impl Default for AdmissibilityHook {
    fn default() -> Self {
        Self {
            observer: AdmissibilityObserver::default(),
            federation: AdmissibilityFederation::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cycle_observes_and_commits() {
        let mut hook = AdmissibilityHook::new(
            "test",
            None,
            None,
            AdmissibilityRegistryConfig {
                deactivation_threshold: 1,
                ..Default::default()
            },
        );
        let weights = BTreeMap::from([("delta".to_string(), 0.0001)]);
        assert!(hook.cycle(&weights));
        assert!(!hook
            .observer
            .registry
            .get_admissible_set()
            .active_components
            .contains("delta"));
        assert!(hook.observer.registry.history.len() >= 2);
    }

    #[test]
    fn test_cycle_without_change() {
        let mut hook = AdmissibilityHook::new(
            "test",
            None,
            None,
            AdmissibilityRegistryConfig::default(),
        );
        let weights = BTreeMap::from([("delta".to_string(), 1.0)]);
        assert!(!hook.cycle(&weights));
    }
}
