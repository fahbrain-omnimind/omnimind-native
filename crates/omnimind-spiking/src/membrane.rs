//! SPINS 6-state (A–F) action-potential membrane state machine.
//!
//! Reference: Giseli de Sousa (UFSC, 2005), SPINS / Hi-NOON, with the
//! synaptic-input restriction where `S(t)` drives sub-threshold state `A`
//! (and hyperpolarized recovery `F` when returning to rest) while `B–E`
//! evolve deterministically.

use serde::{Deserialize, Serialize};

pub const MP_MIN: f64 = -80.0;
pub const MP_MAX: f64 = 60.0;
pub const RESTING_MP: f64 = -60.0;
pub const THRESHOLD: f64 = -45.0;
pub const PEAK_MP: f64 = 45.0;
pub const MIN_MP: f64 = -69.0;
pub const ALPHA: f64 = 20.0;
pub const MU: f64 = 25.0;
pub const ETA: f64 = 1.5;
pub const TAU: f64 = 0.0;

/// Six discrete action-potential phases (A–F).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MembraneState {
    /// Resting / sub-threshold integration (`S(t)` applies here).
    A,
    /// Supra-threshold depolarization rising toward peak.
    B,
    /// Action-potential peak (spike emitted).
    C,
    /// Post-spike repolarization.
    D,
    /// Undershoot minimum.
    E,
    /// Hyperpolarized recovery toward resting potential.
    F,
}

/// Single spiking neuron implementing the SPINS A–F state machine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpikeNeuron {
    pub neuron_id: usize,
    pub mp: f64,
    pub state: MembraneState,
    pub last_spike_time: Option<u64>,
    pub spike_count: u64,
    pub spiked: bool,
}

impl SpikeNeuron {
    pub fn new(neuron_id: usize) -> Self {
        Self {
            neuron_id,
            mp: RESTING_MP,
            state: MembraneState::F,
            last_spike_time: None,
            spike_count: 0,
            spiked: false,
        }
    }

    #[inline]
    pub fn is_spiking(&self) -> bool {
        self.spiked
    }

    #[inline]
    fn clamp_mp(&mut self) {
        self.mp = self.mp.clamp(MP_MIN, MP_MAX);
    }

    fn next_state(&self) -> MembraneState {
        match self.state {
            MembraneState::C => MembraneState::D,
            MembraneState::D => MembraneState::E,
            MembraneState::E => MembraneState::F,
            MembraneState::F => {
                if self.mp >= RESTING_MP {
                    MembraneState::A
                } else {
                    MembraneState::F
                }
            }
            MembraneState::B => {
                if self.mp >= PEAK_MP {
                    MembraneState::C
                } else if self.mp < THRESHOLD {
                    MembraneState::A
                } else {
                    MembraneState::B
                }
            }
            MembraneState::A => {
                if self.mp >= THRESHOLD {
                    MembraneState::B
                } else {
                    MembraneState::A
                }
            }
        }
    }

    /// Advance one discrete time step `t` with total synaptic input `synaptic_input`.
    pub fn step(&mut self, synaptic_input: f64, t: u64) -> MembraneState {
        self.spiked = false;
        match self.state {
            MembraneState::A => {
                self.mp = self.mp + TAU + synaptic_input;
            }
            MembraneState::B => {
                self.mp += ALPHA;
            }
            MembraneState::C => {
                self.mp = PEAK_MP;
                self.spiked = true;
                self.last_spike_time = Some(t);
                self.spike_count += 1;
            }
            MembraneState::D => {
                self.mp -= MU;
            }
            MembraneState::E => {
                self.mp = MIN_MP;
            }
            MembraneState::F => {
                self.mp += ETA + synaptic_input.max(0.0) * 0.25;
            }
        }
        self.clamp_mp();
        self.state = self.next_state();
        self.state
    }
}
