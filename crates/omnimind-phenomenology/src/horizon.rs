// SPDX-License-Identifier: Apache-2.0
//! Fenomenologia da percepção por perfis e horizontes (Husserl / Merleau-Ponty / Barbaras):
//! preserva canais ausentes como impercepção eficaz (`None`), mede erro de protensão
//! e calcula solicitação motora (`eu_posso`).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HorizonOutcome {
    /// Fração de canais ausentes (`None` / TRMU) — impercepção eficaz.
    pub occlusion_ratio: f64,
    /// Divergência L2 normalizada entre o perfil dado e a protensão anterior.
    pub protention_error: f64,
    /// Solicitação de novo movimento/exploração (`eu_posso`), em `[0, 1]`.
    pub motor_solicitation: f64,
    /// Quantos canais foram observados neste perfil.
    pub visible_channels: usize,
    /// Total de canais do horizonte.
    pub total_channels: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HorizonTracker {
    protention: Vec<f64>,
    alpha: f64,
    cycles: u64,
}

impl HorizonTracker {
    pub fn new(dim: usize, alpha: f64) -> Self {
        Self {
            protention: vec![0.0; dim.max(1)],
            alpha: alpha.clamp(0.02, 0.95),
            cycles: 0,
        }
    }

    /// Observa um perfil parcial (`None` = canal oculto/impercebido, nunca preenchido com zero).
    pub fn observe_profile(
        &mut self,
        profile: &[Option<f64>],
        kinesthetic_drive: f64,
    ) -> HorizonOutcome {
        let total = profile.len().max(1);
        if self.protention.len() != total {
            self.protention.resize(total, 0.0);
        }

        let mut visible = 0usize;
        let mut sq_err = 0.0f64;

        for (i, slot) in profile.iter().enumerate() {
            if let Some(v) = slot.filter(|x| x.is_finite()) {
                visible += 1;
                if self.cycles == 0 {
                    self.protention[i] = v;
                } else {
                    let diff = v - self.protention[i];
                    sq_err += diff * diff;
                    self.protention[i] += self.alpha * diff;
                }
            }
        }

        self.cycles += 1;
        let occlusion_ratio = 1.0 - (visible as f64 / total as f64);
        let rms = if visible > 0 && self.cycles > 1 {
            (sq_err / visible as f64).sqrt()
        } else {
            0.0
        };
        // Normaliza o erro de protensão para [0, 1] sem saturar abruptamente.
        let protention_error = (rms / (1.0 + rms)).clamp(0.0, 1.0);
        let kin = kinesthetic_drive.clamp(0.0, 1.0);
        let motor_solicitation =
            (0.45 * occlusion_ratio + 0.40 * protention_error + 0.15 * kin).clamp(0.0, 1.0);

        HorizonOutcome {
            occlusion_ratio,
            protention_error,
            motor_solicitation,
            visible_channels: visible,
            total_channels: total,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imperception_and_protention_error_drive_motor_solicitation() {
        let mut h = HorizonTracker::new(4, 0.3);
        let first = h.observe_profile(&[Some(0.2), None, Some(0.4), None], 0.2);
        assert!((first.occlusion_ratio - 0.5).abs() < 1e-9);
        assert_eq!(first.protention_error, 0.0);

        // Mudança brusca nos canais visíveis gera erro de protensão > 0
        let second = h.observe_profile(&[Some(1.8), None, Some(-0.6), None], 0.5);
        assert!(second.protention_error > 0.3);
        assert!(second.motor_solicitation > first.motor_solicitation);
    }
}
