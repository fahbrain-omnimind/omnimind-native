// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Statistical causality: VAR(p) Granger, Transfer Entropy (Gaussian & discrete), Cross-prediction pair.

use crate::blas_ffi::linalg_lstsq;
use nalgebra::{DMatrix, DVector};
use statrs::function::beta::beta_reg;

/// Result of VAR(p) Granger causality test.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrangerVarPResult {
    /// Log-likelihood ratio (RSS_restricted / RSS_unrestricted).ln()
    pub log_ratio: f64,
    /// F-statistic.
    pub f_stat: f64,
    /// Exact upper-tail p-value from F-distribution via beta_reg.
    pub p_value: f64,
    /// Degrees of freedom numerator (p).
    pub df1: usize,
    /// Degrees of freedom denominator (n_eff - 2p - 1).
    pub df2: usize,
    /// Effective sample size (n - p).
    pub n_eff: usize,
}

/// Computes VAR(p) Granger causality from `x` -> `y` using OLS via SVD.
///
/// Models:
/// - Restricted: y_t = c + sum_{k=1..p} a_k y_{t-k}
/// - Unrestricted: y_t = c + sum_{k=1..p} a_k y_{t-k} + sum_{k=1..p} b_k x_{t-k}
///
/// Returns `None` if insufficient data or singular matrices.
pub fn compute_granger_var_p(x: &[f64], y: &[f64], max_lag: usize) -> Option<GrangerVarPResult> {
    let n = x.len().min(y.len());
    if n < 2 * max_lag + 5 || max_lag == 0 {
        return None;
    }

    // Build lagged matrices
    let n_eff = n - max_lag;
    let p = max_lag;

    // y_curr: y[p..n-1]
    let y_curr = DVector::from_iterator(n_eff, (max_lag..n).map(|i| y[i]));

    // Design matrices: [1, y_lags..., x_lags...]
    let mut a_res = DMatrix::zeros(n_eff, 1 + p); // restricted: [1, y_{t-1}..y_{t-p}]
    let mut a_unr = DMatrix::zeros(n_eff, 1 + 2 * p); // unrestricted: [1, y_lags, x_lags]

    for (row_idx, t) in (max_lag..n).enumerate() {
        a_res[(row_idx, 0)] = 1.0;
        a_unr[(row_idx, 0)] = 1.0;
        for k in 1..=p {
            a_res[(row_idx, k)] = y[t - k];
            a_unr[(row_idx, k)] = y[t - k];
            a_unr[(row_idx, p + k)] = x[t - k];
        }
    }

    // OLS via SVD (nalgebra)
    let beta_res = linalg_lstsq(&a_res, &y_curr)?;
    let beta_unr = linalg_lstsq(&a_unr, &y_curr)?;

    let rss_res = (y_curr.clone() - a_res * beta_res)
        .norm_squared()
        .max(1e-15);
    let rss_unr = (y_curr - a_unr * beta_unr).norm_squared().max(1e-15);

    let log_ratio = (rss_res / rss_unr).ln().max(0.0);

    let df1 = p as f64;
    let df2 = (n_eff - 2 * p - 1) as f64;
    if df2 <= 0.0 {
        return None;
    }
    let f_stat = ((rss_res - rss_unr).max(0.0) / df1) / (rss_unr / df2);

    // Exact F-test p-value: I_{df2/(df2+df1*F)}(df2/2, df1/2)
    let x_beta = df2 / (df2 + df1 * f_stat);
    let p_value = beta_reg(0.5 * df2, 0.5 * df1, x_beta).clamp(0.0, 1.0);

    Some(GrangerVarPResult {
        log_ratio,
        f_stat,
        p_value,
        df1: p,
        df2: df2 as usize,
        n_eff,
    })
}

/// Result of Gaussian Transfer Entropy computation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransferEntropyGaussianResult {
    /// TE in nats: 0.5 * ln(var(Y|Y_past) / var(Y|Y_past,X_past))
    pub te_nats: f64,
    /// Normalized TE in [0,1] via tanh(te_nats * 3).
    pub te_normalized: f64,
    /// Residual variance of restricted model (Y ~ Y_past).
    pub var_restricted: f64,
    /// Residual variance of unrestricted model (Y ~ Y_past, X_past).
    pub var_unrestricted: f64,
}

/// Computes Gaussian Transfer Entropy X -> Y with lag `k`.
/// TE = H(Y_t | Y_past) - H(Y_t | Y_past, X_past)
/// For Gaussian: TE = 0.5 * ln(var(Y|Y_past) / var(Y|Y_past,X_past))
pub fn compute_transfer_entropy_gaussian(
    x: &[f64],
    y: &[f64],
    k: usize,
) -> Option<TransferEntropyGaussianResult> {
    let n = x.len().min(y.len());
    if n < 8 {
        return None;
    }
    let lag = k.max(1).min(n.saturating_sub(4) / 2);
    if n <= lag + 4 {
        return None;
    }

    let n_eff = n - lag;
    let y_curr = DVector::from_iterator(n_eff, (lag..n).map(|i| y[i]));
    let y_past = DVector::from_iterator(n_eff, (0..n_eff).map(|i| y[i]));
    let x_past = DVector::from_iterator(n_eff, (0..n_eff).map(|i| x[i]));

    if y_curr.variance() < 1e-12 || x_past.variance() < 1e-12 {
        return None;
    }

    // Restricted: Y_t ~ [1, Y_past]
    let mut a_res = DMatrix::zeros(n_eff, 2);
    for i in 0..n_eff {
        a_res[(i, 0)] = 1.0;
        a_res[(i, 1)] = y_past[i];
    }
    let beta_res = linalg_lstsq(&a_res, &y_curr)?;
    let var_res = (y_curr.clone() - a_res * beta_res).variance().max(1e-12);

    // Unrestricted: Y_t ~ [1, Y_past, X_past]
    let mut a_unr = DMatrix::zeros(n_eff, 3);
    for i in 0..n_eff {
        a_unr[(i, 0)] = 1.0;
        a_unr[(i, 1)] = y_past[i];
        a_unr[(i, 2)] = x_past[i];
    }
    let beta_unr = linalg_lstsq(&a_unr, &y_curr.clone())?;
    let var_unr = (y_curr - a_unr * beta_unr).variance().max(1e-12);

    let te_nats = 0.5 * (var_res / var_unr).ln().max(0.0);
    let te_normalized = (te_nats * 3.0).tanh().clamp(0.0, 1.0);

    Some(TransferEntropyGaussianResult {
        te_nats,
        te_normalized,
        var_restricted: var_res,
        var_unrestricted: var_unr,
    })
}

/// Result of discrete Transfer Entropy computation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransferEntropyDiscreteResult {
    /// Transfer entropy in bits.
    pub te_bits: f64,
    /// Normalized TE in [0,1] (divided by max possible TE = log2(n_bins_y)).
    pub te_normalized: f64,
    /// Number of bins used for Y.
    pub n_bins_y: usize,
}

/// Computes discrete Transfer Entropy X -> Y using equal-width binning.
/// TE = H(Y_t | Y_past) - H(Y_t | Y_past, X_past)
pub fn compute_transfer_entropy_discrete(
    x: &[f64],
    y: &[f64],
    k: usize,
    n_bins: usize,
) -> Option<TransferEntropyDiscreteResult> {
    let n = x.len().min(y.len());
    if n < 8 {
        return None;
    }
    let lag = k.max(1).min(n.saturating_sub(4) / 2);
    if n <= lag + 4 || n_bins < 2 {
        return None;
    }

    let n_eff = n - lag;
    let y_curr: Vec<f64> = (lag..n).map(|i| y[i]).collect();
    let y_past: Vec<f64> = (0..n_eff).map(|i| y[i]).collect();
    let x_past: Vec<f64> = (0..n_eff).map(|i| x[i]).collect();

    // Equal-width binning - simpler and more robust
    fn bin_data(data: &[f64], bins: usize) -> Vec<usize> {
        let min_val = data.iter().copied().fold(f64::INFINITY, f64::min);
        let max_val = data.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if (max_val - min_val).abs() < 1e-12 {
            return vec![0; data.len()];
        }
        let bin_width = (max_val - min_val) / bins as f64;
        data.iter()
            .map(|&v| {
                let idx = ((v - min_val) / bin_width).floor() as isize;
                idx.clamp(0, bins as isize - 1) as usize
            })
            .collect()
    }

    let yb = bin_data(&y_past, n_bins);
    let xb = bin_data(&x_past, n_bins);
    let yc = bin_data(&y_curr, n_bins);

    // H(Y|Y_past) = H(Y, Y_past) - H(Y_past)
    let h_y_given_past = conditional_entropy_2d(&yb, &yc);
    // H(Y|Y_past, X_past) = H(Y, Y_past, X_past) - H(Y_past, X_past)
    let h_y_given_both = conditional_entropy_3d(&yb, &xb, &yc);

    let te_bits = (h_y_given_past - h_y_given_both).max(0.0);
    let n_bins_y = yc.iter().max().copied().unwrap_or(0) + 1;
    let max_te = (n_bins_y as f64).log2().max(1.0);
    let te_normalized = (te_bits / max_te).clamp(0.0, 1.0);

    Some(TransferEntropyDiscreteResult {
        te_bits,
        te_normalized,
        n_bins_y,
    })
}

pub fn entropy_1d(data: &[usize]) -> f64 {
    let n = data.len() as f64;
    if n == 0.0 {
        return 0.0;
    }
    let mut counts = std::collections::HashMap::new();
    for &v in data {
        *counts.entry(v).or_insert(0) += 1;
    }
    counts
        .values()
        .map(|&c| {
            let p = c as f64 / n;
            -p * p.log2()
        })
        .sum()
}

fn conditional_entropy_2d(a: &[usize], b: &[usize]) -> f64 {
    let n = a.len() as f64;
    if n == 0.0 {
        return 0.0;
    }
    let mut joint_counts = std::collections::HashMap::new();
    let mut a_counts = std::collections::HashMap::new();
    for (&ai, &bi) in a.iter().zip(b.iter()) {
        *joint_counts.entry((ai, bi)).or_insert(0) += 1;
        *a_counts.entry(ai).or_insert(0) += 1;
    }
    // H(B|A) = -Σ p(a,b) log2(p(a,b)/p(a))
    -joint_counts
        .iter()
        .map(|(&(ai, _bi), &c)| {
            let p_joint = c as f64 / n;
            let p_a = *a_counts.get(&ai).unwrap() as f64 / n;
            p_joint * (p_joint / p_a).log2()
        })
        .sum::<f64>()
}

fn conditional_entropy_3d(a: &[usize], b: &[usize], c: &[usize]) -> f64 {
    let n = a.len() as f64;
    if n == 0.0 {
        return 0.0;
    }
    let mut joint_counts = std::collections::HashMap::new();
    let mut ab_counts = std::collections::HashMap::new();
    for ((&ai, &bi), &ci) in a.iter().zip(b.iter()).zip(c.iter()) {
        *joint_counts.entry((ai, bi, ci)).or_insert(0) += 1;
        *ab_counts.entry((ai, bi)).or_insert(0) += 1;
    }
    // H(C|A,B) = -Σ p(a,b,c) log2(p(a,b,c)/p(a,b))
    -joint_counts
        .iter()
        .map(|(&(ai, bi, _ci), &cnt)| {
            let p_joint = cnt as f64 / n;
            let p_ab = *ab_counts.get(&(ai, bi)).unwrap() as f64 / n;
            p_joint * (p_joint / p_ab).log2()
        })
        .sum::<f64>()
}

/// Result of cross-prediction pair analysis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossPredictionPairResult {
    /// Multi-output OLS R² (source -> target).
    pub r_squared: f64,
    /// Pearson correlation between source and target.
    pub pearson_r: f64,
    /// Normalized Gaussian mutual information: tanh(-0.5 * ln(1 - r²)).
    pub mi_normalized: f64,
    /// Granger causality result (if sufficient data).
    pub granger: Option<GrangerVarPResult>,
    /// Gaussian Transfer Entropy result (if sufficient data).
    pub transfer_entropy: Option<TransferEntropyGaussianResult>,
}

/// Computes cross-prediction metrics from source_series -> target_series.
/// Uses max_lag for VAR(p) Granger; Transfer Entropy uses lag=1.
pub fn compute_cross_prediction_pair(
    source_series: &[f64],
    target_series: &[f64],
    max_lag: usize,
) -> Option<CrossPredictionPairResult> {
    let n = source_series.len().min(target_series.len());
    if n < 5 {
        return None;
    }

    let x = DVector::from_column_slice(source_series);
    let y = DVector::from_column_slice(target_series);

    // Pearson correlation
    let x_mean = x.mean();
    let y_mean = y.mean();
    let x_centered = x.map(|v| v - x_mean);
    let y_centered = y.map(|v| v - y_mean);
    let x_std = x_centered.norm() / (n as f64).sqrt();
    let y_std = y_centered.norm() / (n as f64).sqrt();
    if x_std < 1e-12 || y_std < 1e-12 {
        return None;
    }
    let pearson_r = x_centered.dot(&y_centered) / (x_std * y_std * n as f64);
    let r_squared = (pearson_r * pearson_r).clamp(0.0, 1.0);

    // Gaussian MI: I = -0.5 * ln(1 - r²), normalized via tanh
    let mi_nats = -0.5 * (1.0 - r_squared).max(1e-12).ln();
    let mi_normalized = mi_nats.tanh().clamp(0.0, 1.0);

    // Granger VAR(p)
    let granger = compute_granger_var_p(source_series, target_series, max_lag);

    // Transfer Entropy (Gaussian, lag=1)
    let transfer_entropy = compute_transfer_entropy_gaussian(source_series, target_series, 1);

    Some(CrossPredictionPairResult {
        r_squared,
        pearson_r,
        mi_normalized,
        granger,
        transfer_entropy,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_granger_var_p_known_causal() {
        // y[t] = 2.0 * x[t-1] + noise, x[t] = sin(t)
        let n = 100;
        let mut x = Vec::with_capacity(n);
        let mut y = Vec::with_capacity(n);
        for t in 0..n {
            let xt = (t as f64 * 0.3).sin();
            let yt = if t == 0 {
                0.0
            } else {
                2.0 * ((t - 1) as f64 * 0.3).sin() + 0.01 * (t as f64 * 0.7).cos()
            };
            x.push(xt);
            y.push(yt);
        }
        let res = compute_granger_var_p(&x, &y, 3).unwrap();
        assert!(res.log_ratio > 1.0, "log_ratio={}", res.log_ratio);
        assert!(res.p_value < 1e-6, "p_value={}", res.p_value);
        assert!(res.f_stat > 10.0, "f_stat={}", res.f_stat);
        assert_eq!(res.df1, 3);
        assert_eq!(res.n_eff, n - 3);
    }

    #[test]
    fn test_granger_var_p_no_causality() {
        // Independent series
        let n = 100;
        let x: Vec<f64> = (0..n).map(|t| (t as f64 * 0.3).sin()).collect();
        let y: Vec<f64> = (0..n).map(|t| (t as f64 * 0.5 + 1.0).cos()).collect();
        let res = compute_granger_var_p(&x, &y, 3).unwrap();
        assert!(
            res.p_value > 0.1,
            "p_value should be large for independent series, got {}",
            res.p_value
        );
    }

    #[test]
    fn test_transfer_entropy_gaussian_known() {
        // y[t] = 1.5 * x[t-1] + small noise
        let n = 80;
        let mut x = Vec::with_capacity(n);
        let mut y = Vec::with_capacity(n);
        for t in 0..n {
            let xt = (t as f64 * 0.4).sin();
            let yt = if t == 0 {
                0.0
            } else {
                1.5 * ((t - 1) as f64 * 0.4).sin() + 0.02 * (t as f64 * 0.9).cos()
            };
            x.push(xt);
            y.push(yt);
        }
        let res = compute_transfer_entropy_gaussian(&x, &y, 1).unwrap();
        assert!(res.te_nats > 0.1, "te_nats={}", res.te_nats);
        assert!(
            res.te_normalized > 0.1,
            "te_normalized={}",
            res.te_normalized
        );
        assert!(res.var_unrestricted < res.var_restricted);
    }

    #[test]
    fn test_transfer_entropy_gaussian_independent() {
        let n = 80;
        let x: Vec<f64> = (0..n).map(|t| (t as f64 * 0.3).sin()).collect();
        let y: Vec<f64> = (0..n).map(|t| (t as f64 * 0.7 + 2.0).cos()).collect();
        let res = compute_transfer_entropy_gaussian(&x, &y, 1).unwrap();
        assert!(
            res.te_nats < 0.05,
            "te_nats should be near zero for independent, got {}",
            res.te_nats
        );
    }

    #[test]
    fn test_transfer_entropy_discrete_known() {
        let n = 200;
        let mut x = Vec::with_capacity(n);
        let mut y = Vec::with_capacity(n);
        for t in 0..n {
            let xt = (t as f64 * 0.2).sin();
            let yt = if t == 0 {
                0.0
            } else {
                2.0 * ((t - 1) as f64 * 0.2).sin() + 0.05 * (t as f64 * 0.6).cos()
            };
            x.push(xt);
            y.push(yt);
        }
        let res = compute_transfer_entropy_discrete(&x, &y, 1, 6).unwrap();
        assert!(res.te_bits > 0.1, "te_bits={}", res.te_bits);
        assert!(
            res.te_normalized > 0.05,
            "te_normalized={}",
            res.te_normalized
        );
    }

    #[test]
    fn test_cross_prediction_pair_known() {
        let n = 120;
        let mut x = Vec::with_capacity(n);
        let mut y = Vec::with_capacity(n);
        for t in 0..n {
            let xt = (t as f64 * 0.25).sin();
            let yt = if t == 0 {
                0.0
            } else {
                1.8 * ((t - 1) as f64 * 0.25).sin() + 0.03 * (t as f64 * 0.8).cos()
            };
            x.push(xt);
            y.push(yt);
        }
        let res = compute_cross_prediction_pair(&x, &y, 4).unwrap();
        assert!(res.r_squared > 0.5, "r_squared={}", res.r_squared);
        assert!(res.pearson_r.abs() > 0.5, "pearson_r={}", res.pearson_r);
        assert!(
            res.mi_normalized > 0.3,
            "mi_normalized={}",
            res.mi_normalized
        );
        assert!(res.granger.is_some());
        assert!(res.granger.unwrap().p_value < 1e-4);
        assert!(res.transfer_entropy.is_some());
        assert!(res.transfer_entropy.unwrap().te_normalized > 0.1);
    }

    #[test]
    fn test_cross_prediction_pair_independent() {
        let n = 120;
        let x: Vec<f64> = (0..n).map(|t| (t as f64 * 0.3).sin()).collect();
        let y: Vec<f64> = (0..n).map(|t| (t as f64 * 0.7 + 1.5).cos()).collect();
        let res = compute_cross_prediction_pair(&x, &y, 3).unwrap();
        assert!(res.r_squared < 0.1, "r_squared={}", res.r_squared);
        assert!(
            res.mi_normalized < 0.1,
            "mi_normalized={}",
            res.mi_normalized
        );
        assert!(res.granger.unwrap().p_value > 0.1);
    }
}
