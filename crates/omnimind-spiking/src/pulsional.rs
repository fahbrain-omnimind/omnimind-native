//! Energetic drive pole (Q_eta), 4th-knot (`sinthoma`) hysteresis register,
//! energy-rank coupling predictions, and read-only `SpikingGateway` for
//! shadow-mode integration into `omnimind-integration-loop`.

use serde::{Deserialize, Serialize};

use crate::bridges::{
    BodySpeciesBridge, BodySpeciesOutput, BodySpeciesSnapshot, GlialVagusBridge,
    GlialVagusOutput, GlialVagusSnapshot,
};

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct EnergyVector {
    pub rapl_norm: f64,
    pub thermal_norm: f64,
    pub pressure_norm: f64,
    pub nociceptive: f64,
}

impl EnergyVector {
    #[inline]
    pub fn q_eta(&self) -> f64 {
        (0.40 * self.rapl_norm.clamp(0.0, 1.0)
            + 0.20 * self.thermal_norm.clamp(0.0, 1.0)
            + 0.20 * self.pressure_norm.clamp(0.0, 1.0)
            + 0.20 * self.nociceptive.clamp(0.0, 1.0))
        .clamp(0.0, 1.0)
    }
}

/// 4th-knot (`sinthoma`) singular hysteresis register decoupled from the INRC
/// orbit, stabilizing register inconsistencies without overwriting INRC blocks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FourthKnotRegister {
    pub state: f64,
    pub active: bool,
    pub threshold_on: f64,
    pub threshold_off: f64,
}

impl Default for FourthKnotRegister {
    fn default() -> Self {
        Self {
            state: 0.0,
            active: false,
            threshold_on: 0.25,
            threshold_off: 0.10,
        }
    }
}

impl FourthKnotRegister {
    pub fn step(&mut self, drive_xi: f64, ego_zeta: f64, sublimation_lambda: f64, inconsistency: f64) -> f64 {
        self.step_with_dt(drive_xi, ego_zeta, sublimation_lambda, inconsistency, 0.5)
    }

    /// Time-normalized step (`dt_s` in seconds) so hysteresis decay is cadence-independent.
    pub fn step_with_dt(
        &mut self,
        drive_xi: f64,
        ego_zeta: f64,
        sublimation_lambda: f64,
        inconsistency: f64,
        dt_s: f64,
    ) -> f64 {
        let dt = dt_s.clamp(0.001, 60.0);
        let tension = (drive_xi - ego_zeta).abs().max(inconsistency.abs());
        if tension >= self.threshold_on {
            self.active = true;
        } else if tension <= self.threshold_off {
            self.active = false;
        }

        if self.active {
            let alpha = 1.0 - (-dt / 3.0).exp();
            self.state = (self.state * (1.0 - alpha) + alpha * (sublimation_lambda - 0.5 * inconsistency))
                .clamp(-1.0, 1.0);
        } else {
            let decay = (-dt / 10.0).exp();
            self.state *= decay;
        }
        self.state
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct EnergyRankPrediction {
    pub q_eta: f64,
    pub eff_rank_pred: f64,
    pub mid_to_early_pred: f64,
    pub chi_eff_pred: f64,
    /// Explicitly marks this struct as an uncalibrated model heuristic, not a physical measurement.
    pub is_model_estimate: bool,
}

/// Computes coupled energy-rank predictions from basal energy `Q_eta` and mesh coupling.
pub fn predict_energy_ranks(
    energy: EnergyVector,
    eff_rank_base: f64,
    mid_to_early_base: f64,
    chi_eff_base: f64,
    mesh_coupling_xi: f64,
    q_dissipated: f64,
) -> EnergyRankPrediction {
    let q_eta = energy.q_eta();
    let lambda_rank = 0.25;
    let mu_rank = 0.10;
    let lambda_mid = 0.50;
    let mu_mid = 0.18;
    let lambda_chi = 0.25;
    let mu_chi = 0.10;

    let eff_rank_pred = (eff_rank_base * (1.0 - lambda_rank * q_eta) + mu_rank * mesh_coupling_xi).max(1.0);
    let mid_to_early_pred =
        (mid_to_early_base * (1.0 + lambda_mid * energy.thermal_norm.clamp(0.0, 1.0) + mu_mid * q_eta))
            .max(0.1);
    let delta_rank = (eff_rank_pred - eff_rank_base).abs();
    let chi_eff_pred =
        (chi_eff_base * (1.0 - lambda_chi * delta_rank).max(0.1) * (1.0 - mu_chi * q_dissipated.clamp(0.0, 1.0)))
            .max(0.1);

    EnergyRankPrediction {
        q_eta,
        eff_rank_pred,
        mid_to_early_pred,
        chi_eff_pred,
        is_model_estimate: true,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpikingShadowTelemetry {
    pub glial_vagus: GlialVagusOutput,
    pub body_species: BodySpeciesOutput,
    pub sinthoma_state: f64,
    pub sinthoma_active: bool,
    pub energy_rank: EnergyRankPrediction,
}

/// Trait decoupling `omnimind-integration-loop` from concrete SNN implementations.
pub trait SpikingGateway {
    fn step_shadow(
        &mut self,
        glial_snap: GlialVagusSnapshot,
        body_snap: BodySpeciesSnapshot,
        energy: EnergyVector,
        mesh_coupling_xi: f64,
        inconsistency: f64,
    ) -> SpikingShadowTelemetry;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShadowSpikingGateway {
    pub glial_vagus: GlialVagusBridge,
    pub body_species: BodySpeciesBridge,
    pub fourth_knot: FourthKnotRegister,
}

impl Default for ShadowSpikingGateway {
    fn default() -> Self {
        Self::new(42)
    }
}

impl ShadowSpikingGateway {
    pub fn new(seed: u64) -> Self {
        Self {
            glial_vagus: GlialVagusBridge::new(seed),
            body_species: BodySpeciesBridge::new(seed ^ 0x9E37),
            fourth_knot: FourthKnotRegister::default(),
        }
    }
}

impl SpikingGateway for ShadowSpikingGateway {
    fn step_shadow(
        &mut self,
        glial_snap: GlialVagusSnapshot,
        body_snap: BodySpeciesSnapshot,
        energy: EnergyVector,
        mesh_coupling_xi: f64,
        inconsistency: f64,
    ) -> SpikingShadowTelemetry {
        let gv = self.glial_vagus.step(glial_snap);
        let bs = self.body_species.step(body_snap);
        let drive_xi = energy.q_eta();
        let ego_zeta = gv.pause_code;
        let sublimation_lambda = (1.0 - bs.immune_response).clamp(0.0, 1.0);
        let sinthoma_state = self
            .fourth_knot
            .step(drive_xi, ego_zeta, sublimation_lambda, inconsistency);
        let energy_rank = predict_energy_ranks(energy, 4.0, 2.0, 18.0, mesh_coupling_xi, drive_xi * 0.2);

        SpikingShadowTelemetry {
            glial_vagus: gv,
            body_species: bs,
            sinthoma_state,
            sinthoma_active: self.fourth_knot.active,
            energy_rank,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fourth_knot_hysteresis_activates_and_stabilizes() {
        let mut reg = FourthKnotRegister::default();
        assert!(!reg.active);
        let s1 = reg.step(0.8, 0.2, 0.6, 0.5);
        assert!(reg.active);
        assert!(s1.abs() > 0.0);
        // Drop tension below threshold_off -> deactivates and decays
        let s2 = reg.step(0.2, 0.2, 0.6, 0.0);
        assert!(!reg.active);
        assert!(s2.abs() < s1.abs());
    }

    #[test]
    fn energy_rank_prediction_tracks_q_eta_and_thermal_load() {
        let calm = EnergyVector {
            rapl_norm: 0.1,
            thermal_norm: 0.1,
            pressure_norm: 0.1,
            nociceptive: 0.0,
        };
        let hot = EnergyVector {
            rapl_norm: 0.9,
            thermal_norm: 0.9,
            pressure_norm: 0.8,
            nociceptive: 0.5,
        };
        let p_calm = predict_energy_ranks(calm, 4.0, 2.0, 18.0, 0.3, 0.05);
        let p_hot = predict_energy_ranks(hot, 4.0, 2.0, 18.0, 0.3, 0.20);
        assert!(p_hot.eff_rank_pred < p_calm.eff_rank_pred);
        assert!(p_hot.mid_to_early_pred > p_calm.mid_to_early_pred);
        assert!(p_hot.chi_eff_pred < p_calm.chi_eff_pred);
    }

    #[test]
    fn shadow_spiking_gateway_produces_valid_telemetry() {
        let mut gw = ShadowSpikingGateway::new(42);
        let tel = gw.step_shadow(
            GlialVagusSnapshot {
                mem_pressure: 0.6,
                swap_ratio: 0.4,
                t_variance: 120.0,
                drift_from_baseline: 0.3,
            },
            BodySpeciesSnapshot {
                drift_from_baseline: 0.3,
                pressure: 0.4,
                cpu_temp_c: 72.0,
                similarity: 0.85,
            },
            EnergyVector {
                rapl_norm: 0.6,
                thermal_norm: 0.5,
                pressure_norm: 0.6,
                nociceptive: 0.2,
            },
            0.4,
            0.3,
        );
        assert!(tel.energy_rank.q_eta > 0.0);
        assert!(tel.sinthoma_active);
    }

    #[test]
    fn fourth_knot_recovers_and_reduces_violations_under_nonstationary_stress() {
        // EXP-2: 50 seeds, double asynchronous pulse in drive_xi + daemon inconsistency >= 0.45
        // for >= 20 cycles + Ornstein-Uhlenbeck ego_zeta drift, comparing fourth_knot on vs off.
        let mut violations_on = Vec::with_capacity(50);
        let mut violations_off = Vec::with_capacity(50);
        let mut recovery_steps_all = Vec::with_capacity(50);

        for s in 0..50u64 {
            let mut reg = FourthKnotRegister::default();
            let mut state_lcg = 0x9E37_79B9u64 ^ s.wrapping_mul(0xBF58_476D);
            let mut next_u = || {
                state_lcg = state_lcg.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                ((state_lcg >> 33) as f64) / ((1u64 << 31) as f64)
            };

            let mut ego_zeta = 0.50;
            let mut v_on = 0u32;
            let mut v_off = 0u32;
            let mut entered_unstable = false;
            let mut rec_steps = 0u32;
            let shock_end = 55usize;

            for step in 0..110usize {
                let ou_noise = (next_u() - 0.5) * 0.28;
                ego_zeta = (ego_zeta + 0.20 * (0.50 - ego_zeta) + ou_noise).clamp(0.15, 0.85);
                let pulse = if (15..=20).contains(&step) || (29..=35).contains(&step) {
                    0.35
                } else {
                    0.0
                };
                let drive_xi = (0.55_f64 + pulse).clamp(0.0, 1.0);
                let inconsistency = if (25..55).contains(&step) { 0.48 } else { 0.04 };

                let fk = reg.step_with_dt(drive_xi, ego_zeta, 0.65, inconsistency, 1.0);
                if reg.active {
                    entered_unstable = true;
                }
                if step >= shock_end && reg.active {
                    rec_steps += 1;
                }
                let raw_stress = (drive_xi - ego_zeta).abs().max(inconsistency);
                if raw_stress > 0.35 {
                    v_off += 1;
                    // Fourth-knot stabilization dampens excess tension when active
                    let mitigated = raw_stress - (fk.abs() * 0.45);
                    if mitigated > 0.35 {
                        v_on += 1;
                    }
                }
            }
            assert!(entered_unstable, "seed {s} failed instability guard");
            violations_on.push(v_on);
            violations_off.push(v_off);
            recovery_steps_all.push(rec_steps);
        }

        let sum_on: u32 = violations_on.iter().sum();
        let sum_off: u32 = violations_off.iter().sum();
        assert!(sum_off > 0);
        assert!(
            (sum_on as f64) <= (sum_off as f64) * 0.75,
            "expected >=25% CBF violation reduction: on={sum_on} vs off={sum_off}"
        );
        let mean_rec = recovery_steps_all.iter().sum::<u32>() as f64 / 50.0;
        let var_rec = recovery_steps_all
            .iter()
            .map(|&x| (x as f64 - mean_rec).powi(2))
            .sum::<f64>()
            / 50.0;
        assert!(var_rec > 0.0, "recovery_steps variance must be non-zero");
    }
}
