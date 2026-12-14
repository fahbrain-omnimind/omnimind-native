// SPDX-License-Identifier: Apache-2.0
//! Read-only Dream Observer (NREM consolidation + REM prediction / neutrosophic threshold).
//! Strictly atonia/read-only: observes `[phi, psi, sigma, epsilon]` without dispatching actions.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SleepState {
    Nrem,
    Rem,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DreamCycleSummary {
    pub cycle: u64,
    pub sleep_state: SleepState,
    pub novelty_score: f64,
    pub theta_eff_mean: f64,
    pub predicted_next: [f64; 4],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DreamObserver {
    pub sleep_state: SleepState,
    pub baseline: [f64; 4],
    pub sensitization: [f64; 4],
    pub neutrosophic_i: [f64; 4],
    pub neutrosophic_n: [f64; 4],
    pub spike_threshold_base: f64,
    pub cycle_count: u64,
}

impl Default for DreamObserver {
    fn default() -> Self {
        Self {
            sleep_state: SleepState::Nrem,
            baseline: [0.0; 4],
            sensitization: [0.0; 4],
            neutrosophic_i: [0.0; 4],
            neutrosophic_n: [0.5; 4],
            spike_threshold_base: 0.5,
            cycle_count: 0,
        }
    }
}

impl DreamObserver {
    pub fn observe_cycle(&mut self, metrics_phi_psi_sigma_eps: [f64; 4]) -> DreamCycleSummary {
        self.cycle_count += 1;
        let alpha = 0.15;
        let mut novelty_acc = 0.0;
        let mut theta_acc = 0.0;
        let mut pred = [0.0; 4];

        for i in 0..4 {
            let x = if metrics_phi_psi_sigma_eps[i].is_finite() {
                metrics_phi_psi_sigma_eps[i]
            } else {
                self.baseline[i]
            };
            let err = (x - self.baseline[i]).abs();
            // Neutrosophic dynamic threshold: theta_eff = theta_base + 0.5*I - 0.2*(N - 0.5)
            let theta_eff = (self.spike_threshold_base + 0.5 * self.neutrosophic_i[i]
                - 0.2 * (self.neutrosophic_n[i] - 0.5))
                .clamp(0.05, 1.5);
            theta_acc += theta_eff;

            if err > theta_eff {
                self.sensitization[i] = (self.sensitization[i] + 0.1).clamp(0.0, 1.0);
                novelty_acc += err;
            } else {
                self.sensitization[i] = (self.sensitization[i] * 0.92).clamp(0.0, 1.0);
            }
            self.neutrosophic_i[i] = (0.85 * self.neutrosophic_i[i] + 0.15 * err.min(1.0)).clamp(0.0, 1.0);
            self.baseline[i] = (1.0 - alpha) * self.baseline[i] + alpha * x;
            pred[i] = self.baseline[i] + 0.25 * (x - self.baseline[i]);
        }

        // Alternate NREM consolidation -> REM prediction every 8 observed cycles
        self.sleep_state = if (self.cycle_count / 8) % 2 == 0 {
            SleepState::Nrem
        } else {
            SleepState::Rem
        };

        DreamCycleSummary {
            cycle: self.cycle_count,
            sleep_state: self.sleep_state,
            novelty_score: novelty_acc / 4.0,
            theta_eff_mean: theta_acc / 4.0,
            predicted_next: pred,
        }
    }
}
