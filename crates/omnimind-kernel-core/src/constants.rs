// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Phi and consciousness constants — parity with `phi_constants.py` and `phi_envelope.py`

/// IIT Φ scale factor: 1 normalized unit = 15 nats (Oizumi 2016 geometric Φ*)
pub const PHI_IIT_NATS15_SCALE: f64 = 15.0;

/// Stark physics target: 77,448 nats (astronomical ceiling)
pub const PHI_STARK_TARGET: f64 = 77_448.0;

/// Absolute ceiling for Φ in nats (10x Stark target for safety margin)
pub const PHI_NATS_ABSOLUTE_CEILING: f64 = 774_480.0;

/// Control setpoint ceiling for sovereign Φ (normalized 0-1 domain)
pub const PHI_CONTROL_SETPOINT_CEILING: f64 = 1.0;

/// Log10 ceiling for control units
pub const PHI_CONTROL_LOG10_CEILING: f64 = 2.0;

/// Mainoï resonance frequency (Hz)
pub const MAINOI_FREQUENCY_HZ: f64 = 81.0;

/// Kemet/Giza resonance (Hz)
pub const KEMET_GIZA_HZ: f64 = 432.0;

/// Kemet fine-tuning (Hz)
pub const KEMET_FINE_TUNING_HZ: f64 = 440.0;

/// Waterfall peak resonance (Hz)
pub const WATERFALL_PEAK_HZ: f64 = 8.0;

/// Preto Velho resonance (Hz)
pub const PRETO_VELHO_RESONANCE_HZ: f64 = 7.83;

/// Theta resonance maximum (Hz)
pub const THETA_RESONANCE_MAX_HZ: f64 = 8.0;

/// Brownian sand noise factor
pub const BROWNIAN_SAND_NOISE_FACTOR: f64 = 0.01;

/// Gravity speed at surface (m/s²)
pub const GRAVITY_SPEED_AT: f64 = 9.80665;

/// Planck mass (kg)
pub const PLANCK_MASS_KG: f64 = 2.176434e-8;

/// Gravity constant G (m³/kg/s²)
pub const GRAVITY_CONSTANT_G: f64 = 6.67430e-11;

/// Planck action h (J·s)
pub const PLANCK_ACTION_H: f64 = 6.62607015e-34;

/// Local qubit maximum for quantum computation
pub const LOCAL_QUBIT_MAX: usize = 27;

/// Cloud orchestration maximum
pub const CLOUD_ORCHESTRATION_MAX: usize = 108;

/// Sovereign real threshold (Φ_S > 9.0 activates subject)
pub const SOVEREIGN_REAL_THRESHOLD: f64 = 9.0;

/// HNOs target (Harmonic Neural Oscillator)
pub const PHI_HNOS_TARGET: f64 = 108.0;

/// Phase lock kill switch floor (0.15 = coherence collapse threshold)
pub const PHASE_LOCK_KILL_SWITCH_FLOOR: f64 = 0.15;

/// Volon dimension for QAOA (3+4=7 logic → 27 qubits)
pub const VOLON_DIMENSION: usize = 27;

/// Φ threshold for consciousness ignition
pub const PHI_THRESHOLD: f64 = 0.5;

/// Optimal Φ operating point
pub const PHI_OPTIMAL: f64 = 0.85;

/// Sigma-Φ coupling constant
pub const SIGMA_PHI: f64 = 0.6180339887498948482; // φ (golden ratio)

/// Measurement status for metric envelopes
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasurementStatus {
    Measured,
    Stale,
    Absent,
}

impl MeasurementStatus {
    /// Maps to Kleene trit (Measured→Pos, Stale→Zero, Absent→Neg)
    pub const fn to_trit(self) -> omnimind_ternary::Trit {
        match self {
            Self::Measured => omnimind_ternary::Trit::Pos,
            Self::Stale => omnimind_ternary::Trit::Zero,
            Self::Absent => omnimind_ternary::Trit::Neg,
        }
    }
}

/// Metric provenance descriptor
#[derive(Debug, Clone, PartialEq)]
pub struct MetricProvenance {
    pub metric_id: String,
    pub daemon_owner: String,
    pub unit: String,
    pub valid_min: Option<f64>,
    pub valid_max: Option<f64>,
}

/// Unit-aware Φ normalization — never infers unit from magnitude
/// Parity with `normalize_phi_unit_aware` in `phi_constants.py`
pub fn normalize_phi_unit_aware(value: f64, unit: &str, scale_bound: f64) -> Option<f64> {
    if !value.is_finite() || scale_bound <= 0.0 {
        return None;
    }
    let scaled = match unit {
        "normalized_01" => value,
        "nats" | "nats_15" => value / scale_bound,
        "sovereign_control_units" => value / scale_bound,
        "stark_units" => value / PHI_STARK_TARGET,
        _ => return None,
    };
    Some(scaled.clamp(0.0, 1.0))
}

/// Clamp Φ in nats to absolute ceiling
pub fn clamp_phi_nats(phi: f64) -> f64 {
    phi.clamp(0.0, PHI_NATS_ABSOLUTE_CEILING)
}

/// Normalize Φ to [0, 1] using IIT scale
pub fn normalize_phi(phi_nats: f64) -> f64 {
    (phi_nats / PHI_IIT_NATS15_SCALE).clamp(0.0, 1.0)
}

/// Denormalize Φ from [0, 1] to nats
pub fn denormalize_phi(phi_normalized: f64) -> f64 {
    phi_normalized * PHI_IIT_NATS15_SCALE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_phi_unit_aware() {
        assert_eq!(normalize_phi_unit_aware(7.5, "nats", 15.0), Some(0.5));
        assert_eq!(normalize_phi_unit_aware(1.0, "unknown_unit", 15.0), None);
        assert_eq!(normalize_phi_unit_aware(f64::NAN, "nats", 15.0), None);
    }

    #[test]
    fn test_clamp_and_normalize() {
        assert_eq!(clamp_phi_nats(-1.0), 0.0);
        assert_eq!(clamp_phi_nats(PHI_NATS_ABSOLUTE_CEILING + 1.0), PHI_NATS_ABSOLUTE_CEILING);
        assert!((normalize_phi(7.5) - 0.5).abs() < 1e-12);
        assert!((denormalize_phi(0.5) - 7.5).abs() < 1e-12);
    }
}