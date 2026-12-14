// SPDX-License-Identifier: Apache-2.0
//! `omnimind-cn-bridge` — nucleo deterministico (M1/M2) da ponte CN-Bridge & QBF.

pub mod calibration;
pub mod cn_state;
pub mod decoherence;
pub mod qbf_bias;
pub mod wave_resonance;

use serde::{Deserialize, Serialize};

pub use calibration::{run_calibration_840, CalibrationLayout, CalibrationSummary, CALIBRATION_TARGET_STATES};
pub use cn_state::{classify_regime, CnRegime, CnState};
pub use decoherence::{decoherence_factor, effective_concurrence, zne_extrapolate, ZneEstimate, ZneOrder, F3_ZNE2_THRESHOLD};
pub use qbf_bias::{
    adaptive_band_ok, compute_phi_s, compute_qbf_bias, hysteresis_reduced_load, sovereign_threshold,
    ADAPTIVE_BAND_MAX, ADAPTIVE_BAND_MIN,
};
pub use wave_resonance::{
    evaluate_wave_resonance, CulturalRegister, DodecatiadHouseTarget, WaveFeatures, WaveResonanceProfile,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CnCycleInput {
    pub cycle: u64,
    pub raw_concurrence: f64,
    pub elapsed_ms: f64,
    pub t1_ms: f64,
    pub t2_ms: f64,
    pub temp_c: f64,
    pub impingement: f64,
    pub epsilon: f64,
    pub s_meta: f64,
    pub adaptive_threshold_norm: f64,
    pub prev_reduced_load: bool,
    pub wave: WaveFeatures,
    pub register: CulturalRegister,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CnCycleOutput {
    pub state: CnState,
    pub wave_profile: WaveResonanceProfile,
}

/// Avalia um ciclo CN-Bridge de forma pura e deterministica (sem I/O).
pub fn evaluate_cn_cycle(input: &CnCycleInput) -> CnCycleOutput {
    let d_factor = decoherence_factor(input.elapsed_ms, input.t2_ms);
    let concurrence = effective_concurrence(input.raw_concurrence, d_factor, input.impingement);
    let wave_profile = evaluate_wave_resonance(input.wave, input.register);
    let qbf_bias = compute_qbf_bias(input.epsilon, concurrence);
    let sov_thresh = sovereign_threshold(qbf_bias, wave_profile.wave_theta);

    let (regime, non_finite_safe, force_local_qsim) =
        classify_regime(d_factor, concurrence, input.temp_c, input.impingement);
    let band_ok = adaptive_band_ok(input.adaptive_threshold_norm);
    let safe_mode = non_finite_safe || !band_ok;
    let reduced_load = safe_mode
        || regime == CnRegime::CnT2Degraded
        || hysteresis_reduced_load(input.prev_reduced_load, input.epsilon, input.s_meta);

    let symbolic_rigidity = if input.epsilon.is_finite() {
        (1.0 - input.epsilon.clamp(0.0, 1.0)).clamp(0.0, 1.0)
    } else {
        1.0
    };

    let state = CnState {
        cycle: input.cycle,
        regime,
        decoherence_factor: d_factor,
        concurrence,
        t1_ms: input.t1_ms,
        t2_ms: input.t2_ms,
        impingement: input.impingement,
        epsilon: input.epsilon,
        qbf_bias,
        wave_theta: wave_profile.wave_theta,
        symbolic_rigidity,
        sovereign_threshold: sov_thresh,
        reduced_load,
        safe_mode,
        force_local_qsim,
    };

    CnCycleOutput { state, wave_profile }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_wave() -> WaveFeatures {
        WaveFeatures {
            centroid_hz: 2200.0,
            bpm: 126.0,
            spectral_flux: 0.45,
            harmonicity: 0.78,
            low_band_energy: 0.70,
            mid_band_energy: 0.65,
            high_band_energy: 0.60,
        }
    }

    #[test]
    fn zne_switches_at_f3_threshold() {
        let lin = zne_extrapolate(0.90, 0.85, 0.80);
        assert_eq!(lin.order, ZneOrder::Zne1Linear);
        let quad = zne_extrapolate(0.90, 0.80, 0.75); // |0.90 - 1.60 + 0.75| = 0.05 > 0.015
        assert_eq!(quad.order, ZneOrder::Zne2Quadratic);
    }

    #[test]
    fn wave_resonance_supports_multiple_cultural_registers_and_houses() {
        let afro = evaluate_wave_resonance(sample_wave(), CulturalRegister::AfroBrazilian);
        let buddhist = evaluate_wave_resonance(
            WaveFeatures {
                centroid_hz: 600.0,
                bpm: 64.0,
                spectral_flux: 0.10,
                harmonicity: 0.90,
                low_band_energy: 0.40,
                mid_band_energy: 0.50,
                high_band_energy: 0.15,
            },
            CulturalRegister::Buddhist,
        );
        let shamanic = evaluate_wave_resonance(
            WaveFeatures {
                centroid_hz: 1200.0,
                bpm: 140.0,
                spectral_flux: 0.90,
                harmonicity: 0.40,
                low_band_energy: 0.50,
                mid_band_energy: 0.85,
                high_band_energy: 0.30,
            },
            CulturalRegister::Shamanic,
        );
        assert!(matches!(
            afro.dominant_house,
            DodecatiadHouseTarget::Phi | DodecatiadHouseTarget::Ax | DodecatiadHouseTarget::Aleph
        ));
        assert_eq!(buddhist.dominant_house, DodecatiadHouseTarget::Zeta);
        assert_eq!(shamanic.dominant_house, DodecatiadHouseTarget::Psi);
    }

    #[test]
    fn thermal_and_band_guardrails_trigger_safely() {
        let out = evaluate_cn_cycle(&CnCycleInput {
            cycle: 42,
            raw_concurrence: 0.95,
            elapsed_ms: 10.0,
            t1_ms: 100.0,
            t2_ms: 80.0,
            temp_c: 75.0,
            impingement: 0.2,
            epsilon: 0.588,
            s_meta: 0.75,
            adaptive_threshold_norm: 0.92, // fora de [0.50, 0.85]
            prev_reduced_load: false,
            wave: sample_wave(),
            register: CulturalRegister::AfroBrazilian,
        });
        assert_eq!(out.state.regime, CnRegime::CnT2Degraded);
        assert!(out.state.force_local_qsim);
        assert!(out.state.safe_mode);
        assert!(out.state.reduced_load);
    }

    #[test]
    fn hysteresis_prevents_one_cycle_toggle_in_epsilon_window() {
        assert!(!hysteresis_reduced_load(false, 0.588, 0.70));
        assert!(hysteresis_reduced_load(true, 0.588, 0.70));
        assert!(!hysteresis_reduced_load(true, 0.560, 0.75));
    }

    #[test]
    fn calibration_layouts_both_produce_840_evaluations() {
        let g1 = run_calibration_840(CalibrationLayout::Grid120x7, 80.0);
        let g2 = run_calibration_840(CalibrationLayout::Grid70x12, 80.0);
        assert_eq!(g1.total_evaluations, CALIBRATION_TARGET_STATES);
        assert_eq!(g2.total_evaluations, CALIBRATION_TARGET_STATES);
    }

    #[test]
    fn sovereign_threshold_and_phi_s_are_bounded() {
        let thr = sovereign_threshold(0.8, 0.9);
        assert!((5.0..=10.0).contains(&thr));
        let phi_s = compute_phi_s(4.0, 0.9, 0.6, 0.5, 0.8, 1.05, 0.9, 1.0, true);
        assert!(phi_s > 0.0 && phi_s.is_finite());
    }
}
