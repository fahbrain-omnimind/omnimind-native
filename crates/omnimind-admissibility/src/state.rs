// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `AdmissibilityState` — the admissible operation space at instant `h` (`A_h`).

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// State of the admissible operation space (equality deliberately ignores
/// `timestamp`, `history_hash` and `change_reason`, mirroring the i5 class).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdmissibilityState {
    #[serde(default)]
    pub active_components: BTreeSet<String>,
    #[serde(default)]
    pub active_heads: BTreeSet<String>,
    #[serde(default)]
    pub active_faces: BTreeSet<String>,
    #[serde(default)]
    pub active_operators: BTreeSet<String>,
    #[serde(default)]
    pub active_pathways: BTreeSet<String>,
    #[serde(default)]
    pub invariants: BTreeMap<String, f64>,
    #[serde(default)]
    pub timestamp: String,
    #[serde(default)]
    pub history_hash: String,
    #[serde(default)]
    pub change_reason: String,
}

impl PartialEq for AdmissibilityState {
    fn eq(&self, other: &Self) -> bool {
        self.active_components == other.active_components
            && self.active_heads == other.active_heads
            && self.active_faces == other.active_faces
            && self.active_operators == other.active_operators
            && self.active_pathways == other.active_pathways
            && self.invariants == other.invariants
    }
}

impl AdmissibilityState {
    /// Builds `A_0` — the fixed initial OmniMind set (i5 `_build_initial_state`).
    pub fn initial() -> Self {
        let set = |items: &[&str]| items.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>();
        Self {
            active_components: set(&[
                "innovation",
                "surprise",
                "relevance",
                "trauma",
                "excess",
                "regulatory",
                "sinthome",
                "delta",
                "psi",
                "embedding_psi",
            ]),
            active_heads: set(&["piaget", "vygotsky", "bowlby", "lacan", "wallon", "stern"]),
            active_faces: set(&[
                "phi",
                "psi",
                "sigma",
                "epsilon",
                "lambda_vibration",
                "blit_axe",
                "plitogenic_contradiction",
                "aleph_resonance",
                "maat_balance",
                "omega_teleology",
                "gamma_flow",
                "zeta_void",
            ]),
            active_operators: set(&["I", "N", "R", "C"]),
            active_pathways: set(&["workspace", "causal"]),
            invariants: [
                ("continuity".to_string(), 0.85),
                ("coherence".to_string(), 0.75),
                ("sovereignty".to_string(), 0.80),
            ]
            .into_iter()
            .collect(),
            timestamp: crate::utc_now_iso8601(),
            history_hash: String::new(),
            change_reason: "initial".to_string(),
        }
    }

    /// Deterministic JSON representation (sorted sets via BTreeSet).
    pub fn to_dict(&self) -> serde_json::Value {
        serde_json::to_value(self).unwrap_or(serde_json::Value::Null)
    }

    /// Restores a state from JSON (missing fields default).
    pub fn from_dict(value: &serde_json::Value) -> Self {
        serde_json::from_value(value.clone()).unwrap_or_else(|_| Self::initial())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initial_state_contents_and_equality() {
        let a = AdmissibilityState::initial();
        assert_eq!(a.active_components.len(), 10);
        assert_eq!(a.active_heads.len(), 6);
        assert_eq!(a.active_faces.len(), 12);
        assert_eq!(a.active_operators.len(), 4);
        let mut b = a.clone();
        b.timestamp = "different".into();
        b.history_hash = "abc".into();
        b.change_reason = "other".into();
        // Equality ignores volatile fields.
        assert_eq!(a, b);
        b.active_faces.insert("new_face".into());
        assert_ne!(a, b);
    }

    #[test]
    fn test_json_roundtrip() {
        let mut a = AdmissibilityState::initial();
        a.change_reason = "test".into();
        let value = a.to_dict();
        let b = AdmissibilityState::from_dict(&value);
        assert_eq!(a, b);
        assert_eq!(b.change_reason, "test");
    }
}
