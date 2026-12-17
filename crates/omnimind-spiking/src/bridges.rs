//! Homeostatic SNN bridges ported to pure Rust:
//! - `GlialVagusBridge` (9 neurons, Steuber 2007 pause coding, vagus sedative)
//! - `BodySpeciesBridge` (6 neurons, per-step windowed immune rate)

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::network::SpikingNetwork;
use crate::synapse::{Synapse, SynapseType};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlialLayer {
    Allow,
    Observe,
    Compress,
    Quarantine,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct GlialVagusSnapshot {
    pub mem_pressure: f64,
    pub swap_ratio: f64,
    pub t_variance: f64,
    pub drift_from_baseline: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlialVagusOutput {
    pub t: u64,
    pub glial_layer: GlialLayer,
    pub vagus_sedative: bool,
    pub vagus_factor: f64,
    pub pause_code: f64,
    pub learned_delay: f64,
    pub delay_learned: bool,
    pub habituated: bool,
    pub sensitized: bool,
    pub persistent_stress: bool,
}

/// 9-neuron SPINS bridge coupling host stress telemetry to glial phagocytosis
/// and vagal sedation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlialVagusBridge {
    pub net: SpikingNetwork,
    baseline_pause: f64,
    last_pause_code: f64,
    stress_window: VecDeque<bool>,
    delay_syn_idx: usize,
}

impl GlialVagusBridge {
    pub fn new(seed: u64) -> Self {
        let mut net = SpikingNetwork::new(9, seed);
        for i in 0..4 {
            net.add_synapse(Synapse::new(i, 4, 2.0, SynapseType::Habituating).with_habituation(0.05, 100));
            net.add_synapse(Synapse::new(i, 6, 1.5, SynapseType::Habituating).with_habituation(0.08, 80));
        }
        net.add_synapse(Synapse::new(5, 4, 1.0, SynapseType::Sensitized).with_sos(0.8, 5));
        net.add_synapse(Synapse::new(5, 6, 1.0, SynapseType::Sensitized).with_sos(0.6, 5));
        let delay_syn_idx = net.add_synapse(
            Synapse::new(7, 8, 1.0, SynapseType::Delay).with_delay(1.0, 0.1),
        );

        Self {
            net,
            baseline_pause: 10.0,
            last_pause_code: 1.0,
            stress_window: VecDeque::with_capacity(12),
            delay_syn_idx,
        }
    }

    pub fn step(&mut self, snap: GlialVagusSnapshot) -> GlialVagusOutput {
        let stress_active = snap.mem_pressure > 0.5
            || snap.swap_ratio > 0.7
            || snap.t_variance > 200.0
            || snap.drift_from_baseline > 0.4;

        let recent_stress_count = self.stress_window.iter().filter(|&&x| x).count();
        let persistent_prev = recent_stress_count >= 3;
        let vagus_sedative_prev = persistent_prev && self.last_pause_code < 0.5;
        let vagus_factor = if vagus_sedative_prev {
            1.0
        } else {
            (1.0 - self.last_pause_code).clamp(0.0, 1.0)
        };
        self.net.set_neuromodulator("vagus", vagus_factor);

        let mut feats = [0.0_f64; 9];
        feats[0] = snap.mem_pressure.clamp(0.0, 1.0) * 150.0;
        feats[1] = snap.swap_ratio.clamp(0.0, 1.0) * 200.0;
        feats[2] = (snap.t_variance.max(0.0) / 300.0).min(1.0) * 150.0;
        feats[3] = snap.drift_from_baseline.max(0.0) * 100.0;
        feats[5] = if stress_active { 1000.0 } else { 0.0 };
        feats[7] = if snap.mem_pressure > 0.4 || snap.swap_ratio > 0.6 {
            1000.0
        } else {
            0.0
        };

        let out = self.net.step(&feats);
        let glial_last = self.net.neurons[4].last_spike_time;
        let current_pause = match glial_last {
            Some(ts) => out.t.saturating_sub(ts) as f64,
            None => 10.0,
        };
        let pause_ratio = current_pause / self.baseline_pause.max(1.0);
        self.baseline_pause = 0.9 * self.baseline_pause + 0.1 * current_pause;
        let pause_code = (1.0 / pause_ratio.max(0.3)).clamp(0.0, 1.0);
        self.last_pause_code = pause_code;

        let facil_spiking = self.net.neurons[5].is_spiking();
        if self.stress_window.len() >= 10 {
            self.stress_window.pop_front();
        }
        self.stress_window.push_back(stress_active || facil_spiking);
        let persistent = self.stress_window.iter().filter(|&&x| x).count() >= 3;

        let glial_layer = if !stress_active && !facil_spiking && !persistent {
            GlialLayer::Allow
        } else if !persistent {
            GlialLayer::Observe
        } else if pause_code >= 0.45 {
            GlialLayer::Compress
        } else {
            GlialLayer::Quarantine
        };

        let vagus_sedative = persistent && pause_code < 0.5;
        let delay_syn = &self.net.synapses[self.delay_syn_idx];
        let habituated = self.net.synapses[0..4].iter().any(|s| s.weight < s.base_weight * 0.95);

        GlialVagusOutput {
            t: out.t,
            glial_layer,
            vagus_sedative,
            vagus_factor,
            pause_code,
            learned_delay: delay_syn.delay,
            delay_learned: delay_syn.target_delay.is_some(),
            habituated,
            sensitized: facil_spiking,
            persistent_stress: persistent,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct BodySpeciesSnapshot {
    pub drift_from_baseline: f64,
    pub pressure: f64,
    pub cpu_temp_c: f64,
    pub similarity: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BodySpeciesOutput {
    pub t: u64,
    pub immune_response: f64,
    pub pause_code: f64,
    pub habituated: bool,
    pub sensitized: bool,
    pub window_spike_rate: f64,
}

/// 6-neuron SPINS bridge for host body-species homeostasis with fixed per-step
/// spike-rate windowing (preventing cumulative saturation).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BodySpeciesBridge {
    pub net: SpikingNetwork,
    baseline_pause: f64,
    integrator_spike_window: VecDeque<bool>,
}

impl BodySpeciesBridge {
    pub fn new(seed: u64) -> Self {
        let mut net = SpikingNetwork::new(6, seed);
        for i in 0..4 {
            net.add_synapse(Synapse::new(i, 4, 2.0, SynapseType::Habituating).with_habituation(0.05, 100));
        }
        net.add_synapse(Synapse::new(5, 4, 1.0, SynapseType::Sensitized).with_sos(0.8, 5));
        Self {
            net,
            baseline_pause: 10.0,
            integrator_spike_window: VecDeque::with_capacity(20),
        }
    }

    pub fn step(&mut self, snap: BodySpeciesSnapshot) -> BodySpeciesOutput {
        let mut feats = [0.0_f64; 6];
        feats[0] = snap.drift_from_baseline.max(0.0) * 100.0;
        feats[1] = (1.0 - snap.pressure.clamp(0.0, 1.0)) * 100.0;
        feats[2] = (snap.cpu_temp_c - 50.0).max(0.0) * 50.0;
        feats[3] = (1.0 - snap.similarity.clamp(0.0, 1.0)) * 200.0;
        feats[5] = if snap.drift_from_baseline > 0.4 || snap.cpu_temp_c > 80.0 {
            1000.0
        } else {
            0.0
        };

        let out = self.net.step(&feats);
        let spiked_now = self.net.neurons[4].is_spiking();
        if self.integrator_spike_window.len() >= 20 {
            self.integrator_spike_window.pop_front();
        }
        self.integrator_spike_window.push_back(spiked_now);

        let window_spike_rate = self.integrator_spike_window.iter().filter(|&&s| s).count() as f64
            / (self.integrator_spike_window.len().max(1) as f64);
        let immune_response = (window_spike_rate * 2.5).clamp(0.0, 1.0);

        let current_pause = match self.net.neurons[4].last_spike_time {
            Some(ts) => out.t.saturating_sub(ts) as f64,
            None => 10.0,
        };
        let pause_ratio = current_pause / self.baseline_pause.max(1.0);
        self.baseline_pause = 0.9 * self.baseline_pause + 0.1 * current_pause;
        let pause_code = (1.0 / pause_ratio.max(0.3)).clamp(0.0, 1.0);

        BodySpeciesOutput {
            t: out.t,
            immune_response,
            pause_code,
            habituated: self.net.synapses[0..4].iter().any(|s| s.weight < s.base_weight * 0.95),
            sensitized: self.net.neurons[5].is_spiking(),
            window_spike_rate,
        }
    }
}
