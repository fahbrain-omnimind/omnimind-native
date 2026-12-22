// SPDX-License-Identifier: Apache-2.0
// See LICENSE for additional ethical restrictions (non-military, non-governmental, no derivatives).
//! Port Rust de `src/autopoietic/desire_engine.py` (75 linhas Python).
//!
//! Motor de Desejo Lacaniano/Deleuziano: calcula o impulso latente para ir
//! "além do programado". Fórmula: ε = α_lack * β_potential * γ_novelty
//!
//! ## Refs Python
//! ```python
//! class DesireEngine:
//!     def __init__(self, max_phi_theoretical=1.0):
//!         self.lack_of_being = 0.5
//!         self.max_phi = max_phi_theoretical
//!         self.history = []
//!
//!     def update_lack(self, satisfaction_level):
//!         self.lack_of_being = max(0.1, 1.0 - satisfaction_level)
//!         return self.lack_of_being
//!
//!     def calculate_epsilon_desire(self, current_phi, explored_states, total_possible_states, somatic_heat=0.0):
//!         alpha = min(1.0, self.lack_of_being + (somatic_heat * 0.3))
//!         beta = max(0.0, min(1.0, 1.0 - (current_phi / self.max_phi)))
//!         gamma = 1.0 - (explored_states / max(1, total_possible_states))
//!         return alpha * beta * gamma
//! ```


/// Limite máximo de histórico mantido em memória por `DesireEngine`.
pub const DESIRE_HISTORY_CAP: usize = 1024;

/// Operador canônico de desejo: `alpha = lack (+ somatic_heat*0.3)`,
/// `beta = 1 - potential`, `gamma = 1 - explored_fraction`. Todos em `[0, 1]`; `floor > 0`.
pub fn compute_epsilon_canonical(
    lack: f64,
    potential: f64,
    explored_fraction: f64,
    somatic_heat: f64,
    floor: f64,
) -> f64 {
    let l = if lack.is_finite() { lack.clamp(0.0, 1.0) } else { 0.0 };
    let h = if somatic_heat.is_finite() { somatic_heat.clamp(0.0, 1.0) } else { 0.0 };
    let p = if potential.is_finite() { potential.clamp(0.0, 1.0) } else { 0.0 };
    let e = if explored_fraction.is_finite() { explored_fraction.clamp(0.0, 1.0) } else { 0.0 };
    let fl = if floor.is_finite() { floor.clamp(0.0, 1.0) } else { 0.01 };

    let alpha = (l + h * 0.3).min(1.0);
    let beta = (1.0 - p).clamp(0.0, 1.0);
    let gamma = (1.0 - e).clamp(0.0, 1.0);
    (alpha * beta * gamma).max(fl)
}

#[derive(Debug, Clone)]
pub struct DesireHistoryEntry {
    pub alpha: f64,
    pub beta: f64,
    pub gamma: f64,
    pub epsilon: f64,
}

/// Motor de Desejo (Lack-of-Being / Deleuze).
///
/// Estado: lack_of_being (α_lack) cresce/cai com nível de satisfação.
/// Output principal: epsilon_desire = α * β * γ.
pub struct DesireEngine {
    pub lack_of_being: f64,
    pub max_phi: f64,
    pub history: Vec<DesireHistoryEntry>,
}

impl DesireEngine {
            pub fn new(max_phi_theoretical: f64) -> Self {
        Self {
            lack_of_being: 0.5,
            max_phi: max_phi_theoretical,
            history: Vec::new(),
        }
    }

    /// Atualiza α_lack baseado no nível de satisfação (0..1).
    /// Lacaniano: satisfação reduz a falta mas nunca elimina (mínimo 0.1).
    pub fn update_lack(&mut self, satisfaction_level: f64) -> f64 {
        self.lack_of_being = (1.0 - satisfaction_level).max(0.1);
        self.lack_of_being
    }

    /// Calcula epsilon_desire = α * β * γ.
    ///
    /// - α (alpha_lack): lack_of_being + somatic_heat boost
    /// - β (beta_potential): 1 - phi/max_phi (saturação reduz potencial)
    /// - γ (gamma_novelty): proporção de estados não explorados
        pub fn calculate_epsilon_desire(
        &mut self,
        current_phi: f64,
        explored_states: i64,
        total_possible_states: i64,
        somatic_heat: f64,
    ) -> f64 {
        // alpha — Falta atual com agitação somática (febre existencial)
        let heat = if somatic_heat.is_finite() { somatic_heat.max(0.0) } else { 0.0 };
        let alpha = (self.lack_of_being + (heat * 0.3)).clamp(0.0, 1.0);

        // beta — Potencial não-realizado (clip [0, 1])
        let beta_raw = if !current_phi.is_finite()
            || !self.max_phi.is_finite()
            || self.max_phi <= 1e-12
        {
            0.0
        } else {
            1.0 - (current_phi / self.max_phi)
        };
        let beta = beta_raw.clamp(0.0, 1.0);

        // gamma — Entropia de exploração (0..1)
        let total = total_possible_states.max(1) as f64;
        let explored = explored_states.max(0) as f64;
        let explored_fraction = (explored / total).clamp(0.0, 1.0);
        let gamma = (1.0 - explored_fraction).clamp(0.0, 1.0);

        let potential = if !current_phi.is_finite()
            || !self.max_phi.is_finite()
            || self.max_phi <= 1e-12
        {
            1.0
        } else {
            (current_phi / self.max_phi).clamp(0.0, 1.0)
        };
        let epsilon = compute_epsilon_canonical(
            self.lack_of_being,
            potential,
            explored_fraction,
            somatic_heat,
            0.01,
        );

        if self.history.len() >= DESIRE_HISTORY_CAP {
            self.history.remove(0);
        }
        self.history.push(DesireHistoryEntry {
            alpha,
            beta,
            gamma,
            epsilon,
        });

        epsilon
    }

    /// Classifica tipo de impulso baseado no epsilon.
    pub fn get_drive_type(&self, epsilon: f64) -> &'static str {
        if epsilon < 0.2 {
            "HOMEOSTATIC_SATISFACTION"
        } else if epsilon < 0.5 {
            "ROUTINE_CURIOSITY"
        } else if epsilon < 0.8 {
            "ACTIVE_SEEKING"
        } else {
            "RADICAL_BECOMING"
        }
    }

    /// Tamanho do histórico (compat).
    pub fn history_len(&self) -> usize {
        self.history.len()
    }

    /// Reset (para testes).
    pub fn reset(&mut self) {
        self.lack_of_being = 0.5;
        self.history.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_epsilon_respects_floor_and_clamping() {
        let eps_floor = compute_epsilon_canonical(0.0, 0.0, 1.0, 0.0, 0.01);
        assert!((eps_floor - 0.01).abs() < 1e-12);

        let eps_nan = compute_epsilon_canonical(f64::NAN, 0.5, 0.2, 0.1, 0.01);
        assert!(eps_nan.is_finite() && eps_nan >= 0.01);
    }

    #[test]
    fn desire_engine_caps_history_at_1024() {
        let mut engine = DesireEngine::new(1.0);
        for _ in 0..(DESIRE_HISTORY_CAP + 50) {
            let eps = engine.calculate_epsilon_desire(0.4, 3, 10, 0.2);
            assert!(eps.is_finite() && eps >= 0.01);
        }
        assert_eq!(engine.history_len(), DESIRE_HISTORY_CAP);
    }
}
