//! Public pure-Rust SPINS 6-state spiking neural model, biological
//! plasticity rules, and homeostatic bridges for OmniMind Native.

pub mod bridges;
pub mod membrane;
pub mod network;
pub mod pulsional;
pub mod synapse;

pub use bridges::{
    BodySpeciesBridge, BodySpeciesOutput, BodySpeciesSnapshot, GlialLayer, GlialVagusBridge,
    GlialVagusOutput, GlialVagusSnapshot,
};
pub use membrane::{MembraneState, SpikeNeuron, PEAK_MP, RESTING_MP, THRESHOLD};
pub use network::{NetworkSummary, SplitMix64, SpikingNetwork, StepOutcome};
pub use pulsional::{
    predict_energy_ranks, EnergyRankPrediction, EnergyVector, FourthKnotRegister,
    ShadowSpikingGateway, SpikingGateway, SpikingShadowTelemetry,
};
pub use synapse::{Synapse, SynapseType, K_COND};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neuron_traverses_six_states_a_to_f_on_sustained_drive() {
        let mut n = SpikeNeuron::new(0);
        n.state = MembraneState::A;
        n.mp = RESTING_MP;
        let mut visited = Vec::new();
        for t in 0..10 {
            let st = n.step(20.0, t);
            visited.push(st);
        }
        assert!(visited.contains(&MembraneState::B));
        assert!(visited.contains(&MembraneState::C));
        assert!(visited.contains(&MembraneState::D));
        assert!(visited.contains(&MembraneState::E));
        assert!(visited.contains(&MembraneState::F));
        assert!(n.spike_count >= 1);
    }

    #[test]
    fn habituation_reduces_weight_on_repeated_pre_spikes() {
        let mut net = SpikingNetwork::new(2, 42);
        net.neurons[0].state = MembraneState::A;
        net.add_synapse(Synapse::new(0, 1, 10.0, SynapseType::Habituating).with_habituation(1.0, 100));
        for _ in 0..12 {
            net.step(&[20.0, 0.0]);
        }
        assert!(net.synapses[0].weight < 10.0);
    }

    #[test]
    fn classical_conditioning_follows_k_cond_formula() {
        let mut syn = Synapse::new(0, 1, 1.0, SynapseType::Conditioned);
        syn.last_pre_spike_t = Some(0);
        syn.last_post_spike_t = Some(3);
        let nm = std::collections::HashMap::new();
        syn.condition(&nm);
        let expected = 1.0 + K_COND * (1.0 - 3.0 / 100.0);
        assert!((syn.weight - expected).abs() < 1e-12);
    }

    #[test]
    fn delay_synapse_propagates_with_learned_latency() {
        let mut net = SpikingNetwork::new(2, 42);
        net.neurons[0].state = MembraneState::C;
        net.neurons[0].mp = PEAK_MP;
        net.neurons[1].state = MembraneState::A;
        net.add_synapse(Synapse::new(0, 1, 2.0, SynapseType::Delay).with_delay(3.0, 0.1));

        // Step 0: neuron 0 runs in state C and sets spiked=true
        net.step(&[0.0, 0.0]);
        assert!((net.neurons[1].mp - RESTING_MP).abs() < 1e-9);
        // Step 1: collect_synaptic_inputs enqueues spike at t=1 for delivery at t=4
        net.step(&[0.0, 0.0]);
        net.step(&[0.0, 0.0]);
        net.step(&[0.0, 0.0]);
        assert!((net.neurons[1].mp - RESTING_MP).abs() < 1e-9);
        // Step 4: delayed spike arrives and depolarizes neuron 1
        net.step(&[0.0, 0.0]);
        assert!(net.neurons[1].mp > RESTING_MP);
    }

    #[test]
    fn glial_vagus_bridge_escalates_and_triggers_sedative() {
        let mut bridge = GlialVagusBridge::new(42);
        let calm = GlialVagusSnapshot {
            mem_pressure: 0.1,
            swap_ratio: 0.05,
            t_variance: 10.0,
            drift_from_baseline: 0.02,
        };
        let out_calm = bridge.step(calm);
        assert_eq!(out_calm.glial_layer, GlialLayer::Allow);

        let stress = GlialVagusSnapshot {
            mem_pressure: 0.85,
            swap_ratio: 0.80,
            t_variance: 250.0,
            drift_from_baseline: 0.60,
        };
        let mut saw_escalated = false;
        for _ in 0..10 {
            let out = bridge.step(stress);
            if matches!(out.glial_layer, GlialLayer::Compress | GlialLayer::Quarantine) {
                saw_escalated = true;
            }
        }
        assert!(saw_escalated);
    }

    #[test]
    fn body_species_bridge_uses_per_step_window_rate() {
        let mut bridge = BodySpeciesBridge::new(42);
        let normal = BodySpeciesSnapshot {
            drift_from_baseline: 0.05,
            pressure: 0.95,
            cpu_temp_c: 48.0,
            similarity: 0.98,
        };
        for _ in 0..15 {
            let out = bridge.step(normal);
            assert!(out.immune_response <= 1.0);
        }
    }
}
