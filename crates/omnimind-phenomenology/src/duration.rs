// SPDX-License-Identifier: Apache-2.0
//! Duração e intencionalidade longitudinal (Bergson / Prado Jr. / Bento Prado Neto):
//! distingue interpenetração de passado virtual por ressonância da mera justaposição
//! Markoviana de ticks discretos, e acompanha arcos intencionais (busca -> cumprimento).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VirtualTrace {
    pub cycle: u64,
    pub state: Vec<f64>,
    pub affect_intensity: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntentStatus {
    Open,
    Fulfilled,
    Frustrated,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentArc {
    pub id: String,
    pub opened_cycle: u64,
    pub closed_cycle: Option<u64>,
    pub status: IntentStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DurationOutcome {
    /// Fração do peso ressonante vinda de traços não-adjacentes (`cycle < t - 1`).
    pub interpenetration_index: f64,
    /// Ciclo do traço passado mais fortemente reativado no presente.
    pub strongest_echo_cycle: Option<u64>,
    /// Taxa de cumprimento entre arcos intencionais encerrados (`[0, 1]`).
    pub longitudinal_fulfillment: f64,
    pub open_intents: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LongitudinalDuration {
    traces: Vec<VirtualTrace>,
    max_traces: usize,
    intents: Vec<IntentArc>,
    current_cycle: u64,
}

impl Default for LongitudinalDuration {
    fn default() -> Self {
        Self::new(64)
    }
}

impl LongitudinalDuration {
    pub fn new(max_traces: usize) -> Self {
        Self {
            traces: Vec::new(),
            max_traces: max_traces.max(4),
            intents: Vec::new(),
            current_cycle: 0,
        }
    }

    pub fn open_intent(&mut self, id: impl Into<String>) {
        let id = id.into();
        if self
            .intents
            .iter()
            .any(|a| a.id == id && a.status == IntentStatus::Open)
        {
            return;
        }
        self.intents.push(IntentArc {
            id,
            opened_cycle: self.current_cycle,
            closed_cycle: None,
            status: IntentStatus::Open,
        });
    }

    pub fn resolve_intent(&mut self, id: &str, fulfilled: bool) {
        if let Some(arc) = self
            .intents
            .iter_mut()
            .rev()
            .find(|a| a.id == id && a.status == IntentStatus::Open)
        {
            arc.status = if fulfilled {
                IntentStatus::Fulfilled
            } else {
                IntentStatus::Frustrated
            };
            arc.closed_cycle = Some(self.current_cycle);
        }
    }

    /// Registra o presente e calcula a reativação do passado virtual por ressonância.
    pub fn step(&mut self, current_state: &[f64], affect_intensity: f64) -> DurationOutcome {
        self.current_cycle += 1;
        let t = self.current_cycle;
        let intensity = affect_intensity.clamp(0.05, 1.0);

        let mut total_w = 0.0f64;
        let mut non_adjacent_w = 0.0f64;
        let mut best: Option<(u64, f64)> = None;

        for tr in &self.traces {
            let sim = cosine_sim(current_state, &tr.state).max(0.0);
            let w = sim * tr.affect_intensity;
            total_w += w;
            if tr.cycle + 1 < t {
                non_adjacent_w += w;
            }
            if best.map(|(_, bw)| w > bw).unwrap_or(true) && w > 0.0 {
                best = Some((tr.cycle, w));
            }
        }

        let interpenetration_index = if total_w > 1e-9 {
            (non_adjacent_w / total_w).clamp(0.0, 1.0)
        } else {
            0.0
        };

        self.traces.push(VirtualTrace {
            cycle: t,
            state: current_state.to_vec(),
            affect_intensity: intensity,
        });
        if self.traces.len() > self.max_traces {
            self.traces.remove(0);
        }

        let mut fulfilled = 0usize;
        let mut closed = 0usize;
        let mut open = 0usize;
        for a in &self.intents {
            match a.status {
                IntentStatus::Open => open += 1,
                IntentStatus::Fulfilled => {
                    fulfilled += 1;
                    closed += 1;
                }
                IntentStatus::Frustrated => closed += 1,
            }
        }
        let longitudinal_fulfillment = if closed > 0 {
            fulfilled as f64 / closed as f64
        } else {
            0.0
        };

        DurationOutcome {
            interpenetration_index,
            strongest_echo_cycle: best.map(|(c, _)| c),
            longitudinal_fulfillment,
            open_intents: open,
        }
    }
}

fn cosine_sim(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    if n == 0 {
        return 0.0;
    }
    let (mut dot, mut na, mut nb) = (0.0, 0.0, 0.0);
    for i in 0..n {
        dot += a[i] * b[i];
        na += a[i] * a[i];
        nb += b[i] * b[i];
    }
    let denom = (na * nb).sqrt();
    if denom > 1e-12 {
        dot / denom
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_adjacent_resonant_trace_drives_interpenetration() {
        let mut d = LongitudinalDuration::new(16);
        d.open_intent("manter_coerencia");
        let _ = d.step(&[1.0, 0.0, 0.0], 0.9); // ciclo 1
        let _ = d.step(&[0.0, 1.0, 0.0], 0.2); // ciclo 2 (ortogonal)
        // ciclo 3 ressoa com ciclo 1 (não-adjacente), não com ciclo 2
        let out = d.step(&[1.0, 0.0, 0.0], 0.7);
        assert!(out.interpenetration_index > 0.9);
        assert_eq!(out.strongest_echo_cycle, Some(1));

        d.resolve_intent("manter_coerencia", true);
        let out2 = d.step(&[0.5, 0.5, 0.0], 0.5);
        assert!((out2.longitudinal_fulfillment - 1.0).abs() < 1e-9);
        assert_eq!(out2.open_intents, 0);
    }
}
