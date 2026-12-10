// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Bio-neuro & dendritic-morphology weight resolver for the Dimensional Lack Graph.
//!
//! Pure-Rust port of `i5 psychology/bio_neuro_weights.py`:
//! - HCP 7-RSN coalitions per clinical nucleus (VIS, SOM, DAN, VAN, LIM, FPN, DMN);
//! - canonical 10×10 Freud10D / dendritic-morphology matrix (Giseli de Sousa);
//! - Banach spectral contraction `||W||_2 <= 0.85 < 1` (monotone Lyapunov decay);
//! - Schmitt hysteresis `[0.35, 0.50]` for cleavage/rupture channels;
//! - non-destructive phase gating (Kuramoto / tACS / |<ZZ>| quantum correlation);
//! - Epistemic Negative contract: absent telemetry stays `None` (no synthetic noise).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// HCP RSN order: VIS, SOM, DAN, VAN, LIM, FPN, DMN.
pub const RSN_ORDER: [&str; 7] = ["VIS", "SOM", "DAN", "VAN", "LIM", "FPN", "DMN"];

/// Projection of each clinical nucleus on the 7 RSNs (rows sum ≈ 1.0).
pub const HCP_RSN_PROFILES: [(&str, [f64; 7]); 8] = [
    ("freud", [0.00, 0.20, 0.00, 0.25, 0.55, 0.00, 0.00]),
    ("ferenczi", [0.00, 0.00, 0.00, 0.00, 0.60, 0.00, 0.40]),
    ("lacan", [0.00, 0.00, 0.30, 0.00, 0.00, 0.50, 0.20]),
    ("klein", [0.00, 0.00, 0.00, 0.35, 0.00, 0.45, 0.20]),
    ("winnicott", [0.00, 0.20, 0.00, 0.30, 0.00, 0.00, 0.50]),
    ("dolto", [0.45, 0.35, 0.20, 0.00, 0.00, 0.00, 0.00]),
    ("groddeck", [0.00, 0.30, 0.00, 0.50, 0.20, 0.00, 0.00]),
    ("nasio", [0.00, 0.20, 0.00, 0.45, 0.35, 0.00, 0.00]),
];

/// Nucleus → canonical Freud10D index (0=Phi, 2=Omega, 3=Theta, 4=Upsilon,
/// 5=Xi, 7=Eta, 8=Kappa).
pub const NUCLEUS_TO_FREUD10D_IDX: [(&str, usize); 8] = [
    ("dolto", 0),
    ("groddeck", 2),
    ("nasio", 2),
    ("lacan", 3),
    ("ferenczi", 4),
    ("freud", 5),
    ("klein", 7),
    ("winnicott", 8),
];

/// Local dendritic depth per nucleus (§4.12 Giseli de Sousa / Freud10D).
pub const LOCAL_DENDRITIC_DEPTH: [(&str, f64); 8] = [
    ("freud", 1.50),
    ("ferenczi", 2.45),
    ("lacan", 1.70),
    ("klein", 1.65),
    ("winnicott", 1.60),
    ("dolto", 1.25),
    ("groddeck", 1.40),
    ("nasio", 1.45),
];

pub const SCHMITT_LOW_DEFAULT: f64 = 0.35;
pub const SCHMITT_HIGH_DEFAULT: f64 = 0.50;
/// Banach contraction target (Computacao_Psicanalitica_v3.2.md §4.12).
pub const BANACH_TARGET_L2: f64 = 0.85;

#[inline]
pub fn clip01(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

fn cosine(a: &[f64], b: &[f64]) -> f64 {
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let na = a.iter().map(|x| x * x).sum::<f64>().sqrt();
    let nb = b.iter().map(|y| y * y).sum::<f64>().sqrt();
    if na <= 1e-12 || nb <= 1e-12 {
        0.0
    } else {
        dot / (na * nb)
    }
}

/// Estimates `||W||_2` by power iteration on `WᵀW` (deterministic).
pub fn spectral_norm_l2(mat: &[Vec<f64>], iters: usize) -> f64 {
    let n = mat.len();
    if n == 0 {
        return 0.0;
    }
    let mut v = vec![1.0 / (n as f64).sqrt(); n];
    let mut sigma = 0.0;
    for _ in 0..iters {
        let wv: Vec<f64> = (0..n)
            .map(|i| (0..n).map(|j| mat[i][j] * v[j]).sum())
            .collect();
        sigma = wv.iter().map(|x| x * x).sum::<f64>().sqrt();
        if sigma <= 1e-12 {
            return 0.0;
        }
        let wtwv: Vec<f64> = (0..n)
            .map(|j| (0..n).map(|i| mat[i][j] * wv[i]).sum())
            .collect();
        let norm = wtwv.iter().map(|x| x * x).sum::<f64>().sqrt();
        if norm <= 1e-12 {
            return sigma;
        }
        v = wtwv.iter().map(|x| x / norm).collect();
    }
    sigma
}

/// Projects a matrix into the spectral ball `||W||_2 <= target_l2`.
/// Returns `(projected, measured_norm)`.
pub fn project_banach_ball(mat: &[Vec<f64>], target_l2: f64) -> (Vec<Vec<f64>>, f64) {
    let l2 = spectral_norm_l2(mat, 32);
    if l2 <= target_l2 || l2 <= 1e-12 {
        return (mat.to_vec(), l2);
    }
    let scale = target_l2 / l2;
    (
        mat.iter()
            .map(|row| row.iter().map(|v| v * scale).collect())
            .collect(),
        l2 * scale,
    )
}

/// Mean shortest path (BFS) over edges above `edge_eps`.
pub fn graph_dendritic_depth(mat: &[Vec<f64>], edge_eps: f64) -> f64 {
    let n = mat.len();
    if n <= 1 {
        return 0.0;
    }
    let mut total = 0.0;
    let mut count: usize = 0;
    for s in 0..n {
        let mut dist = vec![-1i64; n];
        dist[s] = 0;
        let mut queue = std::collections::VecDeque::from([s]);
        while let Some(u) = queue.pop_front() {
            for v in 0..n {
                if u != v && mat[u][v] > edge_eps && dist[v] < 0 {
                    dist[v] = dist[u] + 1;
                    queue.push_back(v);
                }
            }
        }
        for (v, &d) in dist.iter().enumerate().take(n) {
            if v != s && d > 0 {
                total += d as f64;
                count += 1;
            }
        }
    }
    total / (count.max(1) as f64)
}

/// `1 − depth/(N−1)` in `[0,1]`.
pub fn graph_morphology_score(mat: &[Vec<f64>], edge_eps: f64) -> f64 {
    let n = mat.len();
    if n <= 1 {
        return 1.0;
    }
    let depth = graph_dendritic_depth(mat, edge_eps);
    (1.0 - depth / (n - 1) as f64).max(0.0)
}

/// Canonical 10×10 Freud10D matrix (fallback identical to
/// `dendritic_morphology.load_worker_weight_matrix()`), with optional shortcuts.
pub fn canonical_freud10d_matrix(apply_shortcuts: bool, n_shortcuts: usize) -> Vec<Vec<f64>> {
    let n = 10usize;
    let mut w = vec![vec![0.0f64; n]; n];
    for (i, row) in w.iter_mut().enumerate() {
        row[i] = 0.2;
    }
    let edges: [(usize, usize, f64); 14] = [
        (0, 1, 0.80),
        (1, 2, 0.70),
        (1, 3, 0.60),
        (3, 4, 0.30),
        (4, 1, 0.20),
        (1, 5, 0.45),
        (4, 5, 0.75),
        (3, 6, 0.55),
        (5, 6, 0.90),
        (6, 7, 0.50),
        (7, 1, 0.40),
        (6, 8, 0.60),
        (8, 9, 0.50),
        (9, 0, 0.30),
    ];
    for (i, j, v) in edges {
        w[i][j] = v;
    }
    if apply_shortcuts && n_shortcuts > 0 {
        let mut added = 0usize;
        'outer: for jump in [2usize, 3] {
            let mut idx = 0usize;
            while idx < n.saturating_sub(jump) {
                if added >= n_shortcuts {
                    break 'outer;
                }
                let (i, j) = (idx, idx + jump);
                if w[i][j] < 0.01 {
                    w[i][j] = 0.35;
                    added += 1;
                }
                idx += 2;
            }
        }
    }
    w
}

/// Schmitt hysteresis gate `[0.35, 0.50]` (anti-chattering for cleavage/rupture).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchmittHysteresisGate {
    pub low: f64,
    pub high: f64,
    pub active: bool,
}

impl Default for SchmittHysteresisGate {
    fn default() -> Self {
        Self {
            low: SCHMITT_LOW_DEFAULT,
            high: SCHMITT_HIGH_DEFAULT,
            active: false,
        }
    }
}

impl SchmittHysteresisGate {
    pub fn step(&mut self, signal: f64) -> bool {
        if !self.active && signal >= self.high {
            self.active = true;
        } else if self.active && signal <= self.low {
            self.active = false;
        }
        self.active
    }
}

/// Extracts `|<ZZ>| = |P00 + P11 − P01 − P10|` from a quantum JSON payload.
///
/// Accepts the probability map at the top level or under `probabilities`,
/// `measurementProbabilities`, `result.probabilities`, `data.probabilities`.
/// Returns `None` when the 2-qubit keys are absent (Epistemic Negative).
pub fn parse_quantum_zz_correlation(payload: &Value) -> Option<f64> {
    let mut candidates: Vec<&Value> = vec![payload];
    for key in ["probabilities", "measurementProbabilities"] {
        if let Some(v) = payload.get(key) {
            candidates.push(v);
        }
    }
    for parent in ["result", "data"] {
        if let Some(v) = payload.get(parent).and_then(|p| p.get("probabilities")) {
            candidates.push(v);
        }
    }
    let probs = candidates
        .into_iter()
        .find(|c| c.is_object() && c.get("00").is_some() && c.get("11").is_some())?;
    let get = |k: &str| probs.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let (p00, p01, p10, p11) = (get("00"), get("01"), get("10"), get("11"));
    let total = p00 + p01 + p10 + p11;
    if total <= 1e-12 {
        return None;
    }
    let zz = (p00 + p11 - p01 - p10) / total;
    Some(clip01(zz.abs()))
}

/// Live bio-neuro telemetry; absent channels stay `None` (no synthetic noise).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BioNeuroTelemetry {
    pub dendritic_depth: Option<f64>,
    pub morphology_score: Option<f64>,
    pub ipr_dim_mean: Option<f64>,
    pub eff_dim_ratio_mean: Option<f64>,
    pub contract_drift: Option<f64>,
    pub kuramoto_r: Option<f64>,
    pub freud10d_kuramoto_triad: Option<f64>,
    pub nucleus_phases: Option<BTreeMap<String, f64>>,
    pub quantum_zz: Option<f64>,
    pub allen_ri_gain: Option<f64>,
    pub rem_latency_min: Option<f64>,
    pub soremp_count: Option<f64>,
    pub spindle_density: Option<f64>,
    pub pac_strength: Option<f64>,
    pub sleep_efficiency: Option<f64>,
}

impl BioNeuroTelemetry {
    /// Builds from a JSON object, preserving `None` for missing/invalid fields.
    pub fn from_json(data: &Value) -> Self {
        let opt = |key: &str| data.get(key).and_then(Value::as_f64);
        // Python `a or b`: a falsy 0.0 falls through to the second key.
        let kuramoto = match opt("omega_kuramoto_r") {
            Some(v) if v != 0.0 => Some(v),
            _ => opt("kuramoto_r"),
        };
        let nucleus_phases = data
            .get("nucleus_phases")
            .and_then(|v| v.as_object())
            .map(|m| {
                m.iter()
                    .filter_map(|(k, v)| v.as_f64().map(|f| (k.clone(), f)))
                    .collect()
            });
        Self {
            dendritic_depth: opt("dendritic_depth"),
            morphology_score: opt("morphology_score"),
            ipr_dim_mean: opt("ipr_dim_mean"),
            eff_dim_ratio_mean: opt("eff_dim_ratio_mean"),
            contract_drift: opt("contract_drift"),
            kuramoto_r: kuramoto,
            freud10d_kuramoto_triad: opt("freud10d_kuramoto_triad"),
            nucleus_phases,
            quantum_zz: opt("quantum_zz"),
            allen_ri_gain: opt("allen_ri_gain"),
            rem_latency_min: opt("rem_latency_min"),
            soremp_count: opt("soremp_count"),
            spindle_density: opt("spindle_density"),
            pac_strength: opt("pac_strength"),
            sleep_efficiency: opt("sleep_efficiency"),
        }
    }

    /// Epistemic Negative contract: names of channels without a reading.
    pub fn absent_fields(&self) -> Vec<String> {
        let mut absent = Vec::new();
        let mut push = |name: &str, missing: bool| {
            if missing {
                absent.push(name.to_string());
            }
        };
        push("dendritic_depth", self.dendritic_depth.is_none());
        push("morphology_score", self.morphology_score.is_none());
        push("ipr_dim_mean", self.ipr_dim_mean.is_none());
        push("eff_dim_ratio_mean", self.eff_dim_ratio_mean.is_none());
        push("contract_drift", self.contract_drift.is_none());
        push("kuramoto_r", self.kuramoto_r.is_none());
        push(
            "freud10d_kuramoto_triad",
            self.freud10d_kuramoto_triad.is_none(),
        );
        push("quantum_zz", self.quantum_zz.is_none());
        push("allen_ri_gain", self.allen_ri_gain.is_none());
        push("rem_latency_min", self.rem_latency_min.is_none());
        push("soremp_count", self.soremp_count.is_none());
        push("spindle_density", self.spindle_density.is_none());
        push("pac_strength", self.pac_strength.is_none());
        push("sleep_efficiency", self.sleep_efficiency.is_none());
        absent
    }
}

/// Serialized topology summary of the resolver.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BioNeuroSnapshot {
    pub nuclei: Vec<String>,
    pub spectral_norm_l2: f64,
    pub banach_target_l2: f64,
    pub banach_contractive: bool,
    pub structural_depth: f64,
    pub structural_morphology_score: f64,
    pub empirical_updates: u64,
}

/// Builds the contractive weight matrix from HCP 7-RSN + Freud10D + morphology.
#[derive(Debug, Clone)]
pub struct BioNeuroWeightResolver {
    pub nuclei: Vec<String>,
    pub rsn_profiles: BTreeMap<String, [f64; 7]>,
    pub local_depths: BTreeMap<String, f64>,
    pub freud10d_mapping: BTreeMap<String, usize>,
    pub target_l2: f64,
    pub apply_dendritic_shortcuts: bool,
    pub n_shortcuts: usize,
    pub w: Vec<Vec<f64>>,
    pub spectral_norm: f64,
    pub structural_depth: f64,
    pub structural_morphology_score: f64,
    pub empirical_updates: u64,
}

impl Default for BioNeuroWeightResolver {
    fn default() -> Self {
        let mut resolver = Self {
            nuclei: HCP_RSN_PROFILES
                .iter()
                .map(|(n, _)| n.to_string())
                .collect(),
            rsn_profiles: HCP_RSN_PROFILES
                .iter()
                .map(|(n, p)| (n.to_string(), *p))
                .collect(),
            local_depths: LOCAL_DENDRITIC_DEPTH
                .iter()
                .map(|(n, d)| (n.to_string(), *d))
                .collect(),
            freud10d_mapping: NUCLEUS_TO_FREUD10D_IDX
                .iter()
                .map(|(n, i)| (n.to_string(), *i))
                .collect(),
            target_l2: BANACH_TARGET_L2,
            apply_dendritic_shortcuts: true,
            n_shortcuts: 3,
            w: Vec::new(),
            spectral_norm: 0.0,
            structural_depth: 0.0,
            structural_morphology_score: 0.0,
            empirical_updates: 0,
        };
        resolver.rebuild_structural_matrix();
        resolver
    }
}

impl BioNeuroWeightResolver {
    /// Registers a new theoretical nucleus (e.g. bion, hawking, jung) and rebuilds W.
    pub fn register_nucleus(
        &mut self,
        name: &str,
        rsn_profile: [f64; 7],
        local_depth: f64,
        freud10d_idx: Option<usize>,
    ) {
        if !self.nuclei.iter().any(|n| n == name) {
            self.nuclei.push(name.to_string());
        }
        self.rsn_profiles.insert(name.to_string(), rsn_profile);
        self.local_depths.insert(name.to_string(), local_depth);
        if let Some(idx) = freud10d_idx {
            self.freud10d_mapping.insert(name.to_string(), idx);
        }
        self.rebuild_structural_matrix();
    }

    /// Rebuilds `W_contractive` (Banach-projected) from RSN/Freud10D/morphology.
    pub fn rebuild_structural_matrix(&mut self) -> &[Vec<f64>] {
        let freud_w = canonical_freud10d_matrix(self.apply_dendritic_shortcuts, self.n_shortcuts);
        let n = self.nuclei.len();
        let mean_depth = self
            .nuclei
            .iter()
            .map(|k| self.local_depths.get(k).copied().unwrap_or(1.50))
            .sum::<f64>()
            / n.max(1) as f64;

        let default_profile = [1.0 / 7.0; 7];
        let mut raw = vec![vec![0.0f64; n]; n];
        for (i, src) in self.nuclei.clone().iter().enumerate() {
            let r_src = self
                .rsn_profiles
                .get(src)
                .copied()
                .unwrap_or(default_profile);
            let d_src = self.local_depths.get(src).copied().unwrap_or(mean_depth);
            let atten = (-(d_src - 1.0).max(0.0) / mean_depth.max(0.5)).exp();
            let fi = self.freud10d_mapping.get(src).copied();
            for (j, dst) in self.nuclei.clone().iter().enumerate() {
                if i == j {
                    continue;
                }
                let r_dst = self
                    .rsn_profiles
                    .get(dst)
                    .copied()
                    .unwrap_or(default_profile);
                let sim = cosine(&r_src, &r_dst);
                let fj = self.freud10d_mapping.get(dst).copied();
                let freud_edge = match (fi, fj) {
                    (Some(a), Some(b)) if a < 10 && b < 10 => freud_w[a][b],
                    _ => 0.0,
                };
                let base = if sim > 0.0 { sim } else { 0.15 * freud_edge };
                raw[i][j] = base * atten * (1.0 + freud_edge);
            }
        }

        let (w, norm) = project_banach_ball(&raw, self.target_l2);
        self.structural_depth = graph_dendritic_depth(&w, 0.01);
        self.structural_morphology_score = graph_morphology_score(&w, 0.01);
        self.w = w;
        self.spectral_norm = norm;
        &self.w
    }

    /// Non-destructive dynamic gating (Kuramoto / tACS / dendritic_scan / |ZZ|).
    /// Never overwrites `self.w`; re-projects to preserve the Banach invariant.
    pub fn effective_matrix(&self, telemetry: Option<&BioNeuroTelemetry>) -> Vec<Vec<f64>> {
        let n = self.nuclei.len();
        let Some(tel) = telemetry else {
            return self.w.clone();
        };

        let mut coherence: Vec<f64> = Vec::new();
        if let Some(v) = tel.freud10d_kuramoto_triad {
            coherence.push(clip01(v));
        }
        if let Some(v) = tel.kuramoto_r {
            coherence.push(clip01(v));
        }
        if let Some(v) = tel.quantum_zz {
            coherence.push(clip01(v));
        }
        let global_phase_gain = if coherence.is_empty() {
            1.0
        } else {
            0.70 + 0.30 * (coherence.iter().sum::<f64>() / coherence.len() as f64)
        };

        let mut morph_gain = 1.0;
        if let Some(ms) = tel.morphology_score {
            morph_gain *= 0.80 + 0.20 * clip01(ms);
        }
        if let Some(drift) = tel.contract_drift {
            morph_gain *= 1.0 - 0.15 * clip01(drift);
        }

        let empty = BTreeMap::new();
        let phases = tel.nucleus_phases.as_ref().unwrap_or(&empty);
        let mut eff = vec![vec![0.0f64; n]; n];
        for i in 0..n {
            for j in 0..n {
                if i == j {
                    continue;
                }
                let src = &self.nuclei[i];
                let dst = &self.nuclei[j];
                let pair_phase = match (phases.get(src), phases.get(dst)) {
                    (Some(a), Some(b)) => 0.5 * (1.0 + (b - a).cos()),
                    _ => 1.0,
                };
                eff[i][j] = self.w[i][j] * global_phase_gain * morph_gain * pair_phase;
            }
        }
        project_banach_ball(&eff, self.target_l2).0
    }

    /// Dendritic coincidence gain (Aizenbud FCI × Allen RI × dendritic_scan).
    pub fn dendritic_coincidence_gain(&self, telemetry: Option<&BioNeuroTelemetry>) -> f64 {
        let Some(tel) = telemetry else {
            return 1.0;
        };
        let mut gain = 1.0;
        if let Some(ri) = tel.allen_ri_gain {
            gain *= ri.clamp(0.5, 1.5);
        }
        if let Some(eff_r) = tel.eff_dim_ratio_mean {
            gain *= 0.85 + 0.30 * clip01(eff_r);
        }
        (gain * 1e4).round() / 1e4
    }

    /// Conservative empirical update from co-variations, then re-project.
    /// Each item: `{"source", "target", "corr_abs"|"r2"|"mi"}`.
    pub fn update_from_empirical_coupling(
        &mut self,
        empirical_pairs: &[Value],
        learning_rate: f64,
    ) -> f64 {
        let idx = |name: &str| self.nuclei.iter().position(|n| n == name);
        let lr = learning_rate.clamp(0.01, 0.5);
        let mut updated = self.w.clone();
        let mut changed = false;
        for item in empirical_pairs {
            let src = item.get("source").and_then(Value::as_str).unwrap_or("");
            let dst = item.get("target").and_then(Value::as_str).unwrap_or("");
            let (Some(i), Some(j)) = (idx(src), idx(dst)) else {
                continue;
            };
            if src == dst {
                continue;
            }
            let strength = item
                .get("corr_abs")
                .and_then(Value::as_f64)
                .or_else(|| item.get("r2").and_then(Value::as_f64))
                .or_else(|| {
                    item.get("mi")
                        .and_then(Value::as_f64)
                        .map(|mi| (mi / 2.0).tanh())
                });
            let Some(strength) = strength else {
                continue;
            };
            let target = clip01(strength);
            updated[i][j] = (1.0 - lr) * updated[i][j] + lr * target;
            changed = true;
        }
        if changed {
            let (w, norm) = project_banach_ball(&updated, self.target_l2);
            self.structural_depth = graph_dendritic_depth(&w, 0.01);
            self.structural_morphology_score = graph_morphology_score(&w, 0.01);
            self.w = w;
            self.spectral_norm = norm;
            self.empirical_updates += 1;
        }
        self.spectral_norm
    }

    /// Serializable topology summary.
    pub fn snapshot(&self) -> BioNeuroSnapshot {
        BioNeuroSnapshot {
            nuclei: self.nuclei.clone(),
            spectral_norm_l2: (self.spectral_norm * 1e6).round() / 1e6,
            banach_target_l2: self.target_l2,
            banach_contractive: self.spectral_norm <= self.target_l2 + 1e-6,
            structural_depth: (self.structural_depth * 1e4).round() / 1e4,
            structural_morphology_score: (self.structural_morphology_score * 1e4).round() / 1e4,
            empirical_updates: self.empirical_updates,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spectral_projection_contractive() {
        let m = vec![vec![2.0, 0.0], vec![0.0, 2.0]];
        let (w, norm) = project_banach_ball(&m, 0.85);
        assert!(norm <= 0.85 + 1e-9);
        let re = spectral_norm_l2(&w, 32);
        assert!(re <= 0.85 + 1e-6, "re-measured {re}");
    }

    #[test]
    fn test_resolver_default_banach_and_depth() {
        let r = BioNeuroWeightResolver::default();
        assert_eq!(r.nuclei.len(), 8);
        assert!(r.spectral_norm <= 0.85 + 1e-6);
        assert!(r.structural_depth >= 1.0);
        assert!((0.0..=1.0).contains(&r.structural_morphology_score));
        let snap = r.snapshot();
        assert!(snap.banach_contractive);
    }

    #[test]
    fn test_schmitt_hysteresis_band() {
        let mut g = SchmittHysteresisGate::default();
        assert!(!g.step(0.49));
        assert!(g.step(0.50));
        assert!(g.step(0.40));
        assert!(!g.step(0.35));
        assert!(!g.step(0.30));
    }

    #[test]
    fn test_zz_correlation_parsing() {
        let payload = serde_json::json!({
            "probabilities": {"00": 0.45, "01": 0.05, "10": 0.05, "11": 0.45}
        });
        let zz = parse_quantum_zz_correlation(&payload).unwrap();
        assert!((zz - 0.8).abs() < 1e-9);
        let nested = serde_json::json!({
            "result": {"probabilities": {"00": 0.5, "01": 0.0, "10": 0.0, "11": 0.5}}
        });
        assert!((parse_quantum_zz_correlation(&nested).unwrap() - 1.0).abs() < 1e-9);
        assert!(parse_quantum_zz_correlation(&serde_json::json!({})).is_none());
    }

    #[test]
    fn test_telemetry_absent_fields() {
        let tel = BioNeuroTelemetry::from_json(&serde_json::json!({"kuramoto_r": 0.9}));
        assert_eq!(tel.kuramoto_r, Some(0.9));
        assert!(tel.absent_fields().contains(&"quantum_zz".to_string()));
        assert!(!tel.absent_fields().contains(&"kuramoto_r".to_string()));
    }

    #[test]
    fn test_effective_matrix_preserves_invariant() {
        let r = BioNeuroWeightResolver::default();
        let tel = BioNeuroTelemetry {
            kuramoto_r: Some(0.9),
            morphology_score: Some(0.8),
            quantum_zz: Some(0.7),
            ..Default::default()
        };
        let eff = r.effective_matrix(Some(&tel));
        assert!(spectral_norm_l2(&eff, 32) <= 0.85 + 1e-4);
    }
}
