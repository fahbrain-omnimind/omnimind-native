// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-consciousness`: Pure-Rust operational primitives migrated from
//! `running_normalizer.py`, `phi_envelope.py`, `phi_constants.py`, and `shared_workspace.py`.

use omnimind_ternary::Trit;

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
}
