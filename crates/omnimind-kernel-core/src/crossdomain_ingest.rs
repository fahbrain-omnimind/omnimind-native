// SPDX-License-Identifier: Apache-2.0
//! Native Rust P0 cross-domain ingestion, D12/D13/D15/D27/Q19 projections,
//! trit gate (+1/0/-1), and M-Lattice modulation producer.
//!
//! Covers `gravitational-wave-autoencoders` (`gw_strain`) and
//! `quantum-anomaly-detection-lhc` (`qml_latent`) in deterministic `f64`,
//! preserving the epistemic negativity contract (absent/corrupt -> 0/MU or -1,
//! never synthetic noise).

use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

pub const KAPPA_MOD: f64 = 1e-6;
pub const Q_SI: f64 = 1.0;
pub const A_TERMO: f64 = 0.25;
pub const DELTA_CR_SATURATION: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReadingScale {
    SensorialD12_12,
    MaterialId,
    HomeostasisD12_08,
    Relational,
    Symbolic,
    InrcIntegration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TritSignal {
    Pos = 1,
    Mu = 0,
    Neg = -1,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DodecatriadProjection {
    pub d12: [f64; 12],
    pub d13: [f64; 13],
    pub d15: [f64; 15],
    pub d27: [f64; 27],
    pub q19: [f64; 19],
    pub activity: f64,
    pub coverage: f64,
    pub signal: TritSignal,
    pub mu_reason: Option<String>,
    pub scale: ReadingScale,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MLatticeModulation {
    pub events_count: u64,
    pub delta_wear_total: f64,
    pub delta_thermal_total: f64,
    pub delta_cr_diffusion: f64,
    pub strain_h: f64,
    pub trit: i8,
    pub scale: ReadingScale,
    pub source_family: String,
    pub mu_reason: Option<String>,
}

/// Twin-prime bootstrap projection `Q19 = norm_L1(|W(19×42) · [D15; D27]|)`.
pub fn project_q19(d15: &[f64; 15], d27: &[f64; 27]) -> [f64; 19] {
    let mut concat = [0.0f64; 42];
    concat[..15].copy_from_slice(d15);
    concat[15..42].copy_from_slice(d27);

    let mut raw = [0.0f64; 19];
    let mut l1 = 0.0f64;
    for (i, out) in raw.iter_mut().enumerate() {
        let mut acc = 0.0f64;
        for (j, &x) in concat.iter().enumerate() {
            // Product-frequency sine kernel over prime 43: full rank (19) instead of rank-2 additive phase.
            let w = (2.0 * PI * ((i + 1) as f64) * ((j + 1) as f64) * 17.0 / 43.0).sin();
            acc += w * x;
        }
        let v = acc.abs();
        *out = v;
        l1 += v;
    }
    if l1 > 1e-12 {
        for out in &mut raw {
            *out /= l1;
        }
    }
    raw
}

fn assemble_projection(
    d12: [f64; 12],
    boundary: f64,
    lateral: [f64; 3],
    phi15: [f64; 15],
    coverage: f64,
    scale: ReadingScale,
) -> DodecatriadProjection {
    let mut d13 = [0.0f64; 13];
    d13[..12].copy_from_slice(&d12);
    d13[12] = boundary;

    let mut d15 = [0.0f64; 15];
    d15[..12].copy_from_slice(&d12);
    d15[12..15].copy_from_slice(&lateral);

    let mut d27 = [0.0f64; 27];
    d27[..12].copy_from_slice(&d12);
    d27[12..27].copy_from_slice(&phi15);

    let q19 = project_q19(&d15, &d27);
    let activity = q19.iter().copied().fold(0.0f64, f64::max);
    let (signal, mu_reason) = if coverage <= 0.0 {
        (TritSignal::Neg, Some("zero_coverage".to_string()))
    } else if coverage < 0.85 {
        (TritSignal::Mu, Some("partial_coverage".to_string()))
    } else {
        (TritSignal::Pos, None)
    };

    DodecatriadProjection {
        d12,
        d13,
        d15,
        d27,
        q19,
        activity,
        coverage,
        signal,
        mu_reason,
        scale,
    }
}

/// Goertzel power at frequency `freq_hz` over `samples`.
fn goertzel_power(samples: &[f64], freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let n = samples.len();
    if n == 0 || sample_rate_hz <= 0.0 {
        return 0.0;
    }
    let omega = 2.0 * PI * freq_hz / sample_rate_hz;
    let coeff = 2.0 * omega.cos();
    let mut s_prev = 0.0f64;
    let mut s_prev2 = 0.0f64;
    for &x in samples {
        let s = x + coeff * s_prev - s_prev2;
        s_prev2 = s_prev;
        s_prev = s;
    }
    let p = s_prev2 * s_prev2 + s_prev * s_prev - coeff * s_prev * s_prev2;
    (p.max(0.0)) / (n as f64)
}

/// Extracts `gw_strain` features (`fabricioslv/gravitational-wave-autoencoders`) -> D12..Q19.
pub fn extract_gw_strain(samples: &[f64], sample_rate_hz: f64) -> DodecatriadProjection {
    if samples.len() < 32 || sample_rate_hz <= 60.0 || !samples.iter().all(|v| v.is_finite()) {
        return DodecatriadProjection {
            d12: [0.0; 12],
            d13: [0.0; 13],
            d15: [0.0; 15],
            d27: [0.0; 27],
            q19: [0.0; 19],
            activity: 0.0,
            coverage: 0.0,
            signal: TritSignal::Neg,
            mu_reason: Some("invalid_or_short_gw_samples".to_string()),
            scale: ReadingScale::SensorialD12_12,
        };
    }

    let n = samples.len() as f64;
    let mean = samples.iter().sum::<f64>() / n;
    let mut sq = 0.0f64;
    let mut quartic = 0.0f64;
    let mut peak = 0.0f64;
    for &x in samples {
        let c = x - mean;
        let c2 = c * c;
        sq += c2;
        quartic += c2 * c2;
        peak = peak.max(c.abs());
    }
    let rms = (sq / n).sqrt();
    let boundary = if peak > 1e-12 {
        (1.0 - rms / peak).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let kurt = if sq > 1e-12 {
        (quartic / n) / ((sq / n) * (sq / n))
    } else {
        0.0
    };
    let mid = samples.len() / 2;
    let e_left: f64 = samples[..mid].iter().map(|x| x * x).sum();
    let e_right: f64 = samples[mid..].iter().map(|x| x * x).sum();
    let asym = if e_left + e_right > 1e-12 {
        ((e_left - e_right) / (e_left + e_right)).abs().clamp(0.0, 1.0)
    } else {
        0.0
    };
    let lateral = [
        (rms / 0.5).clamp(0.0, 1.0),
        (kurt / (kurt + 3.0)).clamp(0.0, 1.0),
        asym,
    ];

    let f_min = 30.0f64;
    let f_max = (sample_rate_hz * 0.48).max(60.0);
    let mut d12 = [0.0f64; 12];
    let mut max_band = 1e-12f64;
    for (b, slot) in d12.iter_mut().enumerate() {
        let frac = (b as f64 + 0.5) / 12.0;
        let freq = f_min * (f_max / f_min).powf(frac);
        let val = (1.0 + goertzel_power(samples, freq, sample_rate_hz)).ln();
        *slot = val;
        max_band = max_band.max(val);
    }
    for slot in &mut d12 {
        *slot /= max_band;
    }

    let mut phi15 = [0.0f64; 15];
    let win = (samples.len() / 15).max(1);
    for (i, slot) in phi15.iter_mut().enumerate() {
        let start = i * win;
        let end = if i == 14 { samples.len() } else { ((i + 1) * win).min(samples.len()) };
        if end > start && rms > 1e-12 {
            let sub_sq: f64 = samples[start..end].iter().map(|x| (x - mean) * (x - mean)).sum();
            let sub_rms = (sub_sq / (end - start) as f64).sqrt();
            *slot = (sub_rms / rms).clamp(0.0, 3.0) / 3.0;
        }
    }

    assemble_projection(d12, boundary, lateral, phi15, 1.0, ReadingScale::SensorialD12_12)
}

/// Extracts `qml_latent` features (`fabricioslv/quantum-anomaly-detection-lhc`) -> D12..Q19.
pub fn extract_qml_latent(v0: &[f64], v1: &[f64]) -> DodecatriadProjection {
    if v0.is_empty()
        || v0.len() != v1.len()
        || !v0.iter().all(|v| v.is_finite())
        || !v1.iter().all(|v| v.is_finite())
    {
        return DodecatriadProjection {
            d12: [0.0; 12],
            d13: [0.0; 13],
            d15: [0.0; 15],
            d27: [0.0; 27],
            q19: [0.0; 19],
            activity: 0.0,
            coverage: 0.0,
            signal: TritSignal::Neg,
            mu_reason: Some("invalid_qml_latent_pair".to_string()),
            scale: ReadingScale::Relational,
        };
    }
    let n = v0.len() as f64;
    let a0 = v0.iter().map(|x| x * x).sum::<f64>().sqrt();
    let a1 = v1.iter().map(|x| x * x).sum::<f64>().sqrt();
    let boundary = if a0 + a1 > 1e-12 {
        ((a0 - a1).abs() / (a0 + a1)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let diff_norm = v0
        .iter()
        .zip(v1.iter())
        .map(|(x, y)| (x - y) * (x - y))
        .sum::<f64>()
        .sqrt();
    let sep = if a0 + a1 > 1e-12 {
        (diff_norm / (a0 + a1)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let eta0 = (3.0 * v0.iter().sum::<f64>() / n).clamp(-3.9, 3.9);
    let eta1 = (3.0 * v1.iter().sum::<f64>() / n).clamp(-3.9, 3.9);
    let lateral = [
        (a0 / (a0 + 1.0)).clamp(0.0, 1.0),
        ((eta0 - eta1).abs() / 7.8).clamp(0.0, 1.0),
        sep,
    ];

    let mut d12 = [0.0f64; 12];
    for i in 0..12 {
        let x0 = v0[i % v0.len()].abs();
        let x1 = v1[i % v1.len()].abs();
        d12[i] = ((x0 + x1) * 0.5).tanh();
    }
    let mut phi15 = [0.0f64; 15];
    for i in 0..15 {
        let idx = i % v0.len();
        let theta = PI * v0[idx].clamp(-1.0, 1.0);
        phi15[i] = 0.5 * (1.0 + theta.cos());
    }

    assemble_projection(d12, boundary, lateral, phi15, 1.0, ReadingScale::Relational)
}

/// Builds an `M_Lattice` modulation event compatible with `workspace.rs::m_lattice_cosmic_modulation_latest.json`.
pub fn build_m_lattice_modulation(
    proj: &DodecatriadProjection,
    events_count: u64,
    source_family: &str,
) -> MLatticeModulation {
    let (wear, thermal, cr) = if proj.signal == TritSignal::Pos {
        let w = KAPPA_MOD * proj.activity * Q_SI;
        let t = w * A_TERMO;
        let c = (w * 1e-12).tanh() * DELTA_CR_SATURATION;
        (w, t, c)
    } else {
        (0.0, 0.0, 0.0)
    };
    MLatticeModulation {
        events_count,
        delta_wear_total: wear,
        delta_thermal_total: thermal,
        delta_cr_diffusion: cr,
        strain_h: proj.activity,
        trit: proj.signal as i8,
        scale: proj.scale,
        source_family: source_family.to_string(),
        mu_reason: proj.mu_reason.clone(),
    }
}

fn invalid_projection(scale: ReadingScale, reason: &str) -> DodecatriadProjection {
    DodecatriadProjection {
        d12: [0.0; 12],
        d13: [0.0; 13],
        d15: [0.0; 15],
        d27: [0.0; 27],
        q19: [0.0; 19],
        activity: 0.0,
        coverage: 0.0,
        signal: TritSignal::Neg,
        mu_reason: Some(reason.to_string()),
        scale,
    }
}

/// Extracts `neuro_brain_rsn` features (fMRI/EEG/HCP 7-RSN signals) -> D12..Q19.
pub fn extract_neuro_brain_rsn(rsn_signals: &[f64]) -> DodecatriadProjection {
    if rsn_signals.len() < 7 || !rsn_signals.iter().all(|v| v.is_finite()) {
        return invalid_projection(ReadingScale::Relational, "invalid_or_short_neuro_rsn");
    }
    let n = rsn_signals.len() as f64;
    // Compute the mean and variance on the scaled values v / max_abs so large
    // finite inputs (e.g. 1e200) do not overflow the squared deviations to
    // Inf/NaN before normalization.
    let max_abs = rsn_signals.iter().map(|v| v.abs()).fold(0.0f64, f64::max).max(1e-12);
    let scaled: Vec<f64> = rsn_signals.iter().map(|v| v / max_abs).collect();
    let mean = scaled.iter().sum::<f64>() / n;
    let var = scaled.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n;
    let std = var.sqrt();
    let boundary = (std / max_abs).clamp(0.0, 1.0);
    let lateral = [
        (mean.abs()).clamp(0.0, 1.0),
        boundary,
        (rsn_signals.first().copied().unwrap_or(0.0) - rsn_signals.last().copied().unwrap_or(0.0))
            .abs()
            .min(max_abs)
            / max_abs,
    ];
    let mut d12 = [0.0f64; 12];
    for (i, slot) in d12.iter_mut().enumerate() {
        *slot = (rsn_signals[i % rsn_signals.len()].abs() / max_abs).clamp(0.0, 1.0);
    }
    let mut phi15 = [0.0f64; 15];
    for (i, slot) in phi15.iter_mut().enumerate() {
        let a = rsn_signals[i % rsn_signals.len()];
        let b = rsn_signals[(i + 1) % rsn_signals.len()];
        *slot = (0.5 + 0.5 * ((a - b) / max_abs).tanh()).clamp(0.0, 1.0);
    }
    assemble_projection(d12, boundary, lateral, phi15, 1.0, ReadingScale::Relational)
}

/// Extracts `cellular_spatial` features (BICAN/CODEX/Visium densities + entropy) -> D12..Q19.
pub fn extract_cellular_spatial(
    densities: &[f64],
    neighbor_entropy: f64,
    metabolic_ratio: f64,
) -> DodecatriadProjection {
    if densities.is_empty()
        || !densities.iter().all(|v| v.is_finite() && *v >= 0.0)
        || !neighbor_entropy.is_finite()
        || !metabolic_ratio.is_finite()
    {
        return invalid_projection(ReadingScale::HomeostasisD12_08, "invalid_cellular_spatial");
    }
    let max_d = densities.iter().copied().fold(0.0f64, f64::max).max(1e-12);
    // Normalize before summing so large densities (e.g. 1e308) cannot
    // overflow the mean to Inf/NaN.
    let mean_d = densities
        .iter()
        .map(|v| v / max_d)
        .sum::<f64>()
        / (densities.len() as f64);
    let boundary = neighbor_entropy.clamp(0.0, 1.0);
    let lateral = [
        mean_d.clamp(0.0, 1.0),
        boundary,
        metabolic_ratio.clamp(0.0, 1.0),
    ];
    let mut d12 = [0.0f64; 12];
    for (i, slot) in d12.iter_mut().enumerate() {
        *slot = (densities[i % densities.len()] / max_d).clamp(0.0, 1.0);
    }
    let mut phi15 = [0.0f64; 15];
    for (i, slot) in phi15.iter_mut().enumerate() {
        let d = densities[i % densities.len()] / max_d;
        *slot = (0.5 * d + 0.3 * boundary + 0.2 * metabolic_ratio.clamp(0.0, 1.0)).clamp(0.0, 1.0);
    }
    assemble_projection(d12, boundary, lateral, phi15, 1.0, ReadingScale::HomeostasisD12_08)
}

/// Extracts `morphological_dendritic` features (`dendritic_scan` / `bio_neuro`) -> D12..Q19.
pub fn extract_morphological_dendritic(
    branch_depths: &[f64],
    morphology_score: f64,
    twonn_dim: f64,
) -> DodecatriadProjection {
    if branch_depths.is_empty()
        || !branch_depths.iter().all(|v| v.is_finite() && *v >= 0.0)
        || !morphology_score.is_finite()
        || !twonn_dim.is_finite()
    {
        return invalid_projection(ReadingScale::Symbolic, "invalid_morphological_dendritic");
    }
    let max_b = branch_depths.iter().copied().fold(0.0f64, f64::max).max(1e-12);
    // Normalize before summing so large depths (e.g. 1e308) cannot overflow
    // the mean to Inf/NaN.
    let mean_b = branch_depths
        .iter()
        .map(|v| v / max_b)
        .sum::<f64>()
        / (branch_depths.len() as f64);
    let boundary = morphology_score.clamp(0.0, 1.0);
    let twonn_norm = (twonn_dim / 16.0).clamp(0.0, 1.0);
    let lateral = [
        mean_b.clamp(0.0, 1.0),
        boundary,
        twonn_norm,
    ];
    let mut d12 = [0.0f64; 12];
    for (i, slot) in d12.iter_mut().enumerate() {
        *slot = (branch_depths[i % branch_depths.len()] / max_b).clamp(0.0, 1.0);
    }
    let mut phi15 = [0.0f64; 15];
    for (i, slot) in phi15.iter_mut().enumerate() {
        let b = branch_depths[i % branch_depths.len()] / max_b;
        *slot = (0.4 * b + 0.4 * boundary + 0.2 * twonn_norm).clamp(0.0, 1.0);
    }
    assemble_projection(d12, boundary, lateral, phi15, 1.0, ReadingScale::Symbolic)
}

/// Dimensões contratuais da Malha Psicanalítica 464D (368 clínicos + 96 regulatórios).
pub const MESH_CLINICAL_DIM: usize = 368;
pub const MESH_REGULATORY_DIM: usize = 96;
pub const MESH_464_TOTAL_DIM: usize = MESH_CLINICAL_DIM + MESH_REGULATORY_DIM;

/// Homologous 15-block projection into all 9 clinical networks + 6 regulatory blocks of Mesh 464D
/// (`Freud`, `Ferenczi`, `Klein`, `Winnicott`, `Dolto`, `Lacan`, `Groddeck`, `NasioPain`, `NasioRev` + Reg).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mesh464HomologousProfile {
    pub freud: f64,
    pub ferenczi: f64,
    pub klein: f64,
    pub winnicott: f64,
    pub dolto: f64,
    pub lacan: f64,
    pub groddeck: f64,
    pub nasio_pain: f64,
    pub nasio_rev: f64,
    pub reg_uncertainty: f64,
    pub reg_conflict: f64,
    pub reg_fatigue: f64,
    pub reg_relief: f64,
    pub reg_confab_alarm: f64,
    pub reg_social_val: f64,
    pub scale: ReadingScale,
    pub signal: TritSignal,
}

impl Mesh464HomologousProfile {
    /// Expande os 15 blocos homólogos no vetor completo de 464 dimensões
    /// (`[0..368]` = 9 redes clínicas: Freud 48 + 8×40; `[368..464]` = 6 blocos regulatórios × 16).
    pub fn to_464d_vector(&self) -> [f64; MESH_464_TOTAL_DIM] {
        let mut out = [0.0f64; MESH_464_TOTAL_DIM];
        let clinical_blocks: [(usize, f64); 9] = [
            (48, self.freud),
            (40, self.ferenczi),
            (40, self.klein),
            (40, self.winnicott),
            (40, self.dolto),
            (40, self.lacan),
            (40, self.groddeck),
            (40, self.nasio_pain),
            (40, self.nasio_rev),
        ];
        let mut offset = 0usize;
        for (len, val) in clinical_blocks {
            let clean = if val.is_finite() { val.clamp(0.0, 1.0) } else { 0.0 };
            for slot in &mut out[offset..offset + len] {
                *slot = clean;
            }
            offset += len;
        }
        debug_assert_eq!(offset, MESH_CLINICAL_DIM);
        let reg_blocks = [
            self.reg_uncertainty,
            self.reg_conflict,
            self.reg_fatigue,
            self.reg_relief,
            self.reg_confab_alarm,
            self.reg_social_val,
        ];
        for val in reg_blocks {
            let clean = if val.is_finite() { val.clamp(0.0, 1.0) } else { 0.0 };
            for slot in &mut out[offset..offset + 16] {
                *slot = clean;
            }
            offset += 16;
        }
        debug_assert_eq!(offset, MESH_464_TOTAL_DIM);
        out
    }
}

/// White-box per-turn attribution trace for `project_to_mesh_464`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectedMeshTrace {
    pub q19_input: [f64; 19],
    pub d15_input: [f64; 15],
    pub profile: Mesh464HomologousProfile,
    pub delta_freud: f64,
    pub delta_ferenczi: f64,
    pub delta_dolto: f64,
    pub delta_conflict: f64,
}

/// Projects `DodecatriadProjection` to Mesh 464D and computes per-turn deltas vs. `prev`.
pub fn project_to_mesh_464_with_trace(
    proj: &DodecatriadProjection,
    prev: Option<&Mesh464HomologousProfile>,
) -> ProjectedMeshTrace {
    let profile = project_to_mesh_464(proj);
    let (df, dfe, dd, dc) = match prev {
        Some(p) => (
            profile.freud - p.freud,
            profile.ferenczi - p.ferenczi,
            profile.dolto - p.dolto,
            profile.reg_conflict - p.reg_conflict,
        ),
        None => (0.0, 0.0, 0.0, 0.0),
    };
    ProjectedMeshTrace {
        q19_input: proj.q19,
        d15_input: proj.d15,
        profile,
        delta_freud: df,
        delta_ferenczi: dfe,
        delta_dolto: dd,
        delta_conflict: dc,
    }
}

/// Projects any `DodecatriadProjection` (`neuro/brain`, `cellular`, `morphological`, `gw_strain`, `qml_latent`)
/// homologously across all 15 blocks of `SovereignPsychoanalyticMesh` (464D).
pub fn project_to_mesh_464(proj: &DodecatriadProjection) -> Mesh464HomologousProfile {
    let q = &proj.q19;
    let d15 = &proj.d15;
    Mesh464HomologousProfile {
        freud: ((q[0] + q[1]) * 3.5).clamp(0.0, 1.0),
        ferenczi: ((q[2] + q[3]) * 3.5).clamp(0.0, 1.0),
        klein: ((q[4] + q[5]) * 3.5).clamp(0.0, 1.0),
        winnicott: ((q[6] + q[7]) * 3.5).clamp(0.0, 1.0),
        dolto: ((q[8] + q[9]) * 3.5).clamp(0.0, 1.0),
        lacan: ((q[10] + q[11]) * 3.5).clamp(0.0, 1.0),
        groddeck: ((q[12] + q[13]) * 3.5).clamp(0.0, 1.0),
        nasio_pain: ((q[14] + q[15]) * 3.5).clamp(0.0, 1.0),
        nasio_rev: ((q[16] + q[17] + q[18]) * 2.5).clamp(0.0, 1.0),
        reg_uncertainty: d15[9].clamp(0.0, 1.0),
        reg_conflict: d15[10].clamp(0.0, 1.0),
        reg_fatigue: d15[11].clamp(0.0, 1.0),
        reg_relief: d15[12].clamp(0.0, 1.0),
        reg_confab_alarm: d15[13].clamp(0.0, 1.0),
        reg_social_val: d15[14].clamp(0.0, 1.0),
        scale: proj.scale,
        signal: proj.signal,
    }
}

/// Open, extensible taxonomy of external/user-coupled knowledge domains mapped onto Mesh 464D.
/// Uses domain-theoretic mesh semantics rather than historical development phase names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum KnowledgeDomainKind {
    AstrophysicalDynamics,
    BiologicalCellular,
    NeuroConnectome,
    MorphologicalDendritic,
    SymbolicTelemetry,
    Custom(String),
}

/// Normalized input packet from any external knowledge domain or user-coupled activity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgeDomainSignal {
    pub domain: KnowledgeDomainKind,
    /// Domain observables (arbitrary length >= 1; normalized internally against peak magnitude).
    pub observables: Vec<f64>,
    /// Epistemic novelty in [0, 1].
    pub novelty: f64,
    /// Structural coherence / predictability in [0, 1].
    pub coherence: f64,
    /// Contradiction or prediction-error density in [0, 1].
    pub contradiction_density: f64,
    /// Processing / compute / latency cost in [0, 1] (feeds 2nd-order load `u(t)`).
    pub processing_cost: f64,
}

/// Unified output coupling any knowledge domain to Mesh 464D + epistemic reward/cost balance.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgeDomainCoupling {
    pub domain: KnowledgeDomainKind,
    pub projection: DodecatriadProjection,
    pub mesh_464: Mesh464HomologousProfile,
    /// Epistemic satisfaction / curiosity reward in [0, 1].
    pub epistemic_reward: f64,
    /// Processing cost in [0, 1].
    pub processing_cost: f64,
    /// Net symbolic drive `epistemic_reward - 0.5 * processing_cost` clamped to [-1, 1].
    pub net_symbolic_drive: f64,
}

/// Open, scalable adapter projecting any `KnowledgeDomainSignal` into D12..Q19, Mesh 464D,
/// and the reward/satisfaction vs. processing-cost balance consumed by the 2nd-order loop.
pub fn ingest_knowledge_domain(sig: &KnowledgeDomainSignal) -> KnowledgeDomainCoupling {
    let invalid = sig.observables.is_empty()
        || !sig.observables.iter().all(|v| v.is_finite())
        || !sig.novelty.is_finite()
        || !sig.coherence.is_finite()
        || !sig.contradiction_density.is_finite()
        || !sig.processing_cost.is_finite();

    if invalid {
        let projection = invalid_projection(ReadingScale::Symbolic, "invalid_knowledge_domain_signal");
        let mesh_464 = project_to_mesh_464(&projection);
        return KnowledgeDomainCoupling {
            domain: sig.domain.clone(),
            projection,
            mesh_464,
            epistemic_reward: 0.0,
            processing_cost: 1.0,
            net_symbolic_drive: -0.5,
        };
    }

    let max_abs = sig
        .observables
        .iter()
        .map(|v| v.abs())
        .fold(0.0f64, f64::max)
        .max(1e-12);
    let nov = sig.novelty.clamp(0.0, 1.0);
    let coh = sig.coherence.clamp(0.0, 1.0);
    let con = sig.contradiction_density.clamp(0.0, 1.0);
    let cost = sig.processing_cost.clamp(0.0, 1.0);

    let mut d12 = [0.0f64; 12];
    for (i, slot) in d12.iter_mut().enumerate() {
        let obs_norm = (sig.observables[i % sig.observables.len()].abs() / max_abs).clamp(0.0, 1.0);
        *slot = (0.5 * obs_norm + 0.3 * coh + 0.2 * nov).clamp(0.0, 1.0);
    }
    let mut phi15 = [0.0f64; 15];
    for (i, slot) in phi15.iter_mut().enumerate() {
        let obs_norm = (sig.observables[i % sig.observables.len()].abs() / max_abs).clamp(0.0, 1.0);
        *slot = (0.4 * obs_norm + 0.35 * nov + 0.25 * con).clamp(0.0, 1.0);
    }

    let scale = match sig.domain {
        KnowledgeDomainKind::BiologicalCellular => ReadingScale::HomeostasisD12_08,
        KnowledgeDomainKind::NeuroConnectome => ReadingScale::Relational,
        _ => ReadingScale::Symbolic,
    };

    let projection = assemble_projection(d12, coh, [nov, coh, con], phi15, 1.0, scale);
    let mesh_464 = project_to_mesh_464(&projection);
    let epistemic_reward = (0.45 * nov + 0.35 * coh + 0.20 * (1.0 - con * 0.5)).clamp(0.0, 1.0);
    let net_symbolic_drive = (epistemic_reward - 0.5 * cost).clamp(-1.0, 1.0);

    KnowledgeDomainCoupling {
        domain: sig.domain.clone(),
        projection,
        mesh_464,
        epistemic_reward,
        processing_cost: cost,
        net_symbolic_drive,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gw_strain_produces_l1_normalized_q19_and_positive_gate() {
        let samples: Vec<f64> = (0..512)
            .map(|i| (2.0 * PI * 120.0 * (i as f64) / 2048.0).sin() * 0.4)
            .collect();
        let proj = extract_gw_strain(&samples, 2048.0);
        assert_eq!(proj.signal, TritSignal::Pos);
        let l1: f64 = proj.q19.iter().sum();
        assert!((l1 - 1.0).abs() < 1e-12);
        let mlat = build_m_lattice_modulation(&proj, 64, "gw_strain");
        assert_eq!(mlat.trit, 1);
        assert!(mlat.delta_wear_total > 0.0);
    }

    #[test]
    fn corrupt_or_empty_input_gates_negative_and_zeroes_deltas() {
        let proj = extract_gw_strain(&[f64::NAN; 64], 2048.0);
        assert_eq!(proj.signal, TritSignal::Neg);
        let mlat = build_m_lattice_modulation(&proj, 1, "gw_strain");
        assert_eq!(mlat.trit, -1);
        assert_eq!(mlat.delta_wear_total, 0.0);
        assert_eq!(mlat.delta_thermal_total, 0.0);
    }

    #[test]
    fn qml_latent_pair_projects_and_normalizes() {
        let v0 = vec![0.1, -0.4, 0.7, -0.2, 0.5, 0.3, -0.6, 0.2];
        let v1 = vec![-0.2, 0.3, -0.5, 0.1, -0.4, 0.2, 0.5, -0.1];
        let proj = extract_qml_latent(&v0, &v1);
        assert_eq!(proj.signal, TritSignal::Pos);
        let l1: f64 = proj.q19.iter().sum();
        assert!((l1 - 1.0).abs() < 1e-12);
    }

    #[test]
    fn neuro_and_cell_extrema_do_not_overflow() {
        let neuro = extract_neuro_brain_rsn(&[1e200, -1e200, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert!(neuro.activity.is_finite(), "activity = {}", neuro.activity);
        assert!(neuro.d12.iter().all(|v| v.is_finite()));
        assert!(neuro.q19.iter().all(|v| v.is_finite()));
        assert!(neuro.signal != TritSignal::Neg || neuro.mu_reason.is_some());

        let cell = extract_cellular_spatial(&[1e308, 1e308], 0.5, 0.5);
        assert!(cell.activity.is_finite(), "activity = {}", cell.activity);
        assert!(cell.d12.iter().all(|v| v.is_finite()));

        let morph = extract_morphological_dendritic(&[1e308, 1e308], 0.5, 0.5);
        assert!(morph.activity.is_finite(), "activity = {}", morph.activity);
        assert!(morph.q19.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn neuro_cellular_morphological_map_homologously_to_all_15_mesh_blocks() {
        let neuro = extract_neuro_brain_rsn(&[0.4, 0.7, 0.2, 0.9, 0.5, 0.3, 0.8]);
        let cell = extract_cellular_spatial(&[12.0, 25.0, 18.0, 9.0], 0.65, 0.72);
        let morph = extract_morphological_dendritic(&[2.0, 4.0, 6.0, 3.0], 0.81, 5.4);
        for proj in [&neuro, &cell, &morph] {
            assert_eq!(proj.signal, TritSignal::Pos);
            let m464 = project_to_mesh_464(proj);
            assert!(m464.freud >= 0.0 && m464.freud <= 1.0);
            assert!(m464.groddeck >= 0.0 && m464.groddeck <= 1.0);
            assert!(m464.nasio_pain >= 0.0 && m464.nasio_pain <= 1.0);
            assert!(m464.nasio_rev >= 0.0 && m464.nasio_rev <= 1.0);
        }
    }

    #[test]
    fn open_knowledge_domain_adapter_scales_uniformly_across_domains() {
        for domain in [
            KnowledgeDomainKind::AstrophysicalDynamics,
            KnowledgeDomainKind::BiologicalCellular,
            KnowledgeDomainKind::Custom("user_epistemic_probe".to_string()),
        ] {
            let out = ingest_knowledge_domain(&KnowledgeDomainSignal {
                domain: domain.clone(),
                observables: vec![1.2, 3.4, 0.8, 2.1],
                novelty: 0.80,
                coherence: 0.70,
                contradiction_density: 0.30,
                processing_cost: 0.25,
            });
            assert_eq!(out.projection.signal, TritSignal::Pos);
            assert!(out.epistemic_reward > 0.6);
            assert!(out.net_symbolic_drive > 0.0);
            assert!(out.mesh_464.freud >= 0.0 && out.mesh_464.lacan <= 1.0);
        }
    }

    #[test]
    fn d13_boundary_at_index12_is_inert_downstream() {
        let d12 = [0.25f64; 12];
        let lateral = [0.4, 0.5, 0.6];
        let phi15 = [0.3f64; 15];
        let p_low = assemble_projection(d12, 0.05, lateral, phi15, 1.0, ReadingScale::Symbolic);
        let p_high = assemble_projection(d12, 0.95, lateral, phi15, 1.0, ReadingScale::Symbolic);
        assert!((p_low.d13[12] - 0.05).abs() < 1e-12);
        assert!((p_high.d13[12] - 0.95).abs() < 1e-12);
        assert_eq!(p_low.q19, p_high.q19);
        assert!((p_low.activity - p_high.activity).abs() < 1e-12);
        assert_eq!(p_low.signal, p_high.signal);

        let m_low = project_to_mesh_464(&p_low);
        let m_high = project_to_mesh_464(&p_high);
        assert!((m_low.freud - m_high.freud).abs() < 1e-12);
        assert!((m_low.reg_uncertainty - m_high.reg_uncertainty).abs() < 1e-12);
        assert!((m_low.reg_social_val - m_high.reg_social_val).abs() < 1e-12);
    }

    #[test]
    fn coverage_gate_matrix() {
        let d12 = [0.5f64; 12];
        let lateral = [0.5, 0.5, 0.5];
        let phi15 = [0.5f64; 15];
        let cases = [
            (0.0, TritSignal::Neg, Some("zero_coverage")),
            (0.5, TritSignal::Mu, Some("partial_coverage")),
            (0.849, TritSignal::Mu, Some("partial_coverage")),
            (0.85, TritSignal::Pos, None),
            (1.0, TritSignal::Pos, None),
        ];
        for (cov, expected_sig, expected_reason) in cases {
            let proj = assemble_projection(d12, 0.5, lateral, phi15, cov, ReadingScale::Symbolic);
            assert_eq!(proj.signal, expected_sig, "coverage={cov}");
            assert_eq!(proj.mu_reason.as_deref(), expected_reason, "coverage={cov}");
        }
    }

    #[test]
    fn invalid_signal_no_nan_propagates() {
        let bad_signals = [
            KnowledgeDomainSignal {
                domain: KnowledgeDomainKind::SymbolicTelemetry,
                observables: vec![],
                novelty: 0.5,
                coherence: 0.5,
                contradiction_density: 0.2,
                processing_cost: 0.1,
            },
            KnowledgeDomainSignal {
                domain: KnowledgeDomainKind::SymbolicTelemetry,
                observables: vec![f64::NAN, 1.0, 2.0],
                novelty: 0.5,
                coherence: 0.5,
                contradiction_density: 0.2,
                processing_cost: 0.1,
            },
            KnowledgeDomainSignal {
                domain: KnowledgeDomainKind::SymbolicTelemetry,
                observables: vec![f64::INFINITY, 1.0],
                novelty: 0.5,
                coherence: 0.5,
                contradiction_density: 0.2,
                processing_cost: 0.1,
            },
            KnowledgeDomainSignal {
                domain: KnowledgeDomainKind::SymbolicTelemetry,
                observables: vec![0.4, 0.6],
                novelty: f64::NAN,
                coherence: 0.5,
                contradiction_density: 0.2,
                processing_cost: 0.1,
            },
        ];
        for sig in &bad_signals {
            let out = ingest_knowledge_domain(sig);
            assert_eq!(out.projection.signal, TritSignal::Neg);
            assert_eq!(out.processing_cost, 1.0);
            assert_eq!(out.net_symbolic_drive, -0.5);
            assert_eq!(out.epistemic_reward, 0.0);
            assert!(out.projection.d12.iter().all(|v| v.is_finite()));
            assert!(out.projection.d13.iter().all(|v| v.is_finite()));
            assert!(out.projection.d15.iter().all(|v| v.is_finite()));
            assert!(out.projection.d27.iter().all(|v| v.is_finite()));
            assert!(out.projection.q19.iter().all(|v| v.is_finite()));
            assert!(out.mesh_464.freud.is_finite());
            assert!(out.mesh_464.reg_uncertainty.is_finite());
            assert!(out.mesh_464.reg_social_val.is_finite());
        }
    }

    #[test]
    fn observables_length_6_repeats_in_d12() {
        let out = ingest_knowledge_domain(&KnowledgeDomainSignal {
            domain: KnowledgeDomainKind::SymbolicTelemetry,
            observables: vec![0.1, 0.2, 0.3, 0.4, 0.5, 0.6],
            novelty: 0.5,
            coherence: 0.5,
            contradiction_density: 0.2,
            processing_cost: 0.1,
        });
        for i in 0..6 {
            assert!(
                (out.projection.d12[i] - out.projection.d12[i + 6]).abs() < 1e-12,
                "d12[{i}] should repeat at d12[{}]",
                i + 6
            );
        }
    }

    #[test]
    fn mesh_464_vector_enforces_368_plus_96_contract() {
        assert_eq!(MESH_CLINICAL_DIM + MESH_REGULATORY_DIM, 464);
        assert_eq!(MESH_464_TOTAL_DIM, 464);
        let out = ingest_knowledge_domain(&KnowledgeDomainSignal {
            domain: KnowledgeDomainKind::NeuroConnectome,
            observables: vec![0.4, 0.7, 0.2, 0.9],
            novelty: 0.6,
            coherence: 0.8,
            contradiction_density: 0.3,
            processing_cost: 0.2,
        });
        let v = out.mesh_464.to_464d_vector();
        assert_eq!(v.len(), 464);
        assert!(v.iter().all(|x| x.is_finite() && (0.0..=1.0).contains(x)));
        // Freud occupies [0..48], reg_social_val occupies [448..464]
        assert!((v[0] - out.mesh_464.freud).abs() < 1e-12);
        assert!((v[47] - out.mesh_464.freud).abs() < 1e-12);
        assert!((v[368] - out.mesh_464.reg_uncertainty).abs() < 1e-12);
        assert!((v[463] - out.mesh_464.reg_social_val).abs() < 1e-12);
    }

    #[test]
    fn q19_projection_distinguishes_distinct_inputs_and_is_not_rank_collapsed() {
        let a = ingest_knowledge_domain(&KnowledgeDomainSignal {
            domain: KnowledgeDomainKind::NeuroConnectome,
            observables: vec![0.1, 0.9, 0.2, 0.8, 0.3, 0.7, 0.4, 0.6, 0.5, 0.5, 0.2, 0.9],
            novelty: 0.7,
            coherence: 0.8,
            contradiction_density: 0.2,
            processing_cost: 0.1,
        });
        let b = ingest_knowledge_domain(&KnowledgeDomainSignal {
            domain: KnowledgeDomainKind::NeuroConnectome,
            observables: vec![0.9, 0.1, 0.8, 0.2, 0.7, 0.3, 0.6, 0.4, 0.5, 0.5, 0.9, 0.2],
            novelty: 0.2,
            coherence: 0.3,
            contradiction_density: 0.8,
            processing_cost: 0.6,
        });
        let l1_diff: f64 = a
            .projection
            .q19
            .iter()
            .zip(b.projection.q19.iter())
            .map(|(x, y)| (x - y).abs())
            .sum();
        assert!(l1_diff > 1e-3, "q19 collapsed distinct inputs (l1_diff={l1_diff})");
        assert!(
            (a.projection.activity - b.projection.activity).abs() > 1e-4,
            "activity should vary with distinct inputs"
        );
    }
}
