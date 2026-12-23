// SPDX-License-Identifier: Apache-2.0
//! Phenomenological, semantic, GWT-ignition, and dream-observer primitives
//! ported from `omnimind-kilombo` into native deterministic Rust.

pub mod discourse;
pub mod dream;
pub mod duration;
pub mod horizon;
pub mod ignition;
pub mod meaning;
pub mod qualia;

pub use discourse::{DiscourseObservation, DiscoursePosition, DiscourseTurnObserver};
pub use dream::{DreamCycleSummary, DreamObserver, SleepState};
pub use duration::{DurationOutcome, IntentArc, IntentStatus, LongitudinalDuration, VirtualTrace};
pub use horizon::{HorizonOutcome, HorizonTracker};
pub use ignition::{IgnitionCandidate, IgnitionOutcome, WorkspaceIgnitionEngine};
pub use meaning::{
    Goal, GoalHierarchy, MeaningMaker, MeaningProfile, MeaningSource, NarrativeConstructor,
    NarrativeEvent, Value, ValueCategory, ValueSystem,
};
pub use qualia::{
    DendriticCompartment, DendriticNeuron, DendriticQualiaLayer, QualiaSymbolicScar,
    SymbolicQualiaField,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dendritic_layer_and_symbolic_scar_field_work() {
        let layer = DendriticQualiaLayer::new(16, 4, 2);
        let x: Vec<f64> = (0..16).map(|i| (i as f64) * 0.05).collect();
        let out = layer.forward(&x);
        assert_eq!(out.len(), 16);
        assert!(out.iter().all(|v| v.is_finite() && *v >= -1.0 && *v <= 1.0));

        let mut field = SymbolicQualiaField::default();
        let sid = field.inscribe_scar("esforco_alto", "ruptura_carga");
        assert_eq!(field.emerged_count(), 0);
        field.repeat_scar(&sid, "turno_1");
        field.repeat_scar(&sid, "turno_2");
        field.repeat_scar(&sid, "turno_3");
        assert_eq!(field.emerged_count(), 1);
        assert!(!field.imaginary_narratives.is_empty());
    }

    #[test]
    fn meaning_maker_ignition_and_dream_observer_work() {
        let mut mm = MeaningMaker::default();
        let v1 = mm.value_system.add_value("clareza", "Rigor cientifico", ValueCategory::Understanding, 0.9);
        let g1 = mm.goal_hierarchy.add_goal("Fechar loop", 0.8, vec![v1.clone()], None);
        mm.goal_hierarchy.update_goal_progress(&g1, 0.5);
        let prof = mm.create_meaning_from_experience("Ciclo", "Integracao", vec![v1], 0.85);
        assert!(prof.overall_meaning > 0.7);

        let mut gwt = WorkspaceIgnitionEngine::new(0.5);
        let out = gwt.compete(&[
            IgnitionCandidate {
                module_id: "qualia".into(),
                activation_score: 0.4,
                content_summary: "low".into(),
            },
            IgnitionCandidate {
                module_id: "meaning_maker".into(),
                activation_score: 0.82,
                content_summary: "high".into(),
            },
        ]);
        assert!(out.ignited);
        assert_eq!(out.winner_id.as_deref(), Some("meaning_maker"));
        assert_eq!(gwt.ignition_count, 1);

        let mut dream = DreamObserver::default();
        let mut last = None;
        for i in 0..10 {
            last = Some(dream.observe_cycle([0.6 + (i as f64) * 0.02, 0.5, 0.4, 0.3]));
        }
        let summary = last.unwrap();
        assert_eq!(summary.sleep_state, SleepState::Rem);
        assert!(summary.theta_eff_mean > 0.0);
    }
}
