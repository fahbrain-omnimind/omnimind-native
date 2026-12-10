// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Dimensional Lack Graph — clinical nuclei as a contractive directed graph on
//! 4 canonical axes of lack (`simbolica`, `traumatica`, `relacional`, `corporal`).
//!
//! Pure-Rust port of `i5 psychology/lack_graph.py`; propagation uses the
//! Banach-projected `W_eff` from [`crate::bio_neuro::BioNeuroWeightResolver`]
//! (`||W||_2 <= 0.85`), Schmitt hysteresis `[0.35, 0.50]` on cleavage/rupture
//! nuclei, dendritic coincidence nonlinearity, and the Epistemic Negative
//! contract (absent nuclei are explicit, never silently zeroed into the
//! clinical dilution of present channels).

use crate::bio_neuro::{
    clip01, BioNeuroSnapshot, BioNeuroTelemetry, BioNeuroWeightResolver, SchmittHysteresisGate,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Canonical axes of lack.
pub const LACK_AXES: [&str; 4] = ["simbolica", "traumatica", "relacional", "corporal"];

/// Theoretical projection of each nucleus on the 4 axes (row sum = 1.0).
pub const NUCLEUS_AXIS_MAP: [(&str, [f64; 4]); 8] = [
    ("freud", [0.35, 0.30, 0.15, 0.20]),
    ("ferenczi", [0.10, 0.60, 0.15, 0.15]),
    ("klein", [0.15, 0.20, 0.55, 0.10]),
    ("winnicott", [0.10, 0.15, 0.60, 0.15]),
    ("lacan", [0.70, 0.10, 0.15, 0.05]),
    ("groddeck", [0.05, 0.15, 0.10, 0.70]),
    ("dolto", [0.25, 0.10, 0.20, 0.45]),
    ("nasio", [0.10, 0.35, 0.15, 0.40]),
];

fn opt_f64(obs: &Value, key: &str) -> Option<f64> {
    obs.get(key).and_then(Value::as_f64)
}

// ---------------------------------------------------------------------------
// Raw activation extractors per theoretical nucleus (0..1).
// Return (value, present) to sustain the Epistemic Negative contract.
// ---------------------------------------------------------------------------
fn extract_freud(obs: &Value) -> (f64, bool) {
    let tension = opt_f64(obs, "freud_tension");
    let repressed = opt_f64(obs, "freud_repressed");
    if tension.is_none() && repressed.is_none() {
        return (0.0, false);
    }
    let t = clip01(tension.unwrap_or(0.0));
    let r = clip01(repressed.unwrap_or(0.0));
    (clip01(0.60 * t + 0.40 * r), true)
}

fn extract_ferenczi(obs: &Value) -> (f64, bool) {
    let cleaved = obs.get("ferenczi_is_cleaved");
    let trauma_load = opt_f64(obs, "ferenczi_trauma_load");
    if cleaved.is_none() && trauma_load.is_none() {
        return (0.0, false);
    }
    let c_val = match cleaved {
        Some(Value::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(v) => v.as_f64().map(clip01).unwrap_or(0.0),
        None => 0.0,
    };
    match trauma_load {
        Some(load) => (clip01((c_val * 0.85).max(clip01(load))), true),
        None => (c_val, true),
    }
}

fn extract_klein(obs: &Value) -> (f64, bool) {
    let pos = opt_f64(obs, "klein_position_regime");
    let pol = opt_f64(obs, "klein_polarization");
    let schism = opt_f64(obs, "klein_schism");
    if pos.is_none() && pol.is_none() && schism.is_none() {
        return (0.0, false);
    }
    let mut vals = Vec::new();
    if let Some(v) = pos {
        vals.push(clip01(1.0 - clip01(v)));
    }
    if let Some(v) = pol {
        vals.push(clip01(v));
    }
    if let Some(v) = schism {
        vals.push(clip01(v));
    }
    (clip01(vals.iter().sum::<f64>() / vals.len() as f64), true)
}

fn extract_winnicott(obs: &Value) -> (f64, bool) {
    let true_self =
        opt_f64(obs, "winnicott_true_self_mean").or_else(|| opt_f64(obs, "winnicott_true_self"));
    match true_self {
        Some(v) => (clip01(1.0 - clip01(v)), true),
        None => (0.0, false),
    }
}

fn extract_lacan(obs: &Value) -> (f64, bool) {
    match opt_f64(obs, "lacan_subject_division") {
        Some(v) => (clip01(v), true),
        None => (0.0, false),
    }
}

fn extract_groddeck(obs: &Value) -> (f64, bool) {
    let sym = opt_f64(obs, "groddeck_somatic_symptom")
        .or_else(|| opt_f64(obs, "groddeck_somatic_tension"));
    match sym {
        Some(v) => (clip01(v), true),
        None => (0.0, false),
    }
}

fn extract_dolto(obs: &Value) -> (f64, bool) {
    let body_inv = opt_f64(obs, "dolto_body_investment");
    let indiv = opt_f64(obs, "dolto_individuation_score");
    if body_inv.is_none() && indiv.is_none() {
        return (0.0, false);
    }
    let mut parts = Vec::new();
    if let Some(v) = body_inv {
        parts.push(clip01(1.0 - clip01(v)));
    }
    if let Some(v) = indiv {
        parts.push(clip01(1.0 / (clip01(v) + 0.1) / 10.0));
    }
    (clip01(parts.iter().sum::<f64>() / parts.len() as f64), true)
}

fn extract_nasio(obs: &Value) -> (f64, bool) {
    let pain = opt_f64(obs, "nasio_pain_rupture");
    let comocao = opt_f64(obs, "nasio_comocao");
    let drive_phase = opt_f64(obs, "nasio_drive_phase");
    let fantasy = opt_f64(obs, "nasio_fantasy_polarity");
    if pain.is_none() && comocao.is_none() && drive_phase.is_none() && fantasy.is_none() {
        return (0.0, false);
    }
    let mut base = 0.65 * clip01(pain.unwrap_or(0.0)) + 0.35 * clip01(comocao.unwrap_or(0.0));
    if let Some(phase) = drive_phase {
        if phase >= 1.5 {
            base -= 0.20;
        } else if phase < 0.5 {
            base += 0.08;
        }
    }
    if let Some(f) = fantasy {
        if f.abs() < 0.2 {
            base -= 0.10;
        } else if f.abs() > 0.8 {
            base += 0.10;
        }
    }
    (clip01(base), true)
}

type LackExtractor = fn(&Value) -> (f64, bool);

fn default_extractor(name: &str) -> Option<LackExtractor> {
    Some(match name {
        "freud" => extract_freud,
        "ferenczi" => extract_ferenczi,
        "klein" => extract_klein,
        "winnicott" => extract_winnicott,
        "lacan" => extract_lacan,
        "groddeck" => extract_groddeck,
        "dolto" => extract_dolto,
        "nasio" => extract_nasio,
        _ => return None,
    })
}

/// Result of one pass over the dimensional lack graph.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LackGraphState {
    pub scalar_lack: f64,
    pub vector_4d: BTreeMap<String, f64>,
    pub nuclei_raw: BTreeMap<String, f64>,
    pub nuclei_propagated: BTreeMap<String, f64>,
    pub dominant_nucleus: String,
    pub dominant_axis: String,
    pub lyapunov_energy: f64,
    pub dendritic_coincidence_bonus: f64,
    pub schmitt_states: BTreeMap<String, bool>,
    pub absent_nuclei: Vec<String>,
    pub absent_bio_fields: Vec<String>,
    pub morphology_snapshot: BioNeuroSnapshot,
    pub regime: String,
}

/// Directed lack graph with weights anchored on the bio-neuro mesh.
#[derive(Debug, Clone)]
pub struct DimensionalLackGraph {
    pub resolver: BioNeuroWeightResolver,
    pub propagation_steps: usize,
    pub floor_lack: f64,
    pub axis_map: BTreeMap<String, [f64; 4]>,
    pub schmitt_gates: BTreeMap<String, SchmittHysteresisGate>,
}

impl Default for DimensionalLackGraph {
    fn default() -> Self {
        let schmitt_gates = [
            ("ferenczi", SchmittHysteresisGate::default()),
            ("nasio", SchmittHysteresisGate::default()),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        Self {
            resolver: BioNeuroWeightResolver::default(),
            propagation_steps: 2,
            floor_lack: 0.1,
            axis_map: NUCLEUS_AXIS_MAP
                .iter()
                .map(|(n, a)| (n.to_string(), *a))
                .collect(),
            schmitt_gates,
        }
    }
}

impl DimensionalLackGraph {
    pub fn new(
        resolver: BioNeuroWeightResolver,
        propagation_steps: usize,
        floor_lack: f64,
    ) -> Self {
        let schmitt_gates = [
            ("ferenczi", SchmittHysteresisGate::default()),
            ("nasio", SchmittHysteresisGate::default()),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        Self {
            resolver,
            propagation_steps: propagation_steps.max(1),
            floor_lack: floor_lack.clamp(0.05, 0.5),
            axis_map: NUCLEUS_AXIS_MAP
                .iter()
                .map(|(n, a)| (n.to_string(), *a))
                .collect(),
            schmitt_gates,
        }
    }

    fn apply_exogenous_hooks(
        &self,
        raw: &mut BTreeMap<String, f64>,
        present: &mut BTreeMap<String, bool>,
        scars_context: Option<&Value>,
        hawking_state: Option<&Value>,
    ) {
        if let Some(scars) = scars_context {
            let n_scars = scars
                .get("applicable_scars")
                .and_then(Value::as_array)
                .map(|a| a.len())
                .unwrap_or(0);
            let modified = scars
                .get("decision_modified_by_trauma")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if n_scars > 0 || modified {
                let scar_boost =
                    (0.12 * n_scars as f64 + if modified { 0.15 } else { 0.0 }).min(0.35);
                if let Some(v) = raw.get_mut("ferenczi") {
                    *v = clip01(*v + scar_boost);
                    present.insert("ferenczi".into(), true);
                }
                if let Some(v) = raw.get_mut("nasio") {
                    *v = clip01(*v + 0.5 * scar_boost);
                    present.insert("nasio".into(), true);
                }
            }
        }
        if let Some(hawking) = hawking_state {
            let urgency = opt_f64(hawking, "evaporation_urgency")
                .or_else(|| opt_f64(hawking, "urgency_factor"));
            let frustration = opt_f64(hawking, "frustration");
            if urgency.is_some() || frustration.is_some() {
                let h_sig = clip01(
                    0.6 * clip01(urgency.unwrap_or(0.0)) + 0.4 * clip01(frustration.unwrap_or(0.0)),
                );
                if let Some(v) = raw.get_mut("lacan") {
                    *v = clip01(*v + 0.25 * h_sig);
                    present.insert("lacan".into(), true);
                }
                if let Some(v) = raw.get_mut("freud") {
                    *v = clip01(*v + 0.20 * h_sig);
                    present.insert("freud".into(), true);
                }
            }
        }
    }

    /// One full pass: extraction → Schmitt → contractive propagation → 4D.
    pub fn step(
        &mut self,
        observables: &Value,
        bio_telemetry: Option<&BioNeuroTelemetry>,
        scars_context: Option<&Value>,
        hawking_state: Option<&Value>,
    ) -> LackGraphState {
        let nuclei = self.resolver.nuclei.clone();
        let n = nuclei.len();
        let obs = if observables.is_object() {
            observables.clone()
        } else {
            Value::Object(Default::default())
        };

        let mut raw: BTreeMap<String, f64> = BTreeMap::new();
        let mut present: BTreeMap<String, bool> = BTreeMap::new();
        for name in &nuclei {
            match default_extractor(name) {
                Some(f) => {
                    let (val, ok) = f(&obs);
                    raw.insert(name.clone(), clip01(val));
                    present.insert(name.clone(), ok);
                }
                None => {
                    raw.insert(name.clone(), 0.0);
                    present.insert(name.clone(), false);
                }
            }
        }

        self.apply_exogenous_hooks(&mut raw, &mut present, scars_context, hawking_state);

        // Schmitt hysteresis on cleavage/rupture nuclei (sticky across passes).
        let gate_names: Vec<String> = self.schmitt_gates.keys().cloned().collect();
        let mut schmitt_states: BTreeMap<String, bool> = BTreeMap::new();
        for g_name in gate_names {
            if let Some(value) = raw.get(&g_name).copied() {
                let gate = self.schmitt_gates.get_mut(&g_name).expect("gate exists");
                let is_on = gate.step(value);
                let (low, high) = (gate.low, gate.high);
                schmitt_states.insert(g_name.clone(), is_on);
                if is_on && value < high {
                    raw.insert(g_name, value.max(low));
                }
            }
        }

        let absent_nuclei: Vec<String> = nuclei
            .iter()
            .filter(|name| !present.get(*name).copied().unwrap_or(false))
            .cloned()
            .collect();
        let absent_set: std::collections::BTreeSet<&String> = absent_nuclei.iter().collect();

        let w_eff = self.resolver.effective_matrix(bio_telemetry);

        // Contractive discrete propagation:
        // x_{k+1}[j] = clip01(tanh(x0[j] + 0.5 * Σ_i W_eff[i][j] * x_k[i]))
        let x0: Vec<f64> = nuclei.iter().map(|name| raw[name]).collect();
        let mut x = x0.clone();
        for _ in 0..self.propagation_steps {
            let incoming: Vec<f64> = (0..n)
                .map(|j| (0..n).map(|i| w_eff[i][j] * x[i]).sum())
                .collect();
            x = (0..n)
                .map(|j| clip01((x0[j] + 0.5 * incoming[j]).tanh()))
                .collect();
        }

        // Dendritic coincidence nonlinearity: trauma (ferenczi) × body
        // (nasio/groddeck) co-activation yields a superlinear jump.
        let idx = |name: &str| nuclei.iter().position(|n| n == name);
        let coinc_gain = self.resolver.dendritic_coincidence_gain(bio_telemetry);
        let mut coincidence_bonus = 0.0;
        if let Some(ti) = idx("ferenczi") {
            let t_val = x[ti];
            let c_val = idx("nasio")
                .map(|i| x[i])
                .unwrap_or(0.0)
                .max(idx("groddeck").map(|i| x[i]).unwrap_or(0.0));
            coincidence_bonus = (0.25 * coinc_gain * t_val * c_val).min(0.20);
        }

        let propagated: Vec<f64> = x.clone();
        let lyapunov_energy = 0.5 * x.iter().map(|v| v * v).sum::<f64>();

        // Projection on the 4 canonical axes.
        let default_axes = [0.25f64; 4];
        let mut axis_totals = [0.0f64; 4];
        let mut axis_weights_sum = [0.0f64; 4];
        for (name, &val) in nuclei.iter().zip(propagated.iter()) {
            let aw = self.axis_map.get(name).copied().unwrap_or(default_axes);
            for k in 0..4 {
                axis_totals[k] += val * aw[k];
                axis_weights_sum[k] += aw[k];
            }
        }
        let mut vector_4d: Vec<f64> = (0..4)
            .map(|k| {
                if axis_weights_sum[k] > 1e-12 {
                    clip01(axis_totals[k] / axis_weights_sum[k])
                } else {
                    0.0
                }
            })
            .collect();
        if coincidence_bonus > 0.0 {
            vector_4d[1] = clip01(vector_4d[1] + 0.5 * coincidence_bonus);
            vector_4d[3] = clip01(vector_4d[3] + 0.5 * coincidence_bonus);
        }

        // Regime modulation (compatible with desire_epsilon.py).
        let regime = obs
            .get("regime")
            .and_then(Value::as_str)
            .unwrap_or("estavel")
            .to_string();
        let regime_delta = match regime.as_str() {
            "colapso" => 0.15,
            "reparacao" => -0.05,
            "oscilacao" => 0.03,
            _ => 0.0,
        };

        // Backward-compatible scalar projection [floor_lack, 1.0]; when no
        // nucleus was observed keep the basal 0.5 (compat). Otherwise combine
        // max(rms_4d, active_rms) over present nuclei only.
        let scalar_lack = if absent_nuclei.len() == n && regime_delta == 0.0 {
            0.5
        } else {
            let rms_4d = (vector_4d.iter().map(|v| v * v).sum::<f64>() / 4.0).sqrt();
            let active_vals: Vec<f64> = nuclei
                .iter()
                .zip(propagated.iter())
                .filter(|(name, _)| !absent_set.contains(*name))
                .map(|(_, v)| *v)
                .collect();
            let active_rms = if active_vals.is_empty() {
                0.0
            } else {
                (active_vals.iter().map(|v| v * v).sum::<f64>() / active_vals.len() as f64).sqrt()
            };
            let rms_base = rms_4d.max(active_rms);
            (rms_base + coincidence_bonus + regime_delta).clamp(self.floor_lack, 1.0)
        };

        let dominant_nucleus = nuclei
            .iter()
            .zip(propagated.iter())
            .fold((String::new(), f64::NEG_INFINITY), |acc, (name, &v)| {
                if v > acc.1 {
                    (name.clone(), v)
                } else {
                    acc
                }
            })
            .0;
        let dominant_axis = LACK_AXES
            .iter()
            .enumerate()
            .fold((String::new(), f64::NEG_INFINITY), |acc, (k, name)| {
                if vector_4d[k] > acc.1 {
                    (name.to_string(), vector_4d[k])
                } else {
                    acc
                }
            })
            .0;

        LackGraphState {
            scalar_lack,
            vector_4d: LACK_AXES
                .iter()
                .zip(vector_4d.iter())
                .map(|(name, v)| (name.to_string(), *v))
                .collect(),
            nuclei_raw: raw,
            nuclei_propagated: nuclei
                .iter()
                .zip(propagated.iter())
                .map(|(name, v)| (name.clone(), *v))
                .collect(),
            dominant_nucleus,
            dominant_axis,
            lyapunov_energy,
            dendritic_coincidence_bonus: coincidence_bonus,
            schmitt_states,
            absent_nuclei,
            absent_bio_fields: bio_telemetry
                .map(BioNeuroTelemetry::absent_fields)
                .unwrap_or_else(|| BioNeuroTelemetry::default().absent_fields()),
            morphology_snapshot: self.resolver.snapshot(),
            regime,
        }
    }

    /// Verifies monotone decay of `V(x) = 0.5||x||²` under `u=0`
    /// (`x_{t+1} = Wᵀ x_t`). Returns `(monotone, energies)`.
    pub fn verify_autonomous_lyapunov_decay(&self, steps: usize) -> (bool, Vec<f64>) {
        let n = self.resolver.nuclei.len();
        let mut x = vec![1.0 / (n.max(1) as f64).sqrt(); n];
        let mut energies = vec![0.5 * x.iter().map(|v| v * v).sum::<f64>()];
        let w = &self.resolver.w;
        for _ in 0..steps {
            x = (0..n)
                .map(|j| (0..n).map(|i| w[i][j] * x[i]).sum())
                .collect();
            energies.push(0.5 * x.iter().map(|v| v * v).sum::<f64>());
        }
        let monotone = energies.windows(2).all(|pair| pair[1] <= pair[0] + 1e-12);
        (monotone, energies)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_absent_keeps_basal_half() {
        let mut g = DimensionalLackGraph::default();
        let state = g.step(&serde_json::json!({}), None, None, None);
        assert_eq!(state.absent_nuclei.len(), 8);
        assert!((state.scalar_lack - 0.5).abs() < 1e-12);
        assert_eq!(state.dominant_nucleus, "freud");
    }

    #[test]
    fn test_lacan_division_raises_symbolic_axis() {
        let mut g = DimensionalLackGraph::default();
        let state = g.step(
            &serde_json::json!({"lacan_subject_division": 0.9}),
            None,
            None,
            None,
        );
        assert!(state.scalar_lack > 0.1);
        assert!(state.vector_4d["simbolica"] > 0.0);
        assert_eq!(state.dominant_nucleus, "lacan");
        assert!(state.nuclei_propagated["lacan"] > 0.1);
    }

    #[test]
    fn test_lyapunov_decay_monotone() {
        let g = DimensionalLackGraph::default();
        let (monotone, energies) = g.verify_autonomous_lyapunov_decay(12);
        assert!(monotone, "energies not monotone: {energies:?}");
        assert!(energies.last().unwrap() < energies.first().unwrap());
    }

    #[test]
    fn test_schmitt_sticky_across_steps() {
        let mut g = DimensionalLackGraph::default();
        let high = serde_json::json!({"ferenczi_trauma_load": 0.8});
        let s1 = g.step(&high, None, None, None);
        assert_eq!(s1.schmitt_states.get("ferenczi"), Some(&true));
        let mid = serde_json::json!({"ferenczi_trauma_load": 0.40});
        let s2 = g.step(&mid, None, None, None);
        // Still above low (0.35) → gate stays on and raw is held at ≥ low.
        assert_eq!(s2.schmitt_states.get("ferenczi"), Some(&true));
        assert!(s2.nuclei_raw["ferenczi"] >= 0.35 - 1e-12);
        let low = serde_json::json!({"ferenczi_trauma_load": 0.10});
        let s3 = g.step(&low, None, None, None);
        assert_eq!(s3.schmitt_states.get("ferenczi"), Some(&false));
    }

    #[test]
    fn test_scars_and_hawking_hooks() {
        let mut g = DimensionalLackGraph::default();
        let base = g.step(&serde_json::json!({}), None, None, None);
        let boosted = g.step(
            &serde_json::json!({}),
            None,
            Some(&serde_json::json!({"applicable_scars": ["a", "b"], "decision_modified_by_trauma": true})),
            Some(&serde_json::json!({"evaporation_urgency": 0.9, "frustration": 0.8})),
        );
        assert!(boosted.nuclei_raw["ferenczi"] > base.nuclei_raw["ferenczi"]);
        assert!(boosted.nuclei_raw["lacan"] > base.nuclei_raw["lacan"]);
        // Hooks also mark channels as present, so the all-absent basal 0.5
        // no longer applies; the scalar is computed from present nuclei.
        assert!(boosted.absent_nuclei.len() < 8);
        assert!(boosted.scalar_lack >= crate::desire::MIN_LACK);
    }
}
