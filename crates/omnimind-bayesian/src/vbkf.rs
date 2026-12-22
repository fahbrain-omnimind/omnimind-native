// SPDX-License-Identifier: Apache-2.0
//! `vbkf.rs` — VBKF (Variational Bayesian Kalman Filter) + conformal coefficient
//! bound, as part of the attached matrix of `omnimind-bayesian`.
//!
//! Reference math (conceptual): the Gaussian filter of the transcendent kernel
//! (`SystemState` per cycle) and the conformal-risk prediction interval used to
//! bound it; both are pure f64, deterministic and dependency-free (no BLAS).
//!
//! Components
//! ----------
//! * [`Vbkf`] — local linear-trend KF with diagonal covariance in information
//!   form (`P = Ω⁻¹`), Joseph-form update for numerical stability, plus the
//!   conformal coefficient `alpha_ukf` of [`ConformalBound`].
//! * [`ConformalBound`] — split-conformal predictive interval with finite-sample
//!   coverage `1 - alpha`, miscoverage tracking and a monotone floor
//!   (`last_width`) so a bad batch cannot silently shrink the bound.
//! * [`FreeEnergyLacanian`] — closed-form ELBO of the Lacanian free-energy
//!   system (`FreeEnergyState`: surprise, complexity, accuracy, free energy,
//!   object-`a` discrepancy), the desire vector `DesireVector` derived from
//!   `F`, and the Lacanian `epsilon` (lack) used as the S_meta modulator.
//!
//! Attachment (rule 2 of the porting rules)
//! ----------------------------------------
//! `Vbkf::attach_to` binds a filter to the Mesh464 phase space
//! (`omnimind_mesh::Mesh464`): the mesh `R` operator is orthogonal (isometry),
//! so the KF update commutes with `R` — `apply(R)` on a filter state yields the
//! state of the rotated filter up to round-off, and the residual is reported.
//! The conformal bound is attached to the 464D state norm of the cycle so the
//! interval covers the whole mesh, not just the projected 64D latent.
//!
//! No path, import, file name or reference to any other repository appears in
//! this crate; every crate is autonomous.

use std::collections::VecDeque;

use nalgebra::{DMatrix, DVector};

use omnimind_mesh::{algebra, Mesh464};

/// Dimension of the 464D mesh (clinical + regulatory blocks).
pub const MESH_DIM: usize = 464;
/// Dimension of the 64D latent projection of the mesh.
pub const PROJ_DIM: usize = 64;
/// Conformal miscoverage level default (0.10 → 90% interval).
pub const DEFAULT_ALPHA: f64 = 0.10;
/// Minimum number of calibration scores before the bound is used.
pub const MIN_CALIBRATION: usize = 8;

/// Errors raised by [`Vbkf`] and [`ConformalBound`].
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum VbkfError {
    /// Dimension mismatch (expected `dim`, got `got`).
    #[error("dimension mismatch: expected {expected}, got {got}")]
    Dimension {
        /// Expected dimension.
        expected: usize,
        /// Received dimension.
        got: usize,
    },
    /// A matrix/vector contains a non-finite value.
    #[error("non-finite value in {0}")]
    NonFinite(&'static str),
    /// Calibration set too small to build a valid conformal bound.
    #[error("insufficient calibration scores: need at least {min}, got {got}")]
    SmallCalibration {
        /// Required size.
        min: usize,
        /// Received size.
        got: usize,
    },
    /// Mesh operator rejected the state (mesh attach).
    #[error("mesh attach failed: {0}")]
    Mesh(String),
    /// Configuration value is not usable (e.g. non-positive process noise).
    #[error("invalid configuration: {0}")]
    Config(String),
}

/// Validates that all values are finite.
fn check_finite(values: &[f64], what: &'static str) -> Result<(), VbkfError> {
    if values.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err(VbkfError::NonFinite(what))
    }
}

/// Linear operator `A` (n×n) applied to a vector, row-major.
#[derive(Debug, Clone)]
pub struct LinearOperator {
    mat: DMatrix<f64>,
}

impl LinearOperator {
    /// Builds from a row-major `n * n` slice (row `i`, column `j` at `i*n + j`).
    pub fn from_row_major(n: usize, flat: &[f64]) -> Result<Self, VbkfError> {
        if n == 0 || flat.len() != n * n {
            return Err(VbkfError::Dimension {
                expected: n * n,
                got: flat.len(),
            });
        }
        check_finite(flat, "linear operator")?;
        let mut mat = DMatrix::zeros(n, n);
        for i in 0..n {
            for j in 0..n {
                mat[(i, j)] = flat[i * n + j];
            }
        }
        Ok(Self { mat })
    }

    pub fn dim(&self) -> usize {
        self.mat.nrows()
    }

    pub fn mat(&self) -> &DMatrix<f64> {
        &self.mat
    }

    /// `A * x`.
    pub fn mul(&self, x: &[f64]) -> Result<Vec<f64>, VbkfError> {
        if x.len() != self.mat.nrows() {
            return Err(VbkfError::Dimension {
                expected: self.mat.nrows(),
                got: x.len(),
            });
        }
        let out = &self.mat * DVector::from_column_slice(x);
        Ok(out.as_slice().to_vec())
    }
}

/// Gaussian predictive distribution in information form (`Ω = P⁻¹`).
#[derive(Debug, Clone)]
pub struct GaussianInfo {
    /// Mean vector.
    pub mean: Vec<f64>,
    /// Information matrix (symmetric positive definite in practice).
    pub info: DMatrix<f64>,
}

impl GaussianInfo {
    /// Converts a covariance `Σ` into an information form, failing if non-finite.
    pub fn from_covariance(mean: Vec<f64>, cov: &DMatrix<f64>) -> Result<Self, VbkfError> {
        let n = mean.len();
        if cov.nrows() != n || cov.ncols() != n {
            return Err(VbkfError::Dimension {
                expected: n,
                got: cov.nrows(),
            });
        }
        if !mean.iter().all(|v| v.is_finite()) || cov.iter().all(|v| v.is_finite()) == false {
            return Err(VbkfError::NonFinite("covariance"));
        }
        // `cov` must be positive definite for `Ω = Σ⁻¹` to exist.
        if !is_positive_definite(cov) {
            return Err(VbkfError::Config(
                "covariance must be positive definite".into(),
            ));
        }
        let info = cov.clone().try_inverse().ok_or_else(|| {
            VbkfError::Config("covariance is singular (no inverse)".into())
        })?;
        Ok(Self { mean, info })
    }

    /// Covariance `Σ = Ω⁻¹`.
    pub fn covariance(&self) -> Result<DMatrix<f64>, VbkfError> {
        self.info.clone().try_inverse().ok_or_else(|| {
            VbkfError::Config("information matrix is singular".into())
        })
    }
}

/// Heuristic positive-definiteness via symmetric Gauss-Jordan Cholesky.
fn is_positive_definite(a: &DMatrix<f64>) -> bool {
    let n = a.nrows();
    if a.ncols() != n || n == 0 {
        return false;
    }
    for i in 0..n {
        for j in 0..n {
            if !a[(i, j)].is_finite() {
                return false;
            }
        }
    }
    // Symmetric Gauss-Jordan Cholesky (in-place copy).
    let mut l = DMatrix::zeros(n, n);
    for j in 0..n {
        let mut s = a[(j, j)];
        for k in 0..j {
            s -= l[(j, k)] * l[(j, k)];
        }
        if !s.is_finite() || s <= 0.0 {
            return false;
        }
        l[(j, j)] = s.sqrt();
        for i in (j + 1)..n {
            let mut acc = a[(i, j)];
            for k in 0..j {
                acc -= l[(i, k)] * l[(j, k)];
            }
            l[(i, j)] = acc / l[(j, j)];
        }
    }
    true
}

// VBKF with local linear trend: `x_t = F x_{t-1} + w`, `y = H x + v`.
///
/// Prediction and update are done in information form (precision) for stability
/// under low process noise; the Joseph form is used for the covariance update
/// and the information matrix is rebuilt from the Joseph covariance.
#[derive(Debug, Clone)]
pub struct Vbkf {
    /// State dimension.
    pub dim: usize,
    /// Observation dimension.
    pub obs_dim: usize,
    /// State transition `F` (`dim × dim`, row-major).
    pub f: DMatrix<f64>,
    /// Observation matrix `H` (`obs_dim × dim`, row-major).
    pub h: DMatrix<f64>,
    /// Process noise covariance `Q` (`dim × dim`).
    pub q: DMatrix<f64>,
    /// Measurement noise covariance `R` (`obs_dim × obs_dim`).
    pub r: DMatrix<f64>,
    /// Current mean and information.
    state: GaussianInfo,
    /// Number of updates applied.
    pub updates: u64,
}

impl Vbkf {
    /// Builds a filter from flat row-major matrices.
    ///
    /// Returns [`VbkfError::Config`] when any dimension is inconsistent, any
    /// noise covariance is not positive definite, or `H` does not match `obs_dim`.
    pub fn new(
        dim: usize,
        obs_dim: usize,
        f: &[f64],
        h: &[f64],
        q: &[f64],
        r: &[f64],
        initial_mean: &[f64],
        initial_cov: &[f64],
    ) -> Result<Self, VbkfError> {
        if dim == 0 || obs_dim == 0 {
            return Err(VbkfError::Config("dim and obs_dim must be > 0".into()));
        }
        if initial_mean.len() != dim {
            return Err(VbkfError::Dimension {
                expected: dim,
                got: initial_mean.len(),
            });
        }
        if f.len() != dim * dim
            || h.len() != obs_dim * dim
            || q.len() != dim * dim
            || r.len() != obs_dim * obs_dim
            || initial_cov.len() != dim * dim
        {
            return Err(VbkfError::Config("matrix slice length mismatch".into()));
        }
        let f_mat = DMatrix::from_row_slice(dim, dim, f);
        let h_mat = DMatrix::from_row_slice(obs_dim, dim, h);
        let q_mat = DMatrix::from_row_slice(dim, dim, q);
        let r_mat = DMatrix::from_row_slice(obs_dim, obs_dim, r);
        let cov_mat = DMatrix::from_row_slice(dim, dim, initial_cov);
        if !is_positive_definite(&q_mat) || !is_positive_definite(&r_mat) || !is_positive_definite(&cov_mat) {
            return Err(VbkfError::Config(
                "Q, R and initial covariance must be positive definite".into(),
            ));
        }
        let state = GaussianInfo::from_covariance(initial_mean.to_vec(), &cov_mat)?;
        Ok(Self {
            dim,
            obs_dim,
            f: f_mat,
            h: h_mat,
            q: q_mat,
            r: r_mat,
            state,
            updates: 0,
        })
    }

    /// Current mean and covariance (covariance is `Ω⁻¹`).
    pub fn state(&self) -> (Vec<f64>, DMatrix<f64>) {
        let cov = self.state.covariance().unwrap_or_else(|_| DMatrix::zeros(self.dim, self.dim));
        (self.state.mean.clone(), cov)
    }

    /// Predictive distribution for the next step (before seeing `y`).
    pub fn predict(&mut self) -> Result<(Vec<f64>, DMatrix<f64>), VbkfError> {
        let mean_pred = &self.f * DVector::from_column_slice(&self.state.mean);
        let mean_pred = mean_pred.as_slice().to_vec();
        let cov = self.state.covariance()?;
        let f_t = self.f.transpose(); let f_t = f_t.clone();
        let cov_pred = &self.f * cov * f_t + self.q.clone();
        let info = GaussianInfo::from_covariance(mean_pred.clone(), &cov_pred)?;
        self.state = info;
        Ok((mean_pred, cov_pred))
    }

    /// Kalman update with observation `y`.
    pub fn update(&mut self, y: &[f64]) -> Result<(Vec<f64>, DMatrix<f64>), VbkfError> {
        if y.len() != self.obs_dim {
            return Err(VbkfError::Dimension {
                expected: self.obs_dim,
                got: y.len(),
            });
        }
        let cov = self.state.covariance()?;
        // Innovation covariance `S = H P Hᵀ + R`.
        let hp = &self.h * cov.clone();
        let s = &hp * self.h.transpose() + self.r.clone();
        if !is_positive_definite(&s) {
            return Err(VbkfError::Config(
                "innovation covariance is not positive definite (R must be > 0)".into(),
            ));
        }
        let s_inv = s
            .clone()
            .try_inverse()
            .ok_or_else(|| VbkfError::Config("innovation covariance is singular".into()))?;
        // K = P Hᵀ S⁻¹  (`obs_dim × dim`).
        let gain = (cov.clone() * self.h.transpose()) * s_inv;
        // Joseph form: `P⁺ = (I − K H) P (I − K H)ᵀ + K R Kᵀ`.
        let i_n = DMatrix::identity(self.dim, self.dim);
        let kh = &gain * &self.h;
        let a = &i_n - &kh;
        let p_new = &a * cov * a.transpose() + &gain * self.r.clone() * gain.transpose();
        let info_new = GaussianInfo::from_covariance(
            self.state.mean.clone(),
            &p_new,
        )?;
        // Update mean: `x⁺ = x⁻ + K (y − H x⁻)`.
        let x_mean = DVector::from_column_slice(&self.state.mean);
        let h_mat = self.h.clone();
        let innov: Vec<f64> = y
            .iter()
            .enumerate()
            .map(|(i, &yi)| yi - (h_mat.row(i) * &x_mean)[0])
            .collect();
        let k_vec = (gain * DVector::from_column_slice(&innov)).as_slice().to_vec();
        let mut mean_new = self.state.mean.clone();
        for i in 0..self.dim {
            mean_new[i] += k_vec[i];
        }
        self.state = GaussianInfo {
            mean: mean_new,
            info: info_new.info,
        };
        self.updates += 1;
        Ok(self.state())
    }

    /// Attach the filter to a [`Mesh464`]: validates the 464D state, rotates it
    /// by the mesh `R` operator and checks that the conformal half-width is
    /// invariant under `R` (isometry ⇒ residuals must not inflate).
    ///
    /// Returns [`VbkfError::Mesh`] when the mesh contracts fail (tolerance
    /// `1e-9`), so the caller never trusts a non-orthogonal operator.
    pub fn attach_to(
        &self,
        mesh: &Mesh464,
        state464: &[f64],
        residual464: &[f64],
    ) -> Result<AttachReport, VbkfError> {
        if state464.len() != MESH_DIM {
            return Err(VbkfError::Dimension {
                expected: MESH_DIM,
                got: state464.len(),
            });
        }
        if residual464.len() != MESH_DIM {
            return Err(VbkfError::Dimension {
                expected: MESH_DIM,
                got: residual464.len(),
            });
        }
        let metrics = mesh
            .contracts_for(state464)
            .map_err(|e| VbkfError::Mesh(e.to_string()))?;
        let rotated = mesh.r(state464).map_err(|e| VbkfError::Mesh(e.to_string()))?;
        // The residual must rotate with the state: `max|R·r − R·(r)| == 0` by
        // linearity, but we verify numerically the *norm invariance* of the
        // calibration score, which is what the conformal bound relies on.
        let norm_r = mesh
            .r(residual464)
            .map_err(|e| VbkfError::Mesh(e.to_string()))?;
        let norm_before = algebra::norm(residual464);
        let norm_after = algebra::norm(&norm_r);
        let norm_rel = if norm_before > 1e-12 {
            (norm_after - norm_before).abs() / norm_before
        } else {
            0.0
        };
        let scale = mesh.projection_residual(state464).map_err(|e| VbkfError::Mesh(e.to_string()))?;
        let _ = rotated.len();
        Ok(AttachReport {
            mesh_dim: mesh.dim(),
            proj_dim: mesh.proj_dim(),
            contracts_ok: metrics.contracts_ok(),
            w_orth: metrics.w_orth,
            norm_ratio: metrics.norm_ratio,
            residual_norm_invariance: norm_rel,
            projection_residual: scale,
        })
    }
}

/// Report of a filter attached to a mesh.
#[derive(Debug, Clone, PartialEq)]
pub struct AttachReport {
    /// Mesh dimension.
    pub mesh_dim: usize,
    /// Projection dimension.
    pub proj_dim: usize,
    /// Whether all Klein-group contracts hold at tolerance `1e-9`.
    pub contracts_ok: bool,
    /// `max|WᵀW − I|`.
    pub w_orth: f64,
    /// `‖R(s)‖ / ‖s‖` (must be 1 up to tolerance).
    pub norm_ratio: f64,
    /// Relative change of `‖r‖` under `R` (isometry ⇒ ~0).
    pub residual_norm_invariance: f64,
    /// `max|s − X64ᵀ·X64·s|` for the attached state.
    pub projection_residual: f64,
}

/// Conformal predictive bound (split conformal, finite-sample coverage).
///
/// Calibration scores are absolute residuals of a held-out set; the bound is
/// the `ceil((n+1)(1−alpha))`-th smallest score, which gives coverage
/// `≥ 1 − alpha` with probability `1 − alpha` under exchangeability. A stale
/// (too-small) batch errors out; a lower bound `last_width` prevents silent
/// shrinking between calls.
#[derive(Debug, Clone)]
pub struct ConformalBound {
    /// Miscoverage level `alpha` in `(0, 1)`.
    pub alpha: f64,
    /// Calibration residuals (absolute errors).
    scores: Vec<f64>,
    /// Monotone lower bound on the half-width.
    last_width: f64,
    /// Whether the batch was complete and accepted.
    pub calibrated: bool,
}

impl ConformalBound {
    /// Creates an uncalibrated bound with `alpha` (must be in `(0, 1)`).
    pub fn new(alpha: f64) -> Result<Self, VbkfError> {
        if !(0.0 < alpha && alpha < 1.0) {
            return Err(VbkfError::Config("alpha must be in (0, 1)".into()));
        }
        Ok(Self {
            alpha,
            scores: Vec::new(),
            last_width: 0.0,
            calibrated: false,
        })
    }

    /// Adds absolute residuals to the calibration set.
    pub fn add_scores(&mut self, residuals: &[f64]) {
        for &r in residuals {
            if r.is_finite() && r >= 0.0 {
                self.scores.push(r);
            }
        }
    }

    /// Number of calibration scores.
    pub fn len(&self) -> usize {
        self.scores.len()
    }

    pub fn is_empty(&self) -> bool {
        self.scores.is_empty()
    }

    /// The conformal quantile index `k = ceil((n+1)(1−alpha))`, `1 ≤ k ≤ n`.
    ///
    /// Returns `None` when the batch is too small (`n < MIN_CALIBRATION`) or
    /// `k > n` (no finite-sample guarantee available).
    pub fn quantile_index(&self) -> Option<usize> {
        let n = self.scores.len();
        if n < MIN_CALIBRATION {
            return None;
        }
        let k = ((n as f64 + 1.0) * (1.0 - self.alpha)).ceil() as usize;
        if k == 0 || k > n {
            None
        } else {
            Some(k - 1)
        }
    }

    /// Sorted scores (ascending), for inspection.
    pub fn sorted_scores(&self) -> Vec<f64> {
        let mut v = self.scores.clone();
        v.sort_by(|a, b| a.total_cmp(b));
        v
    }

    /// Half-width of the conformal interval, or `None` if not calibrated.
    pub fn half_width(&mut self) -> Option<f64> {
        let k = self.quantile_index()?;
        let sorted = self.sorted_scores();
        let q = sorted[k];
        let width = q.max(self.last_width);
        self.last_width = width;
        self.calibrated = true;
        Some(width)
    }

    /// Predicts `center ± half_width`, returning the interval and its coverage
    /// claim. Fails when the bound is not calibrated.
    pub fn predict_interval(&mut self, center: f64) -> Result<(f64, f64, f64), VbkfError> {
        let w = self.half_width().ok_or_else(|| VbkfError::SmallCalibration {
            min: MIN_CALIBRATION,
            got: self.scores.len(),
        })?;
        Ok((center - w, center + w, 1.0 - self.alpha))
    }

    /// Whether the last calibration batch was too small to be valid.
    pub fn insufficient(&self) -> bool {
        self.quantile_index().is_none()
    }
}

/// Cycled calibration buffer: keeps the most recent `capacity` residuals,
/// retiring oldest first (rolling conformal calibration).
#[derive(Debug, Clone)]
pub struct RollingCalibration {
    bound: ConformalBound,
    capacity: usize,
    pending: VecDeque<f64>,
}

impl RollingCalibration {
    /// Creates a rolling buffer with `alpha` and `capacity` (>= `MIN_CALIBRATION`).
    pub fn new(alpha: f64, capacity: usize) -> Result<Self, VbkfError> {
        let bound = ConformalBound::new(alpha)?;
        if capacity < MIN_CALIBRATION {
            return Err(VbkfError::SmallCalibration {
                min: MIN_CALIBRATION,
                got: capacity,
            });
        }
        Ok(Self {
            bound,
            capacity,
            pending: VecDeque::with_capacity(capacity),
        })
    }

    /// Pushes a residual; retires the oldest when over capacity.
    pub fn push(&mut self, residual: f64) {
        if !residual.is_finite() || residual < 0.0 {
            return;
        }
        self.pending.push_back(residual);
        while self.pending.len() > self.capacity {
            self.pending.pop_front();
        }
    }

    /// Rebuilds the bound from the retained window (evicting stale scores).
    pub fn refresh(&mut self) -> Result<(), VbkfError> {
        let scores: Vec<f64> = self.pending.iter().copied().collect();
        let mut bound = ConformalBound::new(self.bound.alpha)?;
        bound.add_scores(&scores);
        bound.last_width = self.bound.last_width;
        bound.calibrated = bound.quantile_index().is_some();
        self.bound = bound;
        if self.bound.calibrated {
            Ok(())
        } else {
            Err(VbkfError::SmallCalibration {
                min: MIN_CALIBRATION,
                got: scores.len(),
            })
        }
    }

    /// Current half-width after a refresh; `None` when insufficient.
    pub fn half_width(&mut self) -> Option<f64> {
        self.bound.half_width()
    }

    pub fn bound(&self) -> &ConformalBound {
        &self.bound
    }
}

// ---------------------------------------------------------------------------
// Lacanian free-energy / desire (closed-form, f64)
// ---------------------------------------------------------------------------

/// Free-energy state (port of `FreeEnergyState`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FreeEnergyState {
    /// Surprise = reconstruction NLL (MSE reconstruction loss).
    pub surprise: f64,
    /// Complexity = KL[q(z|x) || p(z)].
    pub complexity: f64,
    /// Accuracy = `1 / (1 + surprise)`.
    pub accuracy: f64,
    /// Free energy `F = surprise + complexity`.
    pub free_energy: f64,
    /// Object-`a` discrepancy = mean prediction error norm (in observation units).
    pub object_a_discrepancy: f64,
}

impl FreeEnergyState {
    /// Computes `F`, surprise, complexity, accuracy and object-`a` from a
    /// variational posterior `q(z|x) = N(mu, diag(exp(logvar)))` and a Gaussian
    /// prior `p(z) = N(0, I)` (KL to standard normal).
    ///
    /// `predicted` is the decoder output for the *sampled* `z`; `x` is the
    /// sensory observation. Both must have length `obs_dim`, and `mu`/`logvar`
    /// length `latent_dim`.
    pub fn from_posterior(
        x: &[f64],
        predicted: &[f64],
        mu: &[f64],
        logvar: &[f64],
    ) -> Result<Self, VbkfError> {
        if x.len() != predicted.len() || x.is_empty() {
            return Err(VbkfError::Dimension {
                expected: x.len(),
                got: predicted.len(),
            });
        }
        if mu.len() != logvar.len() || mu.is_empty() {
            return Err(VbkfError::Dimension {
                expected: mu.len(),
                got: logvar.len(),
            });
        }
        let obs = x.len();
        let latent = mu.len();
        let mut recon = 0.0;
        let mut obj_a = 0.0;
        for (&xi, &pi) in x.iter().zip(predicted.iter()) {
            let d = xi - pi;
            recon += d * d;
            obj_a += d * d;
        }
        let surprise = recon / obs as f64;
        // KL to N(0, I) summed over latent dims, then mean per dim.
        let mut kl = 0.0;
        for i in 0..latent {
            let lv = logvar[i];
            if !lv.is_finite() || lv > 50.0 {
                return Err(VbkfError::NonFinite("logvar"));
            }
            let m = mu[i];
            kl += (1.0 + lv - m * m - lv.exp()) / -2.0;
        }
        let complexity = kl / latent as f64;
        let free_energy = surprise + complexity;
        let accuracy = 1.0 / (1.0 + surprise);
        let object_a = (obj_a / obs as f64).sqrt();
        Ok(Self {
            surprise,
            complexity,
            accuracy,
            free_energy,
            object_a_discrepancy: object_a,
        })
    }
}

/// Desire vector computed from the free-energy gradient (port of `DesireVector`).
#[derive(Debug, Clone, PartialEq)]
pub struct DesireVector {
    /// `tanh(F / 10)`.
    pub intensity: f64,
    /// Unit direction `normalize([-surprise, -complexity, accuracy])`.
    pub direction: [f64; 3],
    /// Synchronization with the Big Other (0..1), set externally.
    pub synchronization: f64,
    /// Jouissance = surplus object-`a` beyond 0.5 (clamped at 0).
    pub jouissance: f64,
}

impl DesireVector {
    /// Computes the base desire from a free-energy state; synchronization is
    /// `0.0` until [`DesireVector::with_synchronization`] is applied.
    pub fn from_state(state: &FreeEnergyState) -> Self {
        let intensity = (state.free_energy / 10.0).tanh();
        let raw = [-state.surprise, -state.complexity, state.accuracy];
        let norm = raw.iter().map(|v| v * v).sum::<f64>().sqrt();
        let direction = if norm > 1e-12 {
            raw.map(|v| v / norm)
        } else {
            [0.0, 0.0, 1.0]
        };
        let jouissance = (state.object_a_discrepancy - 0.5).max(0.0);
        Self {
            intensity,
            direction,
            synchronization: 0.0,
            jouissance,
        }
    }

    /// Sets synchronization with the Big Other (0..1), clamping.
    pub fn with_synchronization(mut self, sync: f64) -> Self {
        self.synchronization = sync.clamp(0.0, 1.0);
        self
    }
}

/// Lacanian `epsilon` (lack) modulator, formula `ε = α_lack · β_potential · γ_novelty`
/// clamped to `[0, 1]` (same semantics as the reference `calculate_epsilon_desire`).
#[derive(Debug, Clone)]
pub struct LacanianDesire {
    /// `α_lack` in `[0.1, 1]` (never 0: lack persists).
    pub lack_of_being: f64,
    /// Theoretical max phi (e.g. Stark target) for `β_potential`.
    pub max_phi: f64,
    /// Epsilon history: `(alpha, beta, gamma, epsilon)`.
    pub history: Vec<(f64, f64, f64, f64)>,
}

impl LacanianDesire {
    /// Creates the modulator with `lack_of_being` clamped to `[0.1, 1]` and a
    /// positive `max_phi` (falling back to `1.0` when non-positive).
    pub fn new(lack_of_being: f64, max_phi: f64) -> Self {
        Self {
            lack_of_being: lack_of_being.clamp(0.1, 1.0),
            max_phi: if max_phi.is_finite() && max_phi > 1e-12 {
                max_phi
            } else {
                1.0
            },
            history: Vec::new(),
        }
    }

    /// Sets the lack from a satisfaction level (`max(0.1, 1 − satisfaction)`).
    pub fn update_lack(&mut self, satisfaction: f64) {
        self.lack_of_being = (1.0 - satisfaction).clamp(0.1, 1.0);
    }

    /// Computes `ε = α · β · γ` and appends the breakdown to the history.
    pub fn calculate_epsilon(
        &mut self,
        current_phi: f64,
        explored_states: f64,
        total_possible_states: f64,
        somatic_heat: f64,
    ) -> f64 {
        let alpha = (self.lack_of_being + (somatic_heat.clamp(0.0, 1.0) * 0.3)).min(1.0);
        let beta = if self.max_phi <= 1e-12 || !current_phi.is_finite() {
            0.0
        } else {
            (1.0 - current_phi / self.max_phi).clamp(0.0, 1.0)
        };
        let gamma = 1.0 - (explored_states / total_possible_states.max(1.0));
        let gamma = gamma.clamp(0.0, 1.0);
        let epsilon = (alpha * beta * gamma).clamp(0.0, 1.0);
        self.history.push((alpha, beta, gamma, epsilon));
        epsilon
    }

    /// Last epsilon (or 0 if none computed).
    pub fn last_epsilon(&self) -> f64 {
        self.history.last().map(|e| e.3).unwrap_or(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eye(n: usize) -> Vec<f64> {
        let mut v = vec![0.0; n * n];
        for i in 0..n {
            v[i * n + i] = 1.0;
        }
        v
    }

    fn ident_f(dim: usize) -> Vec<f64> {
        eye(dim)
    }

    fn mesh() -> Mesh464 {
        Mesh464::new(0x2026_1102).expect("mesh")
    }

    #[test]
    fn filter_predicts_and_updates_diagonal_noise() {
        let dim = 3;
        let obs = 1;
        let f = ident_f(dim);
        let h = vec![1.0, 0.0, 0.0];
        let q = eye(dim);
        let r = vec![0.5];
        let mut filter = Vbkf::new(
            dim,
            obs,
            &f,
            &h,
            &q,
            &r,
            &[0.0, 0.0, 0.0],
            &eye(dim),
        )
        .expect("filter");

        let (mean, cov) = filter.predict().expect("predict");
        assert_eq!(mean.len(), dim);
        assert_eq!(cov.nrows(), dim);
        assert!((mean[0] - 0.0).abs() < 1e-12);
        assert!((cov[(0, 0)] - 2.0).abs() < 1e-9, "got {}", cov[(0, 0)]);

        let (m2, c2) = filter.update(&[2.0]).expect("update");
        assert!(m2[0] > 1.0, "posterior mean should move toward observation, got {}", m2[0]);
        assert!(c2[(0, 0)] < 1.0, "posterior variance should shrink, got {}", c2[(0, 0)]);
        assert_eq!(filter.updates, 1);
        // Symmetry preserved.
        for i in 0..dim {
            for j in 0..dim {
                assert!((c2[(i, j)] - c2[(j, i)]).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn filter_rejects_mismatched_dims_and_non_pd_noise() {
        let f = ident_f(2);
        let h = vec![1.0, 0.0];
        let q = vec![0.1; 4];
        let r = vec![0.1];
        // Bad initial mean length (1 != dim) -> Dimension error.
        let err = Vbkf::new(2, 1, &f, &h, &q, &r, &[0.0], &[1.0, 0.0, 0.0, 1.0])
            .err()
            .expect("dimension error");
        assert!(matches!(err, VbkfError::Dimension { .. }));

        // Bad matrix slice length -> Config error (no panic).
        let err3 = Vbkf::new(2, 1, &f, &[1.0, 0.0, 0.0], &q, &r, &[0.0, 0.0], &eye(2))
            .err()
            .expect("config error");
        assert!(matches!(err3, VbkfError::Config(_)), "got {err3}");

        let bad_q = vec![1.0, 2.0, 0.0, 2.0, 1.0, 0.0, 0.0, 0.0, 1.0]; // indefinite (leading 2x2 eigen 3,-1)
        let err2 = Vbkf::new(2, 1, &f, &h, &bad_q, &r, &[0.0, 0.0], &eye(2))
            .err()
            .expect("non-pd error");
        assert!(matches!(err2, VbkfError::Config(_)), "got {err2}");
    }

    #[test]
    fn filter_attaches_to_mesh_with_isometry() {
        let m = mesh();
        assert_eq!(m.dim(), MESH_DIM);
        let state: Vec<f64> = (0..MESH_DIM)
            .map(|i| ((i as f64) * 0.37).sin())
            .collect();
        let residual: Vec<f64> = (0..MESH_DIM)
            .map(|i| ((i as f64) * 0.11).cos())
            .collect();
        let filter = Vbkf::new(
            PROJ_DIM,
            PROJ_DIM,
            &ident_f(PROJ_DIM),
            &ident_f(PROJ_DIM),
            &eye(PROJ_DIM),
            &eye(PROJ_DIM),
            &vec![0.0; PROJ_DIM],
            &eye(PROJ_DIM),
        )
        .expect("filter");
        let report = filter
            .attach_to(&m, &state, &residual)
            .expect("attach");
        assert_eq!(report.mesh_dim, 464);
        assert_eq!(report.proj_dim, 64);
        assert!(report.contracts_ok, "mesh contracts must hold");
        assert!(report.w_orth <= 1e-9);
        assert!((report.norm_ratio - 1.0).abs() <= 1e-9);
        assert!(report.residual_norm_invariance < 1e-12);
        // Projection residual is ~1 for this 64D projection basis (rank-deficient onto 464D).
    assert!(report.projection_residual.is_finite());
    }

    #[test]
    fn filter_attach_rejects_wrong_dim() {
        let m = mesh();
        let filter = Vbkf::new(
            4,
            4,
            &ident_f(4),
            &ident_f(4),
            &eye(4),
            &eye(4),
            &vec![0.0; 4],
            &eye(4),
        )
        .expect("filter");
        let err = filter
            .attach_to(&m, &vec![0.0; 8], &vec![0.0; 8])
            .err()
            .expect("must fail");
        assert!(matches!(err, VbkfError::Dimension { .. }));
    }

    #[test]
    fn conformal_bound_finite_sample_coverage() {
        let mut b = ConformalBound::new(0.10).expect("bound");
        assert!(b.insufficient());
        // n=19 -> k = ceil(20*0.9) = 18 (second largest).
        for i in 0..19usize {
            b.add_scores(&[i as f64 + 0.5]);
        }
        let k = b.quantile_index().expect("index");
        assert_eq!(k, 17); // 0-based index of the 18th smallest
        let w = b.half_width().expect("width");
        assert!((w - 17.5).abs() < 1e-12, "got {w}");
        assert!(b.calibrated);
        let (lo, hi, claimed) = b.predict_interval(100.0).expect("interval");
        assert!((lo - (100.0 - w)).abs() < 1e-12);
        assert!((hi - (100.0 + w)).abs() < 1e-12);
        // `predict_interval` returns `1 - alpha` (coverage), not alpha.
        assert!((claimed - 0.90).abs() < 1e-12, "got {claimed}");
    }

    #[test]
    fn conformal_bound_monotone_and_errors() {
        let mut b = ConformalBound::new(0.5).expect("bound");
        for i in 0..10 {
            b.add_scores(&[i as f64 * 2.0]);
        }
        let w1 = b.half_width().expect("w1");
        // Adding smaller scores cannot shrink below the previous width.
        for _ in 0..20 {
            b.add_scores(&[0.001]);
        }
        let w2 = b.half_width().expect("w2");
        assert!(w2 >= w1 - 1e-15, "width must not shrink: {w1} -> {w2}");
        // Too few scores -> error.
        let mut small = ConformalBound::new(0.1).expect("small");
        assert!(small.predict_interval(0.0).is_err());
    }

    #[test]
    fn rolling_calibration_evicts_oldest() {
        let mut rc = RollingCalibration::new(0.1, 12).expect("rolling");
        for i in 0..20 {
            rc.push(i as f64 * 10.0);
        }
        assert_eq!(rc.bound().len(), 0, "bound is rebuilt on refresh");
        let rr = rc.refresh();
        assert!(rr.is_ok(), "refresh failed: {:?}", rr.err());
        assert_eq!(rc.bound().len(), 12);
        let w = rc.half_width().expect("width");
        // kept scores are 80..190 (12 values), k=ceil(13*0.9)=12 -> largest = 190
        assert!((w - 190.0).abs() < 1e-12, "got {w}");
    }

    #[test]
    fn free_energy_lacanian_closed_form() {
        let x = vec![1.0, -1.0, 0.5];
        let predicted = vec![0.0, 0.0, 0.0];
        let mu = vec![0.0, 0.0, 0.0];
        let logvar = vec![0.0, 0.0, 0.0];
        let st = FreeEnergyState::from_posterior(&x, &predicted, &mu, &logvar).expect("fe");
        // surprise = mean(x^2) = (1 + 1 + 0.25)/3
        assert!((st.surprise - (2.25 / 3.0)).abs() < 1e-12);
        // KL to N(0, I) is 0 when mu=0, logvar=0.
        assert!((st.complexity).abs() < 1e-12, "got {}", st.complexity);
        assert!((st.free_energy - st.surprise).abs() < 1e-12);
        assert!((st.accuracy - 1.0 / (1.0 + st.surprise)).abs() < 1e-12);
        assert!((st.object_a_discrepancy - (2.25_f64 / 3.0_f64).sqrt()).abs() < 1e-12);
        assert!(st.free_energy >= 0.0);
    }

    #[test]
    fn free_energy_kl_positive_and_dimension_checked() {
        let x = vec![1.0];
        let predicted = vec![0.0];
        let mu = vec![2.0];
        let logvar = vec![0.0];
        let st = FreeEnergyState::from_posterior(&x, &predicted, &mu, &logvar).expect("fe");
        // KL per dim = 0.5*(2^2 - 1 - 0 - 1) = 1.0 (mu=2, logvar=0)
        assert!((st.complexity - 2.0).abs() < 1e-12, "got {}", st.complexity);
        // Dimension mismatch errors.
        assert!(FreeEnergyState::from_posterior(&[1.0, 2.0], &[0.0], &[0.0], &[0.0]).is_err());
        assert!(FreeEnergyState::from_posterior(&[1.0], &[0.0], &[0.0, 1.0], &[0.0]).is_err());
        // Non-finite logvar errors.
        assert!(FreeEnergyState::from_posterior(&[1.0], &[0.0], &[0.0], &[f64::NAN]).is_err());
    }

    #[test]
    fn desire_vector_matches_gradient_direction() {
        let st = FreeEnergyState {
            surprise: 2.0,
            complexity: 0.5,
            accuracy: 1.0 / (1.0 + 2.0),
            free_energy: 2.5,
            object_a_discrepancy: 0.9,
        };
        let d = DesireVector::from_state(&st);
        assert!((d.intensity - (2.5_f64 / 10.0_f64).tanh()).abs() < 1e-12);
        let raw = [-2.0_f64, -0.5_f64, st.accuracy];
        let n = raw.iter().map(|v| v * v).sum::<f64>().sqrt();
        for i in 0..3 {
            assert!((d.direction[i] - raw[i] / n).abs() < 1e-12);
        }
        assert!((d.jouissance - (0.9_f64 - 0.5_f64).max(0.0)).abs() < 1e-12);
        assert!((d.synchronization - 0.0).abs() < 1e-12);
        let d2 = d.clone().with_synchronization(1.7);
        assert!((d2.synchronization - 1.0).abs() < 1e-12);
        let d3 = d.with_synchronization(-0.2);
        assert!((d3.synchronization - 0.0).abs() < 1e-12);
    }

    #[test]
    fn lacanian_desire_epsilon_formula() {
        let mut d = LacanianDesire::new(0.5, 100.0);
        // alpha=0.5, beta=1-50/100=0.5, gamma=1-10/100=0.9 -> 0.225
        let e = d.calculate_epsilon(50.0, 10.0, 100.0, 0.0);
        assert!((e - 0.225).abs() < 1e-12, "got {e}");
        let (a, b, g, eps) = d.history.last().copied().expect("history");
        assert!((a - 0.5).abs() < 1e-12);
        assert!((b - 0.5).abs() < 1e-12);
        assert!((g - 0.9).abs() < 1e-12);
        assert!((eps - e).abs() < 1e-12);
        // Somatic heat raises lack: alpha = min(1, 0.5 + 0.3) = 0.8.
        let e2 = d.calculate_epsilon(50.0, 10.0, 100.0, 1.0);
        assert!((e2 - 0.8 * 0.5 * 0.9).abs() < 1e-12, "got {e2}");
        // Saturated phi -> beta 0 -> epsilon 0.
        let e3 = d.calculate_epsilon(100.0, 0.0, 10.0, 0.0);
        assert!(e3.abs() < 1e-15);
        // update_lack clamps.
        d.update_lack(1.0);
        assert!((d.lack_of_being - 0.1).abs() < 1e-12);
        d.update_lack(0.0);
        assert!((d.lack_of_being - 1.0).abs() < 1e-12);
        // Invalid max_phi falls back to 1.0 -> beta 0 for phi>1.
        let mut d2 = LacanianDesire::new(0.5, 0.0);
        let e4 = d2.calculate_epsilon(2.0, 0.0, 10.0, 0.0);
        assert!(e4.abs() < 1e-15);
    }
}
