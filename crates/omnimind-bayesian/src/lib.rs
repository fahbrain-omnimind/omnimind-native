// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-bayesian`: Operational Rust math kernels for OmniMind:
//! - Exact normalized `elbo` / `neg_elbo` (including `-D/2 * ln(2*pi / tau_x)`)
//! - `SharedWorkspace.write_module_state` hot-path embedding normalization & variance guard.

use core::f64::consts::TAU;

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
    if d == 0 || b.len() != d || w_flat.len() % d != 0 || tau_x <= 0.0 || lambda_p <= 0.0 {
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
        let d = 3;
        let k = 2;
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
}
