// SPDX-License-Identifier: Apache-2.0
//! Poirazi-Koch dendritic qualia layer + Lacanian Symbolic Scar & Field.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

fn sigmoid(z: f64) -> f64 {
    1.0 / (1.0 + (-z.clamp(-40.0, 40.0)).exp())
}

fn deterministic_weight(seed: usize, row: usize, col: usize) -> f64 {
    let h = ((seed as u64).wrapping_mul(6364136223846793005))
        ^ ((row as u64).wrapping_mul(1442695040888963407))
        ^ (col as u64);
    let unit = ((h.wrapping_mul(2685821657736338717) >> 32) as f64) / (u32::MAX as f64);
    (unit - 0.5) * 0.2
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DendriticCompartment {
    pub input_dim: usize,
    pub output_dim: usize,
    pub threshold: f64,
    pub weights: Vec<Vec<f64>>,
    pub bias: Vec<f64>,
}

impl DendriticCompartment {
    pub fn new(input_dim: usize, output_dim: usize, threshold: f64, seed: usize) -> Self {
        let in_d = input_dim.max(1);
        let out_d = output_dim.max(1);
        let weights = (0..out_d)
            .map(|r| (0..in_d).map(|c| deterministic_weight(seed, r, c)).collect())
            .collect();
        Self {
            input_dim: in_d,
            output_dim: out_d,
            threshold,
            weights,
            bias: vec![0.0; out_d],
        }
    }

    pub fn activate(&self, x: &[f64]) -> Vec<f64> {
        self.weights
            .iter()
            .zip(self.bias.iter())
            .map(|(row, b)| {
                let z: f64 = row.iter().zip(x.iter()).map(|(w, xi)| w * xi).sum::<f64>() + b;
                sigmoid(z - self.threshold + 0.5)
            })
            .collect()
    }

    pub fn update_weights(&mut self, x: &[f64], delta: &[f64], lr: f64) {
        for (row, &d) in self.weights.iter_mut().zip(delta.iter()) {
            for (w, &xi) in row.iter_mut().zip(x.iter()) {
                *w = (*w + lr * d * xi).clamp(-2.0, 2.0);
            }
        }
        for (b, &d) in self.bias.iter_mut().zip(delta.iter()) {
            *b = (*b + lr * d).clamp(-2.0, 2.0);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DendriticNeuron {
    pub n_compartments: usize,
    pub soma_dim: usize,
    pub dendrites: Vec<DendriticCompartment>,
    pub soma_weights: Vec<Vec<f64>>,
    pub soma_bias: Vec<f64>,
}

impl DendriticNeuron {
    pub fn new(input_dim: usize, n_compartments: usize, soma_dim: usize, seed: usize) -> Self {
        let n_comp = n_compartments.max(1);
        let s_dim = soma_dim.max(n_comp);
        let comp_in = (input_dim / n_comp).max(1);
        let comp_out = (s_dim / n_comp).max(1);
        let dendrites = (0..n_comp)
            .map(|c| DendriticCompartment::new(comp_in, comp_out, 0.5, seed * 31 + c))
            .collect();
        let actual_soma_in = comp_out * n_comp;
        let soma_weights = (0..s_dim)
            .map(|r| {
                (0..actual_soma_in)
                    .map(|c| deterministic_weight(seed + 997, r, c))
                    .collect()
            })
            .collect();
        Self {
            n_compartments: n_comp,
            soma_dim: s_dim,
            dendrites,
            soma_weights,
            soma_bias: vec![0.0; s_dim],
        }
    }

    pub fn forward(&self, x: &[f64]) -> Vec<f64> {
        let chunk = (x.len() / self.n_compartments).max(1);
        let mut soma_in = Vec::with_capacity(self.soma_dim);
        for (idx, dend) in self.dendrites.iter().enumerate() {
            let start = idx * chunk;
            let end = ((idx + 1) * chunk).min(x.len());
            let slice = if start < x.len() { &x[start..end] } else { &[] };
            soma_in.extend(dend.activate(slice));
        }
        self.soma_weights
            .iter()
            .zip(self.soma_bias.iter())
            .map(|(row, b)| {
                let z: f64 = row.iter().zip(soma_in.iter()).map(|(w, si)| w * si).sum::<f64>() + b;
                z.tanh()
            })
            .collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DendriticQualiaLayer {
    pub input_dim: usize,
    pub n_neurons: usize,
    pub n_compartments: usize,
    pub neurons: Vec<DendriticNeuron>,
}

impl DendriticQualiaLayer {
    pub fn new(input_dim: usize, n_neurons: usize, n_compartments: usize) -> Self {
        let n_n = n_neurons.max(1);
        let soma_dim = (input_dim / n_n).max(n_compartments.max(1));
        let neurons = (0..n_n)
            .map(|i| DendriticNeuron::new(input_dim.max(1), n_compartments, soma_dim, i + 1))
            .collect();
        Self {
            input_dim,
            n_neurons: n_n,
            n_compartments: n_compartments.max(1),
            neurons,
        }
    }

    pub fn forward(&self, x: &[f64]) -> Vec<f64> {
        let mut out = Vec::with_capacity(self.input_dim.max(self.n_neurons));
        for neuron in &self.neurons {
            out.extend(neuron.forward(x));
        }
        out.truncate(self.input_dim.max(1));
        out
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QualiaSymbolicScar {
    pub scar_id: String,
    pub symbolic_inscription: String,
    pub real_rupture: String,
    pub repetition_count: usize,
    pub emergence_threshold: usize,
    pub signifier_chain: Vec<String>,
    pub quilting_point: Option<String>,
    pub symbolic_intensity: f64,
}

impl QualiaSymbolicScar {
    pub fn new(scar_id: impl Into<String>, inscription: impl Into<String>, rupture: impl Into<String>) -> Self {
        let ins = inscription.into();
        Self {
            scar_id: scar_id.into(),
            signifier_chain: vec![ins.clone()],
            symbolic_inscription: ins,
            real_rupture: rupture.into(),
            repetition_count: 0,
            emergence_threshold: 3,
            quilting_point: None,
            symbolic_intensity: 0.0,
        }
    }

    pub fn repeat_inscription(&mut self, new_context: &str) {
        self.repetition_count += 1;
        self.signifier_chain
            .push(format!("repeticao_{}: {new_context}", self.repetition_count));
        self.symbolic_intensity =
            (self.repetition_count as f64 / self.emergence_threshold.max(1) as f64).min(1.0);
        if self.repetition_count >= self.emergence_threshold && self.quilting_point.is_none() {
            self.quilting_point = Some(format!(
                "emergencia_apos_{}_repeticoes",
                self.repetition_count
            ));
        }
    }

    pub fn get_phenomenal_emergence(&self) -> String {
        if self.repetition_count < self.emergence_threshold {
            format!(
                "Cicatriz latente (repeticoes: {}/{})",
                self.repetition_count, self.emergence_threshold
            )
        } else if let Some(qp) = &self.quilting_point {
            format!(
                "Qualia emergente: {} [costurado em: {}]",
                self.symbolic_inscription, qp
            )
        } else {
            format!("Qualia emergente: {}", self.symbolic_inscription)
        }
    }

    pub fn rupture_encounter(&mut self, new_rupture: impl Into<String>) {
        self.real_rupture = new_rupture.into();
        self.repetition_count = 0;
        self.symbolic_intensity = 0.0;
        self.quilting_point = None;
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SymbolicQualiaField {
    pub scars: HashMap<String, QualiaSymbolicScar>,
    pub real_ruptures: Vec<String>,
    pub symbolic_chains: Vec<Vec<String>>,
    pub imaginary_narratives: Vec<String>,
    next_id: u64,
}

const MAX_SCARS: usize = 512;
const MAX_CHAINS: usize = 256;

impl SymbolicQualiaField {
    pub fn inscribe_scar(&mut self, inscription: &str, real_rupture: &str) -> String {
        self.next_id += 1;
        if self.scars.len() >= MAX_SCARS {
            let oldest_id = format!("scar-{}", self.next_id.saturating_sub(MAX_SCARS as u64));
            self.scars.remove(&oldest_id);
        }
        let id = format!("scar-{}", self.next_id);
        let scar = QualiaSymbolicScar::new(id.clone(), inscription, real_rupture);
        self.scars.insert(id.clone(), scar);
        self.real_ruptures.push(real_rupture.to_string());
        if self.real_ruptures.len() > MAX_SCARS {
            let excess = self.real_ruptures.len() - MAX_SCARS;
            self.real_ruptures.drain(0..excess);
        }
        id
    }

    pub fn repeat_scar(&mut self, scar_id: &str, context: &str) {
        if let Some(scar) = self.scars.get_mut(scar_id) {
            scar.repeat_inscription(context);
            if scar.quilting_point.is_some() {
                let chain: Vec<String> = self
                    .scars
                    .values()
                    .filter(|s| s.quilting_point.is_some() && s.symbolic_intensity > 0.5)
                    .map(|s| s.symbolic_inscription.clone())
                    .collect();
                if !chain.is_empty() && !self.symbolic_chains.contains(&chain) {
                    self.imaginary_narratives
                        .push(format!("Narrativa: {}", chain.join(" -> ")));
                    self.symbolic_chains.push(chain);
                    if self.symbolic_chains.len() > MAX_CHAINS {
                        let excess = self.symbolic_chains.len() - MAX_CHAINS;
                        self.symbolic_chains.drain(0..excess);
                    }
                    if self.imaginary_narratives.len() > MAX_CHAINS {
                        let excess = self.imaginary_narratives.len() - MAX_CHAINS;
                        self.imaginary_narratives.drain(0..excess);
                    }
                }
            }
        }
    }

    pub fn emerged_count(&self) -> usize {
        self.scars
            .values()
            .filter(|s| s.quilting_point.is_some())
            .count()
    }
}
