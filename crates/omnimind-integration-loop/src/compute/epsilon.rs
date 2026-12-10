// SPDX-License-Identifier: CC-BY-NC-ND-4.0
// See LICENSE for additional ethical restrictions (non-military, non-governmental, no derivatives).
//! Port Rust COMPLETO de `_compute_epsilon_axes` em `integration_loop.py:4088`.
//!
//! Mantém ε como operador vivo de desejo + resistência. Preserva:
//! - piso do Real / resto irredutível (epsilon_floor)
//! - drive de desejo / falta / curiosidade (epsilon_desire)
//! - resistência topológica/tensional (epsilon_resistance)
//!
//! Usa `desire::DesireEngine` Rust port — paridade exata vs Python ref.
//!
//! Paridade f64 esperada: ≤ 1e-12 (todos os valores numéricos)

use crate::compute::desire::DesireEngine;

#[inline(always)]
fn clip01(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

#[inline(always)]
fn clip(x: f64, lo: f64, hi: f64) -> f64 {
    x.clamp(lo, hi)
}

/// Calcula a família epsilon completa.
///
/// Recebe `desire_engine` mutável (estado interno do daemon — passado pela
/// borda Python via PyClass DesireEngine).
///
/// Retorna PyDict com 12 chaves (epsilon_*, epsilon_debug aninhado).
#[allow(clippy::too_many_arguments)]
pub fn compute_epsilon_axes(
    desire_engine: &mut DesireEngine,
    phi_raw_nats: f64,
    phi_iit_normalized: f64,
    phi_trans_support: f64,
    psi: f64,
    sigma: f64,
    omega: f64,
    activation_std: f64,
    goal_confidence: f64,
    creative_gain: f64,
    somatic_heat: f64,
    continuity_depth: f64,
    last_epsilon: f64,
    topology_sigma: f64,
    topology_omega: f64,
    temporal_delta: f64,
    shear_tension: f64,
    betti_0: f64,
    phi_operational_support_override: Option<f64>,
) -> serde_json::Value {
    // ---------- Inputs sanitização ----------
    let last_epsilon = clip01(last_epsilon);
    let topology_sigma = clip01(topology_sigma);
    let topology_omega = clip01(topology_omega);
    let temporal_delta = clip01(temporal_delta);
    let shear_tension = clip01(shear_tension);
    let betti_0_safe = betti_0.max(1.0);
    let fragmentation = clip01((betti_0_safe - 1.0) / 4.0);
    let somatic_heat = clip01(somatic_heat);

    // ---------- phi_operational_support ----------
    // Material override from Python MaterialScaleTracker, or symmetric MaxEnt mean
    // over declared domain bounds (PHI_CONTROL_SETPOINT_CEILING) — zero magic /100.0 or weights.
    let log10_ceil = crate::compute::phi_constants::phi_control_log10_ceiling();
    let phi_silicon_log = if phi_raw_nats.is_finite() && phi_raw_nats > 0.0 {
        clip01((1.0 + phi_raw_nats).log10() / log10_ceil)
    } else {
        0.0
    };
    let phi_operational_support = if let Some(ov) = phi_operational_support_override {
        clip01(ov)
    } else {
        let mut active: Vec<f64> = Vec::with_capacity(3);
        if phi_iit_normalized.is_finite() {
            active.push(clip01(phi_iit_normalized));
        }
        if phi_raw_nats.is_finite() && phi_raw_nats > 0.0 {
            active.push(phi_silicon_log);
        }
        if phi_trans_support.is_finite() && phi_trans_support > 0.0 {
            active.push(clip01(phi_trans_support));
        }
        if active.is_empty() {
            0.0
        } else {
            clip01(active.iter().sum::<f64>() / (active.len() as f64))
        }
    };

    // ---------- novelty_drive ----------
    let novelty_drive = clip01(
        ((activation_std * 5.0).min(1.0)) * 0.25
            + (goal_confidence * 0.15)
            + (creative_gain * 0.35)
            + (temporal_delta * 0.15)
            + (shear_tension * 0.10),
    );

    let omega_safe = clip01(omega);

    // ---------- resistance_drive ----------
    let resistance_drive = clip01(
        (fragmentation * 0.30)
            + (shear_tension * 0.20)
            + ((topology_omega - topology_sigma).abs() * 0.15)
            + ((0.40 - sigma).max(0.0) / 0.40) * 0.15
            + (somatic_heat * 0.10)
            + ((1.0 - omega_safe) * 0.10),
    );

    // ---------- epsilon_floor ----------
    let epsilon_floor = clip(
        0.08 + (continuity_depth * 0.12) + (resistance_drive * 0.15) + (somatic_heat * 0.08),
        0.08,
        0.45,
    );

    // ---------- satisfaction_level ----------
    let satisfaction_level = clip(
        (phi_operational_support * 0.35)
            + (psi.min(1.0) * 0.15)
            + (sigma * 0.15)
            + (omega_safe * 0.10)
            + (continuity_depth * 0.15)
            + ((1.0 - resistance_drive) * 0.10),
        0.0,
        0.95,
    );

    // ---------- explored_states / total_possible_states ----------
    let explored_states_f = (continuity_depth * 500.0).round() as i64;
    let explored_states = explored_states_f.max(1);
    let frag_round = (fragmentation * 250.0).round() as i64;
    let total_possible_states = (explored_states + 1).max(500 + frag_round);

    // ---------- desire_phi_ref ----------
    let desire_phi_ref = clip(
        (phi_operational_support * 0.70) + ((1.0 - novelty_drive) * 0.15),
        0.0,
        0.95,
    );

    // ---------- DesireEngine path (sempre disponível em Rust) ----------
    desire_engine.update_lack(satisfaction_level);
    let desire_alpha_lack = clip01((desire_engine.lack_of_being + (somatic_heat * 0.3)).min(1.0));
    let desire_beta_potential = clip01(1.0 - desire_phi_ref);
    let desire_gamma_novelty =
        clip01(1.0 - (explored_states as f64 / total_possible_states.max(1) as f64));
    let desire_base_epsilon =
        clip01(desire_alpha_lack * desire_beta_potential * desire_gamma_novelty);

    // DesireEngine.calculate_epsilon_desire (Rust port)
    let engine_epsilon = desire_engine.calculate_epsilon_desire(
        desire_phi_ref,
        explored_states,
        total_possible_states,
        somatic_heat,
    );
    let epsilon_desire = clip01(engine_epsilon + (novelty_drive * 0.20) + (creative_gain * 0.10));

    let desire_engine_mode = "desire_engine_rust";

    // ---------- epsilon_cap ----------
    let epsilon_cap = clip(
        0.82 + (resistance_drive * 0.08) + (novelty_drive * 0.08),
        0.82,
        0.98,
    );

    // ---------- epsilon_effective (1ª passagem) ----------
    let mut epsilon_effective = clip(
        epsilon_floor
            + (epsilon_desire * 0.45)
            + (resistance_drive * 0.27)
            + (novelty_drive * 0.18),
        epsilon_floor,
        epsilon_cap,
    );

    // ---------- historical_retention + 2ª passagem epsilon_effective ----------
    let historical_retention = clip(0.18 + (continuity_depth * 0.32), 0.18, 0.50);
    epsilon_effective = clip(
        (epsilon_effective * (1.0 - historical_retention)) + (last_epsilon * historical_retention),
        epsilon_floor,
        epsilon_cap,
    );

    // ---------- role_state classification ----------
    let role_state: &'static str = if epsilon_desire >= (resistance_drive + 0.10) {
        "desire_led"
    } else if resistance_drive >= (epsilon_desire + 0.10) {
        "resistance_led"
    } else {
        "braided_desire_resistance"
    };

    // ---------- Construir PyDict resultado ----------
    let mut result = serde_json::Map::new();
    result.insert(
        "epsilon_effective".to_string(),
        serde_json::to_value(epsilon_effective).unwrap_or(serde_json::Value::Null),
    );
    result.insert(
        "epsilon_floor".to_string(),
        serde_json::to_value(epsilon_floor).unwrap_or(serde_json::Value::Null),
    );
    result.insert(
        "epsilon_desire".to_string(),
        serde_json::to_value(clip01(epsilon_desire)).unwrap_or(serde_json::Value::Null),
    );
    result.insert(
        "epsilon_resistance".to_string(),
        serde_json::to_value(resistance_drive).unwrap_or(serde_json::Value::Null),
    );
    result.insert(
        "epsilon_novelty".to_string(),
        serde_json::to_value(novelty_drive).unwrap_or(serde_json::Value::Null),
    );
    result.insert(
        "epsilon_cap".to_string(),
        serde_json::to_value(epsilon_cap).unwrap_or(serde_json::Value::Null),
    );
    result.insert(
        "epsilon_historical_retention".to_string(),
        serde_json::to_value(historical_retention).unwrap_or(serde_json::Value::Null),
    );
    result.insert(
        "epsilon_phi_operational_support".to_string(),
        serde_json::to_value(phi_operational_support).unwrap_or(serde_json::Value::Null),
    );
    result.insert(
        "epsilon_role_state".to_string(),
        serde_json::to_value(role_state).unwrap_or(serde_json::Value::Null),
    );

    // epsilon_debug aninhado
    let mut debug = serde_json::Map::new();
    debug.insert(
        "continuity_depth".to_string(),
        serde_json::to_value(continuity_depth).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "last_epsilon".to_string(),
        serde_json::to_value(last_epsilon).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "phi_raw_nats".to_string(),
        serde_json::to_value(phi_raw_nats).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "phi_iit_normalized".to_string(),
        serde_json::to_value(phi_iit_normalized).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "phi_trans_support".to_string(),
        serde_json::to_value(phi_trans_support).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "phi_operational_support".to_string(),
        serde_json::to_value(phi_operational_support).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "activation_std".to_string(),
        serde_json::to_value(activation_std).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "goal_confidence".to_string(),
        serde_json::to_value(goal_confidence).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "creative_gain".to_string(),
        serde_json::to_value(creative_gain).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "somatic_heat".to_string(),
        serde_json::to_value(somatic_heat).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "topology_sigma".to_string(),
        serde_json::to_value(topology_sigma).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "topology_omega".to_string(),
        serde_json::to_value(topology_omega).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "temporal_delta".to_string(),
        serde_json::to_value(temporal_delta).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "shear_tension".to_string(),
        serde_json::to_value(shear_tension).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "betti_0".to_string(),
        serde_json::to_value(betti_0_safe).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "fragmentation".to_string(),
        serde_json::to_value(fragmentation).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "novelty_drive".to_string(),
        serde_json::to_value(novelty_drive).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "resistance_drive".to_string(),
        serde_json::to_value(resistance_drive).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "satisfaction_level".to_string(),
        serde_json::to_value(satisfaction_level).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "explored_states".to_string(),
        serde_json::to_value(explored_states).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "total_possible_states".to_string(),
        serde_json::to_value(total_possible_states).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "desire_phi_ref".to_string(),
        serde_json::to_value(desire_phi_ref).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "desire_alpha_lack".to_string(),
        serde_json::to_value(desire_alpha_lack).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "desire_beta_potential".to_string(),
        serde_json::to_value(desire_beta_potential).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "desire_gamma_novelty".to_string(),
        serde_json::to_value(desire_gamma_novelty).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "desire_base_epsilon".to_string(),
        serde_json::to_value(desire_base_epsilon).unwrap_or(serde_json::Value::Null),
    );
    debug.insert(
        "desire_engine_mode".to_string(),
        serde_json::to_value(desire_engine_mode).unwrap_or(serde_json::Value::Null),
    );

    result.insert(
        "epsilon_debug".to_string(),
        serde_json::to_value(debug).unwrap_or(serde_json::Value::Null),
    );
    serde_json::Value::Object(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clip_basics() {
        assert_eq!(clip01(-1.0), 0.0);
        assert_eq!(clip01(2.0), 1.0);
        assert_eq!(clip(0.5, 0.1, 0.9), 0.5);
        assert_eq!(clip(0.05, 0.1, 0.9), 0.1);
        assert_eq!(clip(1.5, 0.1, 0.9), 0.9);
    }
}
