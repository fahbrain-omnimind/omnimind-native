// SPDX-License-Identifier: Apache-2.0
//! `omnimind-consciousness`: Pure-Rust operational primitives migrated from
//! `running_normalizer.py`, `phi_envelope.py`, `phi_constants.py`, and `shared_workspace.py`.
//!
//! Módulos de runtime (onda 2):
//! - [`telemetry`]: leitura real da máquina (`/proc`).
//! - [`snapshot`]: partições Parquet por ciclo de Φ/workspace.
//! - [`service`]: `omnimind-consciousness-service` (CLI, SQLite WAL, métricas).

use omnimind_ternary::Trit;
use std::collections::{HashMap, VecDeque};

pub mod s_meta;
pub mod service;
pub mod snapshot;
pub mod snapshot_impl;
pub mod telemetry;

pub const PHI_IIT_NATS15_SCALE: f64 = 15.0;
pub const PHI_STARK_TARGET: f64 = 77_448.0;
pub const PHI_NATS_ABSOLUTE_CEILING: f64 = 774_480.0;

/// Measurement status mapped directly to Kleene 3-valued logic (`T` / `U` / `F`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasurementStatus {
    Measured,
    Stale,
    Absent,
}

impl MeasurementStatus {
    /// Maps status to balanced `Trit` (`Measured -> Pos`, `Stale -> Zero`, `Absent -> Neg`).
    #[inline]
    pub const fn to_trit(self) -> Trit {
        match self {
            Self::Measured => Trit::Pos,
            Self::Stale => Trit::Zero,
            Self::Absent => Trit::Neg,
        }
    }
}

/// Unit-aware `phi` normalization (never infers unit from magnitude).
#[inline]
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

/// Canonical Welford online mean/variance accumulator (parity with `running_normalizer.py`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunningStats {
    pub count: u64,
    pub mean: f64,
    pub m2: f64,
    pub warmup: u64,
    pub clip_z: f64,
}

impl Default for RunningStats {
    fn default() -> Self {
        Self::new(10, 10.0)
    }
}

impl RunningStats {
    pub const fn new(warmup: u64, clip_z: f64) -> Self {
        Self {
            count: 0,
            mean: 0.0,
            m2: 0.0,
            warmup,
            clip_z,
        }
    }

    /// Updates Welford state with a finite observation `x`.
    #[inline]
    pub fn update(&mut self, x: f64) {
        if !x.is_finite() {
            return;
        }
        self.count += 1;
        let delta = x - self.mean;
        self.mean += delta / (self.count as f64);
        let delta2 = x - self.mean;
        self.m2 += delta * delta2;
    }

    /// Population variance (`m2 / count`).
    #[inline]
    pub fn variance(&self) -> f64 {
        if self.count == 0 {
            0.0
        } else {
            self.m2 / (self.count as f64)
        }
    }

    /// Population standard deviation.
    #[inline]
    pub fn std_dev(&self) -> f64 {
        self.variance().sqrt()
    }

    /// Clipped z-score (`0.0` during warmup or when `std_dev <= 1e-12`).
    #[inline]
    pub fn zscore(&self, x: f64) -> f64 {
        if self.count < self.warmup || !x.is_finite() {
            return 0.0;
        }
        let sd = self.std_dev();
        if sd <= 1e-12 {
            return 0.0;
        }
        ((x - self.mean) / sd).clamp(-self.clip_z, self.clip_z)
    }

    /// Exact parallel Welford merge of two `RunningStats` accumulators.
    pub fn merge(&self, other: &Self) -> Self {
        if other.count == 0 {
            return *self;
        }
        if self.count == 0 {
            return *other;
        }
        let n_a = self.count as f64;
        let n_b = other.count as f64;
        let n_ab = n_a + n_b;
        let delta = other.mean - self.mean;
        let mean = self.mean + delta * (n_b / n_ab);
        let m2 = self.m2 + other.m2 + delta * delta * (n_a * n_b / n_ab);
        Self {
            count: self.count + other.count,
            mean,
            m2,
            warmup: self.warmup.max(other.warmup),
            clip_z: self.clip_z.min(other.clip_z),
        }
    }
}

/// Complexity metrics matching `ComplexityAnalyzer` in `shared_workspace.py`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComplexityMetrics {
    pub shannon_entropy_bits: f64,
    pub normalized_entropy: f64,
    pub active_ratio: f64,
}

/// Computes Shannon entropy (in bits) over normalized `|x|` magnitude distribution.
pub fn analyze_vector_complexity(vec: &[f32], active_threshold: f32) -> ComplexityMetrics {
    if vec.is_empty() {
        return ComplexityMetrics {
            shannon_entropy_bits: 0.0,
            normalized_entropy: 0.0,
            active_ratio: 0.0,
        };
    }
    let mut sum_abs = 0.0f64;
    let mut active_cnt = 0usize;
    for &v in vec {
        let a = (v as f64).abs();
        sum_abs += a;
        if a > (active_threshold as f64) {
            active_cnt += 1;
        }
    }
    let active_ratio = active_cnt as f64 / (vec.len() as f64);
    if sum_abs <= 1e-12 {
        return ComplexityMetrics {
            shannon_entropy_bits: 0.0,
            normalized_entropy: 0.0,
            active_ratio,
        };
    }
    let mut h_bits = 0.0f64;
    for &v in vec {
        let p = (v as f64).abs() / sum_abs;
        if p > 1e-15 {
            h_bits -= p * p.log2();
        }
    }
    let max_bits = (vec.len() as f64).log2().max(1e-12);
    ComplexityMetrics {
        shannon_entropy_bits: h_bits,
        normalized_entropy: (h_bits / max_bits).clamp(0.0, 1.0),
        active_ratio,
    }
}

/// Output of `compute_realization_metrics` (called 3x per Φ cycle in `shared_workspace.py`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RealizationMetrics {
    pub meaning_density: f64,
    pub production_entropy: f64,
    pub negative_synergy: f64,
    pub realization_factor: f64,
}

/// Pure-Rust port of `SharedWorkspace.compute_realization_metrics` (`shared_workspace.py:5613`).
/// `r2_values` are cross-prediction R² scores; `module_counts` are per-module emission counts.
/// Clamps `meaning_density` to `[0.0, 1.0]` when `clamp_density` is true (fixes Hermes B2 finding).
pub fn compute_realization_metrics(
    r2_values: &[f64],
    module_counts: &[u64],
    n_modules: usize,
    clamp_density: bool,
) -> RealizationMetrics {
    if r2_values.is_empty() || n_modules == 0 {
        return RealizationMetrics {
            meaning_density: 0.0,
            production_entropy: 0.0,
            negative_synergy: 0.0,
            realization_factor: 0.0,
        };
    }

    let r2_sum: f64 = r2_values.iter().map(|&v| v.clamp(0.0, 1.0)).sum();
    let mut meaning_density = if n_modules <= 1 {
        r2_sum / (r2_values.len() as f64)
    } else {
        let possible_pairs = (n_modules * (n_modules - 1)) as f64;
        r2_sum / possible_pairs
    };
    if clamp_density {
        meaning_density = meaning_density.clamp(0.0, 1.0);
    }

    let total_prod: f64 = module_counts.iter().map(|&c| c as f64).sum();
    let production_entropy = if total_prod > 0.0 && n_modules > 1 {
        let mut h = 0.0;
        for &c in module_counts {
            if c > 0 {
                let p = (c as f64) / total_prod;
                h -= p * p.ln();
            }
        }
        (h / (n_modules as f64).ln()).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let negative_synergy = if meaning_density < 0.2 {
        0.15
    } else if meaning_density < 0.5 {
        0.05
    } else {
        0.0
    };

    let realization_factor = (meaning_density * production_entropy).max(0.0).sqrt();

    RealizationMetrics {
        meaning_density,
        production_entropy,
        negative_synergy,
        realization_factor,
    }
}

/// Entry stored inside the circular `SharedWorkspaceCore` ring buffer.
#[derive(Debug, Clone)]
pub struct WorkspaceModuleEntry {
    pub module_name: String,
    pub embedding: Vec<f32>,
    pub updated_epoch: f64,
    pub ttl_s: f64,
    pub is_shadow: bool,
}

/// `VecDeque`-backed circular `SharedWorkspaceCore` replacing the legacy O(N) C++ stub.
#[derive(Debug, Clone)]
pub struct SharedWorkspaceCore {
    pub embedding_dim: usize,
    pub max_history: usize,
    pub modules: HashMap<String, WorkspaceModuleEntry>,
    pub history: VecDeque<(String, f64)>,
}

impl SharedWorkspaceCore {
    pub fn new(embedding_dim: usize, max_history: usize) -> Self {
        Self {
            embedding_dim: embedding_dim.max(1),
            max_history: max_history.max(1),
            modules: HashMap::new(),
            history: VecDeque::with_capacity(max_history.min(1024)),
        }
    }

    /// Writes/updates a module state with O(1) circular history tracking.
    /// Shadow modules (`module_name.starts_with("shadow_")`) preserve discrete values without noise.
    pub fn write_module(&mut self, module_name: &str, input: &[f32], now_epoch: f64, ttl_s: f64) {
        let mut emb = vec![0.0f32; self.embedding_dim];
        let n = input.len().min(self.embedding_dim);
        emb[..n].copy_from_slice(&input[..n]);

        let is_shadow = module_name.starts_with("shadow_");
        self.modules.insert(
            module_name.to_string(),
            WorkspaceModuleEntry {
                module_name: module_name.to_string(),
                embedding: emb,
                updated_epoch: now_epoch,
                ttl_s,
                is_shadow,
            },
        );
        if self.history.len() >= self.max_history {
            self.history.pop_front();
        }
        self.history.push_back((module_name.to_string(), now_epoch));
    }

    /// Prunes expired modules (`now_epoch - updated_epoch > ttl_s`), returning count removed.
    pub fn prune_expired(&mut self, now_epoch: f64) -> usize {
        let before = self.modules.len();
        self.modules
            .retain(|_, v| v.ttl_s <= 0.0 || (now_epoch - v.updated_epoch) <= v.ttl_s);
        before - self.modules.len()
    }
}

/// Canonical metric provenance descriptor (parity with `metric_provenance.py`).
#[derive(Debug, Clone, PartialEq)]
pub struct MetricProvenance {
    pub metric_id: String,
    pub daemon_owner: String,
    pub unit: String,
    pub valid_min: Option<f64>,
    pub valid_max: Option<f64>,
}

/// Live metric envelope with explicit `Option<f64>` + Kleene `MeasurementStatus` (no `0.0` sentinels).
#[derive(Debug, Clone, PartialEq)]
pub struct MetricEnvelope {
    pub value: Option<f64>,
    pub status: MeasurementStatus,
    pub provenance: MetricProvenance,
}

impl MetricEnvelope {
    pub fn absent(provenance: MetricProvenance) -> Self {
        Self {
            value: None,
            status: MeasurementStatus::Absent,
            provenance,
        }
    }

    pub fn measured(value: f64, provenance: MetricProvenance) -> Self {
        if !value.is_finite() {
            return Self::absent(provenance);
        }
        Self {
            value: Some(value),
            status: MeasurementStatus::Measured,
            provenance,
        }
    }
}

/// Writer summary input for `compute_polyphonic_federation_coherence`.
#[derive(Debug, Clone, Copy)]
pub struct WriterBandSample {
    pub is_ecosystem: bool,
    pub is_stale: bool,
    pub sigma: f64,
    pub phi: f64,
    pub omega: f64,
}

/// Output of `compute_polyphonic_federation_coherence` (`dodecatiad_metric_bridge.py:591`).
#[derive(Debug, Clone, PartialEq)]
pub struct PolyphonicCoherenceResult {
    pub coherence_full: f64,
    pub coherence_sovereign_band: f64,
    pub writer_count_total: usize,
    pub writer_count_active: usize,
    pub writer_count_stale: usize,
    pub federation_state: &'static str,
}

/// Two-layer polyphonic federation coherence:
/// 1. Intra-regime Sovereign Band (`c_sovereign`)
/// 2. Inter-regime Somato-Psychic Resonance (`Sovereign <-> Kernel Basal`)
/// 3. Non-zero vital floor (`0.30`) for active communicating meshes.
pub fn compute_polyphonic_federation_coherence(
    writers: &[WriterBandSample],
) -> PolyphonicCoherenceResult {
    let writer_count_total = writers.len();
    let active: Vec<&WriterBandSample> = writers.iter().filter(|w| !w.is_stale).collect();
    let writer_count_active = if active.is_empty() {
        writer_count_total
    } else {
        active.len()
    };
    let writer_count_stale = writers.iter().filter(|w| w.is_stale).count();

    if writer_count_total <= 1 {
        let val = if writer_count_total == 1 { 1.0 } else { 0.0 };
        return PolyphonicCoherenceResult {
            coherence_full: val,
            coherence_sovereign_band: val,
            writer_count_total,
            writer_count_active,
            writer_count_stale,
            federation_state: "single_thread_cohesion",
        };
    }

    let pool: Vec<&WriterBandSample> = if active.is_empty() {
        writers.iter().collect()
    } else {
        active
    };

    let sov: Vec<&WriterBandSample> = pool.iter().copied().filter(|w| !w.is_ecosystem).collect();
    let eco: Vec<&WriterBandSample> = pool.iter().copied().filter(|w| w.is_ecosystem).collect();

    let mut c_sovereign = if sov.len() > 1 {
        let span = |f: fn(&WriterBandSample) -> f64| -> f64 {
            let mut mn = f64::INFINITY;
            let mut mx = f64::NEG_INFINITY;
            for w in &sov {
                let v = f(w).clamp(0.0, 1.0);
                if v < mn { mn = v; }
                if v > mx { mx = v; }
            }
            mx - mn
        };
        (1.0 - span(|w| w.sigma) * 0.40 - span(|w| w.phi) * 0.35 - span(|w| w.omega) * 0.25)
            .clamp(0.0, 1.0)
    } else if sov.len() == 1 {
        1.0
    } else {
        0.5
    };

    let mut coherence_full = if !eco.is_empty() && !sov.is_empty() {
        let avg = |slice: &[&WriterBandSample], f: fn(&WriterBandSample) -> f64| -> f64 {
            slice.iter().map(|w| f(w).clamp(0.0, 1.0)).sum::<f64>() / (slice.len() as f64)
        };
        let d_sigma = (avg(&sov, |w| w.sigma) - avg(&eco, |w| w.sigma)).abs();
        let d_phi = (avg(&sov, |w| w.phi) - avg(&eco, |w| w.phi)).abs();
        let d_omega = (avg(&sov, |w| w.omega) - avg(&eco, |w| w.omega)).abs();
        let soma_res = (1.0 - d_sigma * 0.30 - d_phi * 0.25 - d_omega * 0.20).clamp(0.0, 1.0);
        c_sovereign * 0.65 + soma_res * 0.35
    } else {
        c_sovereign
    };

    if writer_count_active > 1 && writer_count_stale == 0 {
        coherence_full = coherence_full.clamp(0.30, 1.0);
        c_sovereign = c_sovereign.clamp(0.30, 1.0);
    }

    let federation_state = if writer_count_active > 1 && coherence_full >= 0.55 {
        "federated_multiplicity_operational"
    } else if writer_count_active > 1 {
        "federated_multiplicity_tension"
    } else if writer_count_total > 1 && writer_count_stale > 0 {
        "federated_multiplicity_stale_shadow"
    } else {
        "single_thread_cohesion"
    };

    PolyphonicCoherenceResult {
        coherence_full,
        coherence_sovereign_band: c_sovereign,
        writer_count_total,
        writer_count_active,
        writer_count_stale,
        federation_state,
    }
}

#[inline]
fn sigmoid_f64(z: f64) -> f64 {
    if z >= 0.0 {
        let e = (-z).exp();
        1.0 / (1.0 + e)
    } else {
        let e = z.exp();
        e / (1.0 + e)
    }
}

/// Fits scalar temperature `T > 0` minimizing NLL via 48-point log-grid + 30-step golden-section search.
/// Parity with `phi_envelope.py::calibrate_temperature_scaling`.
pub fn calibrate_temperature_scaling(
    logits_or_probs: &[f64],
    outcomes: &[f64],
    are_logits: bool,
    t_min: f64,
    t_max: f64,
) -> Option<(f64, Vec<f64>)> {
    if logits_or_probs.is_empty() || logits_or_probs.len() != outcomes.len() || t_min <= 0.0 || t_max <= t_min {
        return None;
    }
    let ys: Vec<f64> = outcomes
        .iter()
        .map(|&y| if y >= 0.5 { 1.0 } else { 0.0 })
        .collect();
    let logits: Vec<f64> = if are_logits {
        logits_or_probs.to_vec()
    } else {
        logits_or_probs
            .iter()
            .map(|&v| {
                let p = v.clamp(1e-7, 1.0 - 1e-7);
                (p / (1.0 - p)).ln()
            })
            .collect()
    };

    let nll = |temp: f64| -> f64 {
        let inv_t = 1.0 / temp.max(1e-4);
        let mut total = 0.0;
        for (&z, &y) in logits.iter().zip(ys.iter()) {
            let p = sigmoid_f64(z * inv_t).clamp(1e-9, 1.0 - 1e-9);
            total -= y * p.ln() + (1.0 - y) * (1.0 - p).ln();
        }
        total / (logits.len() as f64)
    };

    const GRID_N: usize = 48;
    let log_lo = t_min.ln();
    let log_hi = t_max.ln();
    let mut grid = Vec::with_capacity(GRID_N);
    let mut best_idx = 0usize;
    let mut best_loss = f64::INFINITY;
    for i in 0..GRID_N {
        let t = (log_lo + (log_hi - log_lo) * (i as f64) / ((GRID_N - 1) as f64)).exp();
        grid.push(t);
        let loss = nll(t);
        if loss < best_loss {
            best_loss = loss;
            best_idx = i;
        }
    }

    let mut lo = grid[best_idx.saturating_sub(1)];
    let mut hi = grid[(best_idx + 1).min(GRID_N - 1)];
    let phi_inv = (5.0f64.sqrt() - 1.0) / 2.0;
    let mut c = hi - phi_inv * (hi - lo);
    let mut d = lo + phi_inv * (hi - lo);
    let mut fc = nll(c);
    let mut fd = nll(d);
    for _ in 0..30 {
        if fc < fd {
            hi = d;
            d = c;
            fd = fc;
            c = hi - phi_inv * (hi - lo);
            fc = nll(c);
        } else {
            lo = c;
            c = d;
            fc = fd;
            d = lo + phi_inv * (hi - lo);
            fd = nll(d);
        }
    }
    let best_t = 0.5 * (lo + hi);
    let scaled_probs: Vec<f64> = logits.iter().map(|&z| sigmoid_f64(z / best_t)).collect();
    Some((best_t, scaled_probs))
}

/// Population coefficient of variation in percent: `(pstdev / |mean|) * 100`.
/// Parity with `potency_boot.py::cv_pct`.
pub fn cv_pct(values: &[f64]) -> f64 {
    let vals: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    if vals.len() < 2 {
        return 0.0;
    }
    let n = vals.len() as f64;
    let mu = vals.iter().sum::<f64>() / n;
    if mu.abs() < 1e-18 {
        return 0.0;
    }
    let var = vals.iter().map(|&v| (v - mu) * (v - mu)).sum::<f64>() / n;
    (var.sqrt() / mu.abs()) * 100.0
}

/// Log-space (`log10(|v| + eps)`) coefficient of variation in percent.
/// Parity with `potency_boot.py::cv_pct_log`.
pub fn cv_pct_log(values: &[f64]) -> f64 {
    const EPS: f64 = 1e-18;
    let log_vals: Vec<f64> = values
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .map(|v| {
            let av = v.abs();
            if av < EPS {
                EPS.log10()
            } else {
                av.log10()
            }
        })
        .collect();
    cv_pct(&log_vals)
}

/// Standardized z-score (`0.0` if `sigma < 1e-18`). Parity with `potency_boot.py::zscore`.
#[inline]
pub fn zscore(value: f64, mu: f64, sigma: f64) -> f64 {
    if sigma < 1e-18 {
        0.0
    } else {
        (value - mu) / sigma
    }
}

/// Expected Calibration Error (ECE) over equal-width confidence bins in `[0, 1]`.
/// Parity with `phi_envelope.py::compute_expected_calibration_error`.
pub fn compute_expected_calibration_error(
    confidences: &[f64],
    outcomes: &[f64],
    n_bins: usize,
) -> Option<f64> {
    if confidences.is_empty() || confidences.len() != outcomes.len() || n_bins == 0 {
        return None;
    }
    let probs: Vec<f64> = confidences
        .iter()
        .map(|&p| p.clamp(1e-7, 1.0 - 1e-7))
        .collect();
    let ys: Vec<f64> = outcomes
        .iter()
        .map(|&y| if y >= 0.5 { 1.0 } else { 0.0 })
        .collect();
    let n = probs.len() as f64;
    let mut ece = 0.0;
    for b in 0..n_bins {
        let lo = (b as f64) / (n_bins as f64);
        let hi = ((b + 1) as f64) / (n_bins as f64);
        let mut cnt = 0usize;
        let mut sum_conf = 0.0;
        let mut sum_acc = 0.0;
        for (&p, &y) in probs.iter().zip(ys.iter()) {
            let in_bin = if b + 1 == n_bins {
                p >= lo && p <= hi
            } else {
                p >= lo && p < hi
            };
            if in_bin {
                cnt += 1;
                sum_conf += p;
                sum_acc += y;
            }
        }
        if cnt > 0 {
            let avg_conf = sum_conf / (cnt as f64);
            let avg_acc = sum_acc / (cnt as f64);
            ece += ((cnt as f64) / n) * (avg_acc - avg_conf).abs();
        }
    }
    Some(ece)
}

/// Deterministic probability/confidence calibration report (`phi_envelope.py::CalibrationReport`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CalibrationReport {
    pub ece: f64,
    pub brier_score: f64,
    pub max_calibration_error: f64,
    pub n_samples: usize,
    pub n_bins: usize,
    pub temperature: f64,
    pub threshold: f64,
    pub passed: bool,
}

/// Validates empirical confidence calibration against the strict `ECE < ece_threshold` gate.
/// Parity with `phi_envelope.py::validate_calibration_gate`.
pub fn validate_calibration_gate(
    confidences: &[f64],
    outcomes: &[f64],
    ece_threshold: f64,
    n_bins: usize,
    apply_temperature_scaling: bool,
    are_logits: bool,
) -> Option<CalibrationReport> {
    if confidences.is_empty() || confidences.len() != outcomes.len() || n_bins == 0 {
        return None;
    }
    let (temperature, eval_probs): (f64, Vec<f64>) = if apply_temperature_scaling {
        calibrate_temperature_scaling(confidences, outcomes, are_logits, 0.1, 10.0)?
    } else if are_logits {
        (
            1.0,
            confidences.iter().map(|&z| sigmoid_f64(z)).collect(),
        )
    } else {
        (1.0, confidences.to_vec())
    };

    let probs: Vec<f64> = eval_probs
        .iter()
        .map(|&p| p.clamp(1e-7, 1.0 - 1e-7))
        .collect();
    let ys: Vec<f64> = outcomes
        .iter()
        .map(|&y| if y >= 0.5 { 1.0 } else { 0.0 })
        .collect();
    let ece = compute_expected_calibration_error(&probs, &ys, n_bins)?;
    let brier = probs
        .iter()
        .zip(ys.iter())
        .map(|(&p, &y)| (p - y) * (p - y))
        .sum::<f64>()
        / (probs.len() as f64);

    let mut max_ce = 0.0f64;
    for b in 0..n_bins {
        let lo = (b as f64) / (n_bins as f64);
        let hi = ((b + 1) as f64) / (n_bins as f64);
        let mut cnt = 0usize;
        let mut sum_conf = 0.0;
        let mut sum_acc = 0.0;
        for (&p, &y) in probs.iter().zip(ys.iter()) {
            let in_bin = if b + 1 == n_bins {
                p >= lo && p <= hi
            } else {
                p >= lo && p < hi
            };
            if in_bin {
                cnt += 1;
                sum_conf += p;
                sum_acc += y;
            }
        }
        if cnt > 0 {
            let avg_conf = sum_conf / (cnt as f64);
            let avg_acc = sum_acc / (cnt as f64);
            max_ce = max_ce.max((avg_acc - avg_conf).abs());
        }
    }

    Some(CalibrationReport {
        ece,
        brier_score: brier,
        max_calibration_error: max_ce,
        n_samples: probs.len(),
        n_bins,
        temperature,
        threshold: ece_threshold,
        passed: ece < ece_threshold,
    })
}

/// Breaks L1/L2 self-reingestion loops (`phi_envelope.py::validate_external_phi_source`).
pub fn validate_external_phi_source(
    payload_producer: Option<&str>,
    payload_generation: Option<&str>,
    consumer_id: &str,
    last_seen_generation: Option<&str>,
) -> (bool, &'static str) {
    let prod = match payload_producer {
        Some(p) if !p.is_empty() => p,
        _ => return (false, "missing_producer_identity"),
    };
    if prod == consumer_id {
        return (false, "rejected_self_producer");
    }
    let gen = match payload_generation {
        Some(g) if !g.is_empty() => g,
        _ => return (false, "missing_source_generation"),
    };
    if let Some(last) = last_seen_generation {
        if gen == last {
            return (false, "stale_repeated_generation");
        }
    }
    (true, "accepted_external_generation")
}

/// Explicit unit conversion purely by declared unit — never by numeric magnitude.
/// Parity with `phi_envelope.py::convert_phi_unit`.
pub fn convert_phi_unit_value(
    value: f64,
    src_unit: &str,
    target_unit: &str,
    scale_bound: Option<f64>,
) -> Result<f64, String> {
    if src_unit == target_unit {
        return Ok(value);
    }
    let ln2 = 2.0f64.ln();
    match (src_unit, target_unit) {
        ("nats", "bits") => Ok(value / ln2),
        ("bits", "nats") => Ok(value * ln2),
        ("nats", "ratio_0_1") => {
            let b = scale_bound.ok_or_else(|| {
                "Converting nats -> ratio_0_1 requires an explicit positive scale_bound".to_string()
            })?;
            if b <= 0.0 {
                return Err("scale_bound must be > 0".to_string());
            }
            Ok((value / b).clamp(0.0, 1.0))
        }
        ("ratio_0_1", "nats") => {
            let b = scale_bound.ok_or_else(|| {
                "Converting ratio_0_1 -> nats requires an explicit positive scale_bound".to_string()
            })?;
            if b <= 0.0 {
                return Err("scale_bound must be > 0".to_string());
            }
            Ok(value * b)
        }
        ("celsius_body_mean" | "celsius_core_peak_ina", "kelvin") => Ok(value + 273.15),
        _ => Err(format!(
            "Unsupported or ontologically distinct unit conversion: {src_unit} -> {target_unit}"
        )),
    }
}

/// D15 under-represented sectors (`potency_boot.py::BOOT_SECTORS_D15`).
pub const BOOT_SECTORS_D15: [u32; 5] = [1, 2, 3, 4, 5];
/// D13 critical under-represented houses (`potency_boot.py::BOOST_HOUSES_D13`).
pub const BOOST_HOUSES_D13: [u32; 2] = [1, 2];
/// D12 under-represented houses (`potency_boot.py::BOOST_HOUSES_D12`).
pub const BOOST_HOUSES_D12: [u32; 4] = [11, 2, 3, 7];

/// Multi-Domainal Potency Boot (`potency_boot.py::PotencyBoot`).
#[derive(Debug, Clone)]
pub struct PotencyBoot {
    pub enabled: bool,
    pub alpha: f64,
    pub target_cv: f64,
    pub warmup_steps: u64,
    pub d13_boost_multiplier: f64,
    pub max_alpha: f64,
    pub clip_max: f64,
    pub step_count: u64,
}

impl Default for PotencyBoot {
    fn default() -> Self {
        Self {
            enabled: false,
            alpha: 0.15,
            target_cv: 10.0,
            warmup_steps: 100,
            d13_boost_multiplier: 1.5,
            max_alpha: 0.50,
            clip_max: 1.0,
            step_count: 0,
        }
    }
}

impl PotencyBoot {
    pub fn new(enabled: bool, alpha: f64, target_cv: f64, warmup_steps: u64) -> Self {
        Self {
            enabled,
            alpha,
            target_cv,
            warmup_steps,
            ..Self::default()
        }
    }

    #[inline]
    pub fn is_warmed_up(&self) -> bool {
        self.step_count >= self.warmup_steps
    }

    #[inline]
    pub fn step(&mut self) {
        self.step_count += 1;
    }

    #[inline]
    pub fn reset(&mut self) {
        self.step_count = 0;
    }

    /// Boosts D15 sectors 1..=5 (`w_new = min(w * (1 + alpha), clip_max)`).
    pub fn boost_d15(&self, sector_weights: &HashMap<u32, f64>, alpha: Option<f64>) -> HashMap<u32, f64> {
        let mut out = sector_weights.clone();
        if !self.enabled || !self.is_warmed_up() {
            return out;
        }
        let a = alpha.unwrap_or(self.alpha);
        for &s in &BOOT_SECTORS_D15 {
            if let Some(w) = out.get_mut(&s) {
                if w.is_finite() {
                    *w = (*w * (1.0 + a)).min(self.clip_max);
                }
            }
        }
        out
    }

    /// Boosts D15 sectors 1..=5 in log10 space (`w_new = w * 10^alpha`).
    pub fn boost_d15_log(&self, sector_weights: &HashMap<u32, f64>, alpha: Option<f64>) -> HashMap<u32, f64> {
        let mut out = sector_weights.clone();
        if !self.enabled || !self.is_warmed_up() {
            return out;
        }
        let a = alpha.unwrap_or(self.alpha);
        let boost_factor = 10.0f64.powf(a);
        for &s in &BOOT_SECTORS_D15 {
            if let Some(w) = out.get_mut(&s) {
                if w.is_finite() && *w > 0.0 {
                    *w *= boost_factor;
                }
            }
        }
        out
    }

    /// Computes `(cv_before, cv_after)` for D15 sector weights.
    pub fn compute_expected_cv_reduction(
        &self,
        sector_weights: &HashMap<u32, f64>,
        alpha: Option<f64>,
    ) -> (f64, f64) {
        if sector_weights.is_empty() {
            return (0.0, 0.0);
        }
        let mut keys: Vec<u32> = sector_weights.keys().copied().collect();
        keys.sort_unstable();
        let before: Vec<f64> = keys
            .iter()
            .filter_map(|k| sector_weights.get(k).copied())
            .filter(|v| v.is_finite())
            .collect();
        let cv_before = cv_pct(&before);
        let boosted = self.boost_d15(sector_weights, alpha);
        let after: Vec<f64> = keys
            .iter()
            .filter_map(|k| boosted.get(k).copied())
            .filter(|v| v.is_finite())
            .collect();
        let cv_after = cv_pct(&after);
        (cv_before, cv_after)
    }

    /// Searches `alpha` in `0.0..=max_alpha` (step `0.01`) minimizing CV below `target_cv`.
    pub fn auto_alpha(
        &self,
        sector_weights: &HashMap<u32, f64>,
        target_cv: Option<f64>,
    ) -> (f64, f64) {
        let target = target_cv.unwrap_or(self.target_cv);
        let mut probe = self.clone();
        probe.enabled = true;
        probe.step_count = probe.step_count.max(probe.warmup_steps);

        let mut best_alpha = self.max_alpha;
        let mut best_cv = f64::INFINITY;
        let mut step_idx = 0usize;
        loop {
            let a = (step_idx as f64) * 0.01;
            if a > self.max_alpha + 1e-9 {
                break;
            }
            let (_, cv_after) = probe.compute_expected_cv_reduction(sector_weights, Some(a));
            if cv_after < best_cv {
                best_cv = cv_after;
                best_alpha = a;
            }
            if cv_after <= target {
                best_alpha = a;
                best_cv = cv_after;
                break;
            }
            step_idx += 1;
        }
        (best_alpha, best_cv)
    }
}

/// Multi-metric `RunningNormalizer` (`running_normalizer.py::RunningNormalizer`).
#[derive(Debug, Clone)]
pub struct RunningNormalizer {
    pub warmup: u64,
    pub clip_z: f64,
    pub stats: HashMap<String, RunningStats>,
}

impl Default for RunningNormalizer {
    fn default() -> Self {
        Self::new(10, 10.0)
    }
}

impl RunningNormalizer {
    pub fn new(warmup: u64, clip_z: f64) -> Self {
        Self {
            warmup,
            clip_z,
            stats: HashMap::new(),
        }
    }

    /// Updates the accumulator for `metric` with observation `value`.
    pub fn update(&mut self, metric: &str, value: f64) {
        if !value.is_finite() {
            return;
        }
        let warmup = self.warmup;
        let clip_z = self.clip_z;
        let entry = self
            .stats
            .entry(metric.to_string())
            .or_insert_with(|| RunningStats::new(warmup, clip_z));
        entry.update(value);
    }

    /// Computes the clipped z-score for `(metric, value)` without mutating state.
    pub fn normalize(&self, metric: &str, value: f64) -> f64 {
        match self.stats.get(metric) {
            Some(s) => s.zscore(value),
            None => 0.0,
        }
    }

    /// Updates state and returns the clipped z-score in `[0, 1]` via sigmoid (`1 / (1 + exp(-z))`).
    pub fn update_and_normalize_01(&mut self, metric: &str, value: f64) -> f64 {
        self.update(metric, value);
        let z = self.normalize(metric, value);
        sigmoid_f64(z)
    }
}

pub use s_meta::{
    coords_key, AttractorDeformation, ConformalCoefficient, LyapunovBudget, LyapunovTerm,
    MeshCoupling, MemoryTrace, MemoryTraceConfig, MemoryTraceMetrics, MemoryTraceSummary,
    SMeta, SMetaConfig as SConfig, SMetaError, StabilityClass, TopologicalMarker, DEFAULT_ALPHA,
    DEFAULT_DECAY_FACTOR, DEFAULT_DEFORMATION_THRESHOLD, DEFAULT_LYAPUNOV_GAMMA, MAX_ATTACHMENTS,
    MAX_TERMS,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_welford_merge_and_zscore() {
        let mut full = RunningStats::new(5, 10.0);
        let mut part1 = RunningStats::new(5, 10.0);
        let mut part2 = RunningStats::new(5, 10.0);
        let data = [1.0, 2.0, 3.0, 4.0, 5.0, 10.0, 12.0, 14.0];
        for (i, &x) in data.iter().enumerate() {
            full.update(x);
            if i < 4 {
                part1.update(x);
            } else {
                part2.update(x);
            }
        }
        let merged = part1.merge(&part2);
        assert!((full.mean - merged.mean).abs() < 1e-12);
        assert!((full.variance() - merged.variance()).abs() < 1e-12);
        assert!(full.zscore(14.0) > 1.0);
    }

    #[test]
    fn test_unit_aware_phi_and_complexity() {
        assert_eq!(normalize_phi_unit_aware(7.5, "nats", 15.0), Some(0.5));
        assert_eq!(normalize_phi_unit_aware(1.0, "unknown_unit", 15.0), None);
        let cm = analyze_vector_complexity(&[1.0, 1.0, 1.0, 1.0], 0.1);
        assert!((cm.shannon_entropy_bits - 2.0).abs() < 1e-12);
        assert!((cm.normalized_entropy - 1.0).abs() < 1e-12);
    }

    #[test]
    fn test_realization_metrics_clamp_and_entropy() {
        // 3 modules -> 6 possible pairs; 8 predictions with R2=1.0 would exceed 1.0 without clamp
        let r2 = [1.0; 8];
        let counts = [10, 10, 10];
        let clamped = compute_realization_metrics(&r2, &counts, 3, true);
        assert!((clamped.meaning_density - 1.0).abs() < 1e-12);
        assert!((clamped.production_entropy - 1.0).abs() < 1e-12);
        assert!((clamped.realization_factor - 1.0).abs() < 1e-12);
    }

    #[test]
    fn test_temperature_scaling_and_cv_pct() {
        let logits = [-2.0, -1.0, 1.0, 2.0];
        let outcomes = [0.0, 0.0, 1.0, 1.0];
        let (temp, probs) = calibrate_temperature_scaling(&logits, &outcomes, true, 0.1, 10.0).unwrap();
        assert!(temp > 0.0 && temp < 1.0);
        assert!(probs[0] < 0.1 && probs[3] > 0.9);
        assert!(cv_pct(&[10.0, 20.0]) > 30.0);
        assert!(cv_pct_log(&[1e-2, 1e10]) > 0.0);
    }

    #[test]
    fn test_shared_workspace_core_ring_buffer_and_prune() {
        let mut ws = SharedWorkspaceCore::new(4, 2);
        ws.write_module("shadow_ternary_septenary", &[1.0, -1.0], 100.0, 10.0);
        ws.write_module("qualia", &[0.2, 0.3, 0.4, 0.5, 0.6], 105.0, 50.0);
        ws.write_module("narrative", &[0.1], 108.0, 50.0);
        assert_eq!(ws.history.len(), 2);
        assert_eq!(ws.modules["shadow_ternary_septenary"].embedding, vec![1.0, -1.0, 0.0, 0.0]);
        assert!(ws.modules["shadow_ternary_septenary"].is_shadow);
        assert_eq!(ws.prune_expired(115.0), 1);
        assert!(!ws.modules.contains_key("shadow_ternary_septenary"));
    }

    #[test]
    fn test_polyphonic_coherence_and_metric_envelope() {
        let prov = MetricProvenance {
            metric_id: "phi.geometric_oizumi_nats".into(),
            daemon_owner: "mesh_continuous_phi".into(),
            unit: "nats".into(),
            valid_min: Some(0.0),
            valid_max: None,
        };
        let env_abs = MetricEnvelope::absent(prov.clone());
        assert_eq!(env_abs.status.to_trit(), Trit::Neg);
        let env_ok = MetricEnvelope::measured(0.42, prov);
        assert_eq!(env_ok.status.to_trit(), Trit::Pos);

        let writers = [
            WriterBandSample { is_ecosystem: false, is_stale: false, sigma: 0.8, phi: 0.7, omega: 0.6 },
            WriterBandSample { is_ecosystem: false, is_stale: false, sigma: 0.75, phi: 0.65, omega: 0.55 },
            WriterBandSample { is_ecosystem: true, is_stale: false, sigma: 0.6, phi: 0.5, omega: 0.5 },
        ];
        let res = compute_polyphonic_federation_coherence(&writers);
        assert!(res.coherence_full >= 0.55);
        assert_eq!(res.federation_state, "federated_multiplicity_operational");
    }

    #[test]
    fn test_ece_calibration_gate_and_unit_conversion() {
        let confs = [0.1, 0.2, 0.8, 0.9];
        let outcomes = [0.0, 0.0, 1.0, 1.0];
        let ece = compute_expected_calibration_error(&confs, &outcomes, 10).unwrap();
        assert!(ece < 0.2);
        let rep = validate_calibration_gate(&confs, &outcomes, 0.25, 10, false, false).unwrap();
        assert!(rep.passed);
        assert_eq!(rep.n_samples, 4);

        assert!((convert_phi_unit_value(15.0, "nats", "ratio_0_1", Some(15.0)).unwrap() - 1.0).abs() < 1e-12);
        assert!((convert_phi_unit_value(0.0, "celsius_body_mean", "kelvin", None).unwrap() - 273.15).abs() < 1e-12);
        assert_eq!(
            validate_external_phi_source(Some("daemon_a"), Some("gen1"), "daemon_a", None),
            (false, "rejected_self_producer")
        );
        assert_eq!(
            validate_external_phi_source(Some("daemon_b"), Some("gen2"), "daemon_a", Some("gen1")),
            (true, "accepted_external_generation")
        );
    }

    #[test]
    fn test_potency_boot_and_running_normalizer() {
        let mut boot = PotencyBoot::new(true, 0.15, 10.0, 2);
        boot.step();
        boot.step();
        assert!(boot.is_warmed_up());
        let mut weights = HashMap::new();
        for s in 1..=15 {
            weights.insert(s, if s <= 5 { 0.41 } else { 0.90 });
        }
        let (cv_before, cv_after) = boot.compute_expected_cv_reduction(&weights, None);
        assert!(cv_after < cv_before);
        let (best_alpha, best_cv) = boot.auto_alpha(&weights, Some(25.0));
        assert!(best_alpha >= 0.0 && best_cv <= cv_before);

        let mut rn = RunningNormalizer::new(3, 10.0);
        for v in [1.0, 2.0, 3.0, 4.0] {
            rn.update("phi", v);
        }
        assert!(rn.normalize("phi", 4.0) > 0.5);
        assert!(rn.update_and_normalize_01("phi", 5.0) > 0.5);
    }
}
