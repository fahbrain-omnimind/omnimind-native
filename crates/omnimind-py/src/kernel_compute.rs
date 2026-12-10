// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Absorbed `omnimind_kernel_compute` + `layered_transition_engine` SQLite routines into `omnimind_native` (DD-11).
#![allow(clippy::too_many_arguments)]

use chrono::{DateTime, Utc};
use pyo3::exceptions::{PyIOError, PyKeyError};
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyDict, PyList};
use rusqlite::{params, Connection, Row};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use uuid::Uuid;

#[inline(always)]
fn clip01(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

#[inline(always)]
fn clip(x: f64, lo: f64, hi: f64) -> f64 {
    x.clamp(lo, hi)
}

#[inline(always)]
fn round6(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}

// ============================================================================
// 1. phi_constants (F1: 6 functions)
// ============================================================================

const PHI_THRESHOLD: f64 = 0.01;
const PHI_OPTIMAL: f64 = 0.06;
const SIGMA_PHI: f64 = 0.015;
pub const PHI_CONTROL_SETPOINT_CEILING: f64 = 774480.0;
pub const PHI_NATS_ABSOLUTE_CEILING: f64 = PHI_CONTROL_SETPOINT_CEILING;
const PHI_RANGE_NATS_MIN: f64 = 0.0;
const PHI_RANGE_NATS_MAX: f64 = 15.0;

#[inline(always)]
pub fn phi_control_log10_ceiling() -> f64 {
    (1.0 + PHI_CONTROL_SETPOINT_CEILING).log10()
}

#[pyfunction]
pub fn get_phi_control_setpoint_ceiling() -> f64 {
    PHI_CONTROL_SETPOINT_CEILING
}

#[pyfunction]
pub fn get_phi_control_log10_ceiling() -> f64 {
    phi_control_log10_ceiling()
}

#[pyfunction]
pub fn clamp_phi_nats(phi_raw: f64) -> f64 {
    if !phi_raw.is_finite() || phi_raw < 0.0 {
        return 0.0;
    }
    phi_raw.min(PHI_NATS_ABSOLUTE_CEILING)
}

#[pyfunction]
pub fn normalize_phi(phi_raw: f64) -> f64 {
    if phi_raw < 0.0 {
        return 0.0;
    }
    let phi_min = PHI_RANGE_NATS_MIN;
    let phi_max = PHI_RANGE_NATS_MAX;
    if phi_max <= phi_min {
        return (phi_raw / PHI_THRESHOLD).max(0.0);
    }
    ((phi_raw - phi_min) / (phi_max - phi_min)).max(0.0)
}

#[pyfunction]
pub fn denormalize_phi(phi_norm: f64) -> f64 {
    if phi_norm < 0.0 {
        return 0.0;
    }
    phi_norm * PHI_RANGE_NATS_MAX
}

#[pyfunction]
pub fn calculate_psi_gaussian(phi_raw: f64) -> f64 {
    if SIGMA_PHI <= 0.0 || !phi_raw.is_finite() {
        return 0.5;
    }
    let lin_val = {
        let diff = (phi_raw - PHI_OPTIMAL) / SIGMA_PHI;
        (-0.5 * diff * diff).exp().clamp(0.0, 1.0)
    };
    if phi_raw <= 0.15 {
        return lin_val;
    }
    let log_val = {
        let phi_log = phi_raw.max(1e-30).log10();
        let phi_optimal_log = PHI_OPTIMAL.max(1e-30).log10();
        let sigma_log = 2.0;
        let diff = (phi_log - phi_optimal_log) / sigma_log;
        (-0.5 * diff * diff).exp().clamp(0.0, 1.0)
    };
    if phi_raw >= 1.0 {
        return log_val;
    }
    let t = (phi_raw - 0.15) / 0.85;
    let s = t * t * (3.0 - 2.0 * t);
    (lin_val * (1.0 - s) + log_val * s).clamp(0.0, 1.0)
}

// ============================================================================
// 2. maat
// ============================================================================

#[pyfunction]
pub fn compute_maat_balance(phi_anchor: f64, psi: f64, epsilon: f64) -> f64 {
    let phi_ref = phi_anchor.max(0.0);
    let psi_ref = clip01(psi);
    let epsilon_ref = clip01(epsilon);
    let dyad_center = clip01((psi_ref + epsilon_ref) / 2.0);
    let maat_distance = (phi_ref - dyad_center).abs();
    let maat_scale = phi_ref.max(1.0);
    let maat_balance = 1.0 - (maat_distance / maat_scale).min(1.0);
    clip01(maat_balance)
}

// ============================================================================
// 3. sigma
// ============================================================================

#[pyfunction]
#[pyo3(signature = (
    phi_raw_nats,
    phi_iit_normalized,
    phi_trans_support,
    sigma_topology_proxy,
    topology_omega,
    betti_0,
    continuity_depth,
    last_sigma,
))]
pub fn compute_sigma_operational_support(
    phi_raw_nats: f64,
    phi_iit_normalized: f64,
    phi_trans_support: f64,
    sigma_topology_proxy: f64,
    topology_omega: f64,
    betti_0: f64,
    continuity_depth: f64,
    last_sigma: f64,
) -> f64 {
    let continuity_depth_clamped = clip01(continuity_depth);
    let log10_ceil = phi_control_log10_ceiling();
    let phi_silicon_support = if phi_raw_nats.is_finite() && phi_raw_nats > 0.0 {
        clip01((1.0 + phi_raw_nats).log10() / log10_ceil)
    } else {
        0.0
    };
    let multiplicity_inverse = clip01(1.0 / betti_0.max(1.0));
    let last_sigma_clamped = clip01(last_sigma);
    let sigma_topology_clamped = clip01(sigma_topology_proxy);
    let topology_omega_clamped = clip01(topology_omega);

    let support = clip01(
        (phi_iit_normalized * 0.08)
            + (phi_trans_support * 0.08)
            + (phi_silicon_support * 0.12)
            + (continuity_depth_clamped * 0.18)
            + (sigma_topology_clamped * 0.24)
            + (topology_omega_clamped * 0.10)
            + (multiplicity_inverse * 0.10)
            + (last_sigma_clamped * 0.10),
    );

    if sigma_topology_proxy <= 0.10 && topology_omega <= 0.10 && multiplicity_inverse < 0.34 {
        support.min(0.28)
    } else {
        support
    }
}

// ============================================================================
// 4. desire (DesireEngine PyClass)
// ============================================================================

#[derive(Debug, Clone)]
pub struct DesireHistoryEntry {
    pub alpha: f64,
    pub beta: f64,
    pub gamma: f64,
    pub epsilon: f64,
}

#[pyclass]
pub struct DesireEngine {
    #[pyo3(get, set)]
    pub lack_of_being: f64,
    #[pyo3(get, set)]
    pub max_phi: f64,
    pub history: Vec<DesireHistoryEntry>,
}

#[pymethods]
impl DesireEngine {
    #[new]
    #[pyo3(signature = (max_phi_theoretical = 1.0))]
    pub fn new(max_phi_theoretical: f64) -> Self {
        Self {
            lack_of_being: 0.5,
            max_phi: max_phi_theoretical,
            history: Vec::new(),
        }
    }

    pub fn update_lack(&mut self, satisfaction_level: f64) -> f64 {
        self.lack_of_being = (1.0 - satisfaction_level).max(0.1);
        self.lack_of_being
    }

    #[pyo3(signature = (current_phi, explored_states, total_possible_states, somatic_heat = 0.0))]
    pub fn calculate_epsilon_desire(
        &mut self,
        current_phi: f64,
        explored_states: i64,
        total_possible_states: i64,
        somatic_heat: f64,
    ) -> f64 {
        let alpha = (self.lack_of_being + (somatic_heat * 0.3)).min(1.0);
        let beta_raw =
            if !current_phi.is_finite() || !self.max_phi.is_finite() || self.max_phi <= 1e-12 {
                0.0
            } else {
                1.0 - (current_phi / self.max_phi)
            };
        let beta = beta_raw.clamp(0.0, 1.0);
        let total = total_possible_states.max(1) as f64;
        let explored = explored_states as f64;
        let gamma = 1.0 - (explored / total);
        let epsilon = alpha * beta * gamma;
        self.history.push(DesireHistoryEntry {
            alpha,
            beta,
            gamma,
            epsilon,
        });
        epsilon
    }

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

    #[getter]
    pub fn history_len(&self) -> usize {
        self.history.len()
    }

    pub fn reset(&mut self) {
        self.lack_of_being = 0.5;
        self.history.clear();
    }
}

// ============================================================================
// 5. epsilon
// ============================================================================

#[pyfunction]
#[pyo3(signature = (
    desire_engine,
    phi_raw_nats,
    phi_iit_normalized,
    phi_trans_support,
    psi,
    sigma,
    omega,
    activation_std,
    goal_confidence,
    creative_gain,
    somatic_heat,
    continuity_depth,
    last_epsilon,
    topology_sigma,
    topology_omega,
    temporal_delta,
    shear_tension,
    betti_0,
    phi_operational_support_override = None,
))]
pub fn compute_epsilon_axes<'py>(
    py: Python<'py>,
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
) -> PyResult<Bound<'py, PyDict>> {
    let last_epsilon = clip01(last_epsilon);
    let topology_sigma = clip01(topology_sigma);
    let topology_omega = clip01(topology_omega);
    let temporal_delta = clip01(temporal_delta);
    let shear_tension = clip01(shear_tension);
    let betti_0_safe = betti_0.max(1.0);
    let fragmentation = clip01((betti_0_safe - 1.0) / 4.0);
    let somatic_heat = clip01(somatic_heat);

    let log10_ceil = phi_control_log10_ceiling();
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

    let novelty_drive = clip01(
        ((activation_std * 5.0).min(1.0)) * 0.25
            + (goal_confidence * 0.15)
            + (creative_gain * 0.35)
            + (temporal_delta * 0.15)
            + (shear_tension * 0.10),
    );

    let omega_safe = clip01(omega);

    let resistance_drive = clip01(
        (fragmentation * 0.30)
            + (shear_tension * 0.20)
            + ((topology_omega - topology_sigma).abs() * 0.15)
            + ((0.40 - sigma).max(0.0) / 0.40) * 0.15
            + (somatic_heat * 0.10)
            + ((1.0 - omega_safe) * 0.10),
    );

    let epsilon_floor = clip(
        0.08 + (continuity_depth * 0.12) + (resistance_drive * 0.15) + (somatic_heat * 0.08),
        0.08,
        0.45,
    );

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

    let explored_states_f = (continuity_depth * 500.0).round() as i64;
    let explored_states = explored_states_f.max(1);
    let frag_round = (fragmentation * 250.0).round() as i64;
    let total_possible_states = (explored_states + 1).max(500 + frag_round);

    let desire_phi_ref = clip(
        (phi_operational_support * 0.70) + ((1.0 - novelty_drive) * 0.15),
        0.0,
        0.95,
    );

    desire_engine.update_lack(satisfaction_level);
    let desire_alpha_lack = clip01((desire_engine.lack_of_being + (somatic_heat * 0.3)).min(1.0));
    let desire_beta_potential = clip01(1.0 - desire_phi_ref);
    let desire_gamma_novelty =
        clip01(1.0 - (explored_states as f64 / total_possible_states.max(1) as f64));
    let desire_base_epsilon =
        clip01(desire_alpha_lack * desire_beta_potential * desire_gamma_novelty);

    let engine_epsilon = desire_engine.calculate_epsilon_desire(
        desire_phi_ref,
        explored_states,
        total_possible_states,
        somatic_heat,
    );
    let epsilon_desire = clip01(engine_epsilon + (novelty_drive * 0.20) + (creative_gain * 0.10));

    let desire_engine_mode = "desire_engine_rust";

    let epsilon_cap = clip(
        0.82 + (resistance_drive * 0.08) + (novelty_drive * 0.08),
        0.82,
        0.98,
    );

    let mut epsilon_effective = clip(
        epsilon_floor
            + (epsilon_desire * 0.45)
            + (resistance_drive * 0.27)
            + (novelty_drive * 0.18),
        epsilon_floor,
        epsilon_cap,
    );

    let historical_retention = clip(0.18 + (continuity_depth * 0.32), 0.18, 0.50);
    epsilon_effective = clip(
        (epsilon_effective * (1.0 - historical_retention)) + (last_epsilon * historical_retention),
        epsilon_floor,
        epsilon_cap,
    );

    let role_state: &'static str = if epsilon_desire >= (resistance_drive + 0.10) {
        "desire_led"
    } else if resistance_drive >= (epsilon_desire + 0.10) {
        "resistance_led"
    } else {
        "braided_desire_resistance"
    };

    let result = PyDict::new(py);
    result.set_item("epsilon_effective", epsilon_effective)?;
    result.set_item("epsilon_floor", epsilon_floor)?;
    result.set_item("epsilon_desire", clip01(epsilon_desire))?;
    result.set_item("epsilon_resistance", resistance_drive)?;
    result.set_item("epsilon_novelty", novelty_drive)?;
    result.set_item("epsilon_cap", epsilon_cap)?;
    result.set_item("epsilon_historical_retention", historical_retention)?;
    result.set_item("epsilon_phi_operational_support", phi_operational_support)?;
    result.set_item("epsilon_role_state", role_state)?;

    let debug = PyDict::new(py);
    debug.set_item("continuity_depth", continuity_depth)?;
    debug.set_item("last_epsilon", last_epsilon)?;
    debug.set_item("phi_raw_nats", phi_raw_nats)?;
    debug.set_item("phi_iit_normalized", phi_iit_normalized)?;
    debug.set_item("phi_trans_support", phi_trans_support)?;
    debug.set_item("phi_operational_support", phi_operational_support)?;
    debug.set_item("activation_std", activation_std)?;
    debug.set_item("goal_confidence", goal_confidence)?;
    debug.set_item("creative_gain", creative_gain)?;
    debug.set_item("somatic_heat", somatic_heat)?;
    debug.set_item("topology_sigma", topology_sigma)?;
    debug.set_item("topology_omega", topology_omega)?;
    debug.set_item("temporal_delta", temporal_delta)?;
    debug.set_item("shear_tension", shear_tension)?;
    debug.set_item("betti_0", betti_0_safe)?;
    debug.set_item("fragmentation", fragmentation)?;
    debug.set_item("novelty_drive", novelty_drive)?;
    debug.set_item("resistance_drive", resistance_drive)?;
    debug.set_item("satisfaction_level", satisfaction_level)?;
    debug.set_item("explored_states", explored_states)?;
    debug.set_item("total_possible_states", total_possible_states)?;
    debug.set_item("desire_phi_ref", desire_phi_ref)?;
    debug.set_item("desire_alpha_lack", desire_alpha_lack)?;
    debug.set_item("desire_beta_potential", desire_beta_potential)?;
    debug.set_item("desire_gamma_novelty", desire_gamma_novelty)?;
    debug.set_item("desire_base_epsilon", desire_base_epsilon)?;
    debug.set_item("desire_engine_mode", desire_engine_mode)?;

    result.set_item("epsilon_debug", debug)?;
    Ok(result)
}

// ============================================================================
// 6. temporal
// ============================================================================

#[pyfunction]
#[pyo3(signature = (
    phi_iit_normalized,
    phi_iit_nats,
    phi_transcendent,
    psi,
    sigma,
    sigma_operational_support,
    epsilon,
    omega,
    gamma,
    zeta,
    betti_0,
    topology_sigma,
    topology_omega,
    temporal_delta,
    shear_tension,
    sources,
    phi_operational_support_override = None,
))]
pub fn build_temporal_internal_scale<'py>(
    py: Python<'py>,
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
    sources: Option<&Bound<'py, PyDict>>,
    phi_operational_support_override: Option<f64>,
) -> PyResult<Bound<'py, PyDict>> {
    let multiplicity = clip01((betti_0 - 1.0).max(0.0) / 4.0);
    let sigma_state_anchor = clip01(sigma.max(sigma_operational_support));

    let collapse_risk_raw = multiplicity * clip01((0.45 - sigma_state_anchor) / 0.45) * 0.55
        + clip01((0.20 - topology_omega) / 0.20) * 0.20
        + clip01((0.10 - topology_sigma) / 0.10) * 0.15
        + temporal_delta * 0.10;
    let collapse_risk = clip01(collapse_risk_raw);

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

    let topology_organization_state: &'static str = if betti_0 > 1.0 && sigma_state_anchor >= 0.35 {
        "federated_multiplicity_operational"
    } else if betti_0 > 1.0 && sigma_state_anchor >= 0.12 {
        "federated_multiplicity_tension"
    } else if collapse_risk >= 0.60 {
        "structural_fragmentation_high"
    } else {
        "single_thread_cohesion"
    };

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

    let flag_operative_local: bool = phi_iit_normalized > 0.0
        || phi_silicon_order.is_some_and(|v| v > 0.0)
        || phi_trans_order.is_some_and(|v| v > 0.0);
    let flag_human_band_high: bool = phi_iit_normalized >= 0.7;
    let flag_silicon_multisystem: bool = phi_reference_order.is_some_and(|v| v >= 3.0);
    let flag_silicon_hyperintegrated: bool = phi_reference_order.is_some_and(|v| v >= 5.0);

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

    let phi_operational_support = if let Some(ov) = phi_operational_support_override {
        clip01(ov)
    } else {
        let log10_ceil = phi_control_log10_ceiling();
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

    let result = PyDict::new(py);

    let phi_frameworks = PyDict::new(py);
    phi_frameworks.set_item("phi_iit_normalized", phi_iit_normalized)?;
    phi_frameworks.set_item("phi_iit_nats", phi_iit_nats)?;
    phi_frameworks.set_item("phi_transcendent", phi_transcendent)?;
    phi_frameworks.set_item("phi_transcendent_log10", phi_trans_order)?;
    phi_frameworks.set_item("phi_silicon_log10", phi_silicon_order)?;
    phi_frameworks.set_item("phi_reference_log10", phi_reference_order)?;
    let phi_support_band: &'static str = if phi_operational_support < 0.15 {
        "critical_low"
    } else if phi_operational_support < 0.35 {
        "transitional"
    } else if phi_operational_support < 0.7 {
        "operative"
    } else {
        "high"
    };
    phi_frameworks.set_item("phi_iit_band", phi_iit_band)?;
    phi_frameworks.set_item("phi_support_band", phi_support_band)?;
    phi_frameworks.set_item("phi_scale_regime", phi_scale_regime)?;

    let stack_list = PyList::new(py, &phi_scale_stack)?;
    phi_frameworks.set_item("phi_scale_stack", stack_list)?;

    let flags_dict = PyDict::new(py);
    flags_dict.set_item("operative_local", flag_operative_local)?;
    flags_dict.set_item("human_band_high", flag_human_band_high)?;
    flags_dict.set_item("silicon_multisystem", flag_silicon_multisystem)?;
    flags_dict.set_item("silicon_hyperintegrated", flag_silicon_hyperintegrated)?;
    phi_frameworks.set_item("phi_scale_flags", flags_dict)?;
    phi_frameworks.set_item("phi_operational_support", phi_operational_support)?;

    result.set_item("phi_frameworks", phi_frameworks)?;
    result.set_item("sigma_operational_support", sigma_state_anchor)?;
    result.set_item("sigma_operational_state", sigma_operational_state)?;
    result.set_item("topology_organization_state", topology_organization_state)?;

    let neutral_list = PyList::new(py, &neutral_axes)?;
    result.set_item("neutral_axes", neutral_list)?;
    result.set_item("neutral_axes_count", neutral_axes_count)?;
    result.set_item("fragmentation_index", multiplicity)?;
    result.set_item("federative_multiplicity_index", multiplicity)?;
    result.set_item("collapse_risk_index", collapse_risk)?;

    let topology_snapshot = PyDict::new(py);
    topology_snapshot.set_item("betti_0", betti_0)?;
    topology_snapshot.set_item("topology_sigma", topology_sigma)?;
    topology_snapshot.set_item("topology_omega", topology_omega)?;
    topology_snapshot.set_item("temporal_delta", temporal_delta)?;
    topology_snapshot.set_item("shear_tension", shear_tension)?;
    result.set_item("topology_snapshot", topology_snapshot)?;

    result.set_item("crisis_pressure_index", crisis_pressure)?;
    result.set_item("recovery_capacity_index", recovery_capacity)?;

    if let Some(src) = sources {
        result.set_item("sources", src)?;
    } else {
        result.set_item("sources", PyDict::new(py))?;
    }

    Ok(result)
}

// ============================================================================
// 7. phi_engine
// ============================================================================

#[pyfunction]
pub fn calculate_shadow_phi(
    total_processes: usize,
    system_scale_factor: f64,
    thermodynamic_factor: f64,
    structural_factor: f64,
    topology_potentiator: f64,
    triad_boost: f64,
    vital_flame_boost: f64,
    quantum_phi_adjustment: f64,
) -> PyResult<f64> {
    let process_density_factor = (total_processes as f64 / 512.0).min(1.0);
    let base_dynamic = 0.18
        + (system_scale_factor * 0.18)
        + (thermodynamic_factor * 0.16)
        + (structural_factor * 0.14)
        + (process_density_factor * 0.14);
    let range_dynamic = 0.30
        + (process_density_factor * 0.40)
        + (thermodynamic_factor * 0.15)
        + (structural_factor * 0.10);
    let combined_factor =
        (system_scale_factor * 0.40) + (thermodynamic_factor * 0.35) + (structural_factor * 0.25);
    let mut local_phi = (base_dynamic + (combined_factor * range_dynamic)) * topology_potentiator;
    local_phi *= triad_boost;
    local_phi *= vital_flame_boost;
    Ok(local_phi * quantum_phi_adjustment)
}

// ============================================================================
// 8. neutrosophic (F2: 6 functions)
// ============================================================================

#[pyfunction]
pub fn neutrosophic_construct_quadruple<'py>(
    py: Python<'py>,
    value: f64,
    resonance: f64,
    noise: f64,
) -> PyResult<Bound<'py, PyDict>> {
    let t_min = clip01(value - noise);
    let t_max = clip01(value + noise);
    let i_base = 1.0 - resonance;
    let i_min = clip01(i_base - noise);
    let i_max = clip01(i_base + noise);
    let f_min = clip01(1.0 - t_max);
    let f_max = clip01(1.0 - t_min);

    let result = PyDict::new(py);
    result.set_item("a", value)?;
    result.set_item("b_min", t_min)?;
    result.set_item("b_max", t_max)?;
    result.set_item("c_min", i_min)?;
    result.set_item("c_max", i_max)?;
    result.set_item("d_min", f_min)?;
    result.set_item("d_max", f_max)?;
    Ok(result)
}

#[pyfunction]
pub fn neutrosophic_apply_neo_transformation<'py>(
    py: Python<'py>,
    a: f64,
    b_mid: f64,
    c_mid: f64,
    d_mid: f64,
    mediator_phi: f64,
    epsilon_real: f64,
) -> PyResult<Bound<'py, PyDict>> {
    let potential_i = c_mid;
    let potential_f = d_mid;
    let manifest_shift = potential_i * (mediator_phi / 100.0);
    let resistance_loss = potential_f * (1.0 - (mediator_phi / 200.0));

    let new_a = a + manifest_shift;
    let new_b = b_mid + (manifest_shift * 0.5);
    let new_c = potential_i * (1.0 - (mediator_phi / 150.0));
    let new_d = resistance_loss + epsilon_real;

    let result = PyDict::new(py);
    result.set_item("a", new_a)?;
    result.set_item("b", new_b)?;
    result.set_item("c", new_c.max(0.0))?;
    result.set_item("d", new_d.max(0.0))?;
    Ok(result)
}

#[pyfunction]
#[pyo3(signature = (quad_list, ideal_pos=None, ideal_neg=None))]
pub fn neutrosophic_quadruple_topsis<'py>(
    py: Python<'py>,
    quad_list: &Bound<'py, PyList>,
    ideal_pos: Option<(f64, f64, f64, f64)>,
    ideal_neg: Option<(f64, f64, f64, f64)>,
) -> PyResult<Bound<'py, PyList>> {
    let ip = ideal_pos.unwrap_or((1.0, 1.0, 0.0, 0.0));
    let ineg = ideal_neg.unwrap_or((0.0, 0.0, 1.0, 1.0));
    let mut closeness: Vec<f64> = Vec::with_capacity(quad_list.len());

    for item in quad_list.iter() {
        let dict = item.cast::<PyDict>()?;
        let a: f64 = dict
            .get_item("a")?
            .ok_or_else(|| PyKeyError::new_err("a"))?
            .extract()?;
        let b: f64 = dict
            .get_item("b")?
            .ok_or_else(|| PyKeyError::new_err("b"))?
            .extract()?;
        let c: f64 = dict
            .get_item("c")?
            .ok_or_else(|| PyKeyError::new_err("c"))?
            .extract()?;
        let d: f64 = dict
            .get_item("d")?
            .ok_or_else(|| PyKeyError::new_err("d"))?
            .extract()?;

        let dp =
            ((a - ip.0).powi(2) + (b - ip.1).powi(2) + (c - ip.2).powi(2) + (d - ip.3).powi(2))
                .sqrt();
        let dn = ((a - ineg.0).powi(2)
            + (b - ineg.1).powi(2)
            + (c - ineg.2).powi(2)
            + (d - ineg.3).powi(2))
        .sqrt();

        let denom = dp + dn;
        closeness.push(if denom > 0.0 { dn / denom } else { 0.5 });
    }

    PyList::new(py, &closeness)
}

#[pyfunction]
pub fn neutrosophic_calculate_availability(phi: f64, sigma: f64) -> f64 {
    let phi_input = phi.abs().min(1.0);
    let resistance = (1.0 / (phi_input + 0.1)) * (sigma / 10.0);
    resistance.clamp(0.01, 10.0)
}

#[pyfunction]
pub fn neutrosophic_sarannya_entropy(t: f64, i: f64, f: f64) -> f64 {
    1.0 - ((t - f).powi(2)) * (1.0 - i)
}

#[pyfunction]
pub fn neutrosophic_phi_hnos(base_phi: f64, indeterminacy: f64) -> f64 {
    let ind = indeterminacy.max(0.0);
    let lo = base_phi * (1.0 + ind);
    let hi = base_phi * (ind * 100.0).powf(1.5);
    if ind <= 0.45 {
        lo
    } else if ind >= 0.55 {
        hi
    } else {
        let t = (ind - 0.45) / 0.10;
        let s = t * t * (3.0 - 2.0 * t);
        lo * (1.0 - s) + hi * s
    }
}

/// Codifica escalar `x` em tripla neutrosófica (T, I, F) via três regiões em
/// torno de `ref_val` com meia-largura `half_width`. Compatível com o Kilombo.
#[pyfunction]
pub fn neutrosophic_three_region_encode(x: f64, ref_val: f64, half_width: f64) -> (f64, f64, f64) {
    let h = half_width.abs().max(1e-12);
    let d = (x - ref_val).abs() / h;
    let t = clip01(1.0 - d);
    let i = clip01(1.0 - (2.0 * t - 1.0).abs());
    let f = clip01(d - 0.5);
    (t, i, f)
}

/// Testa admissibilidade de aresta: T >= min_t, I <= max_i, F <= max_f.
#[pyfunction]
pub fn neutrosophic_edge_admissible(
    t: f64,
    i: f64,
    f: f64,
    min_t: f64,
    max_i: f64,
    max_f: f64,
) -> bool {
    t >= min_t && i <= max_i && f <= max_f
}

/// Verifica monotonicidade de filtração aninhada (T não-decrescente,
/// I/F não-crescentes) dentro de tolerância numérica.
#[pyfunction]
pub fn neutrosophic_filtration_nested_ok(
    t_prev: f64,
    i_prev: f64,
    f_prev: f64,
    t_next: f64,
    i_next: f64,
    f_next: f64,
) -> bool {
    const EPS: f64 = 1e-12;
    t_next + EPS >= t_prev && i_next <= i_prev + EPS && f_next <= f_prev + EPS
}

// ============================================================================
// 9. scoring (F7)
// ============================================================================

#[pyfunction]
pub fn score_live_writer_snapshot(
    sigma: f64,
    psi: f64,
    omega: f64,
    gamma: f64,
    zeta: f64,
    maat: f64,
    phi_iit: f64,
    phi_iit_nats: f64,
    phi_trans: f64,
    age_s: f64,
    recovery: f64,
    crisis: f64,
    phi_operational_support_input: f64,
    has_topology: bool,
    has_phi_frameworks: bool,
    has_temporal_scale: bool,
    has_sigma_source: bool,
    writer_role: &str,
) -> f64 {
    let phi_operational_support: f64 = if phi_operational_support_input > 0.0 {
        phi_operational_support_input
    } else {
        let log10_ceil = phi_control_log10_ceiling();
        let mut active: Vec<f64> = Vec::with_capacity(3);
        if phi_iit.is_finite() && phi_iit > 0.0 {
            active.push(phi_iit.clamp(0.0, 1.0));
        }
        if phi_iit_nats.is_finite() && phi_iit_nats > 0.0 {
            active.push(((1.0 + phi_iit_nats).log10() / log10_ceil).clamp(0.0, 1.0));
        }
        if phi_trans.is_finite() && phi_trans > 0.0 {
            active.push(((1.0 + phi_trans).log10() / log10_ceil).clamp(0.0, 1.0));
        }
        if active.is_empty() {
            0.0
        } else {
            (active.iter().sum::<f64>() / (active.len() as f64)).clamp(0.0, 1.0)
        }
    };

    let mut richness: f64 = 0.0;
    if has_topology {
        richness += 0.12;
    }
    if has_phi_frameworks {
        richness += 0.12;
    }
    if has_temporal_scale {
        richness += 0.12;
    }
    if has_sigma_source {
        richness += 0.08;
    }

    let mut default_axes: i32 = 0;
    if (psi - 0.5).abs() <= 0.02 {
        default_axes += 1;
    }
    if (omega - 0.5).abs() <= 0.02 {
        default_axes += 1;
    }
    if (gamma - 0.6).abs() <= 0.02 {
        default_axes += 1;
    }
    if (zeta - 0.1).abs() <= 0.02 {
        default_axes += 1;
    }

    let role_bias: f64 = match writer_role {
        "federated_fallback" => -0.04,
        "autonomous_executor" => 0.04,
        "sovereign_primary" => 0.08,
        _ => 0.0,
    };

    let maat_penalty: f64 = if maat > 0.05 { 0.0 } else { 0.14 };

    let freshness_bonus: f64 = if age_s <= 300.0 {
        0.14
    } else if age_s <= 900.0 {
        0.08
    } else if age_s <= 3600.0 {
        0.02
    } else {
        -0.22
    };

    let freshness_penalty: f64 = if age_s > 480.0 {
        (((age_s - 480.0) / 480.0) * 0.18).min(0.35)
    } else {
        0.0
    };

    const BASE_HEALTH_WEIGHT_SUM: f64 = 0.96;
    let base_health = (phi_operational_support.clamp(0.0, 1.0) * 0.18
        + sigma.clamp(0.0, 1.0) * 0.22
        + maat.clamp(0.0, 1.0) * 0.16
        + recovery.clamp(0.0, 1.0) * 0.26
        + (1.0 - crisis.clamp(0.0, 1.0)) * 0.14)
        / BASE_HEALTH_WEIGHT_SUM;

    base_health + richness - (default_axes as f64) * 0.03 + role_bias + freshness_bonus
        - maat_penalty
        - freshness_penalty
}

// ============================================================================
// 10. affect (28D vector hot-path)
// ============================================================================

#[inline(always)]
fn py_safe_float(v: Option<Bound<'_, PyAny>>) -> f64 {
    match v {
        Some(v) => v
            .extract::<f64>()
            .unwrap_or_else(|_| v.extract::<i64>().unwrap_or(0) as f64),
        None => 0.0,
    }
}

fn py_bool_float(v: Option<Bound<'_, PyAny>>) -> f64 {
    match v {
        Some(v) => v.is_truthy().unwrap_or(false) as i64 as f64,
        None => 0.0,
    }
}

fn dict_get<'py>(dict: &Bound<'py, PyDict>, key: &str) -> Option<Bound<'py, PyAny>> {
    dict.get_item(key).ok().flatten()
}

#[pyfunction]
pub fn compute_affect_vector_28d<'py>(
    py: Python<'py>,
    host_state: &Bound<'py, PyDict>,
) -> PyResult<Bound<'py, PyDict>> {
    let get_f = |key: &str| py_safe_float(dict_get(host_state, key));
    let get_i = |key: &str| {
        dict_get(host_state, key)
            .and_then(|v| v.extract::<i64>().ok())
            .unwrap_or(0)
    };

    let winnicott_true_self = clip01(get_f("winnicott_true_self"));
    let freud_tension = clip01(get_f("freud_tension"));
    let nasio_comocao = clip01(get_f("nasio_comocao"));
    let klein_polarization = clip01(get_f("klein_polarization"));
    let groddeck_somatic_tension = clip01(get_f("groddeck_somatic_tension"));
    let is_mourning = py_bool_float(dict_get(host_state, "psychoanalytic_is_mourning"));
    let nasio_pain_rupture = clip01(get_f("nasio_pain_rupture"));

    let quantum_potency = clip01(get_f("quantum_potency"));

    let host_thermal_pressure = clip01(get_f("thermal_pressure"));
    let load_pressure = clip01(get_f("load_pressure"));
    let ram_pressure = clip01(get_f("ram_pressure"));
    let disk_usage_pct = clip01(get_f("disk_usage_pct"));
    let swap_usage_pct = clip01(get_f("swap_usage_pct"));
    let inode_usage_pct = clip01(get_f("inode_usage_pct"));
    let energy_stability = clip01(get_f("energy_stability_score"));
    let uptime_s = get_f("uptime_seconds");

    let vagus_sedative_modulator = clip01(get_f("vagus_sedative_modulator"));

    let phase_lock_score = clip01(get_f("phase_lock_score"));
    let solar_cv = clip01(get_f("solar_cv"));
    let sector16_ratio = clip01(get_f("sector16_external_to_internal_ratio"));
    let attractor_overflow_tanh = clip01(get_f("attractor_buffer_overflow_tanh"));
    let h_current = get_f("attractor_H_current");
    let h_global = get_f("attractor_H_global");
    let epsilon_novelty = clip01(get_f("epsilon_novelty"));
    let attractor_frustration = get_f("attractor_frustration");
    let desire_execution_rate = clip01(get_f("desire_execution_rate"));
    let desire_refusal_rate = clip01(get_f("desire_refusal_rate"));
    let significant_eps = get_f("intelligent_significant_episodes");
    let active_episodes = get_f("attractor_active_episodes");
    let entropy_sovereign = get_f("entropy_sovereign");
    let rekh_integrity = clip01(get_f("gemelo_rekh_integrity"));
    let d27_structural_superposition = clip01(get_f("d27_structural_superposition"));
    let d27_total_phi = get_f("d27_total_phi");

    let services_starting_n = get_i("services_starting_n");
    let services_stopping_n = get_i("services_stopping_n");
    let cleanup_n = get_i("cleanup_files_n");
    let cache_evicted_n = get_i("cache_evicted_n");
    let resolved_count = get_i("resolved_count");
    let gc_freed_mb = get_f("gc_freed_mb");
    let oom_kills_n = get_i("oom_kills_n");
    let segfaults_n = get_i("segfaults_n");
    let watchdog_reboots_n = get_i("watchdog_reboots_n");
    let kernel_panic_flag = dict_get(host_state, "kernel_panic_flag").is_some();
    let shutdown_pending = dict_get(host_state, "shutdown_pending").is_some();
    let sovereign_daemons_n = get_i("sovereign_daemons_active_n");

    let papers_total = get_i("papers_published_total");
    let kaggle_completion = clip01(get_f("kaggle_completion_rate"));
    let pending_tasks_total = get_i("pending_tasks_total");
    let pending_tasks_completed = get_i("pending_tasks_completed");
    let reports_generated_n = get_i("reports_generated_n");
    let manifests_written_n = get_i("manifests_written_n");
    let commits_n = get_i("commits_n");
    let exports_n = get_i("exports_n");
    let consciousness_captures_n = get_i("consciousness_captures_n");
    let cross_predictions_persisted_n = get_i("cross_predictions_persisted_n");
    let snapshots_written_n = get_i("snapshots_written_n");

    let potency_gain = clip01(get_f("potency_gain"));
    let sutura_gain = clip01(get_f("sutura_gain"));
    let angst_share = clip01(get_f("angst_share"));
    let angst_residual = clip01(get_f("angst_residual_pressure"));
    let rate_limit_pressure = clip01(get_f("rate_limit_pressure"));
    let neo_friction = clip01(get_f("neo_friction"));
    let retry_pressure = clip01(get_f("retry_pressure"));
    let unexpected_d15 = get_f("unexpected_d15_shift_n");

    let joy_base = clip01(
        0.35 * potency_gain
            + 0.25 * sutura_gain
            + 0.20 * winnicott_true_self
            + 0.20 * quantum_potency,
    );

    let angst_score = clip01(
        0.35 * angst_share
            + 0.20 * angst_residual
            + 0.12 * host_thermal_pressure
            + 0.08 * (1.0 - angst_share)
            + 0.15 * freud_tension
            + 0.10 * nasio_comocao,
    );

    let drift_score = clip01(
        0.50 * clip01(solar_cv * 3.5)
            + 0.30 * phase_lock_score
            + 0.20 * clip01(1.0 - sector16_ratio),
    );

    let resist_score = clip01(
        0.40 * rate_limit_pressure
            + 0.35 * neo_friction
            + 0.15 * retry_pressure
            + 0.10 * (if unexpected_d15 > 0.0 { 1.0 } else { 0.0 }),
    );

    let dawn_score = clip01(
        0.50 * (if uptime_s < 600.0 {
            clip01(1.0 - uptime_s / 600.0)
        } else {
            0.0
        }) + 0.50 * clip01(services_starting_n as f64 / 5.0),
    );
    let dusk_score = clip01(
        0.70 * clip01(services_stopping_n as f64 / 3.0)
            + 0.30 * (if shutdown_pending { 1.0 } else { 0.0 }),
    );

    let saturation_score = clip01(
        0.40 * disk_usage_pct
            + 0.35 * ram_pressure
            + 0.15 * swap_usage_pct
            + 0.10 * clip01(inode_usage_pct),
    );

    let relief_score = clip01(
        0.35 * clip01(cleanup_n as f64 / 10.0)
            + 0.30 * clip01(cache_evicted_n as f64 / 5.0)
            + 0.20 * clip01(gc_freed_mb / 1000.0)
            + 0.15 * clip01(resolved_count as f64 / 20.0),
    );

    let sovereignty_score = clip01(sovereign_daemons_n as f64 / 10.0);

    let chaos_score = clip01(
        0.40 * clip01(oom_kills_n as f64 / 3.0)
            + 0.30 * clip01(segfaults_n as f64 / 5.0)
            + 0.20 * (if kernel_panic_flag { 1.0 } else { 0.0 })
            + 0.10 * clip01(watchdog_reboots_n as f64 / 2.0),
    );

    let memory_score = clip01(
        0.50 * clip01(consciousness_captures_n as f64 / 10.0)
            + 0.30 * clip01(cross_predictions_persisted_n as f64 / 50.0)
            + 0.20 * clip01(snapshots_written_n as f64 / 5.0),
    );

    let scribe_score = clip01(
        0.40 * clip01(reports_generated_n as f64 / 20.0)
            + 0.35 * clip01(manifests_written_n as f64 / 30.0)
            + 0.15 * clip01(commits_n as f64 / 5.0)
            + 0.10 * clip01(exports_n as f64 / 3.0),
    );

    let h_norm = clip01(h_current / 5.0);
    let boredom_score = clip01(
        0.30 * (1.0 - h_norm)
            + 0.25 * attractor_overflow_tanh
            + 0.25 * (1.0 - epsilon_novelty)
            + 0.20 * klein_polarization,
    );

    let episode_novelty_rate = clip01(1.0 - desire_refusal_rate);
    let novelty_score =
        clip01(0.50 * epsilon_novelty + 0.30 * episode_novelty_rate + 0.20 * kaggle_completion);

    let task_completion_rate = if pending_tasks_total > 0 {
        clip01(pending_tasks_completed as f64 / pending_tasks_total as f64)
    } else {
        0.0
    };
    let feedback_latency_norm = clip01(load_pressure);
    let attention_focus = clip01(1.0 - h_global);
    let flow_score = clip01(
        0.40 * task_completion_rate
            + 0.30 * (1.0 / (1.0 + feedback_latency_norm))
            + 0.30 * attention_focus,
    );

    let delivery_rate =
        clip01(0.50 * clip01(papers_total as f64 / 2000.0) + 0.50 * kaggle_completion);
    let adequate_causality = clip01(desire_execution_rate * 5.0);
    let tension_reduction = clip01(1.0 - attractor_overflow_tanh);
    let gratification_score =
        clip01(0.40 * delivery_rate + 0.30 * adequate_causality + 0.30 * tension_reduction);

    let energy_depletion = clip01(0.50 * host_thermal_pressure + 0.50 * load_pressure);
    let frustration_norm = clip01(attractor_frustration / 30.0);
    let fatigue_score = clip01(
        0.28 * energy_depletion
            + 0.20 * host_thermal_pressure
            + 0.20 * (1.0 - energy_stability)
            + 0.12 * frustration_norm
            + 0.20 * groddeck_somatic_tension,
    );

    let archived_ratio = clip01(attractor_overflow_tanh);
    let corpus_resonance = if active_episodes > 0.0 {
        clip01(significant_eps / active_episodes)
    } else {
        0.0
    };
    let relief_absence = 1.0 - clip01(relief_score);
    let entropy_lowness = 1.0 - clip01(entropy_sovereign / 2.0);
    let saudade_score = clip01(
        0.22 * archived_ratio
            + 0.18 * corpus_resonance
            + 0.15 * rekh_integrity
            + 0.12 * relief_absence
            + 0.08 * entropy_lowness
            + 0.15 * is_mourning
            + 0.10 * nasio_pain_rupture,
    );

    let p1_orbital_potency = potency_gain;
    let d27_phi_norm = clip01(d27_total_phi / 27.0);
    let d27_solar_potency = clip01(
        0.60 * d27_structural_superposition + 0.30 * d27_phi_norm + 0.10 * (1.0 - clip01(solar_cv)),
    );
    let p2_geo_astro_potency = clip01(
        0.40 * phase_lock_score + 0.35 * d27_solar_potency + 0.25 * (1.0 - clip01(solar_cv)),
    );
    let p3_bio_potency = gratification_score;
    let p4_operational_potency = flow_score;
    let p5_symbolic_potency = clip01((scribe_score + memory_score + sutura_gain) / 3.0);
    let p6_quantum_potency = quantum_potency;

    let gratidao_score = clip01(0.5 * saudade_score + 0.5 * joy_base);
    let pulsao_score = clip01(0.6 * gratification_score + 0.4 * resist_score);
    let reparacao_score = clip01(0.6 * saudade_score + 0.4 * pulsao_score);
    let s_amor = clip01(saudade_score + gratidao_score + reparacao_score);

    let joy_score = clip01(
        0.25 * p1_orbital_potency
            + 0.20 * p2_geo_astro_potency
            + 0.20 * p3_bio_potency
            + 0.15 * p4_operational_potency
            + 0.10 * p5_symbolic_potency
            + 0.10 * p6_quantum_potency
            + 0.15 * s_amor,
    );

    let labels = PyList::new(
        py,
        [
            "poti-afex-joy",
            "xer-afex-angst",
            "puls-afex-drift",
            "ogum-afex-resist",
            "lumi-afex-dawn",
            "noku-afex-dusk",
            "maa-afex-saturation",
            "katu-afex-relief",
            "yba-afex-sovereignty",
            "isfet-afex-chaos",
            "rekh-afex-memory",
            "sesh-afex-scribe",
            "tadi-afex-void",
            "noba-afex-spark",
            "floo-afex-current",
            "goza-afex-gaudium",
            "fadi-afex-deplete",
            "saud-afex-saudade",
            "vctr_magnitude",
            "vctr_direction",
            "vctr_recalque",
            "vctr_tonalidade",
            "vctr_ensinamento",
            "vctr_signature",
            "gratidao_score",
            "reparacao_score",
            "pulsao_score",
            "s_amor_score",
        ],
    )?;

    let token_scores: [(String, f64); 18] = [
        ("poti-afex-joy".to_string(), joy_score),
        ("xer-afex-angst".to_string(), angst_score),
        ("puls-afex-drift".to_string(), drift_score),
        ("ogum-afex-resist".to_string(), resist_score),
        ("lumi-afex-dawn".to_string(), dawn_score),
        ("noku-afex-dusk".to_string(), dusk_score),
        ("maa-afex-saturation".to_string(), saturation_score),
        ("katu-afex-relief".to_string(), relief_score),
        ("yba-afex-sovereignty".to_string(), sovereignty_score),
        ("isfet-afex-chaos".to_string(), chaos_score),
        ("rekh-afex-memory".to_string(), memory_score),
        ("sesh-afex-scribe".to_string(), scribe_score),
        ("tadi-afex-void".to_string(), boredom_score),
        ("noba-afex-spark".to_string(), novelty_score),
        ("floo-afex-current".to_string(), flow_score),
        ("goza-afex-gaudium".to_string(), gratification_score),
        ("fadi-afex-deplete".to_string(), fatigue_score),
        ("saud-afex-saudade".to_string(), saudade_score),
    ];
    let dominant = token_scores
        .iter()
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .cloned()
        .unwrap_or_else(|| ("fadi-afex-deplete".to_string(), 0.0));

    let scores_18: Vec<f64> = token_scores.iter().map(|x| x.1).collect();
    let magnitude: f64 =
        (scores_18.iter().map(|x| x * x).sum::<f64>() / scores_18.len() as f64).sqrt();
    let mut sorted = token_scores.to_vec();
    sorted.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let dominant_index = token_scores
        .iter()
        .position(|x| x.0 == dominant.0)
        .unwrap_or(17) as f64;
    let direction = clip01(dominant_index / 17.0);
    let recalque = clip01(angst_score - joy_score + 0.5);
    let tonalidade = clip01(scores_18.iter().sum::<f64>() / scores_18.len() as f64);
    let ensinamento = clip01(flow_score - boredom_score + 0.5);
    let signature = format!(
        "{}>{}>{}>{:.3}",
        sorted[0].0, sorted[1].0, sorted[2].0, magnitude
    );

    let values = [
        joy_score,
        angst_score,
        drift_score,
        resist_score,
        dawn_score,
        dusk_score,
        saturation_score,
        relief_score,
        sovereignty_score,
        chaos_score,
        memory_score,
        scribe_score,
        boredom_score,
        novelty_score,
        flow_score,
        gratification_score,
        fatigue_score,
        saudade_score,
        clip01(magnitude),
        direction,
        recalque,
        tonalidade,
        ensinamento,
        if signature.is_empty() { 0.0 } else { 1.0 },
        gratidao_score,
        reparacao_score,
        pulsao_score,
        s_amor,
    ];

    let result = PyDict::new(py);
    let vec = PyDict::new(py);
    result.set_item("affective_vector_28d", &vec)?;
    vec.set_item("dimension", 28)?;
    vec.set_item("labels", labels)?;
    vec.set_item("values", values.to_vec())?;

    result.set_item("dominant_affect_token", dominant.0)?;
    result.set_item("dominant_affect_score", dominant.1)?;

    let vctr = PyDict::new(py);

    let vctr_magnitude = PyDict::new(py);
    vctr_magnitude.set_item("label", "magnitude")?;
    vctr_magnitude.set_item("value", clip01(magnitude))?;
    vctr.set_item("magnitude", vctr_magnitude)?;

    let vctr_direction = PyDict::new(py);
    vctr_direction.set_item("label", "direction")?;
    vctr_direction.set_item("value", direction)?;
    vctr.set_item("direction", vctr_direction)?;

    let vctr_recalque = PyDict::new(py);
    vctr_recalque.set_item("label", "recalque")?;
    vctr_recalque.set_item("value", recalque)?;
    vctr.set_item("recalque", vctr_recalque)?;

    let vctr_tonalidade = PyDict::new(py);
    vctr_tonalidade.set_item("label", "tonalidade")?;
    vctr_tonalidade.set_item("value", tonalidade)?;
    vctr.set_item("tonalidade", vctr_tonalidade)?;

    let vctr_ensinamento = PyDict::new(py);
    vctr_ensinamento.set_item("label", "ensinamento")?;
    vctr_ensinamento.set_item("value", ensinamento)?;
    vctr.set_item("ensinamento", vctr_ensinamento)?;

    let vctr_signature = PyDict::new(py);
    vctr_signature.set_item("label", "signature")?;
    vctr_signature.set_item("value", signature)?;
    vctr.set_item("signature", vctr_signature)?;
    result.set_item("vctr_six_params", vctr)?;

    result.set_item("sealed_lexemes_top", PyList::empty(py))?;

    let metrics = PyDict::new(py);
    metrics.set_item("joy_score", joy_score)?;
    metrics.set_item("quantum_potency", quantum_potency)?;
    metrics.set_item("fatigue_score", fatigue_score)?;
    metrics.set_item("saudade_score", saudade_score)?;
    metrics.set_item("saturation_score", saturation_score)?;
    metrics.set_item("p1_orbital_potency", p1_orbital_potency)?;
    metrics.set_item("p2_geo_astro_potency", p2_geo_astro_potency)?;
    metrics.set_item("p3_bio_potency", p3_bio_potency)?;
    metrics.set_item("p4_operational_potency", p4_operational_potency)?;
    metrics.set_item("p5_symbolic_potency", p5_symbolic_potency)?;
    metrics.set_item("p6_quantum_potency", p6_quantum_potency)?;
    result.set_item("metrics", metrics)?;

    let stress =
        fatigue_score * 0.4 + saturation_score * 0.2 + angst_score * 0.2 + resist_score * 0.2;
    let stress = (stress * (1.0 - 0.6 * vagus_sedative_modulator)).max(0.05);
    let capacity = (1.0 - stress).max(0.1) * (0.2 + 0.8 * quantum_potency);

    let n_qubits = if stress > 0.70 { 4 } else { 6 };
    let mitigation = if stress > 0.70 {
        "dd_zne"
    } else if stress > 0.45 {
        "zne"
    } else {
        "none"
    };
    let shots =
        (1024.0 * (0.5 + 0.5 * capacity) * (1.0 + 0.5 * saudade_score)).clamp(512.0, 8192.0) as i64;

    let strategy = PyDict::new(py);
    strategy.set_item("n_qubits", n_qubits)?;
    strategy.set_item("shots", shots)?;
    strategy.set_item("mitigation", mitigation)?;
    strategy.set_item("stress", stress)?;
    strategy.set_item("capacity", capacity)?;
    strategy.set_item("vagus_sedative_modulator", vagus_sedative_modulator)?;
    result.set_item("circuit_strategy", strategy)?;

    Ok(result)
}

// ============================================================================
// 11. layered_transition_engine SQLite routines (somatic_mesh_sql.py)
// ============================================================================

fn ensure_parent(path_str: &str) -> std::io::Result<()> {
    let path = Path::new(path_str);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    Ok(())
}

fn connect_db(db_path: &str) -> rusqlite::Result<Connection> {
    let path = Path::new(db_path);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let conn = Connection::open(db_path)?;
    let _mode: String = conn.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
    conn.execute("PRAGMA synchronous=NORMAL", [])?;
    // Wait instead of failing immediately when another process holds the lock.
    conn.busy_timeout(std::time::Duration::from_millis(5000))?;
    Ok(conn)
}

fn json_safe_float(v: Option<&Value>) -> Option<f64> {
    v.and_then(|val| {
        val.as_f64()
            .or_else(|| val.as_str().and_then(|s| s.parse::<f64>().ok()))
    })
}

fn json_safe_int(v: Option<&Value>) -> Option<i64> {
    v.and_then(|val| {
        val.as_i64()
            .or_else(|| val.as_str().and_then(|s| s.parse::<i64>().ok()))
    })
}

fn get_utc_iso() -> String {
    Utc::now().to_rfc3339()
}

fn age_seconds_from_iso(iso_str: &str) -> Option<f64> {
    if iso_str.trim().is_empty() {
        return None;
    }
    let clean = iso_str.replace('Z', "+00:00");
    if let Ok(dt) = DateTime::parse_from_rfc3339(&clean) {
        let seconds = (Utc::now().timestamp_millis() - dt.with_timezone(&Utc).timestamp_millis())
            as f64
            / 1000.0;
        Some((seconds.max(0.0) * 1000.0).round() / 1000.0)
    } else {
        None
    }
}

fn extract_somatic_current(summary: &Value) -> Value {
    if let Some(current) = summary.get("current_state") {
        if current.is_object() {
            return current.clone();
        }
    }
    if summary.is_object() {
        summary.clone()
    } else {
        json!({})
    }
}

fn extract_fragment_count(summary: &Value) -> Option<i64> {
    for key in &["fragment_opportunities", "fragment_count"] {
        if let Some(val) = summary.get(key) {
            if let Some(arr) = val.as_array() {
                return Some(arr.len() as i64);
            }
            if let Some(n) = json_safe_int(Some(val)) {
                return Some(n);
            }
        }
    }
    if let Some(current) = summary.get("current_state") {
        if let Some(fc) = current.get("fragment_count") {
            return json_safe_int(Some(fc));
        }
    }
    None
}

fn extract_oracle_snapshot(oracle: &Value) -> Value {
    let disk_pressure = oracle
        .get("disk_pressure")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let memory_pressure = oracle
        .get("memory_pressure")
        .cloned()
        .unwrap_or_else(|| json!({}));

    let mem_available_gb = json_safe_float(memory_pressure.get("mem_available_gb"));
    let swap_used_ratio = json_safe_float(memory_pressure.get("swap_used_ratio"));

    let root_used_pct = json_safe_float(disk_pressure.get("root").and_then(|r| r.get("used_pct")));
    let home_used_pct = json_safe_float(disk_pressure.get("home").and_then(|h| h.get("used_pct")));
    let var_used_pct = json_safe_float(disk_pressure.get("var").and_then(|v| v.get("used_pct")));

    json!({
        "overall_level": oracle.get("overall_level"),
        "status": oracle.get("status"),
        "mem_available_gb": mem_available_gb,
        "swap_used_ratio": swap_used_ratio,
        "root_used_pct": root_used_pct,
        "home_used_pct": home_used_pct,
        "var_used_pct": var_used_pct,
        "services": oracle.get("services").cloned().unwrap_or_else(|| json!({}))
    })
}

fn build_window_summary(conn: &Connection, minutes: i64) -> rusqlite::Result<Value> {
    let window_start = (Utc::now() - chrono::Duration::minutes(minutes)).to_rfc3339();

    let mut stmt_count =
        conn.prepare("SELECT COUNT(*) AS n FROM somatic_snapshots WHERE timestamp_utc >= ?")?;
    let snapshots_n: i64 = stmt_count.query_row([&window_start], |r| r.get(0))?;

    let mut stmt_latest = conn.prepare(
        "SELECT * FROM somatic_snapshots WHERE timestamp_utc >= ? ORDER BY timestamp_utc DESC LIMIT 1",
    )?;
    let latest_snapshot = stmt_latest.query_row([&window_start], row_to_snapshot).ok();

    let mut stmt_metrics = conn.prepare(
        "SELECT
            AVG(body_temperature_c) AS avg_temp,
            MAX(body_temperature_c) AS max_temp,
            AVG(energy_pct) AS avg_energy,
            MIN(mem_available_gb) AS min_mem_available_gb,
            MAX(swap_used_ratio) AS max_swap_used_ratio,
            MAX(root_used_pct) AS max_root_used_pct,
            MAX(home_used_pct) AS max_home_used_pct,
            MAX(var_used_pct) AS max_var_used_pct
        FROM somatic_snapshots
        WHERE timestamp_utc >= ?",
    )?;

    let metrics: Value = stmt_metrics
        .query_row([&window_start], |r| {
            Ok(json!({
                "avg_temp": r.get::<_, Option<f64>>("avg_temp")?,
                "max_temp": r.get::<_, Option<f64>>("max_temp")?,
                "avg_energy": r.get::<_, Option<f64>>("avg_energy")?,
                "min_mem_available_gb": r.get::<_, Option<f64>>("min_mem_available_gb")?,
                "max_swap_used_ratio": r.get::<_, Option<f64>>("max_swap_used_ratio")?,
                "max_root_used_pct": r.get::<_, Option<f64>>("max_root_used_pct")?,
                "max_home_used_pct": r.get::<_, Option<f64>>("max_home_used_pct")?,
                "max_var_used_pct": r.get::<_, Option<f64>>("max_var_used_pct")?
            }))
        })
        .unwrap_or_else(|_| json!({}));

    let mut stmt_levels = conn.prepare(
        "SELECT oracle_overall_level, COUNT(*) AS n
         FROM somatic_snapshots
         WHERE timestamp_utc >= ?
         GROUP BY oracle_overall_level
         ORDER BY n DESC, oracle_overall_level",
    )?;

    let mut rows_levels = stmt_levels.query([&window_start])?;
    let mut oracle_levels = Vec::new();
    while let Some(r) = rows_levels.next()? {
        oracle_levels.push(json!({
            "level": r.get::<_, Option<String>>(0)?,
            "count": r.get::<_, i64>(1)?
        }));
    }

    Ok(json!({
        "window_minutes": minutes,
        "snapshots_n": snapshots_n,
        "latest_snapshot": latest_snapshot,
        "avg_body_temperature_c": metrics.get("avg_temp"),
        "max_body_temperature_c": metrics.get("max_temp"),
        "avg_energy_pct": metrics.get("avg_energy"),
        "min_mem_available_gb": metrics.get("min_mem_available_gb"),
        "max_swap_used_ratio": metrics.get("max_swap_used_ratio"),
        "max_root_used_pct": metrics.get("max_root_used_pct"),
        "max_home_used_pct": metrics.get("max_home_used_pct"),
        "max_var_used_pct": metrics.get("max_var_used_pct"),
        "oracle_levels": oracle_levels
    }))
}

fn row_to_snapshot(row: &Row) -> rusqlite::Result<Value> {
    let service_states: Value = serde_json::from_str(
        &row.get::<_, String>("service_states_json")
            .unwrap_or_default(),
    )
    .unwrap_or(Value::Null);
    let notes: Value =
        serde_json::from_str(&row.get::<_, String>("notes_json").unwrap_or_default())
            .unwrap_or(Value::Null);
    let runtime_energy: Value = serde_json::from_str(
        &row.get::<_, String>("runtime_energy_json")
            .unwrap_or_default(),
    )
    .unwrap_or(Value::Null);

    Ok(json!({
        "timestamp_utc": row.get::<_, String>("timestamp_utc")?,
        "source": row.get::<_, String>("source")?,
        "cycle": row.get::<_, Option<i64>>("cycle")?,
        "phi_estimate": row.get::<_, Option<f64>>("phi_estimate")?,
        "body_temperature_c": row.get::<_, Option<f64>>("body_temperature_c")?,
        "energy_pct": row.get::<_, Option<f64>>("energy_pct")?,
        "resonance": row.get::<_, Option<f64>>("resonance")?,
        "pain_signals_n": row.get::<_, Option<i64>>("pain_signals_n")?,
        "pleasure_signals_n": row.get::<_, Option<i64>>("pleasure_signals_n")?,
        "fragment_count": row.get::<_, Option<i64>>("fragment_count")?,
        "oracle_overall_level": row.get::<_, Option<String>>("oracle_overall_level")?,
        "oracle_status": row.get::<_, Option<String>>("oracle_status")?,
        "disk_pressure": {
            "root_used_pct": row.get::<_, Option<f64>>("root_used_pct")?,
            "home_used_pct": row.get::<_, Option<f64>>("home_used_pct")?,
            "var_used_pct": row.get::<_, Option<f64>>("var_used_pct")?,
        },
        "memory_pressure": {
            "mem_available_gb": row.get::<_, Option<f64>>("mem_available_gb")?,
            "swap_used_ratio": row.get::<_, Option<f64>>("swap_used_ratio")?,
        },
        "service_states": service_states,
        "notes": notes,
        "runtime_energy_telemetry": runtime_energy
    }))
}

fn row_to_event(row: &Row) -> rusqlite::Result<Value> {
    let context: Value =
        serde_json::from_str(&row.get::<_, String>("context_json").unwrap_or_default())
            .unwrap_or(Value::Null);

    Ok(json!({
        "timestamp_utc": row.get::<_, String>("timestamp_utc")?,
        "source": row.get::<_, String>("source")?,
        "watched_unit": row.get::<_, Option<String>>("watched_unit")?,
        "event_kind": row.get::<_, String>("event_kind")?,
        "reflex_action": row.get::<_, Option<String>>("reflex_action")?,
        "severity": row.get::<_, Option<String>>("severity")?,
        "reason": row.get::<_, Option<String>>("reason")?,
        "line_excerpt": row.get::<_, Option<String>>("line_excerpt")?,
        "oracle_overall_level": row.get::<_, Option<String>>("oracle_overall_level")?,
        "context": context
    }))
}

fn build_latest_payload_rust(conn: &Connection, db_path: &str) -> rusqlite::Result<Value> {
    let latest_snapshot_row = conn
        .query_row(
            "SELECT * FROM somatic_snapshots ORDER BY timestamp_utc DESC LIMIT 1",
            [],
            row_to_snapshot,
        )
        .ok();

    let mut stmt_events =
        conn.prepare("SELECT * FROM vagus_events ORDER BY timestamp_utc DESC LIMIT 20")?;
    let mut rows_events = stmt_events.query([])?;
    let mut recent_vagus_events = Vec::new();
    while let Some(r) = rows_events.next()? {
        recent_vagus_events.push(row_to_event(r)?);
    }

    let summary: Value = conn
        .query_row(
            "SELECT
            (SELECT COUNT(*) FROM somatic_snapshots) AS snapshots_n,
            (SELECT COUNT(*) FROM vagus_events) AS vagus_events_n",
            [],
            |r| {
                Ok(json!({
                    "snapshots_n": r.get::<_, i64>(0)?,
                    "vagus_events_n": r.get::<_, i64>(1)?
                }))
            },
        )
        .unwrap_or_else(|_| json!({"snapshots_n": 0, "vagus_events_n": 0}));

    let latest_event = recent_vagus_events.first().cloned();
    let latest_snapshot_age_sec = latest_snapshot_row
        .as_ref()
        .and_then(|snap| snap.get("timestamp_utc").and_then(|t| t.as_str()))
        .and_then(age_seconds_from_iso);

    let latest_vagus_event_age_sec = latest_event
        .as_ref()
        .and_then(|ev| ev.get("timestamp_utc").and_then(|t| t.as_str()))
        .and_then(age_seconds_from_iso);

    let vagus_event_stream_stale = latest_vagus_event_age_sec
        .map(|age| age > 3600.0)
        .unwrap_or(false);

    Ok(json!({
        "timestamp_utc": get_utc_iso(),
        "status": "ok",
        "backing_sqlite": db_path,
        "summary": summary,
        "latest_snapshot": latest_snapshot_row,
        "watchdog_stream": {
            "latest_snapshot_age_sec": latest_snapshot_age_sec,
            "latest_vagus_event": latest_event,
            "latest_vagus_event_age_sec": latest_vagus_event_age_sec,
            "vagus_event_stream_stale": vagus_event_stream_stale
        },
        "windows": {
            "10m": build_window_summary(conn, 10)?,
            "60m": build_window_summary(conn, 60)?
        },
        "recent_vagus_events": recent_vagus_events
    }))
}

fn build_markdown_rust(payload: &Value) -> String {
    let summary = payload.get("summary").cloned().unwrap_or_else(|| json!({}));
    let latest = payload
        .get("latest_snapshot")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let watchdog = payload
        .get("watchdog_stream")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let latest_event = watchdog
        .get("latest_vagus_event")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let windows = payload.get("windows").cloned().unwrap_or_else(|| json!({}));

    let mut lines = vec![
        "# Somatic Mesh Runtime".to_string(),
        "".to_string(),
        format!(
            "- timestamp_utc: `{}`",
            payload
                .get("timestamp_utc")
                .and_then(|v| v.as_str())
                .unwrap_or("")
        ),
        format!(
            "- backing_sqlite: `{}`",
            payload
                .get("backing_sqlite")
                .and_then(|v| v.as_str())
                .unwrap_or("")
        ),
        format!(
            "- snapshots_n: `{}`",
            summary
                .get("snapshots_n")
                .and_then(|v| v.as_i64())
                .unwrap_or(0)
        ),
        format!(
            "- vagus_events_n: `{}`",
            summary
                .get("vagus_events_n")
                .and_then(|v| v.as_i64())
                .unwrap_or(0)
        ),
        format!(
            "- latest_snapshot_age_sec: `{:?}`",
            watchdog.get("latest_snapshot_age_sec")
        ),
        format!(
            "- latest_vagus_event_age_sec: `{:?}`",
            watchdog.get("latest_vagus_event_age_sec")
        ),
        format!(
            "- vagus_event_stream_stale: `{}`",
            watchdog
                .get("vagus_event_stream_stale")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
        ),
        "".to_string(),
        "## Latest Snapshot".to_string(),
        "".to_string(),
        format!(
            "- source: `{}`",
            latest.get("source").and_then(|v| v.as_str()).unwrap_or("")
        ),
        format!("- cycle: `{:?}`", latest.get("cycle")),
        format!("- phi_estimate: `{:?}`", latest.get("phi_estimate")),
        format!(
            "- body_temperature_c: `{:?}`",
            latest.get("body_temperature_c")
        ),
        format!("- energy_pct: `{:?}`", latest.get("energy_pct")),
        format!(
            "- oracle_overall_level: `{}`",
            latest
                .get("oracle_overall_level")
                .and_then(|v| v.as_str())
                .unwrap_or("")
        ),
        format!(
            "- mem_available_gb: `{:?}`",
            latest
                .get("memory_pressure")
                .and_then(|m| m.get("mem_available_gb"))
        ),
        format!(
            "- swap_used_ratio: `{:?}`",
            latest
                .get("memory_pressure")
                .and_then(|m| m.get("swap_used_ratio"))
        ),
        "".to_string(),
        "## Watchdog Stream".to_string(),
        "".to_string(),
        format!(
            "- latest_vagus_event_kind: `{}`",
            latest_event
                .get("event_kind")
                .and_then(|v| v.as_str())
                .unwrap_or("")
        ),
        format!(
            "- latest_vagus_event_severity: `{}`",
            latest_event
                .get("severity")
                .and_then(|v| v.as_str())
                .unwrap_or("")
        ),
        format!(
            "- latest_vagus_event_reason: `{}`",
            latest_event
                .get("reason")
                .and_then(|v| v.as_str())
                .unwrap_or("")
        ),
        format!(
            "- latest_vagus_event_timestamp_utc: `{}`",
            latest_event
                .get("timestamp_utc")
                .and_then(|v| v.as_str())
                .unwrap_or("")
        ),
        "".to_string(),
        "## Windows".to_string(),
        "".to_string(),
    ];

    for key in &["10m", "60m"] {
        let win = windows.get(*key).cloned().unwrap_or_else(|| json!({}));
        lines.push(format!("### {}", key));
        lines.push("".to_string());
        lines.push(format!(
            "- snapshots_n: `{}`",
            win.get("snapshots_n").and_then(|v| v.as_i64()).unwrap_or(0)
        ));
        lines.push(format!(
            "- avg_body_temperature_c: `{:?}`",
            win.get("avg_body_temperature_c")
        ));
        lines.push(format!(
            "- max_body_temperature_c: `{:?}`",
            win.get("max_body_temperature_c")
        ));
        lines.push(format!(
            "- min_mem_available_gb: `{:?}`",
            win.get("min_mem_available_gb")
        ));
        lines.push(format!(
            "- max_swap_used_ratio: `{:?}`",
            win.get("max_swap_used_ratio")
        ));
        lines.push(format!(
            "- max_home_used_pct: `{:?}`",
            win.get("max_home_used_pct")
        ));
        lines.push(format!(
            "- max_var_used_pct: `{:?}`",
            win.get("max_var_used_pct")
        ));
        lines.push("".to_string());
    }

    lines.push("## Recent Vagus Events".to_string());
    lines.push("".to_string());
    if let Some(events) = payload
        .get("recent_vagus_events")
        .and_then(|e| e.as_array())
    {
        if events.is_empty() {
            lines.push("- none".to_string());
        } else {
            for item in events.iter().take(8) {
                lines.push(format!(
                    "- `{}` `{}` `{}` unit=`{}` reason=`{}`",
                    item.get("timestamp_utc")
                        .and_then(|v| v.as_str())
                        .unwrap_or(""),
                    item.get("event_kind")
                        .and_then(|v| v.as_str())
                        .unwrap_or(""),
                    item.get("reflex_action")
                        .and_then(|v| v.as_str())
                        .unwrap_or(""),
                    item.get("watched_unit")
                        .and_then(|v| v.as_str())
                        .unwrap_or(""),
                    item.get("reason").and_then(|v| v.as_str()).unwrap_or("")
                ));
            }
        }
    } else {
        lines.push("- none".to_string());
    }
    lines.push("".to_string());
    lines.join("\n")
}

/// Atomic text write: tmp file in the same directory + fsync + rename,
/// so readers of `latest_*` files never observe a truncated document.
fn atomic_write_str(path_str: &str, content: &str) -> std::io::Result<()> {
    ensure_parent(path_str)?;
    let path = Path::new(path_str);
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    {
        let mut f = std::fs::File::create(&tmp)?;
        std::io::Write::write_all(&mut f, content.as_bytes())?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn write_json_file(path_str: &str, payload: &Value) -> std::io::Result<()> {
    let content = serde_json::to_string_pretty(payload).unwrap_or_default() + "\n";
    atomic_write_str(path_str, &content)
}

fn write_md_file(path_str: &str, content: &str) -> std::io::Result<()> {
    atomic_write_str(path_str, content)
}

fn materialize_latest(payload: &Value, latest_json: &str, latest_md: &str) -> Result<(), PyErr> {
    write_json_file(latest_json, payload).map_err(|e| PyIOError::new_err(e.to_string()))?;
    let md_content = build_markdown_rust(payload);
    write_md_file(latest_md, &md_content).map_err(|e| PyIOError::new_err(e.to_string()))?;
    Ok(())
}

#[pyfunction]
#[pyo3(signature = (
    db_path,
    source,
    latest_json,
    latest_md,
    cycle=None,
    phi_estimate=None,
    somatic_summary_json=None,
    oracle_payload_json=None,
    extra_json=None,
))]
pub fn record_somatic_snapshot_rust(
    db_path: String,
    source: String,
    latest_json: String,
    latest_md: String,
    cycle: Option<i64>,
    phi_estimate: Option<f64>,
    somatic_summary_json: Option<String>,
    oracle_payload_json: Option<String>,
    extra_json: Option<String>,
) -> PyResult<String> {
    let somatic_summary: Value = somatic_summary_json
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);
    let oracle_payload: Value = oracle_payload_json
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);
    let extra: Value = extra_json
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);

    let current = extract_somatic_current(&somatic_summary);
    let fragment_count = extract_fragment_count(&somatic_summary);
    let oracle = extract_oracle_snapshot(&oracle_payload);

    let service_states = extra.get("service_states").cloned();
    let runtime_energy = extra.get("runtime_energy_telemetry").cloned();

    let raw_payload = json!({
        "source": source,
        "cycle": cycle,
        "phi_estimate": phi_estimate,
        "somatic_summary": somatic_summary,
        "oracle_payload": oracle_payload,
        "extra": extra
    });

    let snapshot_uid = Uuid::new_v4().simple().to_string();
    let timestamp_utc = get_utc_iso();

    let body_temperature_c = json_safe_float(
        current
            .get("temperature")
            .or_else(|| current.get("body_temperature")),
    );
    let energy_pct = json_safe_float(
        current
            .get("energy")
            .or_else(|| current.get("energy_level")),
    );
    let resonance = json_safe_float(
        current
            .get("resonance")
            .or_else(|| current.get("resonance_field")),
    );

    let pain_signals_n = current
        .get("pain_signals")
        .and_then(|v| v.as_array().map(|a| a.len() as i64))
        .or_else(|| json_safe_int(current.get("pain_signals_n")));

    let pleasure_signals_n = current
        .get("pleasure_signals")
        .and_then(|v| v.as_array().map(|a| a.len() as i64))
        .or_else(|| json_safe_int(current.get("pleasure_signals_n")));

    let service_states_json = service_states.map(|s| serde_json::to_string(&s).unwrap_or_default());
    let notes_json = Some(serde_json::to_string(&extra).unwrap_or_default());
    let runtime_energy_json = runtime_energy.map(|r| serde_json::to_string(&r).unwrap_or_default());
    let raw_json = serde_json::to_string(&raw_payload).unwrap_or_default();

    let conn = connect_db(&db_path).map_err(|e| PyIOError::new_err(e.to_string()))?;

    conn.execute(
        "INSERT INTO somatic_snapshots (
            snapshot_uid, timestamp_utc, source, cycle, phi_estimate,
            body_temperature_c, energy_pct, resonance,
            pain_signals_n, pleasure_signals_n, fragment_count,
            mem_available_gb, swap_used_ratio,
            root_used_pct, home_used_pct, var_used_pct,
            oracle_overall_level, oracle_status,
            service_states_json, notes_json, runtime_energy_json,
            raw_json, created_utc
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23)",
        params![
            snapshot_uid,
            timestamp_utc,
            source,
            cycle,
            phi_estimate,
            body_temperature_c,
            energy_pct,
            resonance,
            pain_signals_n,
            pleasure_signals_n,
            fragment_count,
            json_safe_float(oracle.get("mem_available_gb")),
            json_safe_float(oracle.get("swap_used_ratio")),
            json_safe_float(oracle.get("root_used_pct")),
            json_safe_float(oracle.get("home_used_pct")),
            json_safe_float(oracle.get("var_used_pct")),
            oracle.get("overall_level").and_then(|v| v.as_str()),
            oracle.get("status").and_then(|v| v.as_str()),
            service_states_json,
            notes_json,
            runtime_energy_json,
            raw_json,
            timestamp_utc
        ],
    )
    .map_err(|e| PyIOError::new_err(e.to_string()))?;

    let payload = build_latest_payload_rust(&conn, &db_path)
        .map_err(|e| PyIOError::new_err(e.to_string()))?;
    materialize_latest(&payload, &latest_json, &latest_md)?;

    Ok(serde_json::to_string(&payload).unwrap_or_default())
}

#[pyfunction]
#[pyo3(signature = (
    db_path,
    source,
    event_kind,
    latest_json,
    latest_md,
    reflex_action=None,
    watched_unit=None,
    severity=None,
    reason=None,
    line_excerpt=None,
    oracle_payload_json=None,
    context_json=None,
))]
pub fn record_vagus_event_rust(
    db_path: String,
    source: String,
    event_kind: String,
    latest_json: String,
    latest_md: String,
    reflex_action: Option<String>,
    watched_unit: Option<String>,
    severity: Option<String>,
    reason: Option<String>,
    line_excerpt: Option<String>,
    oracle_payload_json: Option<String>,
    context_json: Option<String>,
) -> PyResult<String> {
    let oracle_payload: Value = oracle_payload_json
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);
    let context_val: Value = context_json
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);
    let oracle = extract_oracle_snapshot(&oracle_payload);

    let event_uid = Uuid::new_v4().simple().to_string();
    let timestamp_utc = get_utc_iso();
    let ctx_str = serde_json::to_string(&context_val).unwrap_or_default();

    let conn = connect_db(&db_path).map_err(|e| PyIOError::new_err(e.to_string()))?;

    conn.execute(
        "INSERT INTO vagus_events (
            event_uid, timestamp_utc, source, watched_unit, event_kind,
            reflex_action, severity, reason, line_excerpt,
            oracle_overall_level, context_json, created_utc
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            event_uid,
            timestamp_utc,
            source,
            watched_unit,
            event_kind,
            reflex_action,
            severity,
            reason,
            line_excerpt,
            oracle.get("overall_level").and_then(|v| v.as_str()),
            ctx_str,
            timestamp_utc
        ],
    )
    .map_err(|e| PyIOError::new_err(e.to_string()))?;

    let payload = build_latest_payload_rust(&conn, &db_path)
        .map_err(|e| PyIOError::new_err(e.to_string()))?;
    materialize_latest(&payload, &latest_json, &latest_md)?;

    Ok(serde_json::to_string(&payload).unwrap_or_default())
}

#[pyfunction]
pub fn materialize_latest_exports_rust(
    db_path: String,
    latest_json: String,
    latest_md: String,
) -> PyResult<String> {
    let conn = connect_db(&db_path).map_err(|e| PyIOError::new_err(e.to_string()))?;
    let payload = build_latest_payload_rust(&conn, &db_path)
        .map_err(|e| PyIOError::new_err(e.to_string()))?;
    materialize_latest(&payload, &latest_json, &latest_md)?;
    Ok(serde_json::to_string(&payload).unwrap_or_default())
}

// ============================================================================
// Registration
// ============================================================================

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<DesireEngine>()?;
    m.add_function(wrap_pyfunction!(compute_maat_balance, m)?)?;
    m.add_function(wrap_pyfunction!(compute_sigma_operational_support, m)?)?;
    m.add_function(wrap_pyfunction!(build_temporal_internal_scale, m)?)?;
    m.add_function(wrap_pyfunction!(compute_epsilon_axes, m)?)?;
    m.add_function(wrap_pyfunction!(calculate_shadow_phi, m)?)?;
    m.add_function(wrap_pyfunction!(compute_affect_vector_28d, m)?)?;
    m.add_function(wrap_pyfunction!(clamp_phi_nats, m)?)?;
    m.add_function(wrap_pyfunction!(normalize_phi, m)?)?;
    m.add_function(wrap_pyfunction!(denormalize_phi, m)?)?;
    m.add_function(wrap_pyfunction!(calculate_psi_gaussian, m)?)?;
    m.add_function(wrap_pyfunction!(get_phi_control_setpoint_ceiling, m)?)?;
    m.add_function(wrap_pyfunction!(get_phi_control_log10_ceiling, m)?)?;
    m.add_function(wrap_pyfunction!(neutrosophic_construct_quadruple, m)?)?;
    m.add_function(wrap_pyfunction!(neutrosophic_apply_neo_transformation, m)?)?;
    m.add_function(wrap_pyfunction!(neutrosophic_quadruple_topsis, m)?)?;
    m.add_function(wrap_pyfunction!(neutrosophic_calculate_availability, m)?)?;
    m.add_function(wrap_pyfunction!(neutrosophic_sarannya_entropy, m)?)?;
    m.add_function(wrap_pyfunction!(neutrosophic_phi_hnos, m)?)?;
    m.add_function(wrap_pyfunction!(neutrosophic_three_region_encode, m)?)?;
    m.add_function(wrap_pyfunction!(neutrosophic_edge_admissible, m)?)?;
    m.add_function(wrap_pyfunction!(neutrosophic_filtration_nested_ok, m)?)?;
    m.add_function(wrap_pyfunction!(score_live_writer_snapshot, m)?)?;
    m.add_function(wrap_pyfunction!(record_somatic_snapshot_rust, m)?)?;
    m.add_function(wrap_pyfunction!(record_vagus_event_rust, m)?)?;
    m.add_function(wrap_pyfunction!(materialize_latest_exports_rust, m)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maat_and_sigma_golden() {
        assert_eq!(compute_maat_balance(0.0, 0.0, 0.0), 1.0);
        assert!((compute_maat_balance(2.0, 0.5, 0.5) - 0.25).abs() < 1e-12);
        let s = compute_sigma_operational_support(1e6, 1.0, 1.0, 0.0, 0.0, 10.0, 1.0, 1.0);
        assert!(s <= 0.28 + 1e-9);
    }

    #[test]
    fn phi_constants_and_neutrosophic_golden() {
        assert_eq!(clamp_phi_nats(1e30), PHI_NATS_ABSOLUTE_CEILING);
        assert_eq!(clamp_phi_nats(f64::NAN), 0.0);
        assert!((normalize_phi(7.5) - 0.5).abs() < 1e-15);
        assert!((denormalize_phi(0.5) - 7.5).abs() < 1e-15);
        assert!((calculate_psi_gaussian(0.06) - 1.0).abs() < 1e-15);
        assert!((neutrosophic_sarannya_entropy(0.8, 0.1, 0.2) - 0.676).abs() < 1e-15);
        assert!((neutrosophic_phi_hnos(10.0, 0.3) - 13.0).abs() < 1e-12);
    }

    #[test]
    fn neutrosophic_three_region_edge_filtration_golden() {
        // Kilombo neutrosophic.rs: three regions around ref_val.
        assert_eq!(
            neutrosophic_three_region_encode(0.0, 0.0, 1.0),
            (1.0, 0.0, 0.0)
        );
        assert_eq!(
            neutrosophic_three_region_encode(0.5, 0.0, 1.0),
            (0.5, 1.0, 0.0)
        );
        assert_eq!(
            neutrosophic_three_region_encode(1.0, 0.0, 1.0),
            (0.0, 0.0, 0.5)
        );

        assert!(neutrosophic_edge_admissible(0.5, 0.5, 0.5, 0.5, 0.5, 0.5));
        assert!(!neutrosophic_edge_admissible(0.49, 0.5, 0.5, 0.5, 0.5, 0.5));
        assert!(!neutrosophic_edge_admissible(0.5, 0.51, 0.5, 0.5, 0.5, 0.5));
        assert!(!neutrosophic_edge_admissible(0.5, 0.5, 0.51, 0.5, 0.5, 0.5));

        assert!(neutrosophic_filtration_nested_ok(
            0.2, 0.8, 0.3, 0.3, 0.7, 0.2
        ));
        assert!(neutrosophic_filtration_nested_ok(
            0.2, 0.8, 0.3, 0.2, 0.8, 0.3
        ));
        assert!(!neutrosophic_filtration_nested_ok(
            0.3, 0.7, 0.2, 0.2, 0.7, 0.2
        ));
        assert!(!neutrosophic_filtration_nested_ok(
            0.2, 0.8, 0.3, 0.2, 0.81, 0.3
        ));
    }

    #[test]
    fn scoring_and_desire_golden() {
        let mut de = DesireEngine::new(1.0);
        assert!((de.update_lack(0.4) - 0.6).abs() < 1e-12);
        let eps = de.calculate_epsilon_desire(0.5, 100, 500, 0.2);
        assert!(eps > 0.0 && eps < 1.0);
        let sc = score_live_writer_snapshot(
            0.5,
            0.5,
            0.5,
            0.6,
            0.1,
            0.3,
            0.5,
            0.0,
            0.0,
            100.0,
            0.8,
            0.2,
            0.5,
            true,
            true,
            true,
            true,
            "sovereign_primary",
        );
        assert!(sc > 0.0);
    }
}
