// SPDX-License-Identifier: Apache-2.0
//! Vies QBF, clamp de limiar soberano, formula Phi_S, banda adaptativa [0.50, 0.85] e histerese.

pub const ADAPTIVE_BAND_MIN: f64 = 0.50;
pub const ADAPTIVE_BAND_MAX: f64 = 0.85;

/// Calcula `qbf_bias` em [0, 1] a partir de `epsilon` e da coerencia/alinhamento QBF.
pub fn compute_qbf_bias(epsilon: f64, concurrence: f64) -> f64 {
    if !epsilon.is_finite() || !concurrence.is_finite() {
        return 0.0;
    }
    let eps_term = (epsilon.clamp(0.0, 2.0) / 2.0).clamp(0.0, 1.0);
    (0.55 * concurrence.clamp(0.0, 1.0) + 0.45 * eps_term).clamp(0.0, 1.0)
}

/// Limiar soberano: `clamp(6.0 + 2.0*qbf_bias - 2.0*wave_theta, 5.0, 10.0)`.
pub fn sovereign_threshold(qbf_bias: f64, wave_theta: f64) -> f64 {
    if !qbf_bias.is_finite() || !wave_theta.is_finite() {
        return 6.0;
    }
    (6.0 + 2.0 * qbf_bias - 2.0 * wave_theta).clamp(5.0, 10.0)
}

/// Verifica se o limiar adaptativo esta na banda [0.50, 0.85]; fora dela exige safe_mode.
pub fn adaptive_band_ok(threshold_norm: f64) -> bool {
    threshold_norm.is_finite() && (ADAPTIVE_BAND_MIN..=ADAPTIVE_BAND_MAX).contains(&threshold_norm)
}

/// Histerese de `reduced_load` para evitar alternancia em 1 ciclo na fronteira epsilon [0.586, 0.589].
pub fn hysteresis_reduced_load(prev_reduced: bool, epsilon: f64, s_meta: f64) -> bool {
    if !epsilon.is_finite() || !s_meta.is_finite() {
        return true;
    }
    if prev_reduced {
        // Sai de reduced_load apenas com folga real (histerese).
        !(s_meta >= 0.72 && epsilon <= 0.575)
    } else {
        epsilon >= 0.595 || s_meta < 0.60
    }
}

/// Formula pura `Phi_S` (F7 da Teoria Unificada).
#[allow(clippy::too_many_arguments)]
pub fn compute_phi_s(
    phi_nats: f64,
    r_safe: f64,
    psi: f64,
    epsilon: f64,
    entropy_h: f64,
    c_f: f64,
    alpha_b: f64,
    p_f: f64,
    intent_valid: bool,
) -> f64 {
    let vals = [phi_nats, r_safe, psi, epsilon, entropy_h, c_f, alpha_b, p_f];
    if vals.iter().any(|v| !v.is_finite()) || (1.0 + entropy_h) <= 1e-9 {
        return 0.0;
    }
    let base = (phi_nats * r_safe * (psi + epsilon)) / (1.0 + entropy_h);
    let mult = (9.0 / 8.0) * c_f * alpha_b * p_f * if intent_valid { 1.5 } else { 1.0 };
    (base * mult).max(0.0)
}
