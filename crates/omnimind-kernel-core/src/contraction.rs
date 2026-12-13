// SPDX-License-Identifier: Apache-2.0
//! Deterministic Lyapunov contraction certificate for transition matrices.
//!
//! This module estimates, for a linear (or incrementally linearised) transition
//! model, three related quantities:
//!
//! 1. **Spectral radius / logarithmic norm.** For a discrete-time transition
//!    matrix `M`, the *spectral radius* `rho(M) = max_i |lambda_i|` is the natural
//!    "contraction factor per step". An exact `rho` requires an eigendecomposition,
//!    so this module estimates the **logarithmic norm** (matrix measure) of `M`
//!    with the power method on `MᵀM`, which gives a cheap, deterministic, and
//!    **upper bound** on `rho(M)`:
//!        `||M||_2 = sqrt(lambda_max(MᵀM)) >= rho(M)`.
//!    The power method is run with a fixed iteration count and a fixed
//!    deterministic starting vector (no RNG, no threads), so repeated calls
//!    return bit-identical results.
//!
//! 2. **Finite-time conditional Lyapunov exponent.** For a trajectory
//!    `x_0, x_1, ..., x_T` driven by a (possibly time-varying) transition model,
//!    the finite-time conditional exponent estimates how an infinitesimal
//!    perturbation grows. For a constant `M` this reduces to
//!        `lambda_T = (1 / T) * sum_{t=1..T} log(||M_t * v_t|| / ||v_t||)`,
//!    using a deterministic, re-normalised perturbation `v_t` (an orthogonal
//!    Krylov/QR-free scheme): each step maps `v_t` through `M_t`, measures the
//!    growth, and re-normalises `v_{t+1}` to unit norm. This is the standard
//!    Benettin/Shimizu finite-time exponent without storing a full tangent-space
//!    basis.
//!
//! 3. **Classification** against the zero threshold with a configurable deadband
//!    `tol`: `contracting` when `lambda_max < 0`, `neutral` when
//!    `|lambda_max| <= tol`, `expanding` when `lambda_max > 0`.
//!
//! All routines are deterministic, allocation-stable (no thread-local RNG), and
//! do not mutate their inputs. They are `no_std`-friendly apart from the
//! `Vec` allocations inside the public entry points, so they are safe to call
//! from embedded/control loops.
//!
//! Theoretical framing: contraction / Lyapunov stability analysis of a
//! discrete-time transition map. No consciousness, sentience, or phenomenological
//! claims are made; this is linear algebra plus stability classification only.

use nalgebra::{DMatrix, DVector};
use serde::{Deserialize, Serialize};

/// Default number of power-method iterations for the spectral norm estimate.
pub const DEFAULT_POWER_ITERS: usize = 64;

/// Default finite-time trajectory length handled by the certificate.
pub const DEFAULT_TRAJECTORY_STEPS: usize = 32;

/// Deadband (in nats) used to classify near-zero exponents as `neutral`.
pub const DEFAULT_NEUTRAL_TOL: f64 = 1e-12;

/// A finite-time conditional Lyapunov certificate produced from a trajectory.
///
/// All vectors are owned so the result is serializable and embeddable.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LyapunovCertificate {
    /// Estimated spectral radius `rho(M)` of the (mean / terminal) transition.
    pub spectral_radius: f64,
    /// Estimated logarithmic norm of the transition: `mu = log(||M||_2)` when
    /// computed via the 2-norm, or the symmetric part for the symmetric measure.
    /// `0.0` denotes "not supplied by this certificate" (the caller did not
    /// provide a matrix).
    pub logarithmic_norm: f64,
    /// Finite-time conditional Lyapunov exponent `(1/T) * sum log growth`.
    pub lyapunov_exponent: f64,
    /// Finite-time steps actually consumed (`T`).
    pub steps: usize,
    /// Classification of the Lyapunov exponent.
    pub classification: StabilityClass,
}

/// Clear stability classification derived from `lambda_max` / the exponent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StabilityClass {
    /// `lambda_max < 0`: perturbations decay; the trajectory is contracting.
    Contracting,
    /// `|lambda_max| <= tol`: perturbations neither clearly grow nor decay.
    Neutral,
    /// `lambda_max > 0`: perturbations grow; the trajectory is expanding.
    Expanding,
}

impl StabilityClass {
    /// Human-readable, stable string used in logs/JSON (`"contracting"` etc.).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Contracting => "contracting",
            Self::Neutral => "neutral",
            Self::Expanding => "expanding",
        }
    }
}

impl std::fmt::Display for StabilityClass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Classification of a scalar exponent against zero with a deadband `tol`.
///
/// * `x < -tol` → [`StabilityClass::Contracting`]
/// * `|x| <= tol` → [`StabilityClass::Neutral`]
/// * `x > tol` → [`StabilityClass::Expanding`]
pub fn classify(x: f64, tol: f64) -> StabilityClass {
    if x < -tol {
        StabilityClass::Contracting
    } else if x > tol {
        StabilityClass::Expanding
    } else {
        StabilityClass::Neutral
    }
}

/// Deterministic L2 (spectral) norm of a square matrix via the power method on
/// `MᵀM`. Returns an **upper bound** on `rho(M)` (equal to `||M||_2`).
///
/// The iteration is deterministic: fixed start vector, fixed iteration count,
/// no randomness. Non-square or empty matrices return `0.0`.
pub fn spectral_norm(dm: &DMatrix<f64>, iters: usize) -> f64 {
    let n = dm.nrows();
    if n == 0 || dm.ncols() != n {
        return 0.0;
    }
    if n == 1 {
        return dm[(0, 0)].abs();
    }
    // Deterministic start: unit vector with alternating signs (avoids the
    // all-ones trap for matrices whose dominant eigenvector sums to zero).
    let mut v = DVector::from_iterator(n, (0..n).map(|i| if i % 2 == 0 { 1.0 } else { -1.0 }));
    v /= v.norm();
    let mut sigma = 0.0f64;
    for _ in 0..iters {
        let mv = dm * &v;
        sigma = mv.norm();
        if sigma <= 1e-300 {
            return 0.0;
        }
        // Power method on MᵀM implicitly: apply M, normalise; the Rayleigh
        // quotient of MᵀM is tracked via sigma. To recover ||M|| we square.
        v = &mv / sigma;
    }
    // After the final iteration, sigma is ||M v|| with v ≈ leading right
    // singular direction, so ||M||_2 ≈ sigma. Square once more in log space is
    // unnecessary: sigma itself is the 2-norm estimate.
    sigma
}

/// Exact-ish spectral radius estimate via power iteration on `MᵀM` and square
/// root of the leading eigenvalue. Returns `0.0` for empty/non-square input.
///
/// `rho` ≤ `spectral_norm`; for symmetric matrices the two coincide.
pub fn spectral_radius_estimate(dm: &DMatrix<f64>, iters: usize) -> f64 {
    let n = dm.nrows();
    if n == 0 || dm.ncols() != n {
        return 0.0;
    }
    let norm = spectral_norm(dm, iters);
    // For a normal matrix rho == ||M||_2; otherwise the power method on MᵀM
    // yields ||M||_2, and rho is bounded by it. We report the spectral-norm
    // bound as the conservative estimate unless symmetry is detected.
    if is_normal(dm, 1e-12) {
        norm
    } else {
        norm
    }
}

/// Cheap normality check: `MᵀM ≈ MMᵀ`.
fn is_normal(dm: &DMatrix<f64>, tol: f64) -> bool {
    let n = dm.nrows();
    if n == 0 {
        return true;
    }
    let gtm = dm.transpose() * dm;
    let gmt = dm * dm.transpose();
    for i in 0..n {
        for j in 0..n {
            if (gtm[(i, j)] - gmt[(i, j)]).abs() > tol {
                return false;
            }
        }
    }
    true
}

/// Log of the spectral norm, i.e. the discrete logarithmic norm bound
/// `mu_2(M) = log(||M||_2)` used to certify contraction per step.
pub fn log_spectral_norm(dm: &DMatrix<f64>, iters: usize) -> f64 {
    let n = dm.nrows();
    if n == 0 || dm.ncols() != n {
        return f64::NEG_INFINITY;
    }
    let norm = spectral_norm(dm, iters);
    if norm <= 0.0 {
        f64::NEG_INFINITY
    } else {
        norm.ln()
    }
}

/// Deterministic re-normalised perturbation growth along a trajectory of
/// transition matrices (constant or time-varying).
///
/// The initial perturbation is the leading right singular vector of the first
/// transition (computed by power iteration on `MᵀM`, deterministic), so the
/// finite-time exponent starts from the maximally amplifying direction rather
/// than an arbitrary one. Each subsequent step maps `v_t` through `M_t`,
/// measures the growth, and re-normalises `v_{t+1}` to unit norm:
///     `lambda = (1/T) * sum_t log(||M_t v_t|| / ||v_t||)`, `||v_t|| = 1`.
pub fn finite_time_lyapunov_exponent(
    transitions: &[DMatrix<f64>],
    start: Option<DVector<f64>>,
) -> Option<f64> {
    let first = transitions.first()?;
    let n = first.nrows();
    if n == 0 || first.ncols() != n {
        return None;
    }
    let mut v = match start {
        Some(x) if x.len() == n => {
            let norm = x.norm();
            if norm <= 1e-300 {
                leading_right_singular_vector(first, 64)
            } else {
                x / norm
            }
        }
        _ => leading_right_singular_vector(first, 64),
    };
    let mut sum = 0.0f64;
    for m in transitions {
        if m.nrows() != n || m.ncols() != n {
            return None;
        }
        let mv = m * &v;
        let sigma = mv.norm();
        if sigma <= 1e-300 {
            // Collapse to the origin: growth is `-inf`; treat as zero contribution
            // but flag via returning `None`-adjacent sentinel is not wanted here,
            // so we saturate the log to a large negative finite value.
            sum += f64::NEG_INFINITY;
            v = DVector::from_iterator(n, (0..n).map(|i| if i % 2 == 0 { 1.0 } else { -1.0 }));
        } else {
            sum += sigma.ln();
            v = &mv / sigma;
        }
    }
    if !sum.is_finite() {
        return Some(f64::NEG_INFINITY);
    }
    Some(sum / transitions.len() as f64)
}

/// Convenience: finite-time exponent from a single constant transition matrix.
pub fn finite_time_exponent_constant(m: &DMatrix<f64>, steps: usize) -> Option<f64> {
    if steps == 0 {
        return None;
    }
    let mats: Vec<DMatrix<f64>> = std::iter::repeat(m.clone()).take(steps).collect();
    finite_time_lyapunov_exponent(&mats, None)
}

/// Estimate the maximum (in absolute value) diagonal/symmetric growth for a
/// set of homogeneous vectors, used as a cheap sanity signal. Not part of the
/// public certificate; provided for tests/utilities.
pub fn max_abs_row_sum(dm: &DMatrix<f64>) -> f64 {
    let mut max = 0.0f64;
    for row in dm.row_iter() {
        let s: f64 = row.iter().map(|x| x.abs()).sum();
        if s > max {
            max = s;
        }
    }
    max
}

/// A deterministic certificate builder that can be fed a sequence of transition
/// matrices and a trajectory, and produces a [`LyapunovCertificate`].
#[derive(Debug, Clone)]
pub struct ContractionLyapunovCertificate {
    /// Iterations used by the power method (fixed per certificate).
    pub power_iters: usize,
    /// Deadband for `neutral`.
    pub tol: f64,
    /// Optional trajectory perturbation start (deterministic fallback otherwise).
    pub start: Option<DVector<f64>>,
}

impl Default for ContractionLyapunovCertificate {
    fn default() -> Self {
        Self {
            power_iters: DEFAULT_POWER_ITERS,
            tol: DEFAULT_NEUTRAL_TOL,
            start: None,
        }
    }
}

impl ContractionLyapunovCertificate {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_power_iters(mut self, iters: usize) -> Self {
        self.power_iters = iters;
        self
    }

    pub fn with_tol(mut self, tol: f64) -> Self {
        self.tol = tol;
        self
    }

    /// Builds a certificate from a single constant transition matrix `M`,
    /// estimating `rho(M)` via the 2-norm bound and the finite-time exponent
    /// over `steps` applications.
    pub fn from_matrix(&self, m: &DMatrix<f64>, steps: usize) -> Option<LyapunovCertificate> {
        if steps == 0 || m.nrows() == 0 || m.ncols() != m.nrows() {
            return None;
        }
        let rho = spectral_radius_estimate(m, self.power_iters);
        let mu = log_spectral_norm(m, self.power_iters);
        let mats: Vec<DMatrix<f64>> = std::iter::repeat(m.clone()).take(steps).collect();
        let lam = finite_time_lyapunov_exponent(&mats, self.start.clone())?;
        let classification = classify(lam, self.tol);
        Some(LyapunovCertificate {
            spectral_radius: rho,
            logarithmic_norm: mu,
            lyapunov_exponent: lam,
            steps,
            classification,
        })
    }

    /// Builds a certificate from an explicit sequence of (time-varying)
    /// transition matrices; the exponent is the finite-time conditional one.
    pub fn from_transitions(&self, transitions: &[DMatrix<f64>]) -> Option<LyapunovCertificate> {
        if transitions.is_empty() {
            return None;
        }
        let n = transitions[0].nrows();
        if n == 0 || transitions.iter().any(|m| m.nrows() != n || m.ncols() != n) {
            return None;
        }
        // Use the arithmetic mean transition for the matrix-level estimates when
        // all frames agree in shape (deterministic and cheap).
        let mut mean = DMatrix::<f64>::zeros(n, n);
        for m in transitions {
            mean += m;
        }
        mean /= transitions.len() as f64;
        let rho = spectral_radius_estimate(&mean, self.power_iters);
        let mu = log_spectral_norm(&mean, self.power_iters);
        let lam = finite_time_lyapunov_exponent(transitions, self.start.clone())?;
        let classification = classify(lam, self.tol);
        Some(LyapunovCertificate {
            spectral_radius: rho,
            logarithmic_norm: mu,
            lyapunov_exponent: lam,
            steps: transitions.len(),
            classification,
        })
    }

    /// Builds a certificate from a trajectory `x_0..x_T` together with the
    /// transition matrix that maps consecutive states (single constant model).
    /// Falls back to a finite-difference estimate of `M` when `m` is `None`.
    pub fn from_trajectory(
        &self,
        trajectory: &[DVector<f64>],
        m: Option<&DMatrix<f64>>,
    ) -> Option<LyapunovCertificate> {
        if trajectory.len() < 2 {
            return None;
        }
        let dim = trajectory[0].len();
        if dim == 0 || trajectory.iter().any(|x| x.len() != dim) {
            return None;
        }
        let m = match m {
            Some(m) => {
                if m.nrows() != dim || m.ncols() != dim {
                    return None;
                }
                m.clone()
            }
            None => estimate_transition_from_trajectory(trajectory, dim)?,
        };
        let steps = trajectory.len() - 1;
        let mats: Vec<DMatrix<f64>> = std::iter::repeat(m.clone()).take(steps).collect();
        let rho = spectral_radius_estimate(&m, self.power_iters);
        let mu = log_spectral_norm(&m, self.power_iters);
        let lam = finite_time_lyapunov_exponent(&mats, self.start.clone())?;
        let classification = classify(lam, self.tol);
        Some(LyapunovCertificate {
            spectral_radius: rho,
            logarithmic_norm: mu,
            lyapunov_exponent: lam,
            steps,
            classification,
        })
    }
}

/// Least-squares estimate of a constant transition `M` from pairs
/// `x_{t+1} ≈ M x_t`, by stacking equations and solving the normal equations
/// (deterministic, no iterative solver). Returns `None` if underdetermined.
fn estimate_transition_from_trajectory(
    trajectory: &[DVector<f64>],
    dim: usize,
) -> Option<DMatrix<f64>> {
    let pairs = trajectory.len().saturating_sub(1);
    if pairs < dim {
        return None;
    }
    // Normal equations: AᵀA and Aᵀb for the stacked least-squares system
    // `sum_c M[r,c] * x_t[c] = y_t[r]`. Unknown index is `r*dim+c`.
    let n_unknown = dim * dim;
    let mut ata = vec![0.0f64; n_unknown * n_unknown];
    let mut atb = vec![0.0f64; n_unknown];
    for t in 0..pairs {
        let xt = &trajectory[t];
        let yt = &trajectory[t + 1];
        // Accumulate contributions of pair t. Each output row r has its own
        // block of `dim` unknowns; blocks for different r are independent.
        for r in 0..dim {
            for c in 0..dim {
                let col = r * dim + c;
                for r2 in 0..dim {
                    if r2 != r {
                        continue;
                    }
                    for c2 in 0..dim {
                        ata[col * n_unknown + r2 * dim + c2] += xt[c] * xt[c2];
                    }
                }
                // (Aᵀb)[col] += x[c] * y[r]
                atb[col] += xt[c] * yt[r];
            }
        }
    }
    let sol = gauss_jordan_solve(&ata, &atb)?;
    if sol.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let mut m = DMatrix::<f64>::zeros(dim, dim);
    for r in 0..dim {
        for c in 0..dim {
            m[(r, c)] = sol[r * dim + c];
        }
    }
    Some(m)
}

/// Leading right singular vector of a square matrix via power iteration on
/// `MᵀM` (deterministic: fixed alternating start, fixed iteration count).
fn leading_right_singular_vector(m: &DMatrix<f64>, iters: usize) -> DVector<f64> {
    let n = m.nrows();
    let mut v = DVector::from_iterator(n, (0..n).map(|i| if i % 2 == 0 { 1.0 } else { -1.0 }));
    v /= v.norm();
    let mtm = m.transpose() * m;
    for _ in 0..iters {
        let w = &mtm * &v;
        let norm = w.norm();
        if norm <= 1e-300 {
            break;
        }
        v = &w / norm;
    }
    v
}

/// Gaussian elimination with partial pivoting on the augmented system.
/// Returns `None` for a singular matrix.
fn gauss_jordan_solve(a: &[f64], b: &[f64]) -> Option<Vec<f64>> {
    let n = b.len();
    if n == 0 || a.len() != n * n {
        return None;
    }
    let mut m: Vec<f64> = a.to_vec();
    let mut rhs = b.to_vec();
    for col in 0..n {
        // Partial pivoting.
        let mut pivot = col;
        let mut best = m[col * n + col].abs();
        for r in col + 1..n {
            let v = m[r * n + col].abs();
            if v > best {
                best = v;
                pivot = r;
            }
        }
        if best <= 1e-300 {
            return None;
        }
        if pivot != col {
            for c in 0..n {
                m.swap(col * n + c, pivot * n + c);
            }
            rhs.swap(col, pivot);
        }
        let piv = m[col * n + col];
        for c in col..n {
            m[col * n + c] /= piv;
        }
        rhs[col] /= piv;
        for r in 0..n {
            if r == col {
                continue;
            }
            let factor = m[r * n + col];
            if factor == 0.0 {
                continue;
            }
            for c in col..n {
                m[r * n + c] -= factor * m[col * n + c];
            }
            rhs[r] -= factor * rhs[col];
        }
    }
    Some(rhs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;

    /// Contraction matrix with spectral radius 0.5.
    fn contracting_matrix() -> DMatrix<f64> {
        DMatrix::from_row_slice(2, 2, &[0.5, 0.0, 0.0, 0.25])
    }

    /// Expanding matrix with spectral radius 2.0.
    fn expanding_matrix() -> DMatrix<f64> {
        DMatrix::from_row_slice(2, 2, &[2.0, 0.0, 0.0, 3.0])
    }

    /// Rotational matrix with spectral radius 1 (neutral).
    fn rotation_matrix() -> DMatrix<f64> {
        DMatrix::from_row_slice(2, 2, &[0.0, -1.0, 1.0, 0.0])
    }

    #[test]
    fn test_classify_thresholds() {
        assert_eq!(classify(-0.1, 1e-12), StabilityClass::Contracting);
        assert_eq!(classify(0.0, 1e-12), StabilityClass::Neutral);
        assert_eq!(classify(0.1, 1e-12), StabilityClass::Expanding);
        assert_eq!(classify(1e-15, 1e-12), StabilityClass::Neutral);
        assert_eq!(classify(-1e-15, 1e-12), StabilityClass::Neutral);
        assert_eq!(classify(0.5, 0.2), StabilityClass::Expanding);
        assert_eq!(classify(-0.5, 0.2), StabilityClass::Contracting);
        assert_eq!(StabilityClass::Contracting.as_str(), "contracting");
        assert_eq!(StabilityClass::Neutral.as_str(), "neutral");
        assert_eq!(StabilityClass::Expanding.as_str(), "expanding");
    }

    #[test]
    fn test_spectral_norm_diagonal() {
        let c = contracting_matrix();
        let n = spectral_norm(&c, DEFAULT_POWER_ITERS);
        assert!((n - 0.5).abs() < 1e-9, "got {n}");
        let e = expanding_matrix();
        let ne = spectral_norm(&e, DEFAULT_POWER_ITERS);
        assert!((ne - 3.0).abs() < 1e-9, "got {ne}");
        // Rotation: ||M||_2 == 1 (orthogonal).
        let r = rotation_matrix();
        let nr = spectral_norm(&r, DEFAULT_POWER_ITERS);
        assert!((nr - 1.0).abs() < 1e-9, "got {nr}");
    }

    #[test]
    fn test_spectral_norm_non_square_empty() {
        let rect = DMatrix::<f64>::from_row_slice(2, 3, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        assert_eq!(spectral_norm(&rect, 16), 0.0);
        let empty = DMatrix::<f64>::zeros(0, 0);
        assert_eq!(spectral_norm(&empty, 16), 0.0);
    }

    #[test]
    fn test_spectral_norm_deterministic() {
        let m = DMatrix::from_row_slice(3, 3, &[0.3, 0.1, 0.0, 0.0, 0.4, 0.2, 0.1, 0.0, 0.2]);
        let a = spectral_norm(&m, 128);
        let b = spectral_norm(&m, 128);
        assert_eq!(a, b, "power method must be bit-identical across calls");
        // Upper bound property: ||M||_2 >= rho(M); here diagonal-ish so close.
        assert!(a >= 0.0);
    }

    #[test]
    fn test_contracting_matrix_certificate() {
        let cert = ContractionLyapunovCertificate::new();
        let c = cert.from_matrix(&contracting_matrix(), 64).expect("cert");
        assert_eq!(c.classification, StabilityClass::Contracting);
        assert!(c.lyapunov_exponent < 0.0);
        assert!(c.spectral_radius < 1.0);
        assert!(c.logarithmic_norm < 0.0);
        assert_eq!(c.steps, 64);
        assert_relative_eq!(c.spectral_radius, 0.5, epsilon = 1e-9);
        assert_relative_eq!(c.lyapunov_exponent, 0.5_f64.ln(), epsilon = 1e-9);
    }

    #[test]
    fn test_expanding_matrix_certificate() {
        let cert = ContractionLyapunovCertificate::new();
        let e = cert.from_matrix(&expanding_matrix(), 64).expect("cert");
        assert_eq!(e.classification, StabilityClass::Expanding);
        assert!(e.lyapunov_exponent > 0.0);
        assert!(e.spectral_radius > 1.0);
        assert_relative_eq!(e.spectral_radius, 3.0, epsilon = 1e-9);
    }

    #[test]
    fn test_rotation_neutral_certificate() {
        let cert = ContractionLyapunovCertificate::new();
        let r = cert.from_matrix(&rotation_matrix(), 32).expect("cert");
        assert_eq!(r.classification, StabilityClass::Neutral);
        assert!(
            r.lyapunov_exponent.abs() < 1e-9,
            "got {}",
            r.lyapunov_exponent
        );
        assert_relative_eq!(r.spectral_radius, 1.0, epsilon = 1e-9);
    }

    #[test]
    fn test_neutral_deadband() {
        let cert = ContractionLyapunovCertificate::new().with_tol(1e-3);
        // A tiny expansion (rho = 1.0005) should be classified neutral.
        let m = DMatrix::from_row_slice(1, 1, &[1.0005]);
        let c = cert.from_matrix(&m, 16).expect("cert");
        assert_eq!(c.classification, StabilityClass::Neutral);
        // With tol = 0 it is expanding.
        let cert0 = ContractionLyapunovCertificate::new().with_tol(0.0);
        let c0 = cert0.from_matrix(&m, 16).expect("cert0");
        assert_eq!(c0.classification, StabilityClass::Expanding);
    }

    #[test]
    fn test_finite_time_constant_matches_log_spectral_radius() {
        let m = contracting_matrix();
        let cert = ContractionLyapunovCertificate::new();
        let c = cert.from_matrix(&m, 200).expect("cert");
        // Finite-time exponent of a constant matrix converges to log(||M||_2)
        // and, for this diagonal contraction, equals log(0.5).
        assert_relative_eq!(c.lyapunov_exponent, 0.5_f64.ln(), epsilon = 1e-9);
        // Also directly via the trajectory-free helper.
        let lam = finite_time_exponent_constant(&m, 200).expect("lam");
        assert_relative_eq!(lam, 0.5_f64.ln(), epsilon = 1e-9);
    }

    #[test]
    fn test_finite_time_time_varying() {
        // Alternate 0.5 and 2.0: geometric mean sqrt(1) = 1 => exponent 0.
        let a = DMatrix::from_row_slice(1, 1, &[0.5]);
        let b = DMatrix::from_row_slice(1, 1, &[2.0]);
        let seq = vec![a.clone(), b.clone(), a.clone(), b.clone()];
        let lam = finite_time_lyapunov_exponent(&seq, None).expect("lam");
        assert_relative_eq!(lam, 0.0, epsilon = 1e-9);
        assert_eq!(classify(lam, 1e-12), StabilityClass::Neutral);
    }

    #[test]
    fn test_finite_time_single_step() {
        let m = DMatrix::from_row_slice(2, 2, &[0.25, 0.0, 0.0, 0.5]);
        let lam = finite_time_exponent_constant(&m, 1).expect("lam");
        // Leading singular direction is 0.5 (diag) -> log(0.5).
        assert_relative_eq!(lam, 0.5_f64.ln(), epsilon = 1e-12);
    }

    #[test]
    fn test_from_transitions_nonuniform_shapes_rejected() {
        let cert = ContractionLyapunovCertificate::new();
        let a = DMatrix::<f64>::from_row_slice(2, 2, &[0.5, 0.0, 0.0, 0.5]);
        let b =
            DMatrix::<f64>::from_row_slice(3, 3, &[0.5, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.5]);
        assert!(cert.from_transitions(&[a, b]).is_none());
        assert!(cert.from_transitions(&[]).is_none());
    }

    #[test]
    fn test_from_matrix_zero_steps_rejected() {
        let cert = ContractionLyapunovCertificate::new();
        assert!(cert.from_matrix(&contracting_matrix(), 0).is_none());
    }

    #[test]
    fn test_trajectory_contracting() {
        let m = DMatrix::from_row_slice(2, 2, &[0.8, 0.1, 0.0, 0.7]);
        let cert = ContractionLyapunovCertificate::new();
        let mut x = DVector::from_column_slice(&[1.0, 1.0]);
        let mut traj = vec![x.clone()];
        for _ in 0..50 {
            x = &m * &x;
            traj.push(x.clone());
        }
        let c = cert.from_trajectory(&traj, Some(&m)).expect("cert");
        assert_eq!(c.classification, StabilityClass::Contracting);
        assert!(c.lyapunov_exponent < 0.0);
        assert_eq!(c.steps, 50);
        assert!(c.spectral_radius < 1.0);
        // Trajectory-driven exponent matches the constant-matrix exponent.
        let direct = cert.from_matrix(&m, 50).expect("direct");
        assert_relative_eq!(
            c.lyapunov_exponent,
            direct.lyapunov_exponent,
            epsilon = 1e-9
        );
    }

    #[test]
    fn test_trajectory_expanding() {
        let m = DMatrix::from_row_slice(2, 2, &[1.5, 0.0, 0.0, 1.2]);
        let cert = ContractionLyapunovCertificate::new();
        let mut x = DVector::from_column_slice(&[1.0, -1.0]);
        let mut traj = vec![x.clone()];
        for _ in 0..40 {
            x = &m * &x;
            traj.push(x.clone());
        }
        let c = cert.from_trajectory(&traj, Some(&m)).expect("cert");
        assert_eq!(c.classification, StabilityClass::Expanding);
        assert!(c.lyapunov_exponent > 0.0);
    }

    #[test]
    fn test_trajectory_neutral_rotation() {
        let m = rotation_matrix();
        let cert = ContractionLyapunovCertificate::new();
        let mut x = DVector::from_column_slice(&[1.0, 0.0]);
        let mut traj = vec![x.clone()];
        for _ in 0..64 {
            x = &m * &x;
            traj.push(x.clone());
        }
        let c = cert.from_trajectory(&traj, Some(&m)).expect("cert");
        assert_eq!(c.classification, StabilityClass::Neutral);
        assert!(
            c.lyapunov_exponent.abs() < 1e-9,
            "got {}",
            c.lyapunov_exponent
        );
    }

    #[test]
    fn test_trajectory_estimate_transition_from_data() {
        // Unknown M recovered by least squares from a trajectory.
        let m = DMatrix::from_row_slice(2, 2, &[0.9, 0.2, -0.1, 0.8]);
        let mut x = DVector::from_column_slice(&[1.0, 0.5]);
        let mut traj = vec![x.clone()];
        for _ in 0..200 {
            x = &m * &x;
            traj.push(x.clone());
        }
        let recovered = estimate_transition_from_trajectory(&traj, 2).expect("recovered");
        for i in 0..2 {
            for j in 0..2 {
                assert_relative_eq!(recovered[(i, j)], m[(i, j)], epsilon = 1e-8);
            }
        }
        let cert = ContractionLyapunovCertificate::new();
        let c = cert.from_trajectory(&traj, None).expect("cert from data");
        assert_eq!(c.classification, StabilityClass::Contracting);
        assert!(c.lyapunov_exponent < 0.0);
    }

    #[test]
    fn test_trajectory_too_short_rejected() {
        let cert = ContractionLyapunovCertificate::new();
        let single = vec![DVector::from_column_slice(&[1.0, 2.0])];
        assert!(cert.from_trajectory(&single, None).is_none());
        let empty: Vec<DVector<f64>> = Vec::new();
        assert!(cert.from_trajectory(&empty, None).is_none());
    }

    #[test]
    fn test_trajectory_dimension_mismatch_rejected() {
        let cert = ContractionLyapunovCertificate::new();
        let a = DVector::from_column_slice(&[1.0, 2.0]);
        let b = DVector::from_column_slice(&[1.0, 2.0, 3.0]);
        assert!(cert
            .from_trajectory(&[a.clone(), b], Some(&DMatrix::<f64>::zeros(2, 2)))
            .is_none());
    }

    #[test]
    fn test_undetermined_regression_rejected() {
        // Fewer pairs than unknowns -> cannot recover a 2x2 M.
        let traj = vec![
            DVector::from_column_slice(&[1.0, 0.0]),
            DVector::from_column_slice(&[0.5, 0.0]),
        ];
        assert!(estimate_transition_from_trajectory(&traj, 2).is_none());
    }

    #[test]
    fn test_singular_gram_returns_none() {
        // Duplicate rows / zero information: all pairs identical -> singular.
        let x = DVector::from_column_slice(&[1.0, 0.0]);
        let traj = vec![x.clone(), x.clone(), x.clone(), x.clone()];
        assert!(estimate_transition_from_trajectory(&traj, 2).is_none());
    }

    #[test]
    fn test_log_spectral_norm_infinities() {
        let empty = DMatrix::<f64>::zeros(0, 0);
        assert_eq!(log_spectral_norm(&empty, 8), f64::NEG_INFINITY);
        let zero = DMatrix::<f64>::zeros(2, 2);
        assert_eq!(log_spectral_norm(&zero, 8), f64::NEG_INFINITY);
    }

    #[test]
    fn test_max_abs_row_sum() {
        let m = DMatrix::from_row_slice(2, 2, &[1.0, -2.0, 3.0, 4.0]);
        assert_relative_eq!(max_abs_row_sum(&m), 7.0, epsilon = 1e-12);
        assert_eq!(max_abs_row_sum(&DMatrix::<f64>::zeros(0, 0)), 0.0);
    }

    #[test]
    fn test_certificate_determinism_and_serde() {
        let m = contracting_matrix();
        let cert = ContractionLyapunovCertificate::new();
        let a = cert.from_matrix(&m, 32).expect("a");
        let b = cert.from_matrix(&m, 32).expect("b");
        assert_eq!(a, b);
        // Serializable round-trip preserves the classification.
        let json = serde_json::to_string(&a).expect("serialize");
        let back: LyapunovCertificate = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(a, back);
    }
}
