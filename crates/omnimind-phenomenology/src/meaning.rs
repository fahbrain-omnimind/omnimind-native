// SPDX-License-Identifier: Apache-2.0
//! Autopoietic MeaningMaker (`ValueSystem`, `GoalHierarchy`, `NarrativeConstructor`).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MeaningSource {
    Purpose,
    Significance,
    Coherence,
    Transcendence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValueCategory {
    Growth,
    Connection,
    Achievement,
    Autonomy,
    Contribution,
    Understanding,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Value {
    pub value_id: String,
    pub name: String,
    pub description: String,
    pub category: ValueCategory,
    pub importance: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Goal {
    pub goal_id: String,
    pub description: String,
    pub importance: f64,
    pub aligned_values: Vec<String>,
    pub parent_goal: Option<String>,
    pub sub_goals: Vec<String>,
    pub progress: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NarrativeEvent {
    pub event_id: String,
    pub description: String,
    pub meaning: String,
    pub connected_values: Vec<String>,
    pub narrative_role: String,
    pub significance: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MeaningProfile {
    pub coherence_score: f64,
    pub purpose_score: f64,
    pub significance_score: f64,
    pub transcendence_score: f64,
    pub overall_meaning: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ValueSystem {
    pub values: HashMap<String, Value>,
    next_id: u64,
}

impl ValueSystem {
    pub fn add_value(
        &mut self,
        name: &str,
        description: &str,
        category: ValueCategory,
        importance: f64,
    ) -> String {
        self.next_id += 1;
        let id = format!("val-{}", self.next_id);
        self.values.insert(
            id.clone(),
            Value {
                value_id: id.clone(),
                name: name.to_string(),
                description: description.to_string(),
                category,
                importance: importance.clamp(0.0, 1.0),
            },
        );
        id
    }

    pub fn assess_value_alignment(&self, value_ids: &[String]) -> f64 {
        if value_ids.is_empty() {
            return 0.0;
        }
        let sum: f64 = value_ids
            .iter()
            .filter_map(|id| self.values.get(id))
            .map(|v| v.importance)
            .sum();
        (sum / value_ids.len() as f64).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GoalHierarchy {
    pub goals: HashMap<String, Goal>,
    next_id: u64,
}

impl GoalHierarchy {
    pub fn add_goal(
        &mut self,
        description: &str,
        importance: f64,
        aligned_values: Vec<String>,
        parent_goal: Option<String>,
    ) -> String {
        self.next_id += 1;
        let id = format!("goal-{}", self.next_id);
        let valid_parent = parent_goal.filter(|pid| self.goals.contains_key(pid));
        if let Some(pid) = &valid_parent {
            if let Some(p) = self.goals.get_mut(pid) {
                p.sub_goals.push(id.clone());
            }
        }
        self.goals.insert(
            id.clone(),
            Goal {
                goal_id: id.clone(),
                description: description.to_string(),
                importance: importance.clamp(0.0, 1.0),
                aligned_values,
                parent_goal: valid_parent,
                sub_goals: Vec::new(),
                progress: 0.0,
            },
        );
        id
    }

    pub fn update_goal_progress(&mut self, goal_id: &str, progress: f64) {
        if let Some(g) = self.goals.get_mut(goal_id) {
            g.progress = progress.clamp(0.0, 1.0);
        }
    }

    pub fn assess_goal_coherence(&self) -> f64 {
        if self.goals.is_empty() {
            return 0.0;
        }
        let aligned = self
            .goals
            .values()
            .filter(|g| !g.aligned_values.is_empty())
            .count();
        (aligned as f64 / self.goals.len() as f64).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NarrativeConstructor {
    pub events: Vec<NarrativeEvent>,
    next_id: u64,
}

const MAX_NARRATIVE_EVENTS: usize = 1024;

impl NarrativeConstructor {
    pub fn add_event(
        &mut self,
        description: &str,
        meaning: &str,
        connected_values: Vec<String>,
        narrative_role: &str,
        significance: f64,
    ) -> String {
        self.next_id += 1;
        let id = format!("evt-{}", self.next_id);
        self.events.push(NarrativeEvent {
            event_id: id.clone(),
            description: description.to_string(),
            meaning: meaning.to_string(),
            connected_values,
            narrative_role: narrative_role.to_string(),
            significance: significance.clamp(0.0, 1.0),
        });
        if self.events.len() > MAX_NARRATIVE_EVENTS {
            let excess = self.events.len() - MAX_NARRATIVE_EVENTS;
            self.events.drain(0..excess);
        }
        id
    }

    pub fn assess_narrative_coherence(&self) -> f64 {
        if self.events.is_empty() {
            return 0.0;
        }
        let anchored = self
            .events
            .iter()
            .filter(|e| !e.meaning.is_empty() && !e.connected_values.is_empty())
            .count();
        (anchored as f64 / self.events.len() as f64).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MeaningMaker {
    pub value_system: ValueSystem,
    pub goal_hierarchy: GoalHierarchy,
    pub narrative: NarrativeConstructor,
}

impl MeaningMaker {
    pub fn create_meaning_from_experience(
        &mut self,
        description: &str,
        meaning: &str,
        value_ids: Vec<String>,
        significance: f64,
    ) -> MeaningProfile {
        self.narrative.add_event(
            description,
            meaning,
            value_ids,
            "chapter",
            significance,
        );
        self.assess_life_meaning()
    }

    pub fn assess_life_meaning(&self) -> MeaningProfile {
        let coherence = self.narrative.assess_narrative_coherence();
        let purpose = self.goal_hierarchy.assess_goal_coherence();
        let significance = if self.narrative.events.is_empty() {
            0.0
        } else {
            self.narrative.events.iter().map(|e| e.significance).sum::<f64>()
                / self.narrative.events.len() as f64
        };
        let transcendence = if self.value_system.values.is_empty() {
            0.0
        } else {
            let trans_vals = self
                .value_system
                .values
                .values()
                .filter(|v| {
                    matches!(
                        v.category,
                        ValueCategory::Contribution | ValueCategory::Understanding | ValueCategory::Connection
                    )
                })
                .count();
            trans_vals as f64 / self.value_system.values.len() as f64
        };
        let overall = (0.3 * coherence + 0.3 * purpose + 0.2 * significance + 0.2 * transcendence)
            .clamp(0.0, 1.0);
        MeaningProfile {
            coherence_score: coherence,
            purpose_score: purpose,
            significance_score: significance,
            transcendence_score: transcendence,
            overall_meaning: overall,
        }
    }
}
