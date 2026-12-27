//! # Hopf Bifurcation Monitor
//!
//! Monitors the spectral radius of the Freud10D connectivity matrix W
//! and detects transitions between dynamical regimes:
//!
//!   - fixed_point:    spectral_radius < 1.0  (stable attractor)
//!   - limit_cycle:    spectral_radius ≈ 1.0  (Hopf bifurcation point)
//!   - chaotic:         spectral_radius > 1.0 + chaos_threshold  (strange attractor)
//!
//! The Hopf bifurcation occurs when a complex-conjugate pair of eigenvalues
//! of the Jacobian crosses the unit circle. For a recurrent network
//! x(t+1) = tanh(W @ x(t)), the Jacobian at a fixed point is:
//!   J = diag(1 - x*²) @ W
//! and the spectral radius of J determines stability.
//!
//! In the psychoanalytic reading:
//!   - fixed_point  = "neurotic equilibrium" (rigid but stable)
//!   - limit_cycle  = "oscillatory affect" (cycling between positions)
//!   - chaotic      = "neurotic chaos" (breakdown of stable patterns)

use ndarray::{Array1, Array2};


// We avoid pulling in a full eigenvalue solver dependency.
// Instead, we use the power iteration method to estimate the spectral radius
// (largest |λ|) of the Jacobian. This is sufficient for regime detection
// and is O(n²) per iteration, converging in ~20-50 iterations for n=10.

/// Regime classification for the dynamical system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DynamicalRegime {
    FixedPoint,
    LimitCycle,
    Chaotic,
    Unknown,
}

impl DynamicalRegime {
    pub fn as_str(&self) -> &'static str {
        match self {
            DynamicalRegime::FixedPoint => "fixed_point",
            DynamicalRegime::LimitCycle => "limit_cycle",
            DynamicalRegime::Chaotic => "chaotic",
            DynamicalRegime::Unknown => "unknown",
        }
    }

    /// Psychoanalytic reading of the regime.
    pub fn psychoanalytic_reading(&self) -> &'static str {
        match self {
            DynamicalRegime::FixedPoint => "neurotic_equilibrium",
            DynamicalRegime::LimitCycle => "oscillatory_affect",
            DynamicalRegime::Chaotic => "neurotic_chaos",
            DynamicalRegime::Unknown => "unresolved",
        }
    }
}

/// Monitor for Hopf bifurcations in the Freud10D recurrent network.
pub struct HopfBifurcationMonitor {
    /// Number of dimensions (typically 10 for Freud10D).
    pub n: usize,
    /// Convergence threshold for power iteration.
    pub convergence_tol: f64,
    /// Maximum power iterations.
    pub max_iterations: usize,
    /// Width of the Hopf bifurcation band (spectral radius within [1-ε, 1+ε]).
    pub hopf_band_epsilon: f64,
    /// Threshold above 1.0+ε beyond which we classify as chaotic.
    pub chaos_threshold: f64,
    /// Last computed spectral radius.
    pub last_spectral_radius: f64,
    /// Last classified regime.
    pub last_regime: DynamicalRegime,
    /// History of spectral radius values for trend detection.
    pub spectral_radius_history: Vec<f64>,
    /// History of regime classifications.
    pub regime_history: Vec<DynamicalRegime>,
    /// WKB delayed-Hopf ramp accumulator (Bilinsky 2012).
    pub wkb_accumulator: WkbRampAccumulator,
}

impl HopfBifurcationMonitor {
    /// Create a new monitor for an n-dimensional system.
    pub fn new(n: usize) -> Self {
        Self {
            n,
            convergence_tol: 1e-8,
            max_iterations: 100,
            hopf_band_epsilon: 0.05,
            chaos_threshold: 0.15,
            last_spectral_radius: 0.0,
            last_regime: DynamicalRegime::Unknown,
            spectral_radius_history: Vec::new(),
            regime_history: Vec::new(),
            wkb_accumulator: WkbRampAccumulator::new(),
        }
    }

    /// Estimate the spectral radius of the Jacobian using power iteration.
    ///
    /// For x(t+1) = tanh(W @ x(t)), the Jacobian at fixed point x* is:
    ///   J = diag(1 - x*²) @ W
    ///
    /// We compute |λ_max(J)| via power iteration on J.
    ///
    /// LIMITAÇÃO CONHECIDA (Greenwood & Ward 2026):
    /// Para matrizes não simétricas com par dominante complexo conjugado α ± iω
    /// (ex.: vizinhança de bifurcação de Hopf), a Power Iteration real com quociente
    /// de Rayleigh real oscila em torno de |α| em vez de |λ| = √(α² + ω²).
    pub fn spectral_radius(&self, w: &Array2<f64>, state: &Array1<f64>) -> f64 {
        // Build Jacobian: J = diag(1 - x*²) @ W
        let mut jacobian = w.clone();
        for i in 0..self.n {
            let diag_val = 1.0 - state[i] * state[i];
            for j in 0..self.n {
                jacobian[(i, j)] *= diag_val;
            }
        }

        // Power iteration to estimate |λ_max|.
        self.power_iteration_sr(&jacobian)
    }

    /// Run real power iteration with Rayleigh quotient on an already-constructed Jacobian.
    fn power_iteration_sr(&self, jacobian: &Array2<f64>) -> f64 {
        let dim = jacobian.nrows();
        if dim == 0 || dim != jacobian.ncols() {
            return 0.0;
        }
        let mut v = Array1::from_elem(dim, 1.0 / (dim as f64).sqrt());
        let mut last_lambda = 0.0_f64;

        for _ in 0..self.max_iterations {
            let wv = jacobian.dot(&v);
            let norm = wv.iter().map(|x| x * x).sum::<f64>().sqrt();
            if norm < 1e-15 {
                return 0.0;
            }
            v = wv / norm;
            // Rayleigh quotient approximation with 1e-12 deterministic quantization
            let jv = jacobian.dot(&v);
            let vv = v.dot(&v);
            let lambda = ((v.dot(&jv) / vv) * 1e12).round() / 1e12;
            if (lambda.abs() - last_lambda.abs()).abs() < self.convergence_tol {
                return lambda.abs();
            }
            last_lambda = lambda;
        }

        last_lambda.abs()
    }

    /// Shadow A/B evaluation comparing legacy Power Iteration against exact Real Schur
    /// spectral radius and WKB delayed-Hopf ramp accumulation.
    pub fn evaluate_shadow(
        &mut self,
        jacobian: &Array2<f64>,
        control_param: f64,
    ) -> Result<HopfShadowReport, String> {
        if !control_param.is_finite() {
            return Err("control_param must be finite".to_string());
        }
        if jacobian.nrows() != self.n || jacobian.ncols() != self.n {
            return Err(format!(
                "jacobian dimension mismatch: expected {}x{}, got {}x{}",
                self.n,
                self.n,
                jacobian.nrows(),
                jacobian.ncols()
            ));
        }

        let schur = real_schur_spectrum(jacobian)?;
        let legacy_sr = self.power_iteration_sr(jacobian);
        let wkb_onset_predicted = self
            .wkb_accumulator
            .step(schur.dominant_modulus, control_param);

        Ok(HopfShadowReport {
            legacy_sr,
            schur_sr: schur.dominant_modulus,
            dominant_real: schur.dominant_real,
            dominant_imag: schur.dominant_imag,
            has_flip_eigenvalue: schur.has_flip_eigenvalue,
            wkb_integral: self.wkb_accumulator.integral(),
            wkb_onset_predicted,
        })
    }

    /// Classify the dynamical regime based on spectral radius.
    pub fn classify_regime(&self, spectral_radius: f64) -> DynamicalRegime {
        if !spectral_radius.is_finite() {
            return DynamicalRegime::Unknown;
        }
        if spectral_radius < 1.0 - self.hopf_band_epsilon {
            DynamicalRegime::FixedPoint
        } else if spectral_radius <= 1.0 + self.hopf_band_epsilon {
            DynamicalRegime::LimitCycle
        } else if spectral_radius > 1.0 + self.chaos_threshold {
            DynamicalRegime::Chaotic
        } else {
            // Between Hopf band and chaos threshold — unstable but not yet chaotic.
            DynamicalRegime::LimitCycle
        }
    }

    /// Update the monitor with a new observation.
    /// Returns the detected regime and spectral radius.
    pub fn update(&mut self, w: &Array2<f64>, state: &Array1<f64>) -> (DynamicalRegime, f64) {
        let sr = self.spectral_radius(w, state);
        let regime = self.classify_regime(sr);

        self.last_spectral_radius = sr;
        self.last_regime = regime;
        self.spectral_radius_history.push(sr);
        self.regime_history.push(regime);

        // Keep history bounded.
        if self.spectral_radius_history.len() > 1000 {
            self.spectral_radius_history.remove(0);
            self.regime_history.remove(0);
        }

        (regime, sr)
    }

    /// Detect if a bifurcation just occurred (regime change between last two observations).
    pub fn bifurcation_just_occurred(&self) -> bool {
        let len = self.regime_history.len();
        if len < 2 {
            return false;
        }
        self.regime_history[len - 1] != self.regime_history[len - 2]
    }

    /// Get the trend of spectral radius over recent history.
    /// Returns +1 (increasing), -1 (decreasing), 0 (stable).
    pub fn spectral_radius_trend(&self) -> i32 {
        let len = self.spectral_radius_history.len();
        if len < 3 {
            return 0;
        }
        let recent = &self.spectral_radius_history[len - 3..];
        let diff = recent[2] - recent[0];
        if diff > self.convergence_tol {
            1
        } else if diff < -self.convergence_tol {
            -1
        } else {
            0
        }
    }

    /// Get a summary of the current state.
    pub fn summary(&self) -> BifurcationSummary {
        BifurcationSummary {
            spectral_radius: self.last_spectral_radius,
            regime: self.last_regime,
            psychoanalytic_reading: self.last_regime.psychoanalytic_reading(),
            bifurcation_just_occurred: self.bifurcation_just_occurred(),
            trend: self.spectral_radius_trend(),
            history_len: self.spectral_radius_history.len(),
        }
    }
}

/// Summary of the bifurcation monitor state.
#[derive(Clone, Debug)]
pub struct BifurcationSummary {
    pub spectral_radius: f64,
    pub regime: DynamicalRegime,
    pub psychoanalytic_reading: &'static str,
    pub bifurcation_just_occurred: bool,
    pub trend: i32,
    pub history_len: usize,
}

/// Maximum matrix dimension supported by the pure-f64 Real Schur solver.
pub const MAX_SCHUR_DIM: usize = 32;
/// Tolerance for detecting a period-doubling / flip eigenvalue near -1.
pub const FLIP_EIGENVALUE_TOL: f64 = 1e-3;
/// Guard threshold for |det(H + I)| to avoid Cayley transform singularity at lambda = -1.
pub const CAYLEY_DET_GUARD: f64 = 1e-12;
/// Saturation bound for WKB ramp accumulator inputs and integral.
const WKB_SATURATION_LIMIT: f64 = 1e6;

/// Exact spectrum summary extracted via Householder Hessenberg + Real Francis double-shift QR.
#[derive(Clone, Debug, PartialEq)]
pub struct SchurSpectrum {
    pub dominant_modulus: f64,
    pub dominant_real: f64,
    pub dominant_imag: f64,
    pub has_flip_eigenvalue: bool,
    pub eigenvalues: Vec<(f64, f64)>,
}

/// Shadow A/B comparison report between legacy Power Iteration and Real Schur + WKB.
#[derive(Clone, Debug, PartialEq)]
pub struct HopfShadowReport {
    pub legacy_sr: f64,
    pub schur_sr: f64,
    pub dominant_real: f64,
    pub dominant_imag: f64,
    pub has_flip_eigenvalue: bool,
    pub wkb_integral: f64,
    pub wkb_onset_predicted: bool,
}

/// Continuous-time algebraic stability margins via Cayley transform (3D Liénard-Chipart, 4D Routh-Hurwitz).
#[derive(Clone, Debug, PartialEq)]
pub enum AlgebraicStabilityMargin {
    Dim3 {
        a1: f64,
        a2: f64,
        a3: f64,
        /// Liénard-Chipart invariant A0 = a1 * a2 - a3.
        a0: f64,
        is_hurwitz_stable: bool,
    },
    Dim4 {
        a1: f64,
        a2: f64,
        a3: f64,
        a4: f64,
        /// Routh-Hurwitz invariant Delta3 = a1*a2*a3 - a3^2 - a1^2*a4.
        delta3: f64,
        is_hurwitz_stable: bool,
    },
}

/// WKB f64 accumulator (Bilinsky 2012) using Kahan compensated summation.
///
/// Integrates gamma(I) = ln(|lambda_dom|) * dI via trapezoidal rule and detects
/// the delayed Hopf onset when the integral crosses from winding-in (< 0) back
/// to winding-out (>= 0) after Hopf passage.
#[derive(Clone, Debug)]
pub struct WkbRampAccumulator {
    integral: f64,
    kahan_c: f64,
    prev_control_param: Option<f64>,
    prev_gamma: Option<f64>,
    has_wound_in: bool,
    onset_predicted: bool,
}

impl Default for WkbRampAccumulator {
    fn default() -> Self {
        Self::new()
    }
}

impl WkbRampAccumulator {
    /// Create a fresh WKB ramp accumulator.
    pub fn new() -> Self {
        Self {
            integral: 0.0,
            kahan_c: 0.0,
            prev_control_param: None,
            prev_gamma: None,
            has_wound_in: false,
            onset_predicted: false,
        }
    }

    /// Reset all accumulator state safely.
    pub fn reset(&mut self) {
        self.integral = 0.0;
        self.kahan_c = 0.0;
        self.prev_control_param = None;
        self.prev_gamma = None;
        self.has_wound_in = false;
        self.onset_predicted = false;
    }

    /// Current Kahan-compensated WKB integral.
    pub fn integral(&self) -> f64 {
        self.integral
    }

    /// Whether delayed Hopf onset has been predicted.
    pub fn onset_predicted(&self) -> bool {
        self.onset_predicted
    }

    /// Advance one step with current `dominant_modulus` and `control_param`.
    /// Safely resets and returns `false` if inputs, `dI`, or `gamma` are non-finite
    /// or saturate outside `[-1e6, 1e6]`.
    pub fn step(&mut self, dominant_modulus: f64, control_param: f64) -> bool {
        if !dominant_modulus.is_finite() || dominant_modulus <= 0.0 || !control_param.is_finite() {
            self.reset();
            return false;
        }
        let gamma = dominant_modulus.ln();
        if !gamma.is_finite() || gamma.abs() > WKB_SATURATION_LIMIT {
            self.reset();
            return false;
        }

        let (Some(prev_i), Some(prev_g)) = (self.prev_control_param, self.prev_gamma) else {
            self.prev_control_param = Some(control_param);
            self.prev_gamma = Some(gamma);
            return false;
        };

        let di = control_param - prev_i;
        if !di.is_finite() || di.abs() > WKB_SATURATION_LIMIT {
            self.reset();
            return false;
        }

        let delta = 0.5 * (prev_g + gamma) * di;
        if !delta.is_finite() || delta.abs() > WKB_SATURATION_LIMIT {
            self.reset();
            return false;
        }

        // Kahan compensated summation
        let y = delta - self.kahan_c;
        let t = self.integral + y;
        self.kahan_c = (t - self.integral) - y;
        self.integral = t;

        if !self.integral.is_finite() || self.integral.abs() > WKB_SATURATION_LIMIT {
            self.reset();
            return false;
        }

        if self.integral < 0.0 {
            self.has_wound_in = true;
        }

        if self.has_wound_in && gamma >= 0.0 && self.integral >= 0.0 {
            self.onset_predicted = true;
        }

        self.prev_control_param = Some(control_param);
        self.prev_gamma = Some(gamma);
        self.onset_predicted
    }
}

/// Pure helper: 3D Liénard-Chipart stability invariant `A0 = A1 * A2 - A3`.
#[inline]
pub fn lienard_chipart_3d_invariant(a1: f64, a2: f64, a3: f64) -> f64 {
    a1 * a2 - a3
}

/// Pure helper: 4D Routh-Hurwitz stability invariant `Delta3 = a1*a2*a3 - a3^2 - a1^2*a4`.
#[inline]
pub fn routh_hurwitz_4d_invariant(a1: f64, a2: f64, a3: f64, a4: f64) -> f64 {
    a1 * a2 * a3 - a3 * a3 - a1 * a1 * a4
}

/// Compute continuous-time Liénard-Chipart (3D) or Routh-Hurwitz (4D) stability margins
/// via Cayley transform `A = (H - I)(H + I)^{-1}`, guarding `|det(H + I)| < 1e-12`
/// to avoid the Cayley singularity at `lambda = -1`.
pub fn algebraic_stability_margin(h_mat: &Array2<f64>) -> Result<AlgebraicStabilityMargin, String> {
    let (rows, cols) = h_mat.dim();
    if rows == 0 || cols == 0 {
        return Err("matrix must not be empty".to_string());
    }
    if rows != cols {
        return Err(format!("matrix must be square, got {}x{}", rows, cols));
    }
    if rows != 3 && rows != 4 {
        return Err(format!(
            "algebraic_stability_margin supports only 3x3 or 4x4 matrices, got {}x{}",
            rows, cols
        ));
    }
    if h_mat.iter().any(|x| !x.is_finite()) {
        return Err("matrix contains non-finite value (NaN or Inf)".to_string());
    }

    let n = rows;
    // Build M = H + I and N = H - I
    let mut m = vec![0.0_f64; n * n];
    let mut rhs = vec![0.0_f64; n * n];
    for i in 0..n {
        for j in 0..n {
            let v = h_mat[(i, j)];
            m[i * n + j] = if i == j { v + 1.0 } else { v };
            rhs[i * n + j] = if i == j { v - 1.0 } else { v };
        }
    }

    let det_m = small_det(&m, n);
    if !det_m.is_finite() || det_m.abs() < CAYLEY_DET_GUARD {
        return Err(format!(
            "Cayley singularity guard triggered: |det(H + I)| = {:.3e} < {:.1e}",
            det_m.abs(),
            CAYLEY_DET_GUARD
        ));
    }

    let m_inv = invert_small_matrix(&m, n)?;
    // A = (H - I) * (H + I)^{-1}
    let mut a = vec![0.0_f64; n * n];
    for i in 0..n {
        for j in 0..n {
            let mut sum = 0.0_f64;
            for k in 0..n {
                sum += rhs[i * n + k] * m_inv[k * n + j];
            }
            a[i * n + j] = sum;
        }
    }

    if n == 3 {
        let tr1 = a[0] + a[4] + a[8];
        let a2_mat = mat_mul_small(&a, &a, 3);
        let tr2 = a2_mat[0] + a2_mat[4] + a2_mat[8];
        let det_a = small_det(&a, 3);
        let a1 = -tr1;
        let a2 = 0.5 * (tr1 * tr1 - tr2);
        let a3 = -det_a;
        let a0 = lienard_chipart_3d_invariant(a1, a2, a3);
        let is_hurwitz_stable = a1 > 0.0 && a3 > 0.0 && a0 > 0.0;
        Ok(AlgebraicStabilityMargin::Dim3 {
            a1,
            a2,
            a3,
            a0,
            is_hurwitz_stable,
        })
    } else {
        // 4D characteristic polynomial via Faddeev-LeVerrier
        let s1 = a[0] + a[5] + a[10] + a[15];
        let a2_mat = mat_mul_small(&a, &a, 4);
        let s2 = a2_mat[0] + a2_mat[5] + a2_mat[10] + a2_mat[15];
        let a3_mat = mat_mul_small(&a2_mat, &a, 4);
        let s3 = a3_mat[0] + a3_mat[5] + a3_mat[10] + a3_mat[15];
        let det_a = small_det(&a, 4);

        let a1 = -s1;
        let a2 = -0.5 * (a1 * s1 + s2);
        let a3 = -(1.0 / 3.0) * (a2 * s1 + a1 * s2 + s3);
        let a4 = det_a;
        let delta3 = routh_hurwitz_4d_invariant(a1, a2, a3, a4);
        let is_hurwitz_stable = a1 > 0.0 && a3 > 0.0 && a4 > 0.0 && delta3 > 0.0;
        Ok(AlgebraicStabilityMargin::Dim4 {
            a1,
            a2,
            a3,
            a4,
            delta3,
            is_hurwitz_stable,
        })
    }
}

fn mat_mul_small(a: &[f64], b: &[f64], n: usize) -> Vec<f64> {
    let mut c = vec![0.0_f64; n * n];
    for i in 0..n {
        for j in 0..n {
            let mut sum = 0.0_f64;
            for k in 0..n {
                sum += a[i * n + k] * b[k * n + j];
            }
            c[i * n + j] = sum;
        }
    }
    c
}

fn small_det(m: &[f64], n: usize) -> f64 {
    if n == 3 {
        let m00 = m[0];
        let m01 = m[1];
        let m02 = m[2];
        let m10 = m[3];
        let m11 = m[4];
        let m12 = m[5];
        let m20 = m[6];
        let m21 = m[7];
        let m22 = m[8];
        m00 * (m11 * m22 - m12 * m21)
            - m01 * (m10 * m22 - m12 * m20)
            + m02 * (m10 * m21 - m11 * m20)
    } else {
        // Gaussian elimination with partial pivoting for 4x4
        let mut a = m.to_vec();
        let mut det = 1.0_f64;
        for col in 0..n {
            let mut pivot_row = col;
            let mut max_val = a[col * n + col].abs();
            for row in (col + 1)..n {
                let v = a[row * n + col].abs();
                if v > max_val {
                    max_val = v;
                    pivot_row = row;
                }
            }
            if max_val == 0.0 {
                return 0.0;
            }
            if pivot_row != col {
                for j in 0..n {
                    a.swap(col * n + j, pivot_row * n + j);
                }
                det = -det;
            }
            let pivot = a[col * n + col];
            det *= pivot;
            for row in (col + 1)..n {
                let factor = a[row * n + col] / pivot;
                for j in (col + 1)..n {
                    a[row * n + j] -= factor * a[col * n + j];
                }
            }
        }
        det
    }
}

fn invert_small_matrix(m: &[f64], n: usize) -> Result<Vec<f64>, String> {
    let mut a = m.to_vec();
    let mut inv = vec![0.0_f64; n * n];
    for i in 0..n {
        inv[i * n + i] = 1.0;
    }
    for col in 0..n {
        let mut pivot_row = col;
        let mut max_val = a[col * n + col].abs();
        for row in (col + 1)..n {
            let v = a[row * n + col].abs();
            if v > max_val {
                max_val = v;
                pivot_row = row;
            }
        }
        if max_val < 1e-15 {
            return Err("singular matrix during Cayley inversion".to_string());
        }
        if pivot_row != col {
            for j in 0..n {
                a.swap(col * n + j, pivot_row * n + j);
                inv.swap(col * n + j, pivot_row * n + j);
            }
        }
        let pivot = a[col * n + col];
        for j in 0..n {
            a[col * n + j] /= pivot;
            inv[col * n + j] /= pivot;
        }
        for row in 0..n {
            if row == col {
                continue;
            }
            let factor = a[row * n + col];
            if factor != 0.0 {
                for j in 0..n {
                    a[row * n + j] -= factor * a[col * n + j];
                    inv[row * n + j] -= factor * inv[col * n + j];
                }
            }
        }
    }
    Ok(inv)
}

/// Compute the exact Real Schur spectrum of a small square matrix (`1 <= n <= 32`)
/// using Householder upper Hessenberg reduction and Francis double-shift QR iteration.
///
/// Strict L4A: rejects empty, non-square, `n > 32`, or non-finite (`NaN`/`Inf`) matrices.
pub fn real_schur_spectrum(matrix: &Array2<f64>) -> Result<SchurSpectrum, String> {
    let (rows, cols) = matrix.dim();
    if rows == 0 || cols == 0 {
        return Err("matrix must not be empty".to_string());
    }
    if rows != cols {
        return Err(format!("matrix must be square, got {}x{}", rows, cols));
    }
    if rows > MAX_SCHUR_DIM {
        return Err(format!(
            "matrix dimension {} exceeds maximum {}",
            rows, MAX_SCHUR_DIM
        ));
    }
    if matrix.iter().any(|x| !x.is_finite()) {
        return Err("matrix contains non-finite value (NaN or Inf)".to_string());
    }

    let n = rows;
    let mut h = Vec::with_capacity(n * n);
    for i in 0..n {
        for j in 0..n {
            h.push(matrix[(i, j)]);
        }
    }

    let norm_h: f64 = h.iter().map(|x| x.abs()).sum();
    if norm_h == 0.0 {
        return Ok(SchurSpectrum {
            dominant_modulus: 0.0,
            dominant_real: 0.0,
            dominant_imag: 0.0,
            has_flip_eigenvalue: false,
            eigenvalues: vec![(0.0, 0.0); n],
        });
    }

    // 1. Householder reduction to upper Hessenberg form (for n >= 3)
    if n >= 3 {
        let mut v = vec![0.0_f64; n];
        for k in 0..(n - 2) {
            let mut scale = 0.0_f64;
            for i in (k + 1)..n {
                scale += h[i * n + k].abs();
            }
            if scale == 0.0 {
                continue;
            }
            let mut sum_sq = 0.0_f64;
            let len = n - (k + 1);
            for idx in 0..len {
                let val = h[(k + 1 + idx) * n + k] / scale;
                v[idx] = val;
                sum_sq += val * val;
            }
            let norm_v = sum_sq.sqrt();
            let alpha = if v[0] >= 0.0 { -norm_v } else { norm_v };
            let v0_orig = v[0];
            let v0_new = v0_orig - alpha;
            let v_norm_sq = sum_sq - v0_orig * v0_orig + v0_new * v0_new;
            if v_norm_sq <= f64::MIN_POSITIVE {
                continue;
            }
            v[0] = v0_new;
            let beta = 2.0 / v_norm_sq;

            // Left multiply: H[k+1..n, k..n] = (I - beta v v^T) H[k+1..n, k..n]
            for j in k..n {
                let mut dot = 0.0_f64;
                for idx in 0..len {
                    dot += v[idx] * h[(k + 1 + idx) * n + j];
                }
                let factor = beta * dot;
                for idx in 0..len {
                    h[(k + 1 + idx) * n + j] -= factor * v[idx];
                }
            }
            // Right multiply: H[0..n, k+1..n] = H[0..n, k+1..n] (I - beta v v^T)
            for i in 0..n {
                let mut dot = 0.0_f64;
                for idx in 0..len {
                    dot += h[i * n + (k + 1 + idx)] * v[idx];
                }
                let factor = beta * dot;
                for idx in 0..len {
                    h[i * n + (k + 1 + idx)] -= factor * v[idx];
                }
            }
            h[(k + 1) * n + k] = alpha * scale;
            for i in (k + 2)..n {
                h[i * n + k] = 0.0;
            }
        }
    }

    // 2. Real Francis double-shift QR iteration (EISPACK hqr)
    let mut eigenvalues = Vec::with_capacity(n);
    let eps = f64::EPSILON;
    let max_iter_per_eig: usize = 60;
    let max_total_iters = max_iter_per_eig * n;
    let mut total_iters = 0usize;
    let mut nn = n;
    let mut iter = 0usize;

    while nn > 0 {
        let m = nn - 1;
        if m == 0 {
            eigenvalues.push((h[0], 0.0));
            break;
        }

        // Find active submatrix lower index l
        let mut l = m;
        while l > 0 {
            let mut s = h[(l - 1) * n + (l - 1)].abs() + h[l * n + l].abs();
            if s == 0.0 {
                s = norm_h;
            }
            if h[l * n + (l - 1)].abs() <= eps * s {
                h[l * n + (l - 1)] = 0.0;
                break;
            }
            l -= 1;
        }

        if l == m {
            eigenvalues.push((h[m * n + m], 0.0));
            nn -= 1;
            iter = 0;
        } else if l == m - 1 {
            let a = h[(m - 1) * n + (m - 1)];
            let b = h[(m - 1) * n + m];
            let c = h[m * n + (m - 1)];
            let d = h[m * n + m];
            let p = 0.5 * (a - d);
            let q = p * p + b * c;
            let z = q.abs().sqrt();
            let mid = 0.5 * (a + d);
            if q >= 0.0 {
                let r1 = if mid >= 0.0 { mid + z } else { mid - z };
                let r2 = if r1.abs() > 0.0 {
                    (a * d - b * c) / r1
                } else {
                    mid - z
                };
                eigenvalues.push((r1, 0.0));
                eigenvalues.push((r2, 0.0));
            } else {
                eigenvalues.push((mid, z));
                eigenvalues.push((mid, -z));
            }
            nn -= 2;
            iter = 0;
        } else {
            if iter >= max_iter_per_eig || total_iters >= max_total_iters {
                return Err(format!(
                    "Real Schur QR failed to converge within {} iterations",
                    max_iter_per_eig
                ));
            }
            iter += 1;
            total_iters += 1;

            let x = h[m * n + m];
            let y = h[(m - 1) * n + (m - 1)];
            let w = h[m * n + (m - 1)] * h[(m - 1) * n + m];

            let (s, t) = if iter % 10 == 0 {
                let ad_hoc = h[m * n + (m - 1)].abs() + h[(m - 1) * n + (m - 2)].abs();
                (1.5 * ad_hoc, ad_hoc * ad_hoc)
            } else {
                (x + y, x * y - w)
            };

            let mut k = m - 2;
            let mut p;
            let mut q;
            let mut r;
            loop {
                let hkk = h[k * n + k];
                let hk1k1 = h[(k + 1) * n + (k + 1)];
                let hk1k = h[(k + 1) * n + k];
                let hkk1 = h[k * n + (k + 1)];
                let hk2k1 = h[(k + 2) * n + (k + 1)];

                p = hkk * (hkk - s) + t + hkk1 * hk1k;
                q = hk1k * (hkk + hk1k1 - s);
                r = hk1k * hk2k1;

                if k == l {
                    break;
                }
                let lhs = h[k * n + (k - 1)].abs() * (q.abs() + r.abs());
                let rhs = p.abs()
                    * (h[(k - 1) * n + (k - 1)].abs() + hkk.abs() + hk1k1.abs());
                if lhs <= eps * rhs {
                    break;
                }
                k -= 1;
            }

            for i in (k + 2)..=m {
                h[i * n + (i - 2)] = 0.0;
                if i != k + 2 {
                    h[i * n + (i - 3)] = 0.0;
                }
            }

            for i in k..m {
                let not_last = i != m - 1;
                if i != k {
                    p = h[i * n + (i - 1)];
                    q = h[(i + 1) * n + (i - 1)];
                    r = if not_last {
                        h[(i + 2) * n + (i - 1)]
                    } else {
                        0.0
                    };
                }

                let scale = p.abs() + q.abs() + r.abs();
                if scale == 0.0 {
                    continue;
                }
                let ps = p / scale;
                let qs = q / scale;
                let rs = r / scale;
                let mut s_norm = (ps * ps + qs * qs + rs * rs).sqrt();
                if ps < 0.0 {
                    s_norm = -s_norm;
                }
                if i != k {
                    h[i * n + (i - 1)] = -s_norm * scale;
                } else if l != k {
                    h[i * n + (i - 1)] = -h[i * n + (i - 1)];
                }

                let p_plus = ps + s_norm;
                let x_v = p_plus / s_norm;
                let y_v = qs / s_norm;
                let z_v = rs / s_norm;
                let q_div = qs / p_plus;
                let r_div = rs / p_plus;

                for j in i..n {
                    let mut val = h[i * n + j] + q_div * h[(i + 1) * n + j];
                    if not_last {
                        val += r_div * h[(i + 2) * n + j];
                        h[(i + 2) * n + j] -= val * z_v;
                    }
                    h[(i + 1) * n + j] -= val * y_v;
                    h[i * n + j] -= val * x_v;
                }

                let row_end = (i + 3).min(m);
                for row in 0..=row_end {
                    let mut val = x_v * h[row * n + i] + y_v * h[row * n + (i + 1)];
                    if not_last {
                        val += z_v * h[row * n + (i + 2)];
                        h[row * n + (i + 2)] -= val * r_div;
                    }
                    h[row * n + (i + 1)] -= val * q_div;
                    h[row * n + i] -= val;
                }
            }
        }
    }

    let mut dominant_modulus = -1.0_f64;
    let mut dominant_real = 0.0_f64;
    let mut dominant_imag = 0.0_f64;
    let mut has_flip_eigenvalue = false;

    for &(re, im) in &eigenvalues {
        if !re.is_finite() || !im.is_finite() {
            return Err("non-finite eigenvalue encountered in Real Schur solver".to_string());
        }
        let modulus = re.hypot(im);
        if modulus > dominant_modulus {
            dominant_modulus = modulus;
            dominant_real = re;
            dominant_imag = im.abs();
        }
        if (re + 1.0).hypot(im) < FLIP_EIGENVALUE_TOL {
            has_flip_eigenvalue = true;
        }
    }

    Ok(SchurSpectrum {
        dominant_modulus,
        dominant_real,
        dominant_imag,
        has_flip_eigenvalue,
        eigenvalues,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_schur_vs_legacy_parity_real_symmetric() {
        let mut mon = HopfBifurcationMonitor::new(4);
        mon.convergence_tol = 1e-12;
        mon.max_iterations = 500;
        let sym = Array2::from_shape_vec(
            (4, 4),
            vec![
                0.7, 0.2, 0.0, 0.1,
                0.2, 0.6, 0.15, 0.0,
                0.0, 0.15, 0.5, 0.1,
                0.1, 0.0, 0.1, 0.4,
            ],
        )
        .unwrap();

        let report = mon.evaluate_shadow(&sym, 0.5).unwrap();
        let diff = (report.legacy_sr - report.schur_sr).abs();
        assert!(
            diff < 1e-10,
            "legacy_sr ({}) vs schur_sr ({}) diff = {}",
            report.legacy_sr,
            report.schur_sr,
            diff
        );
        assert!(report.dominant_imag.abs() < 1e-12);
    }

    #[test]
    fn test_schur_complex_conjugate_pair_recovery() {
        let mut mon = HopfBifurcationMonitor::new(2);
        // Rotation-scaled matrix with exact eigenvalues 0.8 ± 0.6i, modulus = 1.0
        let mat = Array2::from_shape_vec((2, 2), vec![0.8, -0.6, 0.6, 0.8]).unwrap();

        let report = mon.evaluate_shadow(&mat, 1.0).unwrap();
        assert!(
            (report.schur_sr - 1.0).abs() < 1e-10,
            "expected schur_sr = 1.0, got {}",
            report.schur_sr
        );
        assert!(
            (report.dominant_real - 0.8).abs() < 1e-10,
            "expected dominant_real = 0.8, got {}",
            report.dominant_real
        );
        assert!(
            (report.dominant_imag - 0.6).abs() < 1e-10,
            "expected dominant_imag = 0.6, got {}",
            report.dominant_imag
        );
        // Legacy power iteration with real Rayleigh quotient converges to ~0.8 (not 1.0)
        assert!(
            (report.legacy_sr - 1.0).abs() > 0.1,
            "legacy power iteration should fail to recover complex modulus 1.0, got {}",
            report.legacy_sr
        );
    }

    #[test]
    fn test_period_doubling_flip_eigenvalue_no_singularity() {
        let mut mon = HopfBifurcationMonitor::new(3);
        let flip = Array2::from_shape_vec(
            (3, 3),
            vec![
                -1.0, 0.2, 0.1,
                0.0, 0.5, 0.3,
                0.0, -0.3, 0.5,
            ],
        )
        .unwrap();

        let report = mon.evaluate_shadow(&flip, 0.0).unwrap();
        assert!(report.has_flip_eigenvalue);
        assert!((report.schur_sr - 1.0).abs() < 1e-10);
        assert!((report.dominant_real + 1.0).abs() < 1e-10);

        // Cayley transform algebraic margin must explicitly guard |det(H + I)| < 1e-12
        let margin_err = algebraic_stability_margin(&flip);
        assert!(margin_err.is_err(), "expected Cayley singularity guard Err");
    }

    #[test]
    fn test_algebraic_stability_margins_3d_and_4d() {
        // 3D stable discrete matrix (eigenvalues 0.5, 0.3 ± 0.2i -> inside unit disk)
        let h3 = Array2::from_shape_vec(
            (3, 3),
            vec![
                0.5, 0.1, 0.0,
                0.0, 0.3, -0.2,
                0.0, 0.2, 0.3,
            ],
        )
        .unwrap();
        match algebraic_stability_margin(&h3).unwrap() {
            AlgebraicStabilityMargin::Dim3 {
                a0,
                is_hurwitz_stable,
                ..
            } => {
                assert!(a0 > 0.0);
                assert!(is_hurwitz_stable);
            }
            _ => panic!("expected Dim3"),
        }

        // 4D stable discrete matrix
        let h4 = Array2::from_shape_vec(
            (4, 4),
            vec![
                0.4, 0.1, 0.0, 0.0,
                0.0, 0.5, 0.0, 0.0,
                0.0, 0.0, 0.2, -0.3,
                0.0, 0.0, 0.3, 0.2,
            ],
        )
        .unwrap();
        match algebraic_stability_margin(&h4).unwrap() {
            AlgebraicStabilityMargin::Dim4 {
                delta3,
                is_hurwitz_stable,
                ..
            } => {
                assert!(delta3 > 0.0);
                assert!(is_hurwitz_stable);
            }
            _ => panic!("expected Dim4"),
        }
    }

    #[test]
    fn test_wkb_ramp_accumulator_dynamic_delay() {
        let mut wkb = WkbRampAccumulator::new();
        // Slow linear ramp I from 0.0 to 2.1 in steps of 0.1, static Hopf at I_H = 1.0
        // |lambda_dom(I)| = exp(I - 1.0) => gamma(I) = I - 1.0
        let mut onset_at_static_crossing = false;
        let mut onset_after_recovery = false;

        for k in 0..=21 {
            let control_i = (k as f64) * 0.1;
            let mod_lambda = (control_i - 1.0).exp();
            let onset = wkb.step(mod_lambda, control_i);
            if (control_i - 1.0).abs() < 1e-9 {
                onset_at_static_crossing = onset;
                assert!(wkb.integral() < 0.0, "integral must be < 0 at static Hopf I_H");
            }
            if control_i >= 2.05 {
                onset_after_recovery = onset;
            }
        }

        assert!(
            !onset_at_static_crossing,
            "dynamic delay: onset must be false at static Hopf crossing I_H"
        );
        assert!(
            onset_after_recovery,
            "onset must become true after compensated integral returns to >= 0"
        );

        // Safe reset on non-finite / saturation
        assert!(!wkb.step(f64::NAN, 2.2));
        assert_eq!(wkb.integral(), 0.0);
        assert!(!wkb.onset_predicted());
    }

    #[test]
    fn test_l4a_hygiene_rejects_invalid_matrices() {
        let empty = Array2::<f64>::zeros((0, 0));
        assert!(real_schur_spectrum(&empty).is_err());

        let non_square = Array2::<f64>::zeros((2, 3));
        assert!(real_schur_spectrum(&non_square).is_err());

        let too_large = Array2::<f64>::zeros((33, 33));
        assert!(real_schur_spectrum(&too_large).is_err());

        let mut with_nan = Array2::<f64>::eye(2);
        with_nan[(0, 1)] = f64::NAN;
        assert!(real_schur_spectrum(&with_nan).is_err());

        let mut with_inf = Array2::<f64>::eye(2);
        with_inf[(1, 0)] = f64::INFINITY;
        assert!(real_schur_spectrum(&with_inf).is_err());

        let mut mon = HopfBifurcationMonitor::new(2);
        assert!(mon.evaluate_shadow(&with_nan, 0.0).is_err());
        assert!(mon.evaluate_shadow(&Array2::eye(2), f64::NAN).is_err());
    }
}
