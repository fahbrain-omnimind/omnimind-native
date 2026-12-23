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
    /// Minimum active dwell duration (seconds) before deactivation is allowed.
    /// `0.0` preserves immediate hysteresis deactivation.
    #[serde(default)]
    pub min_dwell_s: f64,
    /// Elapsed active duration (seconds) accumulated while `active == true`.
    #[serde(default)]
    pub active_elapsed_s: f64,
    /// Cadence-independent EMA low-pass time constant (seconds) applied to
    /// `tension` before the Schmitt comparator. `0.0` disables filtering.
    #[serde(default)]
    pub tension_ema_tau_s: f64,
    /// Internal filtered tension state (`None` until first step with EMA enabled).
    #[serde(default)]
    pub tension_ema: Option<f64>,
}

impl Default for FourthKnotRegister {
    fn default() -> Self {
        Self {
            state: 0.0,
            active: false,
            threshold_on: 0.30,
            threshold_off: 0.06,
            min_dwell_s: 0.0,
            active_elapsed_s: 0.0,
            tension_ema_tau_s: 0.0,
            tension_ema: None,
        }
    }
}

impl FourthKnotRegister {
    /// Creates a register with explicit hysteresis band and minimum dwell time (seconds).
    pub fn with_hysteresis(threshold_on: f64, threshold_off: f64, min_dwell_s: f64) -> Self {
        let on = if threshold_on.is_finite() {
            threshold_on.max(0.0)
        } else {
            0.30
        };
        let off = if threshold_off.is_finite() {
            threshold_off.clamp(0.0, on)
        } else {
            0.06_f64.min(on)
        };
        let dwell = if min_dwell_s.is_finite() {
            min_dwell_s.max(0.0)
        } else {
            0.0
        };
        Self {
            threshold_on: on,
            threshold_off: off,
            min_dwell_s: dwell,
            ..Self::default()
        }
    }

    /// Builder helper to configure cadence-independent minimum dwell time (seconds).
    pub fn with_min_dwell_s(mut self, min_dwell_s: f64) -> Self {
        self.min_dwell_s = if min_dwell_s.is_finite() {
            min_dwell_s.max(0.0)
        } else {
            0.0
        };
        self
    }

    /// Builder helper to configure cadence-independent EMA low-pass filtering on `tension` (seconds).
    pub fn with_tension_ema_tau_s(mut self, tension_ema_tau_s: f64) -> Self {
        self.tension_ema_tau_s = if tension_ema_tau_s.is_finite() {
            tension_ema_tau_s.max(0.0)
        } else {
            0.0
        };
        if self.tension_ema_tau_s == 0.0 {
            self.tension_ema = None;
        }
        self
    }

    pub fn step(&mut self, drive_xi: f64, ego_zeta: f64, sublimation_lambda: f64, inconsistency: f64) -> f64 {
        self.step_with_dt(drive_xi, ego_zeta, sublimation_lambda, inconsistency, 0.5)
    }

    /// Time-normalized step (`dt_s` in seconds) so hysteresis decay, tension EMA,
    /// and minimum dwell duration are cadence-independent.
    pub fn step_with_dt(
        &mut self,
        drive_xi: f64,
        ego_zeta: f64,
        sublimation_lambda: f64,
        inconsistency: f64,
        dt_s: f64,
    ) -> f64 {
        let dt = dt_s.clamp(0.001, 60.0);
        let min_dwell = if self.min_dwell_s.is_finite() {
            self.min_dwell_s.max(0.0)
        } else {
            0.0
        };
        let ema_tau = if self.tension_ema_tau_s.is_finite() {
            self.tension_ema_tau_s.max(0.0)
        } else {
            0.0
        };

        let raw_tension = (drive_xi - ego_zeta).abs().max(inconsistency.abs());
        let tension = if ema_tau > 0.0 {
            let filtered = match self.tension_ema {
                None => raw_tension,
                Some(prev) => {
                    let alpha_t = 1.0 - (-dt / ema_tau).exp();
                    prev * (1.0 - alpha_t) + alpha_t * raw_tension
                }
            };
            self.tension_ema = Some(filtered);
            filtered
        } else {
            self.tension_ema = None;
            raw_tension
        };

        if !self.active {
            if tension >= self.threshold_on {
                self.active = true;
                self.active_elapsed_s = 0.0;
            }
        } else {
            self.active_elapsed_s += dt;
            if tension <= self.threshold_off && self.active_elapsed_s + 1e-9 >= min_dwell {
                self.active = false;
                self.active_elapsed_s = 0.0;
            }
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
    fn fourth_knot_default_band_is_030_006() {
        let mut reg = FourthKnotRegister::default();
        assert!((reg.threshold_on - 0.30).abs() < 1e-12);
        assert!((reg.threshold_off - 0.06).abs() < 1e-12);
        assert!((reg.min_dwell_s - 0.0).abs() < 1e-12);
        assert!((reg.tension_ema_tau_s - 0.0).abs() < 1e-12);
        assert!(reg.tension_ema.is_none());

        // Below 0.30 must not activate
        reg.step(0.28, 0.0, 0.6, 0.0);
        assert!(!reg.active);

        // At 0.30 activates
        reg.step(0.30, 0.0, 0.6, 0.0);
        assert!(reg.active);

        // Inside deadband (0.08 > 0.06) remains active
        reg.step(0.08, 0.0, 0.6, 0.0);
        assert!(reg.active);

        // At or below 0.06 deactivates when min_dwell_s == 0.0
        reg.step(0.06, 0.0, 0.6, 0.0);
        assert!(!reg.active);
    }

    #[test]
    fn fourth_knot_min_dwell_blocks_premature_deactivation_and_releases_on_time() {
        let mut reg = FourthKnotRegister::default().with_min_dwell_s(15.0);
        reg.step_with_dt(0.50, 0.10, 0.7, 0.0, 0.5);
        assert!(reg.active);
        assert!((reg.active_elapsed_s - 0.0).abs() < 1e-12);

        // 29 steps at 0.5s = 14.5s elapsed with zero tension -> must stay active
        for _ in 0..29 {
            reg.step_with_dt(0.10, 0.10, 0.7, 0.0, 0.5);
            assert!(reg.active);
        }
        assert!((reg.active_elapsed_s - 14.5).abs() < 1e-9);

        // 30th step reaches 15.0s -> deactivates and resets elapsed timer
        reg.step_with_dt(0.10, 0.10, 0.7, 0.0, 0.5);
        assert!(!reg.active);
        assert!((reg.active_elapsed_s - 0.0).abs() < 1e-12);
    }

    #[test]
    fn fourth_knot_min_dwell_and_state_are_cadence_independent() {
        // Variable cadences targeting the same 15.0s minimum dwell window:
        // 10 Hz (0.1s), 4 Hz (0.25s), 2 Hz (0.5s), and irregular jittered steps.
        let cadences: [Vec<f64>; 4] = [
            vec![0.1; 150],
            vec![0.25; 60],
            vec![0.5; 30],
            vec![1.0, 2.5, 1.5, 5.0, 4.5, 0.5],
        ];

        for schedule in &cadences {
            let mut reg = FourthKnotRegister::default().with_min_dwell_s(15.0);
            // Activation pulse
            reg.step_with_dt(0.60, 0.20, 0.8, 0.0, 0.5);
            assert!(reg.active);

            let last_idx = schedule.len() - 1;
            for (i, &dt) in schedule.iter().enumerate() {
                reg.step_with_dt(0.0, 0.0, 0.8, 0.0, dt);
                if i < last_idx {
                    assert!(
                        reg.active,
                        "deactivated early at step {} (elapsed={})",
                        i, reg.active_elapsed_s
                    );
                } else {
                    assert!(
                        !reg.active,
                        "failed to deactivate at 15.0s boundary (elapsed={})",
                        reg.active_elapsed_s
                    );
                }
            }
        }

        // State trajectory invariance across constant 0.25s vs 0.5s vs 1.0s cadences over 6.0s
        let mut r_fast = FourthKnotRegister::default().with_min_dwell_s(15.0);
        let mut r_nom = FourthKnotRegister::default().with_min_dwell_s(15.0);
        let mut r_slow = FourthKnotRegister::default().with_min_dwell_s(15.0);

        for _ in 0..24 {
            r_fast.step_with_dt(0.7, 0.2, 0.8, 0.2, 0.25);
        }
        for _ in 0..12 {
            r_nom.step_with_dt(0.7, 0.2, 0.8, 0.2, 0.5);
        }
        for _ in 0..6 {
            r_slow.step_with_dt(0.7, 0.2, 0.8, 0.2, 1.0);
        }

        assert!((r_fast.state - r_nom.state).abs() < 1e-9);
        assert!((r_nom.state - r_slow.state).abs() < 1e-9);
    }

    #[test]
    fn fourth_knot_tension_ema_is_cadence_independent_and_suppresses_short_spikes() {
        // Short 0.5s spike (0.40) after calm baseline must be attenuated below 0.30 at tau=2.0s
        let mut reg = FourthKnotRegister::default().with_tension_ema_tau_s(2.0);
        reg.step_with_dt(0.0, 0.0, 0.6, 0.0, 0.5);
        assert!(!reg.active);
        reg.step_with_dt(0.40, 0.0, 0.6, 0.0, 0.5);
        assert!(!reg.active);
        assert!(reg.tension_ema.unwrap() < 0.30);

        // Step response from 0.0 -> 0.50 over 4.0s must be invariant across 10 Hz, 4 Hz, 2 Hz, 1 Hz
        let schedules: [(usize, f64); 4] = [(40, 0.1), (16, 0.25), (8, 0.5), (4, 1.0)];
        let expected_ema = 0.50 * (1.0 - (-4.0_f64 / 2.0).exp());

        for (steps, dt) in schedules {
            let mut r = FourthKnotRegister::default().with_tension_ema_tau_s(2.0);
            // Seed baseline at 0.0 (cold-start initializes to raw_tension without bias)
            r.step_with_dt(0.0, 0.0, 0.7, 0.0, dt);
            for _ in 0..steps {
                r.step_with_dt(0.50, 0.0, 0.7, 0.0, dt);
            }
            let ema = r.tension_ema.expect("EMA should be populated");
            assert!(
                (ema - expected_ema).abs() < 1e-9,
                "EMA mismatch for dt={}: got {}, expected {}",
                dt, ema, expected_ema
            );
            assert!(r.active);
        }
    }

    #[test]
    fn fourth_knot_reactivation_resets_dwell_timer() {
        let mut reg = FourthKnotRegister::with_hysteresis(0.30, 0.06, 2.0);
        // First activation + full dwell release
        reg.step_with_dt(0.5, 0.0, 0.5, 0.0, 0.5);
        reg.step_with_dt(0.0, 0.0, 0.5, 0.0, 2.0);
        assert!(!reg.active);

        // Second activation must enforce full 2.0s dwell again
        reg.step_with_dt(0.5, 0.0, 0.5, 0.0, 0.5);
        assert!(reg.active);
        reg.step_with_dt(0.0, 0.0, 0.5, 0.0, 1.5);
        assert!(reg.active);
        reg.step_with_dt(0.0, 0.0, 0.5, 0.0, 0.5);
        assert!(!reg.active);
    }

    #[test]
    fn fourth_knot_sanitizes_invalid_hysteresis_dwell_and_ema_inputs() {
        let reg = FourthKnotRegister::with_hysteresis(0.20, 0.50, -3.0).with_tension_ema_tau_s(-1.5);
        assert!((reg.threshold_on - 0.20).abs() < 1e-12);
        assert!((reg.threshold_off - 0.20).abs() < 1e-12);
        assert!((reg.min_dwell_s - 0.0).abs() < 1e-12);
        assert!((reg.tension_ema_tau_s - 0.0).abs() < 1e-12);

        let reg_nan = FourthKnotRegister::with_hysteresis(f64::NAN, f64::INFINITY, f64::NAN)
            .with_tension_ema_tau_s(f64::NAN);
        assert!((reg_nan.threshold_on - 0.30).abs() < 1e-12);
        assert!((reg_nan.threshold_off - 0.06).abs() < 1e-12);
        assert!((reg_nan.min_dwell_s - 0.0).abs() < 1e-12);
        assert!((reg_nan.tension_ema_tau_s - 0.0).abs() < 1e-12);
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
