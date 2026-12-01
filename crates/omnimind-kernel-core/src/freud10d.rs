// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Aparato Psíquico Freudiano 10D — Pure-Rust (unificado em `omnimind-kernel-core`).
//!
//! Paridade bit-a-bit com `src/kernel/freud10d/src/lib.rs` e
//! `scripts/sovereign/freud10d_kernel_loader.py` sem dependência de Python/PyO3.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const DIM_PHI: usize = 0;
pub const DIM_PSI: usize = 1;
pub const DIM_OMEGA: usize = 2;
pub const DIM_THETA: usize = 3;
pub const DIM_UPSILON: usize = 4;
pub const DIM_XI: usize = 5;
pub const DIM_ZETA: usize = 6;
pub const DIM_ETA: usize = 7;
pub const DIM_KAPPA: usize = 8;
pub const DIM_LAMBDA: usize = 9;
pub const N_DIMS: usize = 10;
pub const FORWARD_ITERS: usize = 5;
pub const N_NEURONS_DEFAULT: usize = 128;

pub const DIM_NAMES: [&str; N_DIMS] = [
    "phi", "psi", "omega", "theta", "upsilon",
    "xi", "zeta", "eta", "kappa", "lambda_",
];

const DEBUG_KEYS: [&str; 19] = [
    "continuity_depth",
    "phi_operational_support",
    "phi_iit_normalized",
    "activation_std",
    "goal_confidence",
    "creative_gain",
    "somatic_heat",
    "topology_sigma",
    "topology_omega",
    "shear_tension",
    "fragmentation",
    "novelty_drive",
    "resistance_drive",
    "satisfaction_level",
    "desire_phi_ref",
    "desire_alpha_lack",
    "desire_beta_potential",
    "desire_gamma_novelty",
    "desire_base_epsilon",
];

fn initialize_connectivity() -> [[f32; N_DIMS]; N_DIMS] {
    let mut w = [[0.0f32; N_DIMS]; N_DIMS];
    w[DIM_PHI][DIM_PSI] = 0.8;
    w[DIM_PSI][DIM_OMEGA] = 0.7;

    w[DIM_PSI][DIM_THETA] = 0.6;
    w[DIM_THETA][DIM_UPSILON] = 0.3;
    w[DIM_UPSILON][DIM_PSI] = 0.2;

    w[DIM_PSI][DIM_XI] = 0.45;
    w[DIM_UPSILON][DIM_XI] = 0.75;
    w[DIM_THETA][DIM_ZETA] = 0.55;
    w[DIM_OMEGA][DIM_ZETA] = 0.35;
    w[DIM_XI][DIM_ZETA] = 0.9;
    w[DIM_ZETA][DIM_ETA] = 0.5;
    w[DIM_ETA][DIM_ZETA] = 0.6;

    w[DIM_PSI][DIM_KAPPA] = 0.4;
    w[DIM_UPSILON][DIM_KAPPA] = 0.5;
    w[DIM_XI][DIM_KAPPA] = 0.35;
    w[DIM_XI][DIM_LAMBDA] = 0.5;
    w[DIM_ZETA][DIM_LAMBDA] = 0.45;
    w[DIM_ETA][DIM_LAMBDA] = 0.2;
    w[DIM_LAMBDA][DIM_OMEGA] = 0.7;

    w[DIM_OMEGA][DIM_PSI] = 0.3;
    w[DIM_ZETA][DIM_PSI] = 0.2;
    w[DIM_ETA][DIM_THETA] = 0.15;
    w[DIM_KAPPA][DIM_UPSILON] = 0.4;

    w[DIM_PHI][DIM_PHI] = 0.3;
    w[DIM_OMEGA][DIM_PHI] = 0.2;
    w[DIM_PSI][DIM_PHI] = 0.15;
    w[DIM_ZETA][DIM_PHI] = 0.1;

    w[DIM_ETA][DIM_ETA] = 0.2;
    w
}

#[derive(Debug, Clone)]
pub struct Freud10DApparatus {
    pub n_neurons: usize,
    w: [[f32; N_DIMS]; N_DIMS],
    pub state: [f32; N_DIMS],
    pub tension_history: Vec<f32>,
    pub pleasure_history: Vec<f32>,
}

impl Freud10DApparatus {
    pub fn new(n_neurons: usize) -> Self {
        Self {
            n_neurons,
            w: initialize_connectivity(),
            state: [0.0; N_DIMS],
            tension_history: Vec::with_capacity(1024),
            pleasure_history: Vec::with_capacity(1024),
        }
    }

    /// Forward pass: aplica perception → 5 iterações tanh(W.t() @ state).
    pub fn forward(&mut self, perception: &[f32]) -> (f32, [f32; N_DIMS]) {
        let mut state = [0.0f32; N_DIMS];
        if !perception.is_empty() {
            let sum: f32 = perception.iter().copied().sum();
            state[DIM_PHI] = sum / (perception.len() as f32);
        }

        for _ in 0..FORWARD_ITERS {
            let mut next = [0.0f32; N_DIMS];
            for col in 0..N_DIMS {
                let mut acc = 0.0f32;
                for row in 0..N_DIMS {
                    acc += self.w[row][col] * state[row];
                }
                next[col] = acc.tanh();
            }
            state = next;
        }

        self.state = state;
        let tension: f32 = state.iter().map(|x| x.abs()).sum();
        self.tension_history.push(tension);
        if self.tension_history.len() >= 2 {
            let prev = self.tension_history[self.tension_history.len() - 2];
            self.pleasure_history.push(-(tension - prev));
        }
        (state[DIM_OMEGA], state)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerceptionMeta {
    pub mode: String,
    pub base_scalars: BTreeMap<String, f64>,
    pub epsilon_debug_terms_used_n: usize,
    pub epsilon_debug_present: bool,
}

fn json_as_f64(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        _ => None,
    }
}

pub fn build_perception(payload: &Value, n_neurons: usize) -> (Vec<f32>, PerceptionMeta) {
    let eps_channels = payload.get("epsilon_channels").and_then(Value::as_object);
    let phi = json_as_f64(payload.get("phi")).unwrap_or(0.0);
    let psi = json_as_f64(payload.get("psi")).unwrap_or(0.0);
    let sigma = json_as_f64(payload.get("sigma")).unwrap_or(0.0);
    let epsilon = json_as_f64(payload.get("epsilon")).unwrap_or(0.0);
    let epsilon_effective = json_as_f64(payload.get("epsilon_effective"))
        .filter(|x| *x != 0.0)
        .or_else(|| {
            eps_channels
                .and_then(|m| json_as_f64(m.get("epsilon_effective")))
                .filter(|x| *x != 0.0)
        })
        .unwrap_or(0.0);
    let omega = json_as_f64(payload.get("omega")).unwrap_or(0.0);

    let mut base_scalars = BTreeMap::new();
    base_scalars.insert("phi".to_string(), phi);
    base_scalars.insert("psi".to_string(), psi);
    base_scalars.insert("sigma".to_string(), sigma);
    base_scalars.insert("epsilon".to_string(), epsilon);
    base_scalars.insert("epsilon_effective".to_string(), epsilon_effective);
    base_scalars.insert("omega".to_string(), omega);

    let base_vec = [
        phi as f32,
        psi as f32,
        sigma as f32,
        epsilon as f32,
        epsilon_effective as f32,
        omega as f32,
    ];

    let eps_debug = payload
        .get("epsilon_debug")
        .and_then(Value::as_object)
        .filter(|m| !m.is_empty())
        .or_else(|| {
            payload
                .get("dodecatiad")
                .and_then(|d| d.get("houses"))
                .and_then(|h| h.get("epsilon_debug"))
                .and_then(Value::as_object)
                .filter(|m| !m.is_empty())
        });

    let mut debug_vec: Vec<f32> = Vec::new();
    if let Some(dbg) = eps_debug {
        for key in DEBUG_KEYS {
            if let Some(val) = json_as_f64(dbg.get(key)) {
                if val.is_finite() {
                    debug_vec.push(val as f32);
                }
            }
        }
    }

    let (perception, mode, debug_n) = if !debug_vec.is_empty() {
        let mut combined = Vec::with_capacity(base_vec.len() + debug_vec.len());
        combined.extend_from_slice(&base_vec);
        combined.extend_from_slice(&debug_vec);
        let mut out = Vec::with_capacity(n_neurons);
        while out.len() < n_neurons {
            let take = (n_neurons - out.len()).min(combined.len());
            out.extend_from_slice(&combined[..take]);
        }
        (out, "v2_epsilon_debug_enriched".to_string(), debug_vec.len())
    } else {
        let mut out = Vec::with_capacity(n_neurons);
        for _ in 0..21 {
            if out.len() + 6 <= n_neurons {
                out.extend_from_slice(&base_vec);
            }
        }
        out.resize(n_neurons, 0.0);
        (out, "v1_base_scalars_only".to_string(), 0usize)
    };

    let meta = PerceptionMeta {
        mode,
        base_scalars,
        epsilon_debug_terms_used_n: debug_n,
        epsilon_debug_present: !debug_vec.is_empty(),
    };
    (perception, meta)
}

pub fn to_x1000(v: f32, clamp: i32) -> i32 {
    if !v.is_finite() {
        return 0;
    }
    let scaled = (v as f64 * 1000.0).round() as i32;
    scaled.clamp(-clamp, clamp)
}

pub fn state_x1000_map(state: &[f32; N_DIMS]) -> BTreeMap<String, i32> {
    let mut map = BTreeMap::new();
    for (idx, name) in DIM_NAMES.iter().enumerate() {
        map.insert((*name).to_string(), to_x1000(state[idx], 1000));
    }
    map
}

pub fn format_proc_payload(state: &[f32; N_DIMS]) -> String {
    DIM_NAMES
        .iter()
        .enumerate()
        .map(|(i, name)| format!("{name}={}", to_x1000(state[i], 1000)))
        .collect::<Vec<_>>()
        .join(",")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_freud10d_forward_nonzero() {
        let mut app = Freud10DApparatus::new(N_NEURONS_DEFAULT);
        let payload = json!({
            "phi": 0.88, "psi": 1.21, "sigma": 0.62,
            "epsilon": 0.49, "epsilon_effective": 0.55, "omega": 0.85,
            "epsilon_debug": {"desire_alpha_lack": 0.5, "somatic_heat": 0.4}
        });
        let (perception, meta) = build_perception(&payload, N_NEURONS_DEFAULT);
        assert_eq!(perception.len(), N_NEURONS_DEFAULT);
        assert_eq!(meta.mode, "v2_epsilon_debug_enriched");
        let (omega, state) = app.forward(&perception);
        assert!(omega.is_finite() && omega != 0.0);
        let proc_str = format_proc_payload(&state);
        assert!(proc_str.contains("omega="));
    }
}
