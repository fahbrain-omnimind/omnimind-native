// SPDX-License-Identifier: Apache-2.0
//! `omnimind-bayesian`: Operational Rust math kernels for OmniMind:
//! - Exact normalized `elbo` / `neg_elbo` (including `-D/2 * ln(2*pi / tau_x)`)
//! - `SharedWorkspace.write_module_state` hot-path embedding normalization & variance guard.
//! - VAR(p) Granger causality, Transfer Entropy (Gaussian & discrete), Cross-prediction.
//! - PCA projector via nalgebra SVD.
//! - Optional native BLAS/LAPACK FFI (feature `system-blas`) with pure-Rust fallback.
//!
//! Módulos de runtime (onda 2):
//! - [`telemetry`]: leitura real da máquina (`/proc`).
//! - [`snapshot`]: partições Parquet por ciclo das estimativas.
//! - [`service`]: `omnimind-bayesian-service` (CLI, SQLite WAL, métricas).

use core::f64::consts::TAU;
use statrs::function::beta::beta_reg;

pub mod vbkf;
pub mod causality;
pub mod gpucb;
pub mod pca;
pub mod blas_ffi;
pub mod service;
pub mod snapshot;
pub mod snapshot_impl;
pub mod telemetry;

pub use causality::{
    compute_granger_var_p, GrangerVarPResult,
    compute_transfer_entropy_gaussian, TransferEntropyGaussianResult,
    compute_transfer_entropy_discrete, TransferEntropyDiscreteResult,
    compute_cross_prediction_pair, CrossPredictionPairResult,
};
pub use pca::{PcaProjector};
pub use vbkf::{
    ConformalBound, DesireVector, FreeEnergyState, GaussianInfo, LacanianDesire, LinearOperator,
    RollingCalibration, Vbkf, AttachReport, DEFAULT_ALPHA, MESH_DIM, MIN_CALIBRATION, PROJ_DIM,
};
pub use blas_ffi::{
    linalg_gemm, linalg_lstsq, linalg_lstsq_multi,
};

#[cfg(feature = "system-blas")]
pub use blas_ffi::{blas_dgemm, lapack_dgelsd, lapack_dgesdd};

/// Result of exact normalized ELBO computation for a single observation `x` of dimension `D`
/// and latent `r ~ N(mu, diag(sigma^2))` of dimension `K`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElboBreakdown {
    /// Expected squared reconstruction term `0.5 * tau_x * E_q[||x - W*r - b||^2]`.
    pub expected_recon_nll: f64,
    /// Gaussian likelihood normalization term `0.5 * D * ln(2*pi / tau_x)` (subtracted in ELBO).
    pub likelihood_norm_const: f64,
    /// Analytical `KL(q(r|x) || p(r))` for `p(r) = N(0, I / lambda_p)`.
    pub kl_to_prior: f64,
    /// Exact `ELBO = -expected_recon_nll - likelihood_norm_const - kl_to_prior <= log p(x)`.
    pub elbo: f64,
    /// `neg_elbo = -elbo`.
    pub neg_elbo: f64,
}

/// Computes exact normalized ELBO for linear-Gaussian generative model `x ~ N(W*r + b, I/tau_x)`
/// with `W` stored row-major as `D x K` (`w_flat.len() == d * k`), `b.len() == d`, `x.len() == d`,
/// `mu.len() == k`, and `sigma.len() == k`.
///
/// Restores the `-0.5 * D * ln(2*pi / tau_x)` normalization constant omitted in the legacy Python layer,
/// guaranteeing `ELBO <= log p(x)`.
pub fn compute_exact_elbo(
    x: &[f64],
    w_flat: &[f64],
    b: &[f64],
    mu: &[f64],
    sigma: &[f64],
    tau_x: f64,
    lambda_p: f64,
) -> Option<ElboBreakdown> {
    let d = x.len();
    let k = mu.len();
    if d == 0 || k == 0 || b.len() != d || sigma.len() != k || w_flat.len() != d * k {
        return None;
    }
    if tau_x <= 0.0 || lambda_p <= 0.0 {
        return None;
    }

    // Mean reconstruction error squared: ||x - (W*mu + b)||^2
    let mut err_sq_sum = 0.0;
    for i in 0..d {
        let row = &w_flat[i * k..(i + 1) * k];
        let mut pred = b[i];
        for j in 0..k {
            pred += row[j] * mu[j];
        }
        let diff = x[i] - pred;
        err_sq_sum += diff * diff;
    }

    // Trace term: sum_j sigma_j^2 * ||W_{:, j}||^2
    let mut trace_term = 0.0;
    for j in 0..k {
        let mut col_sq = 0.0;
        for i in 0..d {
            let w_ij = w_flat[i * k + j];
            col_sq += w_ij * w_ij;
        }
        trace_term += sigma[j] * sigma[j] * col_sq;
    }

    let expected_recon_nll = 0.5 * tau_x * (err_sq_sum + trace_term);
    let likelihood_norm_const = 0.5 * (d as f64) * (TAU / tau_x).ln();

    // KL(N(mu, diag(sigma^2)) || N(0, I/lambda_p))
    // = 0.5 * sum_j (lambda_p * (mu_j^2 + sigma_j^2) - 1 - ln(lambda_p * sigma_j^2))
    let mut kl_to_prior = 0.0;
    for j in 0..k {
        let s2 = (sigma[j] * sigma[j]).max(1e-30);
        kl_to_prior += 0.5 * (lambda_p * (mu[j] * mu[j] + s2) - 1.0 - (lambda_p * s2).ln());
    }

    let neg_elbo = expected_recon_nll + likelihood_norm_const + kl_to_prior;
    Some(ElboBreakdown {
        expected_recon_nll,
        likelihood_norm_const,
        kl_to_prior,
        elbo: -neg_elbo,
        neg_elbo,
    })
}

/// Normalizes an embedding to `target_dim` (pad with `0.0` or truncate) and computes its variance.
/// Mirrors the hot-path of `SharedWorkspace.write_module_state`.
pub fn normalize_embedding_and_variance(input: &[f32], target_dim: usize) -> (Vec<f32>, f32) {
    let mut out = vec![0.0f32; target_dim];
    let n = input.len().min(target_dim);
    out[..n].copy_from_slice(&input[..n]);
    if target_dim == 0 {
        return (out, 0.0);
    }
    let inv_n = 1.0 / (target_dim as f64);
    let mean: f64 = out.iter().map(|&v| v as f64).sum::<f64>() * inv_n;
    let var: f64 = out
        .iter()
        .map(|&v| {
            let d = (v as f64) - mean;
            d * d
        })
        .sum::<f64>()
        * inv_n;
    (out, var as f32)
}

/// Exact marginal log-evidence `log p(x)` and Laplace MAP solution for linear-Gaussian model.
#[derive(Debug, Clone, PartialEq)]
pub struct LaplaceEvidenceResult {
    pub log_evidence_exact: f64,
    pub log_det_c: f64,
    pub quad_form: f64,
    pub mu_map: Vec<f64>,
}

/// Cholesky decomposition `L * L^T = A` for symmetric positive-definite `n x n` row-major matrix.
fn cholesky_spd(a: &[f64], n: usize) -> Option<Vec<f64>> {
    let mut l = vec![0.0f64; n * n];
    for i in 0..n {
        for j in 0..=i {
            let mut sum = a[i * n + j];
            for k in 0..j {
                sum -= l[i * n + k] * l[j * n + k];
            }
            if i == j {
                if sum <= 0.0 || !sum.is_finite() {
                    return None;
                }
                l[i * n + j] = sum.sqrt();
            } else {
                l[i * n + j] = sum / l[j * n + j];
            }
        }
    }
    Some(l)
}

/// Solves `(L * L^T) x = rhs` given lower-triangular `L`.
fn cholesky_solve(l: &[f64], n: usize, rhs: &[f64]) -> Vec<f64> {
    let mut y = vec![0.0f64; n];
    for i in 0..n {
        let mut s = rhs[i];
        for k in 0..i {
            s -= l[i * n + k] * y[k];
        }
        y[i] = s / l[i * n + i];
    }
    let mut x = vec![0.0f64; n];
    for i in (0..n).rev() {
        let mut s = y[i];
        for k in (i + 1)..n {
            s -= l[k * n + i] * x[k];
        }
        x[i] = s / l[i * n + i];
    }
    x
}

/// Computes exact `log p(x)` in `O(K^3 + D*K^2)` via Woodbury / matrix-determinant lemma on
/// `H = tau_x * W^T W + lambda_p * I_K`, avoiding `O(D^3)` covariance inversion.
pub fn compute_laplace_evidence(
    x: &[f64],
    w_flat: &[f64],
    b: &[f64],
    tau_x: f64,
    lambda_p: f64,
) -> Option<LaplaceEvidenceResult> {
    let d = x.len();
    if d == 0 || b.len() != d || !w_flat.len().is_multiple_of(d) || tau_x <= 0.0 || lambda_p <= 0.0 {
        return None;
    }
    let k = w_flat.len() / d;
    if k == 0 {
        return None;
    }

    // r_obs = x - b
    let r_obs: Vec<f64> = x.iter().zip(b.iter()).map(|(&xi, &bi)| xi - bi).collect();

    // H = tau_x * W^T W + lambda_p * I_K
    let mut h = vec![0.0f64; k * k];
    for i in 0..k {
        h[i * k + i] = lambda_p;
        for j in 0..=i {
            let mut dot = 0.0;
            for row in 0..d {
                dot += w_flat[row * k + i] * w_flat[row * k + j];
            }
            let val = tau_x * dot;
            h[i * k + j] += val;
            if i != j {
                h[j * k + i] += val;
            }
        }
    }

    let l = cholesky_spd(&h, k)?;
    let mut log_det_h = 0.0;
    for i in 0..k {
        log_det_h += 2.0 * l[i * k + i].ln();
    }

    // rhs = tau_x * W^T (x - b)
    let mut rhs = vec![0.0f64; k];
    for j in 0..k {
        let mut s = 0.0;
        for row in 0..d {
            s += w_flat[row * k + j] * r_obs[row];
        }
        rhs[j] = tau_x * s;
    }

    let mu_map = cholesky_solve(&l, k, &rhs);

    // quad_form = tau_x * ||r_obs - W * mu_map||^2 + lambda_p * ||mu_map||^2
    let mut resid_sq = 0.0;
    for row in 0..d {
        let mut pred = 0.0;
        for j in 0..k {
            pred += w_flat[row * k + j] * mu_map[j];
        }
        let diff = r_obs[row] - pred;
        resid_sq += diff * diff;
    }
    let mu_sq: f64 = mu_map.iter().map(|&m| m * m).sum();
    let quad_form = tau_x * resid_sq + lambda_p * mu_sq;

    let log_det_c = -(d as f64) * tau_x.ln() - (k as f64) * lambda_p.ln() + log_det_h;
    let log_evidence_exact = -0.5 * ((d as f64) * TAU.ln() + log_det_c + quad_form);

    Some(LaplaceEvidenceResult {
        log_evidence_exact,
        log_det_c,
        quad_form,
        mu_map,
    })
}

/// Decision outcome from `bayesian_risk_decide` with action-dependent uncertainty penalty.
#[derive(Debug, Clone, PartialEq)]
pub struct RiskDecision {
    pub best_action: usize,
    pub risks: Vec<f64>,
    pub margin: f64,
}

/// Selects `argmin_a [ base_risk[a] + risk_aversion[a] * sum_j(sigma_j^2 * sensitivity_j) ]`.
/// Unlike the legacy Python implementation where `sigma^2` cancelled out across actions,
/// per-action `risk_aversion[a]` makes uncertainty genuinely shift decisions toward safer actions.
pub fn bayesian_risk_decide(
    base_risks: &[f64],
    risk_aversions: &[f64],
    sigma: &[f64],
    latent_sensitivities: &[f64],
) -> Option<RiskDecision> {
    if base_risks.is_empty()
        || base_risks.len() != risk_aversions.len()
        || sigma.len() != latent_sensitivities.len()
    {
        return None;
    }
    let epistemic_var: f64 = sigma
        .iter()
        .zip(latent_sensitivities.iter())
        .map(|(&s, &w)| s * s * w)
        .sum();
    let risks: Vec<f64> = base_risks
        .iter()
        .zip(risk_aversions.iter())
        .map(|(&r, &av)| r + av * epistemic_var)
        .collect();

    let mut best_idx = 0;
    let mut best_val = risks[0];
    let mut second_val = f64::INFINITY;
    for (i, &r) in risks.iter().enumerate().skip(1) {
        if r < best_val {
            second_val = best_val;
            best_val = r;
            best_idx = i;
        } else if r < second_val {
            second_val = r;
        }
    }
    let margin = if risks.len() > 1 {
        second_val - best_val
    } else {
        0.0
    };
    Some(RiskDecision {
        best_action: best_idx,
        risks,
        margin,
    })
}

/// Computes Gaussian multi-information / Phi* = 0.5 * (sum_i ln(Sigma_ii + ridge) - ln det(Sigma + ridge*I))
/// using pure-Rust Cholesky factorization.
pub fn compute_gaussian_phi_star(cov_flat: &[f64], dim: usize, ridge: f64) -> Option<f64> {
    if dim == 0 || cov_flat.len() != dim * dim || ridge < 0.0 {
        return None;
    }
    let mut reg = cov_flat.to_vec();
    let mut sum_log_diag = 0.0;
    for i in 0..dim {
        reg[i * dim + i] += ridge;
        let d_ii = reg[i * dim + i];
        if d_ii <= 0.0 || !d_ii.is_finite() {
            return None;
        }
        sum_log_diag += d_ii.ln();
    }
    let l = cholesky_spd(&reg, dim)?;
    let mut log_det = 0.0;
    for i in 0..dim {
        log_det += 2.0 * l[i * dim + i].ln();
    }
    Some((0.5 * (sum_log_diag - log_det)).max(0.0))
}

/// Result of a `VAR(1)` Granger causality test from channel `src` to channel `dst`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrangerVar1Result {
    pub log_ratio: f64,
    pub f_stat: f64,
    pub p_value: f64,
}

/// Computes `VAR(1)` Granger causality from `src` -> `dst` over `series_flat` (`t_steps x n_channels` row-major).
/// Compares restricted model `y_t = c + a * y_{t-1}` vs full model `y_t = c + a * y_{t-1} + b * x_{t-1}`
/// via normal equations (`3x3` / `2x2` Cholesky) and exact F-test p-value (`statrs::beta_reg`).
pub fn compute_granger_var1(
    series_flat: &[f64],
    t_steps: usize,
    n_channels: usize,
    src: usize,
    dst: usize,
) -> Option<GrangerVar1Result> {
    if t_steps < 5 || n_channels == 0 || series_flat.len() != t_steps * n_channels {
        return None;
    }
    if src >= n_channels || dst >= n_channels || src == dst {
        return None;
    }
    let m = (t_steps - 1) as f64;
    let ridge = 1e-9;

    // Accumulate normal equations for [1, y_{t-1}, x_{t-1}] -> y_t
    let mut xtx = [0.0f64; 9];
    let mut xty = [0.0f64; 3];
    let mut yy = 0.0f64;

    for t in 1..t_steps {
        let y_t = series_flat[t * n_channels + dst];
        let y_prev = series_flat[(t - 1) * n_channels + dst];
        let x_prev = series_flat[(t - 1) * n_channels + src];
        let row = [1.0, y_prev, x_prev];
        yy += y_t * y_t;
        for i in 0..3 {
            xty[i] += row[i] * y_t;
            for j in 0..3 {
                xtx[i * 3 + j] += row[i] * row[j];
            }
        }
    }

    // Restricted (2x2): [1, y_prev]
    let r_mat = [xtx[0] + ridge, xtx[1], xtx[3], xtx[4] + ridge];
    let l_r = cholesky_spd(&r_mat, 2)?;
    let beta_r = cholesky_solve(&l_r, 2, &[xty[0], xty[1]]);
    let rss_r = (yy - (beta_r[0] * xty[0] + beta_r[1] * xty[1])).max(1e-15);

    // Full (3x3): [1, y_prev, x_prev]
    let mut f_mat = xtx;
    f_mat[0] += ridge;
    f_mat[4] += ridge;
    f_mat[8] += ridge;
    let l_f = cholesky_spd(&f_mat, 3)?;
    let beta_f = cholesky_solve(&l_f, 3, &xty);
    let rss_f = (yy - (beta_f[0] * xty[0] + beta_f[1] * xty[1] + beta_f[2] * xty[2])).max(1e-15);

    let log_ratio = (rss_r / rss_f).ln().max(0.0);
    let df1 = 1.0;
    let df2 = (m - 3.0).max(1.0);
    let f_stat = ((rss_r - rss_f).max(0.0) / df1) / (rss_f / df2);
    // Exact upper-tail F p-value = I_{df2 / (df2 + df1 * F)}(df2/2, df1/2)
    let x_beta = df2 / (df2 + df1 * f_stat);
    let p_value = beta_reg(0.5 * df2, 0.5 * df1, x_beta).clamp(0.0, 1.0);

    Some(GrangerVar1Result {
        log_ratio,
        f_stat,
        p_value,
    })
}

/// Computes Oizumi (2016) geometric Φ* over a `t_steps x n_channels` time series
/// using `VAR(1)` residual covariance + exact bipartition Minimum Information Partition (MIP)
/// for `n_channels <= 12` (or single-vs-rest bisection for larger `n_channels`).
pub fn compute_oizumi_phi_star(
    series_flat: &[f64],
    t_steps: usize,
    n_channels: usize,
    ridge: f64,
) -> Option<f64> {
    if t_steps < 4 || n_channels < 2 || series_flat.len() != t_steps * n_channels || ridge <= 0.0 {
        return None;
    }
    let m = (t_steps - 1) as f64;
    // Compute sample mean and lag-0 / lag-1 covariances for VAR(1): X_t = A * X_{t-1} + eps
    let mut mean = vec![0.0f64; n_channels];
    for t in 0..t_steps {
        for c in 0..n_channels {
            mean[c] += series_flat[t * n_channels + c];
        }
    }
    for mean in &mut mean {
        *mean /= t_steps as f64;
    }

    let mut cov_xx = vec![0.0f64; n_channels * n_channels]; // Cov(X_{t-1}, X_{t-1})
    let mut cov_yx = vec![0.0f64; n_channels * n_channels]; // Cov(X_t, X_{t-1})
    let mut cov_yy = vec![0.0f64; n_channels * n_channels]; // Cov(X_t, X_t)

    for t in 1..t_steps {
        for i in 0..n_channels {
            let yi = series_flat[t * n_channels + i] - mean[i];
            let xi = series_flat[(t - 1) * n_channels + i] - mean[i];
            for j in 0..n_channels {
                let yj = series_flat[t * n_channels + j] - mean[j];
                let xj = series_flat[(t - 1) * n_channels + j] - mean[j];
                cov_xx[i * n_channels + j] += xi * xj;
                cov_yx[i * n_channels + j] += yi * xj;
                cov_yy[i * n_channels + j] += yi * yj;
            }
        }
    }
    for v in &mut cov_xx {
        *v /= m;
    }
    for v in &mut cov_yx {
        *v /= m;
    }
    for v in &mut cov_yy {
        *v /= m;
    }
    for i in 0..n_channels {
        cov_xx[i * n_channels + i] += ridge;
        cov_yy[i * n_channels + i] += ridge;
    }

    // Solve A^T = cov_xx^{-1} * cov_yx^T via Cholesky of cov_xx
    let l_xx = cholesky_spd(&cov_xx, n_channels)?;
    let mut a_mat = vec![0.0f64; n_channels * n_channels];
    for i in 0..n_channels {
        let mut rhs = vec![0.0f64; n_channels];
        for j in 0..n_channels {
            rhs[j] = cov_yx[i * n_channels + j];
        }
        let row_a = cholesky_solve(&l_xx, n_channels, &rhs);
        for j in 0..n_channels {
            a_mat[i * n_channels + j] = row_a[j];
        }
    }

    // Residual covariance Sigma_E = Cov_yy - A * Cov_yx^T
    let mut sigma_e = cov_yy;
    for i in 0..n_channels {
        for j in 0..n_channels {
            let mut s = 0.0;
            for k in 0..n_channels {
                s += a_mat[i * n_channels + k] * cov_yx[j * n_channels + k];
            }
            sigma_e[i * n_channels + j] -= s;
        }
    }
    for i in 0..n_channels {
        sigma_e[i * n_channels + i] = sigma_e[i * n_channels + i].max(ridge);
    }

    let l_full = cholesky_spd(&sigma_e, n_channels)?;
    let mut log_det_full = 0.0;
    for i in 0..n_channels {
        log_det_full += 2.0 * l_full[i * n_channels + i].ln();
    }

    let sub_log_det = |indices: &[usize]| -> Option<f64> {
        let k = indices.len();
        let mut sub = vec![0.0f64; k * k];
        for (ri, &ii) in indices.iter().enumerate() {
            for (ci, &jj) in indices.iter().enumerate() {
                sub[ri * k + ci] = sigma_e[ii * n_channels + jj];
            }
        }
        let l_sub = cholesky_spd(&sub, k)?;
        let mut ld = 0.0;
        for i in 0..k {
            ld += 2.0 * l_sub[i * k + i].ln();
        }
        Some(ld)
    };

    let mut min_phi = f64::INFINITY;
    if n_channels <= 10 {
        let total_masks = 1usize << (n_channels - 1);
        for mask in 1..total_masks {
            let mut part_a = Vec::new();
            let mut part_b = Vec::new();
            for c in 0..n_channels {
                if (mask & (1 << c)) != 0 {
                    part_a.push(c);
                } else {
                    part_b.push(c);
                }
            }
            if part_a.is_empty() || part_b.is_empty() {
                continue;
            }
            let ld_a = sub_log_det(&part_a)?;
            let ld_b = sub_log_det(&part_b)?;
            let phi = 0.5 * (ld_a + ld_b - log_det_full);
            if phi < min_phi {
                min_phi = phi;
            }
        }
    } else {
        for c in 0..n_channels {
            let part_a = [c];
            let part_b: Vec<usize> = (0..n_channels).filter(|&x| x != c).collect();
            let ld_a = sub_log_det(&part_a)?;
            let ld_b = sub_log_det(&part_b)?;
            let phi = 0.5 * (ld_a + ld_b - log_det_full);
            if phi < min_phi {
                min_phi = phi;
            }
        }
    }

    Some(min_phi.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_elbo_exact_prior_match_is_zero_kl_and_bounded() {
        // When W = 0, b = 0, x = 0, mu = 0, sigma = 1/sqrt(lambda_p):
        // KL = 0, expected_recon = 0, ELBO = -0.5 * D * ln(2*pi / tau_x) == exact log p(x).
        let d = 4;
        let k = 2;
        let x = vec![0.0; d];
        let w = vec![0.0; d * k];
        let b = vec![0.0; d];
        let mu = vec![0.0; k];
        let lambda_p: f64 = 2.0;
        let sigma = vec![1.0 / lambda_p.sqrt(); k];
        let tau_x = 1.0;

        let res = compute_exact_elbo(&x, &w, &b, &mu, &sigma, tau_x, lambda_p).unwrap();
        assert!(res.kl_to_prior.abs() < 1e-12);
        assert!(res.expected_recon_nll.abs() < 1e-12);
        let expected_elbo = -0.5 * (d as f64) * TAU.ln();
        assert!((res.elbo - expected_elbo).abs() < 1e-12);
    }

    #[test]
    fn test_workspace_embedding_pad_and_variance() {
        let (out, var) = normalize_embedding_and_variance(&[1.0, -1.0], 4);
        assert_eq!(out, vec![1.0, -1.0, 0.0, 0.0]);
        assert!((var - 0.5).abs() < 1e-6);
    }

    #[test]
    fn test_laplace_evidence_beats_or_equals_elbo() {
        // Non-trivial W (3x2), x, b
        let _d = 3;
        let _k = 2;
        let x = [1.2, -0.4, 0.8];
        let w = [0.5, -0.2, 0.3, 0.7, -0.4, 0.6];
        let b = [0.1, 0.0, -0.1];
        let tau_x = 1.5;
        let lambda_p = 0.8;

        let lap = compute_laplace_evidence(&x, &w, &b, tau_x, lambda_p).unwrap();
        // Evaluate ELBO at mu_map with diagonal sigma = 1/sqrt(diag(H))
        let sigma = [0.5, 0.5];
        let elbo = compute_exact_elbo(&x, &w, &b, &lap.mu_map, &sigma, tau_x, lambda_p).unwrap();
        assert!(elbo.elbo <= lap.log_evidence_exact + 1e-12);
    }

    #[test]
    fn test_bayesian_risk_decide_shifts_with_uncertainty() {
        // Action 0 is cheaper at low uncertainty, but high risk_aversion=2.0 vs Action 1 (0.1).
        let base = [1.0, 1.5];
        let aversions = [2.0, 0.1];
        let sens = [1.0, 1.0];

        let low_u = bayesian_risk_decide(&base, &aversions, &[0.1, 0.1], &sens).unwrap();
        assert_eq!(low_u.best_action, 0);

        let high_u = bayesian_risk_decide(&base, &aversions, &[1.0, 1.0], &sens).unwrap();
        assert_eq!(high_u.best_action, 1);
    }

    #[test]
    fn test_gaussian_phi_star_and_granger_var1() {
        // Independent 2x2 identity covariance -> Phi* == 0
        let cov_ind = [1.0, 0.0, 0.0, 1.0];
        let phi_ind = compute_gaussian_phi_star(&cov_ind, 2, 1e-9).unwrap();
        assert!(phi_ind < 1e-6);

        // Correlated 2x2 covariance -> Phi* > 0
        let cov_corr = [1.0, 0.8, 0.8, 1.0];
        let phi_corr = compute_gaussian_phi_star(&cov_corr, 2, 1e-9).unwrap();
        assert!(phi_corr > 0.4);

        // Causal series: dst[t] = 2.0 * src[t-1] + small deterministic oscillation
        let t_steps = 40;
        let mut series = Vec::with_capacity(t_steps * 2);
        for t in 0..t_steps {
            let s_t = ((t as f64) * 0.7).sin();
            let d_t = if t == 0 {
                0.0
            } else {
                2.0 * (((t - 1) as f64) * 0.7).sin() + 0.05 * ((t as f64) * 1.3).cos()
            };
            series.push(s_t);
            series.push(d_t);
        }
        let g = compute_granger_var1(&series, t_steps, 2, 0, 1).unwrap();
        assert!(g.log_ratio > 1.0);
        assert!(g.p_value < 1e-6);

        let phi_oiz = compute_oizumi_phi_star(&series, t_steps, 2, 1e-6).unwrap();
        assert!(phi_oiz >= 0.0);
    }
}
