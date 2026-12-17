//! Biological synaptic plasticity rules: habituation, SOS sensitization,
//! classical conditioning (k = 1/450), and Steuber (2004) adaptive delay line.

use std::collections::{HashMap, VecDeque};

use serde::{Deserialize, Serialize};

pub const K_COND: f64 = 1.0 / 450.0;
pub const MAX_NEUROMODULATION: f64 = 2.0;
pub const MAX_DELAY_STEPS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SynapseType {
    Static,
    Habituating,
    Sensitized,
    Conditioned,
    Delay,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Synapse {
    pub pre_id: usize,
    pub post_id: usize,
    pub weight: f64,
    pub base_weight: f64,
    pub synapse_type: SynapseType,
    pub decrement_d: f64,
    pub recovery: u64,
    pub sos_weight: f64,
    pub facilitator_id: Option<usize>,
    pub delay: f64,
    pub base_delay: f64,
    pub delay_learning_rate: f64,
    pub min_delay: f64,
    pub max_delay: f64,
    pub target_delay: Option<f64>,
    pub last_pre_spike_t: Option<u64>,
    pub last_post_spike_t: Option<u64>,
    /// Real spike-propagation ring buffer holding `(delivery_t, weighted_drive)`.
    pending_spikes: VecDeque<(u64, f64)>,
}

impl Synapse {
    pub fn new(pre_id: usize, post_id: usize, weight: f64, synapse_type: SynapseType) -> Self {
        Self {
            pre_id,
            post_id,
            weight,
            base_weight: weight,
            synapse_type,
            decrement_d: 0.05,
            recovery: 100,
            sos_weight: 0.8,
            facilitator_id: None,
            delay: 1.0,
            base_delay: 1.0,
            delay_learning_rate: 0.1,
            min_delay: 0.5,
            max_delay: MAX_DELAY_STEPS as f64,
            target_delay: None,
            last_pre_spike_t: None,
            last_post_spike_t: None,
            pending_spikes: VecDeque::new(),
        }
    }

    pub fn with_habituation(mut self, decrement_d: f64, recovery: u64) -> Self {
        self.decrement_d = decrement_d;
        self.recovery = recovery.max(1);
        self
    }

    pub fn with_sos(mut self, sos_weight: f64, facilitator_id: usize) -> Self {
        self.sos_weight = sos_weight;
        self.facilitator_id = Some(facilitator_id);
        self
    }

    pub fn with_delay(mut self, delay: f64, learning_rate: f64) -> Self {
        self.delay = delay.clamp(self.min_delay, self.max_delay);
        self.base_delay = self.delay;
        self.delay_learning_rate = learning_rate;
        self
    }

    #[inline]
    pub fn effective_delay_steps(&self) -> u64 {
        if self.synapse_type == SynapseType::Delay {
            self.delay.round().clamp(1.0, MAX_DELAY_STEPS as f64) as u64
        } else {
            0
        }
    }

    pub fn enqueue_spike(&mut self, current_t: u64, drive: f64) {
        let deliver_t = current_t + self.effective_delay_steps();
        self.pending_spikes.push_back((deliver_t, drive));
    }

    pub fn pop_due_drive(&mut self, current_t: u64) -> f64 {
        let mut total = 0.0;
        while let Some(&(deliver_t, _)) = self.pending_spikes.front() {
            if deliver_t <= current_t {
                if let Some((_, drive)) = self.pending_spikes.pop_front() {
                    total += drive;
                }
            } else {
                break;
            }
        }
        total
    }

    pub fn habituate(&mut self, nm: &HashMap<String, f64>) {
        let vagus = nm.get("vagus").copied().unwrap_or(0.0).clamp(0.0, MAX_NEUROMODULATION);
        let scale = (1.0 - 0.5 * vagus).max(0.1);
        self.weight = (self.weight - self.decrement_d * scale).max(0.05 * self.base_weight);
    }

    pub fn recover(&mut self) {
        if self.weight < self.base_weight {
            self.weight = (self.weight + 0.01 * self.base_weight).min(self.base_weight);
        }
    }

    pub fn sensitize(&mut self, facilitator_spiking: bool, nm: &HashMap<String, f64>) {
        if !facilitator_spiking {
            return;
        }
        let vagus = nm.get("vagus").copied().unwrap_or(0.0).clamp(0.0, MAX_NEUROMODULATION);
        let gain = 1.0 + vagus;
        self.weight = (self.weight + self.sos_weight * gain).min(4.0 * self.base_weight);
    }

    pub fn condition(&mut self, nm: &HashMap<String, f64>) {
        if let (Some(t_pre), Some(t_post)) = (self.last_pre_spike_t, self.last_post_spike_t) {
            if t_post >= t_pre {
                let dt = (t_post - t_pre) as f64;
                let proximity = (1.0 - dt / 100.0).max(0.0);
                let vagus = nm.get("vagus").copied().unwrap_or(0.0).clamp(0.0, MAX_NEUROMODULATION);
                let delta = K_COND * proximity * (1.0 + vagus);
                self.weight = (self.weight + delta).min(4.0 * self.base_weight);
            }
        }
    }

    /// Steuber (2004) non-Hebbian adaptive delay learning.
    pub fn adapt_delay(&mut self, _nm: &HashMap<String, f64>) {
        if let (Some(t_pre), Some(t_post)) = (self.last_pre_spike_t, self.last_post_spike_t) {
            let dt = t_post.saturating_sub(t_pre).max(1) as f64;
            self.target_delay = Some(dt);
            self.delay = (self.delay + self.delay_learning_rate * (dt - self.delay))
                .clamp(self.min_delay, self.max_delay);
        }
    }
}
