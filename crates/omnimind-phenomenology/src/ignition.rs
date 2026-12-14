// SPDX-License-Identifier: Apache-2.0
//! Global Workspace Theory (GWT) Winner-Take-All Ignition Engine.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IgnitionCandidate {
    pub module_id: String,
    pub activation_score: f64,
    pub content_summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IgnitionOutcome {
    pub winner_id: Option<String>,
    pub broadcast_content: Option<String>,
    pub activation_score: f64,
    pub ignited: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceIgnitionEngine {
    pub ignition_threshold: f64,
    pub last_winner: Option<String>,
    pub ignition_count: u64,
    pub broadcast_history: BTreeSet<String>,
}

impl Default for WorkspaceIgnitionEngine {
    fn default() -> Self {
        Self::new(0.5)
    }
}

impl WorkspaceIgnitionEngine {
    pub fn new(ignition_threshold: f64) -> Self {
        Self {
            ignition_threshold,
            last_winner: None,
            ignition_count: 0,
            broadcast_history: BTreeSet::new(),
        }
    }

    pub fn compete(&mut self, candidates: &[IgnitionCandidate]) -> IgnitionOutcome {
        let Some(best) = candidates.iter().max_by(|a, b| {
            a.activation_score
                .partial_cmp(&b.activation_score)
                .unwrap_or(std::cmp::Ordering::Equal)
        }) else {
            return IgnitionOutcome {
                winner_id: None,
                broadcast_content: None,
                activation_score: 0.0,
                ignited: false,
            };
        };

        if best.activation_score > self.ignition_threshold {
            self.last_winner = Some(best.module_id.clone());
            self.ignition_count += 1;
            self.broadcast_history.insert(best.module_id.clone());
            IgnitionOutcome {
                winner_id: Some(best.module_id.clone()),
                broadcast_content: Some(best.content_summary.clone()),
                activation_score: best.activation_score,
                ignited: true,
            }
        } else {
            IgnitionOutcome {
                winner_id: None,
                broadcast_content: None,
                activation_score: best.activation_score,
                ignited: false,
            }
        }
    }
}
