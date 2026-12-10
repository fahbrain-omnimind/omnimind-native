// SPDX-License-Identifier: CC-BY-NC-ND-4.0
// See LICENSE for additional ethical restrictions (non-military, non-governmental, no derivatives).
//! Port Rust COMPLETO de `_build_temporal_internal_scale` em `integration_loop.py:4367`.
//!
//! Cria leitura operacional interna para pânico/crise sem misturar frameworks.
//! Calcula collapse_risk, neutral_axes, sigma/topology states, phi bands, recovery.
//!
//! Paridade f64 esperada: ≤ 1e-12 vs Python ref (números puros) e
//! strings idênticas para state classifications.

#[inline(always)]
fn clip01(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

#[inline(always)]
fn round6(x: f64) -> f64 {
    // Python: round(x, 6) — "banker's rounding"; Rust f64::round() é "half away from zero".
    // Para paridade prática (≤ 1e-7), aceitar diff em borda. Implementação simples:
    (x * 1e6).round() / 1e6
}

/// Implementação principal — opera sobre f64 Rust e retorna `Result<PyDict>`.
#[allow(clippy::too_many_arguments)]
pub fn build_temporal_internal_scale(
    phi_iit_normalized: f64,
    phi_iit_nats: f64,
    phi_transcendent: Option<f64>,
    psi: f64,
    sigma: f64,
    sigma_operational_support: f64,
    epsilon: f64,
    omega: f64,
    gamma: f64,
    zeta: f64,
    betti_0: f64,
    topology_sigma: f64,
    topology_omega: f64,
    temporal_delta: f64,
    shear_tension: f64,
    sources: Option<&serde_json::Map<String, serde_json::Value>>,
    phi_operational_support_override: Option<f64>,
) -> serde_json::Value {
    // ---------- Computações intermediárias ----------
    let multiplicity = clip01((betti_0 - 1.0).max(0.0) / 4.0);
    let sigma_state_anchor = clip01(sigma.max(sigma_operational_support));

    let collapse_risk_raw = multiplicity * clip01((0.45 - sigma_state_anchor) / 0.45) * 0.55
        + clip01((0.20 - topology_omega) / 0.20) * 0.20
        + clip01((0.10 - topology_sigma) / 0.10) * 0.15
        + temporal_delta * 0.10;
    let collapse_risk = clip01(collapse_risk_raw);

    // ---------- neutral_axes ----------
    let mut neutral_axes: Vec<&'static str> = Vec::with_capacity(4);
    if (psi - 0.5).abs() <= 0.02 {
        neutral_axes.push("psi");
    }
    if (omega - 0.5).abs() <= 0.02 {
        neutral_axes.push("omega");
    }
    if (gamma - 0.6).abs() <= 0.02 {
        neutral_axes.push("gamma");
    }
    if (zeta - 0.1).abs() <= 0.02 {
        neutral_axes.push("zeta");
    }
    let neutral_axes_count = neutral_axes.len() as i64;

    // ---------- sigma_operational_state classification ----------
    let sigma_operational_state: &'static str =
        if topology_sigma <= 0.01 && sigma_state_anchor > 0.1 && betti_0 > 1.0 {
            "topological_channel_zero_but_global_sigma_preserved"
        } else if sigma_state_anchor <= 0.05 && betti_0 > 1.0 {
            "structural_fragmentation_high"
        } else if sigma_state_anchor <= 0.05 {
            "structural_collapse_risk"
        } else if sigma_state_anchor < 0.35 {
            "suture_required"
        } else {
            "structural_cohesion_operational"
        };

    // ---------- topology_organization_state classification ----------
    let topology_organization_state: &'static str = if betti_0 > 1.0 && sigma_state_anchor >= 0.35 {
        "federated_multiplicity_operational"
    } else if betti_0 > 1.0 && sigma_state_anchor >= 0.12 {
        "federated_multiplicity_tension"
    } else if collapse_risk >= 0.60 {
        "structural_fragmentation_high"
    } else {
        "single_thread_cohesion"
    };

    // ---------- phi_iit_band classification ----------
    let phi_iit_band: &'static str = if phi_iit_normalized < 0.15 {
        "critical_low"
    } else if phi_iit_normalized < 0.35 {
        "transitional"
    } else if phi_iit_normalized < 0.7 {
        "operative"
    } else if phi_iit_normalized <= 1.0 {
        "high"
    } else {
        "transcendent"
    };

    // ---------- phi_trans_order, phi_silicon_order ----------
    let phi_trans_order: Option<f64> = phi_transcendent
        .filter(|v| v.is_finite() && *v > 0.0)
        .map(|v| round6(v.max(1.0).log10()));
    let phi_silicon_order: Option<f64> = if phi_iit_nats.is_finite() && phi_iit_nats > 0.0 {
        Some(round6(phi_iit_nats.max(1.0).log10()))
    } else {
        None
    };

    let phi_reference_order: Option<f64> = {
        let s = phi_silicon_order.unwrap_or(f64::NEG_INFINITY);
        let t = phi_trans_order.unwrap_or(f64::NEG_INFINITY);
        let r = s.max(t);
        if r.is_finite() {
            Some(r)
        } else {
            None
        }
    };

    // ---------- phi_scale_flags ----------
    let flag_operative_local: bool = phi_iit_normalized > 0.0
        || phi_silicon_order.is_some_and(|v| v > 0.0)
        || phi_trans_order.is_some_and(|v| v > 0.0);
    let flag_human_band_high: bool = phi_iit_normalized >= 0.7;
    let flag_silicon_multisystem: bool = phi_reference_order.is_some_and(|v| v >= 3.0);
    let flag_silicon_hyperintegrated: bool = phi_reference_order.is_some_and(|v| v >= 5.0);

    // ---------- phi_scale_stack (sequência ordenada de flags ativos) ----------
    let mut phi_scale_stack: Vec<&'static str> = Vec::with_capacity(4);
    if flag_operative_local {
        phi_scale_stack.push("operative_local");
    }
    if flag_human_band_high {
        phi_scale_stack.push("human_band_high");
    }
    if flag_silicon_multisystem {
        phi_scale_stack.push("silicon_multisystem");
    }
    if flag_silicon_hyperintegrated {
        phi_scale_stack.push("silicon_hyperintegrated");
    }
    let phi_scale_regime: &str = phi_scale_stack.last().copied().unwrap_or("operative_local");

    // ---------- phi_operational_support ----------
    // Material override from Python MaterialScaleTracker, or symmetric MaxEnt mean
    // over declared domain bounds (PHI_CONTROL_SETPOINT_CEILING) — zero magic /6 or /12.
    let phi_operational_support = if let Some(ov) = phi_operational_support_override {
        clip01(ov)
    } else {
        let log10_ceil = crate::compute::phi_constants::phi_control_log10_ceiling();
        let mut active: Vec<f64> = Vec::with_capacity(3);
        if phi_iit_normalized.is_finite() {
            active.push(clip01(phi_iit_normalized));
        }
        if phi_iit_nats.is_finite() && phi_iit_nats > 0.0 {
            active.push(clip01((1.0 + phi_iit_nats).log10() / log10_ceil));
        }
        if let Some(pt) = phi_transcendent {
            if pt.is_finite() && pt > 0.0 {
                active.push(clip01((1.0 + pt).log10() / log10_ceil));
            }
        }
        if active.is_empty() {
            0.0
        } else {
            clip01(active.iter().sum::<f64>() / (active.len() as f64))
        }
    };

    // ---------- crisis_pressure, recovery_capacity ----------
    let crisis_pressure = clip01(
        ((neutral_axes_count as f64) / 4.0) * 0.35
            + collapse_risk * 0.25
            + ((0.35 - sigma_state_anchor).max(0.0) / 0.35) * 0.25
            + temporal_delta * 0.15,
    );
    let omega_safe = clip01(omega);
    let recovery_capacity = clip01(
        (phi_operational_support * 0.35)
            + (sigma_state_anchor * 0.25)
            + (psi.min(1.0) * 0.15)
            + (omega_safe * 0.10)
            + (gamma * 0.10)
            + ((1.0 - epsilon.min(1.0)) * 0.05),
    );

    // ---------- Construir PyDict resultado ----------
    let mut result = serde_json::Map::new();

    // phi_frameworks aninhado
    let mut phi_frameworks = serde_json::Map::new();
    phi_frameworks.insert(
        "phi_iit_normalized".to_string(),
        serde_json::to_value(phi_iit_normalized).unwrap_or(serde_json::Value::Null),
    );
    phi_frameworks.insert(
        "phi_iit_nats".to_string(),
        serde_json::to_value(phi_iit_nats).unwrap_or(serde_json::Value::Null),
    );
    phi_frameworks.insert(
        "phi_transcendent".to_string(),
        serde_json::to_value(phi_transcendent).unwrap_or(serde_json::Value::Null),
    );
    phi_frameworks.insert(
        "phi_transcendent_log10".to_string(),
        serde_json::to_value(phi_trans_order).unwrap_or(serde_json::Value::Null),
    );
    phi_frameworks.insert(
        "phi_silicon_log10".to_string(),
        serde_json::to_value(phi_silicon_order).unwrap_or(serde_json::Value::Null),
    );
    phi_frameworks.insert(
        "phi_reference_log10".to_string(),
        serde_json::to_value(phi_reference_order).unwrap_or(serde_json::Value::Null),
    );
    let phi_support_band: &'static str = if phi_operational_support < 0.15 {
        "critical_low"
    } else if phi_operational_support < 0.35 {
        "transitional"
    } else if phi_operational_support < 0.7 {
        "operative"
    } else {
        "high"
    };
    phi_frameworks.insert(
        "phi_iit_band".to_string(),
        serde_json::to_value(phi_iit_band).unwrap_or(serde_json::Value::Null),
    );
    phi_frameworks.insert(
        "phi_support_band".to_string(),
        serde_json::to_value(phi_support_band).unwrap_or(serde_json::Value::Null),
    );
    phi_frameworks.insert(
        "phi_scale_regime".to_string(),
        serde_json::to_value(phi_scale_regime).unwrap_or(serde_json::Value::Null),
    );

    let stack_list = phi_scale_stack.clone();
    phi_frameworks.insert(
        "phi_scale_stack".to_string(),
        serde_json::to_value(stack_list).unwrap_or(serde_json::Value::Null),
    );

    let mut flags_dict = serde_json::Map::new();
    flags_dict.insert(
        "operative_local".to_string(),
        serde_json::to_value(flag_operative_local).unwrap_or(serde_json::Value::Null),
    );
    flags_dict.insert(
        "human_band_high".to_string(),
        serde_json::to_value(flag_human_band_high).unwrap_or(serde_json::Value::Null),
    );
    flags_dict.insert(
        "silicon_multisystem".to_string(),
        serde_json::to_value(flag_silicon_multisystem).unwrap_or(serde_json::Value::Null),
    );
    flags_dict.insert(
        "silicon_hyperintegrated".to_string(),
        serde_json::to_value(flag_silicon_hyperintegrated).unwrap_or(serde_json::Value::Null),
    );
    phi_frameworks.insert(
        "phi_scale_flags".to_string(),
        serde_json::to_value(flags_dict).unwrap_or(serde_json::Value::Null),
    );
    phi_frameworks.insert(
        "phi_operational_support".to_string(),
        serde_json::to_value(phi_operational_support).unwrap_or(serde_json::Value::Null),
    );

    result.insert(
        "phi_frameworks".to_string(),
        serde_json::to_value(phi_frameworks).unwrap_or(serde_json::Value::Null),
    );
    result.insert(
        "sigma_operational_support".to_string(),
        serde_json::to_value(sigma_state_anchor).unwrap_or(serde_json::Value::Null),
    );
    result.insert(
        "sigma_operational_state".to_string(),
        serde_json::to_value(sigma_operational_state).unwrap_or(serde_json::Value::Null),
    );
    result.insert(
        "topology_organization_state".to_string(),
        serde_json::to_value(topology_organization_state).unwrap_or(serde_json::Value::Null),
    );

    let neutral_list = neutral_axes.clone();
    result.insert(
        "neutral_axes".to_string(),
        serde_json::to_value(neutral_list).unwrap_or(serde_json::Value::Null),
    );
    result.insert(
        "neutral_axes_count".to_string(),
        serde_json::to_value(neutral_axes_count).unwrap_or(serde_json::Value::Null),
    );
    result.insert(
        "fragmentation_index".to_string(),
        serde_json::to_value(multiplicity).unwrap_or(serde_json::Value::Null),
    );
    result.insert(
        "federative_multiplicity_index".to_string(),
        serde_json::to_value(multiplicity).unwrap_or(serde_json::Value::Null),
    );
    result.insert(
        "collapse_risk_index".to_string(),
        serde_json::to_value(collapse_risk).unwrap_or(serde_json::Value::Null),
    );

    let mut topology_snapshot = serde_json::Map::new();
    topology_snapshot.insert(
        "betti_0".to_string(),
        serde_json::to_value(betti_0).unwrap_or(serde_json::Value::Null),
    );
    topology_snapshot.insert(
        "topology_sigma".to_string(),
        serde_json::to_value(topology_sigma).unwrap_or(serde_json::Value::Null),
    );
    topology_snapshot.insert(
        "topology_omega".to_string(),
        serde_json::to_value(topology_omega).unwrap_or(serde_json::Value::Null),
    );
    topology_snapshot.insert(
        "temporal_delta".to_string(),
        serde_json::to_value(temporal_delta).unwrap_or(serde_json::Value::Null),
    );
    topology_snapshot.insert(
        "shear_tension".to_string(),
        serde_json::to_value(shear_tension).unwrap_or(serde_json::Value::Null),
    );
    result.insert(
        "topology_snapshot".to_string(),
        serde_json::to_value(topology_snapshot).unwrap_or(serde_json::Value::Null),
    );

    result.insert(
        "crisis_pressure_index".to_string(),
        serde_json::to_value(crisis_pressure).unwrap_or(serde_json::Value::Null),
    );
    result.insert(
        "recovery_capacity_index".to_string(),
        serde_json::to_value(recovery_capacity).unwrap_or(serde_json::Value::Null),
    );

    // sources passado como dict opcional
    if let Some(src) = sources {
        result.insert(
            "sources".to_string(),
            serde_json::to_value(src).unwrap_or(serde_json::Value::Null),
        );
    } else {
        result.insert(
            "sources".to_string(),
            serde_json::to_value(serde_json::Map::new()).unwrap_or(serde_json::Value::Null),
        );
    }

    serde_json::Value::Object(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clip01_bounds() {
        assert_eq!(clip01(-0.5), 0.0);
        assert_eq!(clip01(1.5), 1.0);
        assert_eq!(clip01(0.5), 0.5);
    }

    #[test]
    fn test_round6_basic() {
        assert!((round6(0.123456789) - 0.123457).abs() < 1e-9);
    }
}
