// SPDX-License-Identifier: Apache-2.0
//! Observador auditável de posição discursiva (4 discursos de Lacan — Tobias, FAMERP 2017):
//! opera estritamente sobre enunciados textuais (nunca inventado a partir de tensão numérica),
//! retornando `Indeterminate` (TRMU) quando a confiança da rubrica é insuficiente.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiscoursePosition {
    Master,
    University,
    Hysteric,
    Analyst,
    Indeterminate,
}

impl DiscoursePosition {
    fn idx(self) -> Option<usize> {
        match self {
            Self::Master => Some(0),
            Self::University => Some(1),
            Self::Hysteric => Some(2),
            Self::Analyst => Some(3),
            Self::Indeterminate => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscourseObservation {
    pub position: DiscoursePosition,
    /// Scores normalizados `[Master, University, Hysteric, Analyst]`.
    pub scores: [f64; 4],
    pub confidence: f64,
    /// `true` quando houve giro discursivo em relação ao turno determinado anterior.
    pub discursive_shift: bool,
    /// Matriz de transição 4×4 acumulada (`[from][to]`).
    pub transition_matrix: [[u64; 4]; 4],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscourseTurnObserver {
    min_confidence: f64,
    last_determined: Option<DiscoursePosition>,
    transitions: [[u64; 4]; 4],
}

impl Default for DiscourseTurnObserver {
    fn default() -> Self {
        Self {
            min_confidence: 0.35,
            last_determined: None,
            transitions: [[0; 4]; 4],
        }
    }
}

const MASTER_MARKERS: &[&str] = &[
    "faça",
    "obedeça",
    "tem que",
    "deve ser",
    "ordem",
    "proibido",
    "regra fixa",
    "must",
    "shall",
];
const UNIVERSITY_MARKERS: &[&str] = &[
    "segundo",
    "conforme",
    "definição",
    "protocolo",
    "estudo",
    "dados indicam",
    "evidência",
    "according to",
    "statistically",
];
const HYSTERIC_MARKERS: &[&str] = &[
    "por que",
    "não faz sentido",
    "quem disse",
    "falha",
    "angústia",
    "sintoma",
    "questiono",
    "why",
    "contradiction",
];
const ANALYST_MARKERS: &[&str] = &[
    "o que isso diz",
    "o que se repete",
    "como você escuta",
    "sustentar a falta",
    "que lugar",
    "what repeats",
    "notice how",
];

impl DiscourseTurnObserver {
    pub fn observe_utterance(&mut self, text: &str) -> DiscourseObservation {
        let lower = text.to_lowercase();
        let raw = [
            count_hits(&lower, MASTER_MARKERS),
            count_hits(&lower, UNIVERSITY_MARKERS),
            count_hits(&lower, HYSTERIC_MARKERS) + if lower.contains('?') { 0.5 } else { 0.0 },
            count_hits(&lower, ANALYST_MARKERS),
        ];
        let sum: f64 = raw.iter().sum();
        let scores = if sum > 0.0 {
            [raw[0] / sum, raw[1] / sum, raw[2] / sum, raw[3] / sum]
        } else {
            [0.0; 4]
        };

        let (best_i, best_v) = scores
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(i, &v)| (i, v))
            .unwrap_or((0, 0.0));

        // Confiança exige massa mínima e margem sobre o segundo colocado.
        let mut sorted = scores;
        sorted.sort_by(|a, b| b.total_cmp(a));
        let margin = sorted[0] - sorted[1];
        let confidence = if sum >= 1.0 {
            (best_v * (0.5 + margin)).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let position = if confidence >= self.min_confidence {
            match best_i {
                0 => DiscoursePosition::Master,
                1 => DiscoursePosition::University,
                2 => DiscoursePosition::Hysteric,
                _ => DiscoursePosition::Analyst,
            }
        } else {
            DiscoursePosition::Indeterminate
        };

        let mut discursive_shift = false;
        if let Some(cur_idx) = position.idx() {
            if let Some(prev) = self.last_determined {
                if let Some(prev_idx) = prev.idx() {
                    self.transitions[prev_idx][cur_idx] += 1;
                    discursive_shift = prev != position;
                }
            }
            self.last_determined = Some(position);
        }

        DiscourseObservation {
            position,
            scores,
            confidence,
            discursive_shift,
            transition_matrix: self.transitions,
        }
    }
}

fn count_hits(text: &str, markers: &[&str]) -> f64 {
    markers.iter().filter(|&&m| text.contains(m)).count() as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_discursive_shift_and_preserves_trmu_on_ambiguous_text() {
        let mut obs = DiscourseTurnObserver::default();
        let t0 = obs.observe_utterance("ok");
        assert_eq!(t0.position, DiscoursePosition::Indeterminate);

        let t1 = obs.observe_utterance("Você tem que seguir o comando, faça agora.");
        assert_eq!(t1.position, DiscoursePosition::Master);
        assert!(!t1.discursive_shift);

        let t2 = obs.observe_utterance("Por que essa regra falha e gera angústia?");
        assert_eq!(t2.position, DiscoursePosition::Hysteric);
        assert!(t2.discursive_shift);
        assert_eq!(t2.transition_matrix[0][2], 1);
    }
}
