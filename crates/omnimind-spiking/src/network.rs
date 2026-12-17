//! Deterministic SPINS spiking network with explicit SplitMix64 PRNG
//! and real delayed synaptic propagation.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::membrane::{MembraneState, SpikeNeuron, RESTING_MP};
use crate::synapse::{Synapse, SynapseType, MAX_NEUROMODULATION};

/// Deterministic SplitMix64 PRNG (no external `rand` dependency required).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        Self { state: seed.wrapping_add(0x9E37_79B9_7F4A_7C15) }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_unit_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / ((1u64 << 53) as f64))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StepOutcome {
    pub t: u64,
    pub n_spikes: usize,
    pub states: Vec<MembraneState>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkSummary {
    pub t: u64,
    pub n_neurons: usize,
    pub n_synapses: usize,
    pub total_spikes: u64,
    pub spikes_per_neuron: Vec<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpikingNetwork {
    pub rng: SplitMix64,
    pub neurons: Vec<SpikeNeuron>,
    pub synapses: Vec<Synapse>,
    pub t: u64,
    pub spike_history: Vec<usize>,
    pub neuromodulators: HashMap<String, f64>,
}

impl SpikingNetwork {
    pub fn new(n_neurons: usize, seed: u64) -> Self {
        let neurons = (0..n_neurons).map(SpikeNeuron::new).collect();
        Self {
            rng: SplitMix64::new(seed),
            neurons,
            synapses: Vec::new(),
            t: 0,
            spike_history: Vec::new(),
            neuromodulators: HashMap::new(),
        }
    }

    pub fn set_neuromodulator(&mut self, name: impl Into<String>, value: f64) {
        self.neuromodulators
            .insert(name.into(), value.clamp(0.0, MAX_NEUROMODULATION));
    }

    pub fn add_synapse(&mut self, syn: Synapse) -> usize {
        let idx = self.synapses.len();
        self.synapses.push(syn);
        idx
    }

    fn collect_synaptic_inputs(&mut self) -> Vec<f64> {
        let n = self.neurons.len();
        let mut inputs = vec![0.0; n];

        for syn in &mut self.synapses {
            if let Some(pre) = self.neurons.get(syn.pre_id) {
                if pre.is_spiking() {
                    let drive = syn.weight * (pre.mp - RESTING_MP);
                    if syn.synapse_type == SynapseType::Delay {
                        syn.enqueue_spike(self.t, drive);
                    } else if syn.post_id < n {
                        inputs[syn.post_id] += drive;
                    }
                }
            }
            if syn.synapse_type == SynapseType::Delay && syn.post_id < n {
                inputs[syn.post_id] += syn.pop_due_drive(self.t);
            }
        }
        inputs
    }

    fn update_synapses(&mut self) {
        let nm = &self.neuromodulators;
        let spiked_flags: Vec<bool> = self.neurons.iter().map(|n| n.is_spiking()).collect();
        let t = self.t;

        for syn in &mut self.synapses {
            let pre_spiked = spiked_flags.get(syn.pre_id).copied().unwrap_or(false);
            let post_spiked = spiked_flags.get(syn.post_id).copied().unwrap_or(false);

            match syn.synapse_type {
                SynapseType::Static => {}
                SynapseType::Habituating => {
                    if pre_spiked {
                        syn.habituate(nm);
                    } else if syn.recovery > 0 && t % syn.recovery == 0 {
                        syn.recover();
                    }
                }
                SynapseType::Sensitized => {
                    let facil_spiked = syn
                        .facilitator_id
                        .and_then(|fid| spiked_flags.get(fid).copied())
                        .unwrap_or(false);
                    if facil_spiked {
                        syn.sensitize(true, nm);
                    }
                }
                SynapseType::Conditioned => {
                    if pre_spiked {
                        syn.last_pre_spike_t = Some(t);
                    }
                    if post_spiked {
                        syn.last_post_spike_t = Some(t);
                        syn.condition(nm);
                    }
                }
                SynapseType::Delay => {
                    if pre_spiked {
                        syn.last_pre_spike_t = Some(t);
                    }
                    if post_spiked {
                        syn.last_post_spike_t = Some(t);
                        syn.adapt_delay(nm);
                    }
                }
            }
        }
    }

    pub fn step(&mut self, external_inputs: &[f64]) -> StepOutcome {
        let syn_inputs = self.collect_synaptic_inputs();
        let mut n_spikes = 0usize;
        let mut states = Vec::with_capacity(self.neurons.len());

        for (i, neuron) in self.neurons.iter_mut().enumerate() {
            let ext = external_inputs.get(i).copied().unwrap_or(0.0);
            let st = neuron.step(ext + syn_inputs[i], self.t);
            if neuron.is_spiking() {
                n_spikes += 1;
            }
            states.push(st);
        }

        self.update_synapses();
        self.t += 1;
        self.spike_history.push(n_spikes);

        StepOutcome {
            t: self.t,
            n_spikes,
            states,
        }
    }

    pub fn summary(&self) -> NetworkSummary {
        let spikes_per_neuron: Vec<u64> = self.neurons.iter().map(|n| n.spike_count).collect();
        let total_spikes = spikes_per_neuron.iter().sum();
        NetworkSummary {
            t: self.t,
            n_neurons: self.neurons.len(),
            n_synapses: self.synapses.len(),
            total_spikes,
            spikes_per_neuron,
        }
    }
}
