// SPDX-License-Identifier: Apache-2.0
//! Aparato Psíquico Freudiano 10D — Pure-Rust (unificado em `omnimind-kernel-core`).
//!
//! Port functional do core de `src/kernel/freud10d/src/lib.rs` e
//! `scripts/sovereign/freud10d_kernel_loader.py`, sem Python/PyO3.
//!
//! NÃO é paridade bit-a-bit: a surface PyO3 de Kilombo (`state_dict`,
//! `state_vector`, `topographic_flow`, `structural_conflict`,
//! `get_10d_metrics`, `tension_history_len/window`, `reset`, `version`,
//! `inrc_*`, `neutrosophic_state`, `inrc_recommend`,
//! `freudian_values_from_state`, `#[pymodule]`) não está portada, e
//! `neutrosophic` usa convenção T/I/F diferente (evidência independente vs
//! penalidade de tensão global). Ver `docs/PARITY_DIVERGENCES.md`.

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
    /// State produced by the previous `forward` call — source of the temporal
    /// Δ used as independent opposition evidence in [`Self::neutrosophic`].
    pub prev_state: [f32; N_DIMS],
    pub tension_history: Vec<f32>,
    pub pleasure_history: Vec<f32>,
}

/// White-box per-turn attribution trace for `Freud10DApparatus`.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Freud10DTrace {
    pub perception_mean: f32,
    pub dimension_deltas: [f32; N_DIMS],
    pub dimension_contributions: [f32; N_DIMS],
    pub omega_delta: f32,
    pub tension: f32,
    pub neutrosophic_f: [f64; N_DIMS],
}

impl Freud10DApparatus {
    pub fn new(n_neurons: usize) -> Self {
        Self {
            n_neurons,
            w: initialize_connectivity(),
            state: [0.0; N_DIMS],
            prev_state: [0.0; N_DIMS],
            tension_history: Vec::with_capacity(1024),
            pleasure_history: Vec::with_capacity(1024),
        }
    }

    /// Reseta state/histórios (compatível com o `reset` PyO3 do Kilombo).
    /// `prev_state` é mantido para preservar a semântica do Kilombo; `forward`
    /// repopula o state a partir da percepção.
    pub fn reset(&mut self) {
        self.state = [0.0; N_DIMS];
        self.tension_history.clear();
        self.pleasure_history.clear();
    }

    /// Matriz de conectividade 10×10 (para surface PyO3/topo/structural).
    pub fn connectivity(&self) -> [[f32; N_DIMS]; N_DIMS] {
        self.w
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

        self.prev_state = self.state;
        self.state = state;
        let tension: f32 = state.iter().map(|x| x.abs()).sum();
        self.tension_history.push(tension);
        if self.tension_history.len() >= 2 {
            let prev = self.tension_history[self.tension_history.len() - 2];
            self.pleasure_history.push(-(tension - prev));
        }
        (state[DIM_OMEGA], state)
    }

    /// Blend a structured 10D descriptor into `self.state` with bounded gate `[0.0, 1.0]`.
    pub fn inject_prefill_descriptor(&mut self, descriptor: &[f32; N_DIMS], gate: f32) {
        let g = gate.clamp(0.0, 1.0);
        if g <= 0.0 {
            return;
        }
        for i in 0..N_DIMS {
            self.state[i] = (1.0 - g) * self.state[i] + g * descriptor[i].clamp(-1.0, 1.0);
        }
    }

    /// Forward pass returning `(omega, state, Freud10DTrace)` for white-box turn attribution.
    pub fn forward_with_trace(&mut self, perception: &[f32]) -> (f32, [f32; N_DIMS], Freud10DTrace) {
        let prev = self.state;
        let (omega, state) = self.forward(perception);
        let tif = self.neutrosophic();
        let mut deltas = [0.0f32; N_DIMS];
        let mut contribs = [0.0f32; N_DIMS];
        let mut neut_f = [0.0f64; N_DIMS];
        for i in 0..N_DIMS {
            deltas[i] = state[i] - prev[i];
            let denom = prev[i].abs().max(state[i].abs()) + 1e-8;
            contribs[i] = deltas[i].abs() / denom;
            neut_f[i] = tif[i].f;
        }
        let perception_mean = if perception.is_empty() {
            0.0
        } else {
            perception.iter().copied().sum::<f32>() / (perception.len() as f32)
        };
        let trace = Freud10DTrace {
            perception_mean,
            dimension_deltas: deltas,
            dimension_contributions: contribs,
            omega_delta: state[DIM_OMEGA] - prev[DIM_OMEGA],
            tension: state.iter().map(|x| x.abs()).sum(),
            neutrosophic_f: neut_f,
        };
        (omega, state, trace)
    }

    /// Neutrosophic `(T, I, F)` reading per dimension — corrected convention.
    ///
    /// The neutrosophic cube `[0,1]³` has independent coordinates; the book
    /// rejects `F≡0` / `I=1−T` (intuitionist collapse). Here, for each
    /// dimension:
    /// - `T = |state|` — magnitude of activity ("dimension is active").
    /// - `F` = opposition from two independent evidence families:
    ///   (a) signed inhibition mass `max(−state, 0)` — the native state is
    ///   `tanh`-signed, so negative activation is direct counter-evidence;
    ///   (b) temporal decay `max(prev − state, 0) / 0.10` — a recent drop is
    ///   counter-evidence of activity (0.10 scale from the i5 production
    ///   study: |Δ| median 0.0085, p90 0.04, max 0.14).
    /// - `I = 1 − T` — indeterminacy when the state is weak.
    ///
    /// `T + I + F = 1 + F`, so conflict (`F > 0`) lifts the sum above 1 —
    /// free sum, escaping the rejected convention.
    pub fn neutrosophic(&self) -> [crate::multilattice::NeutroTif; N_DIMS] {
        let mut out = [crate::multilattice::NeutroTif::default(); N_DIMS];
        for (i, slot) in out.iter_mut().enumerate() {
            let t = self.state[i].abs().min(1.0);
            let inhibition = (-self.state[i]).max(0.0);
            // Temporal decay of activity magnitude: |prev| falling to |state|.
            let decay =
                ((self.prev_state[i].abs() - self.state[i].abs()) / 0.10).max(0.0);
            let f = (inhibition + decay).min(1.0);
            *slot = crate::multilattice::NeutroTif {
                t: t as f64,
                i: (1.0 - t).clamp(0.0, 1.0) as f64,
                f: f as f64,
            };
        }
        out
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

    #[test]
    fn test_freud10d_whitebox_trace_and_inject() {
        let mut app = Freud10DApparatus::new(N_NEURONS_DEFAULT);
        let desc = [0.4f32; N_DIMS];
        app.inject_prefill_descriptor(&desc, 0.25);
        assert!((app.state[0] - 0.1).abs() < 1e-5);
        let p = vec![0.5f32; 8];
        let (_omega, _st, tr) = app.forward_with_trace(&p);
        assert!((tr.perception_mean - 0.5).abs() < 1e-5);
        assert!(tr.tension > 0.0);
    }

    #[test]
    fn test_neutrosophic_independent_f() {
        let payload = json!({
            "phi": 0.88, "psi": 1.21, "sigma": 0.62,
            "epsilon": 0.49, "epsilon_effective": 0.55, "omega": 0.85
        });
        let (perception, _) = build_perception(&payload, N_NEURONS_DEFAULT);
        let mut app = Freud10DApparatus::new(N_NEURONS_DEFAULT);
        app.forward(&perception);
        let first = app.neutrosophic();
        // After the first forward, prev_state is the zero state: any positive
        // rise appears as temporal decay F; T/I/F stay in [0,1] and sum to
        // 1+F (free sum, not forced to 1).
        for nif in &first {
            assert!((0.0..=1.0).contains(&nif.t));
            assert!((0.0..=1.0).contains(&nif.i));
            assert!((0.0..=1.0).contains(&nif.f));
            // f32→f64 casting in the T/I pair can differ by ~1e-8.
            assert!((nif.t + nif.i - 1.0).abs() < 1e-6);
        }
        // Deterministic independent-F check: a negative (inhibited) state is
        // direct opposition evidence even when T is moderate.
        app.state = [-0.5; N_DIMS];
        app.prev_state = [0.0; N_DIMS];
        let inhibited = app.neutrosophic();
        assert!(inhibited
            .iter()
            .all(|nif| (nif.f - 0.5).abs() < 1e-6 && (nif.t - 0.5).abs() < 1e-6));

        // Temporal decay of activity also yields F (prev |0.4| → |0.1|).
        app.prev_state = [0.4; N_DIMS];
        app.state = [0.1; N_DIMS];
        let decayed = app.neutrosophic();
        assert!(decayed.iter().all(|nif| nif.f > 0.99));
        assert!(decayed.iter().all(|nif| nif.t < 0.11));
    }

    fn assert_close(actual: f32, expected: f32, tol: f32, label: &str) {
        assert!(
            (actual - expected).abs() <= tol,
            "{label}: actual={actual:.8} expected={expected:.8} tol={tol}"
        );
    }

    fn assert_slice_close(actual: &[f32], expected: &[f32], tol: f32, label: &str) {
        assert_eq!(actual.len(), expected.len(), "{label}: length");
        for (i, (a, e)) in actual.iter().zip(expected).enumerate() {
            assert_close(*a, *e, tol, &format!("{label}[{i}]"));
        }
    }

    #[test]
    fn test_freud10d_golden_forward_sequence() {
        // Fixture gerada a partir do algoritmo Kilombo (W^T @ state, 5 iters,
        // f32; mean da percepção em DIM_PHI; tensão soma|f32|; prazer usa a
        // tensão de duas passadas atrás). Não é o neutrosophic.
        let seq: [&[f32]; 3] = [
            &[0.5, -0.25, 0.75],
            &[0.2, 0.4, -0.1],
            &[-0.6, 0.3, 0.1],
        ];
        let expected_omega = [0.184_545_76_f32, 0.096_231_39, -0.038_975_243];
        let expected_state: [[f32; 10]; 3] = [
            [
                0.073_413_44, 0.116_760_02, 0.184_545_76,
                0.100_882_71, 0.059_327_956, 0.094_228_83,
                0.248_238_03, 0.063_484_39, 0.116_272_49,
                0.116_309_31,
            ],
            [
                0.037_665_624, 0.059_867_34, 0.096_231_39,
                0.052_206_293, 0.030_376_98, 0.048_343_416,
                0.129_913_48, 0.032_423_45, 0.059_816_52,
                0.059_742_354,
            ],
            [
                -0.015_179_997, -0.024_123_238, -0.038_975_243,
                -0.021_094_784, -0.012_234_517, -0.019_483_67,
                -0.052_673_806, -0.013_050_866, -0.024_126_61,
                -0.024_086_043,
            ],
        ];
        let expected_tension = [1.173_462_9_f32, 0.606_586_9, 0.245_028_76];
        let expected_pleasure: [Option<f32>; 3] = [
            None,
            Some(0.566_876),
            Some(0.361_558_1),
        ];

        let mut app = Freud10DApparatus::new(N_NEURONS_DEFAULT);
        for (i, perc) in seq.iter().enumerate() {
            let (omega, state) = app.forward(perc);
            assert_close(omega, expected_omega[i], 2e-5, "omega");
            assert_slice_close(&state, &expected_state[i], 2e-5, "state");
            assert_close(
                *app.tension_history.last().unwrap(),
                expected_tension[i],
                2e-5,
                "tension",
            );
            match expected_pleasure[i] {
                Some(p) => assert_close(
                    *app.pleasure_history.last().unwrap(),
                    p,
                    2e-5,
                    "pleasure",
                ),
                None => assert!(app.pleasure_history.is_empty(), "step 1 pleasure should be empty"),
            }
        }
    }

    #[test]
    fn test_freud10d_golden_neutrosophic_divergence_from_kilombo_global_f() {
        let mut app = Freud10DApparatus::new(N_NEURONS_DEFAULT);
        let state = [0.8f32, 0.2, -0.3, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let prev = [0.9f32, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        app.state = state;
        app.prev_state = prev;
        let native = app.neutrosophic();

        // Native independent evidence: dim0 T=0.8, I=0.2, F=1.0
        // (inhibition 0 + temporal decay (0.9-0.8)/0.10).
        assert_close(native[0].t as f32, 0.8, 1e-6, "native T0");
        assert_close(native[0].i as f32, 0.2, 1e-6, "native I0");
        assert_close(native[0].f as f32, 1.0, 1e-6, "native F0");

        // Kilombo convention: F = clamp(mean_abs - 0.5, 0, 0.5) global;
        // mean_abs = 0.13 -> F=0, I=1-T.
        let mean_abs = state.iter().map(|x| x.abs()).sum::<f32>() / 10.0;
        let f_kilombo = (mean_abs - 0.5).clamp(0.0, 0.5);
        assert_close(f_kilombo, 0.0, 1e-6, "kilombo F0");
        assert!((native[0].f as f32) > f_kilombo, "expected documented divergence");
        // This is a divergence register, not a bug claim: the canonical spec
        // must decide which convention is authoritative.
    }

    #[test]
    fn test_freud10d_build_perception_v1_v2_golden() {
        let base = json!({
            "phi": 0.5, "psi": 0.25, "sigma": 0.75,
            "epsilon": 0.125, "epsilon_effective": 0.375, "omega": 0.625,
        });
        let expected_base = [0.5f32, 0.25, 0.75, 0.125, 0.375, 0.625];

        let (p1, m1) = build_perception(&base, 128);
        assert_eq!(m1.mode, "v1_base_scalars_only");
        assert_eq!(m1.epsilon_debug_terms_used_n, 0);
        assert_eq!(p1.len(), 128);
        for cycle in 0..21 {
            for j in 0..6 {
                assert_close(p1[cycle * 6 + j], expected_base[j], 0.0, "v1 base");
            }
        }
        assert_eq!(p1[126], 0.0);
        assert_eq!(p1[127], 0.0);

        let mut dbg = serde_json::Map::new();
        for (i, k) in DEBUG_KEYS.iter().enumerate() {
            dbg.insert((*k).to_string(), json!(i as f64));
        }
        let payload2 = json!({
            "phi": 0.5, "psi": 0.25, "sigma": 0.75,
            "epsilon": 0.125, "epsilon_effective": 0.375, "omega": 0.625,
            "epsilon_debug": dbg,
        });
        let (p2, m2) = build_perception(&payload2, 128);
        assert_eq!(m2.mode, "v2_epsilon_debug_enriched");
        assert_eq!(m2.epsilon_debug_terms_used_n, DEBUG_KEYS.len());
        assert_eq!(p2.len(), 128);
        for j in 0..6 {
            assert_close(p2[j], expected_base[j], 0.0, "v2 base");
        }
        for (i, key) in DEBUG_KEYS.iter().enumerate() {
            let _ = key;
            assert_close(p2[6 + i], i as f32, 0.0, "v2 debug");
        }
        assert_close(p2[24], 18.0, 0.0, "v2 last debug");
        assert_close(p2[25], expected_base[0], 0.0, "v2 cycle 2 start");
        assert_close(p2[125], expected_base[0], 0.0, "v2 tail cycle start");
        assert_close(p2[126], expected_base[1], 0.0, "v2 tail second");
        assert_close(p2[127], expected_base[2], 0.0, "v2 tail third");
    }

    #[test]
    fn test_freud10d_to_x1000_and_format_golden() {
        assert_eq!(to_x1000(0.0005, 1000), 1);
        assert_eq!(to_x1000(-0.0005, 1000), -1);
        assert_eq!(to_x1000(2000.0, 1000), 1000);
        assert_eq!(to_x1000(f32::NAN, 1000), 0);
        let state = [0.001f32, -0.002, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let map = state_x1000_map(&state);
        assert_eq!(map.get("phi"), Some(&1));
        assert_eq!(map.get("psi"), Some(&-2));
        let s = format_proc_payload(&state);
        assert!(s.starts_with("phi=1,psi=-2,"), "unexpected: {s}");
    }
}
