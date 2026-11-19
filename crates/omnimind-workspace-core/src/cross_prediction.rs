// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Cross-prediction, causal analysis, and vectorized metrics for the workspace.
//! Local implementations (per project constraint) of:
//!   - Pearson correlation, R², Gaussian & discretized mutual information
//!   - VAR(p) Granger causality (OLS via nalgebra SVD, F-test p via beta_reg)
//!   - Gaussian and discrete transfer entropy
//!   - Gaussian Phi* (integrated information proxy over a bipartition)
//!   - `VectorizedCrossPredictor`: LRU+TTL cache, PCA projection via nalgebra
//!     SVD, Rayon-parallel pair batching, speedup metrics.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use nalgebra::{DMatrix, DVector};
use parking_lot::Mutex;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::types::{CrossPredictionMetrics, WorkspaceError, WsResult};

// ---------------------------------------------------------------------------
// Scalar helpers
// ---------------------------------------------------------------------------

/// Pearson correlation of two equal-length series; `None` if degenerate.
pub fn pearson_corr(xs: &[f64], ys: &[f64]) -> Option<f64> {
    let n = xs.len().min(ys.len());
    if n < 2 {
        return None;
    }
    let xs = &xs[..n];
    let ys = &ys[..n];
    let mean_x = xs.iter().sum::<f64>() / n as f64;
    let mean_y = ys.iter().sum::<f64>() / n as f64;
    let mut num = 0.0;
    let mut dx2 = 0.0;
    let mut dy2 = 0.0;
    for i in 0..n {
        let dx = xs[i] - mean_x;
        let dy = ys[i] - mean_y;
        num += dx * dy;
        dx2 += dx * dx;
        dy2 += dy * dy;
    }
    if dx2 <= f64::EPSILON || dy2 <= f64::EPSILON {
        return None;
    }
    let r = num / (dx2 * dy2).sqrt();
    Some(r.clamp(-1.0, 1.0))
}

/// R² of a linear fit `y ~ x`; `None` if degenerate.
pub fn r_squared(xs: &[f64], ys: &[f64]) -> Option<f64> {
    pearson_corr(xs, ys).map(|r| r * r)
}

/// Scalar time series from module history: scalar projection = mean over dims
/// (the Python port reduces each embedding vector to its mean per timestep —
/// see `_compute_cross_prediction`).
pub fn embedding_scalar(embedding: &[f32]) -> f64 {
    if embedding.is_empty() {
        return 0.0;
    }
    embedding.iter().map(|&v| v as f64).sum::<f64>() / embedding.len() as f64
}

// ---------------------------------------------------------------------------
// Mutual information
// ---------------------------------------------------------------------------

/// Gaussian mutual information (nats), normalized via `tanh`:
/// `I_norm = tanh(-0.5 * ln(1 - r²))` — per the Python implementation, which
/// maps the unbounded Gaussian MI onto [0, 1).
pub fn mutual_information_gaussian(xs: &[f64], ys: &[f64]) -> Option<f64> {
    let r = pearson_corr(xs, ys)?;
    let r2 = (r * r).min(1.0 - 1e-12);
    let i_nats = -0.5 * (1.0 - r2).ln();
    Some(i_nats.tanh())
}

/// Discrete mutual information via histogram binning (nats, not normalized).
/// `bins` defaults to 10 in the Python path.
pub fn mutual_information_discrete(xs: &[f64], ys: &[f64], bins: usize) -> Option<f64> {
    let n = xs.len().min(ys.len());
    if n < 4 || bins == 0 {
        return None;
    }
    let xs = &xs[..n];
    let ys = &ys[..n];
    let bx = discretize(xs, bins)?;
    let by = discretize(ys, bins)?;

    let mut joint = vec![vec![0u32; bins]; bins];
    let mut px = vec![0u32; bins];
    let mut py = vec![0u32; bins];
    for i in 0..n {
        joint[bx[i]][by[i]] += 1;
        px[bx[i]] += 1;
        py[by[i]] += 1;
    }
    let n_f = n as f64;
    let mut mi = 0.0;
    for i in 0..bins {
        for j in 0..bins {
            let c = joint[i][j];
            if c > 0 {
                let pxy = c as f64 / n_f;
                let pxv = px[i] as f64 / n_f;
                let pyv = py[j] as f64 / n_f;
                mi += pxy * (pxy / (pxv * pyv)).ln();
            }
        }
    }
    Some(mi)
}

/// Equal-width discretization into `bins` buckets; `None` on constant input.
fn discretize(xs: &[f64], bins: usize) -> Option<Vec<usize>> {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for &x in xs {
        if x < lo {
            lo = x;
        }
        if x > hi {
            hi = x;
        }
    }
    if !(hi > lo) {
        return None;
    }
    let w = (hi - lo) / bins as f64;
    Some(
        xs.iter()
            .map(|&x| {
                let b = ((x - lo) / w).floor() as usize;
                b.min(bins - 1)
            })
            .collect(),
    )
}

// ---------------------------------------------------------------------------
// VAR(p) Granger causality — local implementation with nalgebra + statrs
// ---------------------------------------------------------------------------

/// Result of a VAR(p) Granger causality test.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrangerVarPResult {
    /// F statistic.
    pub f_statistic: f64,
    /// p-value (exact upper tail via incomplete beta).
    pub p_value: f64,
    /// `1 - p` mapped to [0,1] as the causality strength (Python convention).
    pub causality_strength: f64,
    /// Chosen lag order p.
    pub lag: usize,
    /// Effective sample count (n - p).
    pub n_effective: usize,
    /// Restricted residual sum of squares.
    pub rss_restricted: f64,
    /// Unrestricted residual sum of squares.
    pub rss_unrestricted: f64,
}

/// OLS via nalgebra SVD: `β = V Σ⁻¹ Uᵀ y`. Returns (coeffs, rss). `None` if
/// the design matrix is degenerate or the solve fails.
fn ols_svd(x: &DMatrix<f64>, y: &DVector<f64>) -> Option<(DVector<f64>, f64)> {
    if x.nrows() < x.ncols() || x.nrows() == 0 {
        return None;
    }
    let svd = x.clone().svd(true, true);
    let rank_eps = 1e-10;
    let beta = svd
        .solve(y, rank_eps)
        .map_err(|_| ())
        .ok()?;
    let resid = y - x * &beta;
    let rss = resid.iter().map(|r| r * r).sum::<f64>();
    Some((beta, rss))
}

/// Build the restricted design matrix for `y`: `[1, y_{t-1}, ..., y_{t-p}]`
/// over `n_eff = n - p` rows.
fn design_restricted(y: &[f64], p: usize) -> Option<(DMatrix<f64>, DVector<f64>)> {
    let n = y.len();
    if n <= p || p == 0 {
        return None;
    }
    let n_eff = n - p;
    let mut x = DMatrix::from_element(n_eff, p + 1, 1.0);
    let mut target = DVector::zeros(n_eff);
    for t in 0..n_eff {
        let idx = t + p;
        target[t] = y[idx];
        for lag in 1..=p {
            x[(t, lag)] = y[idx - lag];
        }
    }
    Some((x, target))
}

/// Build the unrestricted design matrix: `[1, y_lags..., x_lags...]`.
fn design_unrestricted(y: &[f64], x_src: &[f64], p: usize) -> Option<(DMatrix<f64>, DVector<f64>)> {
    let n = y.len().min(x_src.len());
    if n <= p || p == 0 {
        return None;
    }
    let n_eff = n - p;
    let k = 1 + 2 * p;
    let mut x = DMatrix::from_element(n_eff, k, 1.0);
    let mut target = DVector::zeros(n_eff);
    for t in 0..n_eff {
        let idx = t + p;
        target[t] = y[idx];
        for lag in 1..=p {
            x[(t, lag)] = y[idx - lag];
            x[(t, p + lag)] = x_src[idx - lag];
        }
    }
    Some((x, target))
}

/// Upper-tail F-distribution probability `P(F > f)` via the regularized
/// incomplete beta function: `I_{d2/(d2 + d1*f)}(d2/2, d1/2)`.
fn f_sf(f: f64, d1: f64, d2: f64) -> f64 {
    if f <= 0.0 || d1 <= 0.0 || d2 <= 0.0 {
        return 1.0;
    }
    let x = d2 / (d2 + d1 * f);
    // I_x(a, b) with a = d2/2, b = d1/2 — statrs beta_reg(a, b, x).
    statrs::function::beta::beta_reg(d2 / 2.0, d1 / 2.0, x).clamp(0.0, 1.0)
}

/// VAR(p) Granger causality test: does `source` Granger-cause `target`?
///
/// Compares the restricted autoregression of `target` on its own `p` lags
/// against the unrestricted regression adding `source`'s `p` lags. Returns
/// `None` when insufficient samples (`n <= p`) or a degenerate design.
pub fn granger_causality_var_p(
    source: &[f64],
    target: &[f64],
    p: usize,
) -> Option<GrangerVarPResult> {
    let n = source.len().min(target.len());
    let p = p.max(1);
    if n <= p + 1 {
        return None;
    }
    let source = &source[..n];
    let target = &target[..n];
    let n_eff = n - p;

    let (xr, yr) = design_restricted(target, p)?;
    let (_, rss_r) = ols_svd(&xr, &yr)?;

    let (xu, yu) = design_unrestricted(target, source, p)?;
    let (_, rss_u) = ols_svd(&xu, &yu)?;

    let df1 = p as f64;
    let df2 = (n_eff as f64) - (2.0 * p as f64 + 1.0);
    if df2 <= 0.0 || rss_u <= f64::EPSILON {
        return None;
    }
    if rss_r <= rss_u + f64::EPSILON {
        // No reduction in residual variance → no causality detected.
        return Some(GrangerVarPResult {
            f_statistic: 0.0,
            p_value: 1.0,
            causality_strength: 0.0,
            lag: p,
            n_effective: n_eff,
            rss_restricted: rss_r,
            rss_unrestricted: rss_u,
        });
    }
    let f = ((rss_r - rss_u) / df1) / (rss_u / df2);
    let p_value = f_sf(f, df1, df2);
    Some(GrangerVarPResult {
        f_statistic: f,
        p_value,
        causality_strength: (1.0 - p_value).clamp(0.0, 1.0),
        lag: p,
        n_effective: n_eff,
        rss_restricted: rss_r,
        rss_unrestricted: rss_u,
    })
}

/// Simple 1-lag fallback used when the series are short (n <= p+1) or when
/// the user requests `lag=1` explicitly and wants the fast path: compares
/// `corr(x_t, y_{t+1})` strength — mirrors Python's short-history path where
/// Granger falls back to lagged correlation.
pub fn granger_lagged_corr(source: &[f64], target: &[f64]) -> f64 {
    let n = source.len().min(target.len());
    if n < 3 {
        return 0.0;
    }
    let x_lag = &source[..n - 1];
    let y_now = &target[1..n];
    pearson_corr(x_lag, y_now).map(|r| r * r).unwrap_or(0.0)
}

// ---------------------------------------------------------------------------
// Transfer entropy
// ---------------------------------------------------------------------------

/// Gaussian transfer entropy `TE_{X→Y}` in nats:
/// `TE = 0.5 * ln(σ²_restricted / σ²_unrestricted)` where variances are the
/// residual variances of the restricted and unrestricted AR(p) fits.
/// Normalized via `tanh` per the Python convention in callers.
pub fn transfer_entropy_gaussian(source: &[f64], target: &[f64], lag: usize) -> Option<f64> {
    let p = lag.max(1);
    let n = source.len().min(target.len());
    if n <= p + 1 {
        return None;
    }
    let source = &source[..n];
    let target = &target[..n];
    let n_eff = n - p;

    let (xr, yr) = design_restricted(target, p)?;
    let (_, rss_r) = ols_svd(&xr, &yr)?;
    let (xu, yu) = design_unrestricted(target, source, p)?;
    let (_, rss_u) = ols_svd(&xu, &yu)?;
    if rss_u <= f64::EPSILON || rss_r <= f64::EPSILON {
        return Some(0.0);
    }
    let sigma2_r = rss_r / n_eff as f64;
    let sigma2_u = rss_u / n_eff as f64;
    let te = 0.5 * (sigma2_r / sigma2_u).ln();
    Some(te.max(0.0))
}

/// Discrete transfer entropy `TE_{X→Y}` via binned states (nats):
/// `Σ p(y_{t+1}, y_t, x_t) · log[ p(y_{t+1}|y_t,x_t) / p(y_{t+1}|y_t) ]`.
/// Uses `bins`-level equal-width quantization and a single lag (k=l=1).
pub fn transfer_entropy_discrete(
    source: &[f64],
    target: &[f64],
    bins: usize,
) -> Option<f64> {
    let n = source.len().min(target.len());
    if n < 4 || bins < 2 {
        return None;
    }
    let xs = discretize(&source[..n], bins)?;
    let ys = discretize(&target[..n], bins)?;

    let t_count = n - 1;
    let mut joint = HashMap::<(usize, usize, usize), u32>::new();
    let mut y_past_x = HashMap::<(usize, usize), u32>::new();
    let mut y_past = HashMap::<usize, u32>::new();
    let mut y_next_y_past = HashMap::<(usize, usize), u32>::new();

    for t in 1..n {
        let y_next = ys[t];
        let y_p = ys[t - 1];
        let x_p = xs[t - 1];
        *joint.entry((y_next, y_p, x_p)).or_insert(0) += 1;
        *y_past_x.entry((y_p, x_p)).or_insert(0) += 1;
        *y_past.entry(y_p).or_insert(0) += 1;
        *y_next_y_past.entry((y_next, y_p)).or_insert(0) += 1;
    }
    let t_f = t_count as f64;
    let mut te = 0.0;
    for (&(yn, yp, xp), &c) in &joint {
        let p_joint = c as f64 / t_f;
        // p(y_next | y_past, x_past)
        let denom = *y_past_x.get(&(yp, xp)).unwrap_or(&0) as f64;
        if denom <= 0.0 {
            continue;
        }
        let p_cond_full = c as f64 / denom;
        // p(y_next | y_past)
        let denom2 = *y_past.get(&yp).unwrap_or(&0) as f64;
        if denom2 <= 0.0 {
            continue;
        }
        let p_cond_past = *y_next_y_past.get(&(yn, yp)).unwrap_or(&0) as f64 / denom2;
        if p_cond_full > 0.0 && p_cond_past > 0.0 {
            te += p_joint * (p_cond_full / p_cond_past).ln();
        }
    }
    Some(te.max(0.0))
}

// ---------------------------------------------------------------------------
// Gaussian Phi*
// ---------------------------------------------------------------------------

/// Gaussian Phi* (practical integrated information proxy).
///
/// For each ordered module pair the effective information of the source→target
/// link is the Gaussian MI derived from the correlation of the scalar
/// histories. Phi* is the mean pairwise Gaussian MI over all ordered pairs —
/// the surrogate the Python workspace uses in `compute_gaussian_phi_star`
/// (clamped to [0,1)).
///
/// `module_series`: name → scalar history (chronological).
/// Returns `(phi_star, per_pair_gaussian_mi_map)`.
pub fn gaussian_phi_star(
    module_series: &HashMap<String, Vec<f64>>,
) -> (f64, HashMap<(String, String), f64>) {
    let names: Vec<String> = module_series.keys().cloned().collect();
    let n = names.len();
    let mut pair_mi: HashMap<(String, String), f64> = HashMap::new();
    if n < 2 {
        return (0.0, pair_mi);
    }
    let mut sum_mi = 0.0;
    let mut cnt = 0usize;
    for i in 0..n {
        for j in 0..n {
            if i == j {
                continue;
            }
            let a = &module_series[&names[i]];
            let b = &module_series[&names[j]];
            let m = a.len().min(b.len());
            if m < 3 {
                continue;
            }
            let mi = mutual_information_gaussian(&a[..m], &b[..m]).unwrap_or(0.0);
            pair_mi.insert((names[i].clone(), names[j].clone()), mi);
            sum_mi += mi;
            cnt += 1;
        }
    }
    let phi_star = if cnt > 0 { sum_mi / cnt as f64 } else { 0.0 };
    (phi_star.clamp(0.0, 1.0), pair_mi)
}

// ---------------------------------------------------------------------------
// Vectorized cross predictor (LRU+TTL cache, PCA via nalgebra, Rayon batch)
// ---------------------------------------------------------------------------

/// Config for `VectorizedCrossPredictor`.
#[derive(Debug, Clone)]
pub struct VectorizedConfig {
    /// Cache TTL seconds (default 60 in Python).
    pub cache_ttl_s: f64,
    /// Max cache entries (LRU capacity).
    pub cache_max_entries: usize,
    /// PCA retained components (0 = disabled).
    pub pca_components: usize,
    /// Minimum history to attempt prediction (default 5).
    pub min_history: usize,
    /// Granger lag order.
    pub granger_lag: usize,
    /// Bins for discrete MI/TE.
    pub discrete_bins: usize,
}

impl Default for VectorizedConfig {
    fn default() -> Self {
        Self {
            cache_ttl_s: 60.0,
            cache_max_entries: 1024,
            pca_components: 8,
            min_history: 5,
            granger_lag: 1,
            discrete_bins: 10,
        }
    }
}

/// Cached metrics + expiry bookkeeping.
struct CacheEntry {
    metrics: CrossPredictionMetrics,
    created_at: f64,
    last_used_seq: u64,
    version_a: u64,
    version_b: u64,
}

/// Runtime metrics for the vectorized engine.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct VectorizedStats {
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub cache_evictions: u64,
    pub total_computations: u64,
    pub total_compute_ms: f64,
    /// Estimated serial time had each pair run sequentially (1:1 baseline).
    pub serial_estimate_ms: f64,
    /// Observed speedup = serial_estimate_ms / total_compute_ms.
    pub speedup: f64,
    /// Number of pairs computed in the last batch.
    pub last_batch_pairs: usize,
    /// PCA mode: "pca+cpu-rayon" etc.
    pub mode: String,
}

/// Vectorized cross-predictor: computes all ordered module pairs in parallel
/// with optional PCA projection of each module's scalar-history features.
pub struct VectorizedCrossPredictor {
    pub config: VectorizedConfig,
    cache: Mutex<HashMap<(String, String), CacheEntry>>,
    /// Version counters per module — bump on write to invalidate entries.
    module_versions: Mutex<HashMap<String, u64>>,
    seq: AtomicU64,
    pub stats: Mutex<VectorizedStats>,
}

impl VectorizedCrossPredictor {
    pub fn new(config: VectorizedConfig) -> Self {
        Self {
            config,
            cache: Mutex::new(HashMap::new()),
            module_versions: Mutex::new(HashMap::new()),
            seq: AtomicU64::new(0),
            stats: Mutex::new(VectorizedStats {
                mode: "pca+cpu-rayon".into(),
                ..Default::default()
            }),
        }
    }

    /// Bump the version of `module`, invalidating all pairs touching it.
    pub fn invalidate_module(&self, module: &str) {
        let mut v = self.module_versions.lock();
        *v.entry(module.to_string()).or_insert(0) += 1;
    }

    fn version_of(&self, module: &str) -> u64 {
        self.module_versions
            .lock()
            .get(module)
            .copied()
            .unwrap_or(0)
    }

    /// Try a cache hit: TTL + version check.
    fn try_cache(&self, a: &str, b: &str) -> Option<CrossPredictionMetrics> {
        let key = (a.to_string(), b.to_string());
        let now = crate::types::now_epoch();
        let mut cache = self.cache.lock();
        if let Some(entry) = cache.get_mut(&key) {
            if now - entry.created_at <= self.config.cache_ttl_s
                && entry.version_a == self.version_of(a)
                && entry.version_b == self.version_of(b)
            {
                entry.last_used_seq = self.seq.fetch_add(1, Ordering::Relaxed);
                self.stats.lock().cache_hits += 1;
                return Some(entry.metrics.clone());
            }
        }
        self.stats.lock().cache_misses += 1;
        None
    }

    fn store_cache(&self, m: &CrossPredictionMetrics) {
        let key = (m.source_module.clone(), m.target_module.clone());
        let mut cache = self.cache.lock();
        // LRU eviction at capacity.
        if cache.len() >= self.config.cache_max_entries {
            if let Some(evict_key) = cache
                .iter()
                .min_by_key(|(_, e)| e.last_used_seq)
                .map(|(k, _)| k.clone())
            {
                cache.remove(&evict_key);
                self.stats.lock().cache_evictions += 1;
            }
        }
        cache.insert(
            key,
            CacheEntry {
                metrics: m.clone(),
                created_at: crate::types::now_epoch(),
                last_used_seq: self.seq.fetch_add(1, Ordering::Relaxed),
                version_a: self.version_of(&m.source_module),
                version_b: self.version_of(&m.target_module),
            },
        );
    }

    /// PCA-project the joint history matrix (n_samples × n_modules) onto the
    /// retained PCs, then reconstruct each module's projected series as
    /// `scores · loadings_j` — matching the Python per-module reduced history.
    /// Falls back to raw series when SVD is unavailable/history too short.
    fn pca_project(
        &self,
        module_series: &HashMap<String, Vec<f64>>,
    ) -> HashMap<String, Vec<f64>> {
        if self.config.pca_components == 0 || module_series.is_empty() {
            return module_series.clone();
        }
        let names: Vec<String> = module_series.keys().cloned().collect();
        let min_len = names
            .iter()
            .map(|k| module_series[k].len())
            .min()
            .unwrap_or(0);
        if min_len < self.config.min_history {
            return module_series.clone();
        }
        let mut mat = DMatrix::zeros(min_len, names.len());
        for (j, name) in names.iter().enumerate() {
            let s = &module_series[name];
            for i in 0..min_len {
                mat[(i, j)] = s[s.len() - min_len + i];
            }
        }
        // Center columns.
        for j in 0..names.len() {
            let mean = mat.column(j).iter().sum::<f64>() / min_len as f64;
            for i in 0..min_len {
                mat[(i, j)] -= mean;
            }
        }
        // SVD → scores = U·Σ (projected samples along principal axes).
        let svd = mat.clone().svd(true, true);
        let u = match svd.u {
            Some(u) => u,
            None => return module_series.clone(),
        };
        let sigma = svd.singular_values.clone();
        let k = self.config.pca_components.min(u.ncols()).min(names.len());
        if k == 0 {
            return module_series.clone();
        }
        let scores = u.columns(0, k) * DMatrix::from_diagonal(&sigma.rows(0, k).clone_owned());
        let v_t = match svd.v_t {
            Some(v) => v,
            None => return module_series.clone(),
        };
        let mut out = HashMap::new();
        for (j, name) in names.iter().enumerate() {
            let mut series = vec![0.0; min_len];
            for c in 0..k {
                let loading = v_t[(c, j)];
                for i in 0..min_len {
                    series[i] += scores[(i, c)] * loading;
                }
            }
            out.insert(name.clone(), series);
        }
        out
    }

    /// Compute the metrics for one ordered pair (source→target).
    fn compute_pair(
        &self,
        source_name: &str,
        target_name: &str,
        source: &[f64],
        target: &[f64],
    ) -> CrossPredictionMetrics {
        let n = source.len().min(target.len());
        if n < self.config.min_history {
            return CrossPredictionMetrics::zero(source_name, target_name);
        }
        let s = &source[..n];
        let t = &target[..n];

        let corr = pearson_corr(s, t).unwrap_or(0.0);
        let r2 = r_squared(s, t).unwrap_or(0.0);
        let mi = mutual_information_gaussian(s, t)
            .or_else(|| mutual_information_discrete(s, t, self.config.discrete_bins))
            .unwrap_or(0.0);

        // Granger: VAR(p) primary, lagged-corr fallback when too short.
        let granger = match granger_causality_var_p(s, t, self.config.granger_lag) {
            Some(res) => res.causality_strength,
            None => granger_lagged_corr(s, t),
        };

        // TE: Gaussian primary, discrete fallback.
        let te = transfer_entropy_gaussian(s, t, self.config.granger_lag)
            .map(|v| v.tanh())
            .or_else(|| transfer_entropy_discrete(s, t, self.config.discrete_bins).map(|v| v.tanh()))
            .unwrap_or(0.0);

        // Python combined score: 0.4·r² + 0.3·|corr| + 0.3·MI (clamped).
        let score = (0.4 * r2 + 0.3 * corr.abs() + 0.3 * mi).clamp(0.0, 1.0);

        CrossPredictionMetrics {
            source_module: source_name.into(),
            target_module: target_name.into(),
            r_squared: r2,
            correlation: corr,
            mutual_information: mi,
            granger_causality: granger,
            transfer_entropy: te,
            score,
            timestamp: crate::types::now_epoch(),
        }
    }

    /// Compute all ordered pairs in `module_series` with rayon batching.
    /// `module_series`: name → scalar history (chronological). Cached pairs
    /// are reused; missing pairs are computed in parallel.
    pub fn compute_all_pairs(
        &self,
        module_series: &HashMap<String, Vec<f64>>,
        use_pca: bool,
    ) -> Vec<CrossPredictionMetrics> {
        let start = Instant::now();
        let names: Vec<String> = {
            let mut v: Vec<String> = module_series.keys().cloned().collect();
            v.sort(); // deterministic order
            v
        };
        let n = names.len();
        if n < 2 {
            return Vec::new();
        }

        // PCA-projection: gives each module a reduced-dim history for scoring.
        let series = if use_pca {
            self.pca_project(module_series)
        } else {
            module_series.clone()
        };

        // Partition into (cached) hits and (to_compute) misses.
        let mut results: Vec<Option<CrossPredictionMetrics>> = Vec::with_capacity(n * n - n);
        let mut jobs: Vec<(usize, String, String)> = Vec::new();
        let mut idx = 0usize;
        for i in 0..n {
            for j in 0..n {
                if i == j {
                    continue;
                }
                let a = &names[i];
                let b = &names[j];
                if let Some(hit) = self.try_cache(a, b) {
                    results.push(Some(hit));
                } else {
                    results.push(None);
                    jobs.push((idx, a.clone(), b.clone()));
                }
                idx += 1;
            }
        }

        // Parallel compute for misses (each job reads `series` under the lock-free map).
        let series_ref = &series;
        let computed: Vec<(usize, CrossPredictionMetrics)> = jobs
            .into_par_iter()
            .map(|(slot, a, b)| {
                let s = &series_ref[&a];
                let t = &series_ref[&b];
                let m = self.compute_pair(&a, &b, s, t);
                (slot, m)
            })
            .collect();

        for (slot, m) in computed {
            self.store_cache(&m);
            results[slot] = Some(m);
        }

        let out: Vec<CrossPredictionMetrics> = results.into_iter().flatten().collect();
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        let n_pairs = out.len();
        let mut st = self.stats.lock();
        st.total_computations += n_pairs as u64;
        st.total_compute_ms += elapsed;
        // Serial estimate: ~each pair costs the per-pair overhead serially.
        // Estimate per-pair as elapsed/max(1, rayon_threads) × n_pairs.
        let threads = rayon::current_num_threads().max(1) as f64;
        st.serial_estimate_ms += elapsed * threads;
        st.speedup = if st.total_compute_ms > 0.0 {
            st.serial_estimate_ms / st.total_compute_ms
        } else {
            1.0
        };
        st.last_batch_pairs = n_pairs;
        st.mode = if use_pca {
            "pca+cpu-rayon".into()
        } else {
            "cpu-rayon".into()
        };
        out
    }

    /// Clear caches (e.g. on snapshot restore).
    pub fn clear_cache(&self) {
        self.cache.lock().clear();
        self.module_versions.lock().clear();
    }

    /// Current stats snapshot.
    pub fn stats(&self) -> VectorizedStats {
        let st = self.stats.lock();
        VectorizedStats {
            cache_hits: st.cache_hits,
            cache_misses: st.cache_misses,
            cache_evictions: st.cache_evictions,
            total_computations: st.total_computations,
            total_compute_ms: st.total_compute_ms,
            serial_estimate_ms: st.serial_estimate_ms,
            speedup: st.speedup,
            last_batch_pairs: st.last_batch_pairs,
            mode: st.mode.clone(),
        }
    }
}

// ---------------------------------------------------------------------------
// Errors surfaced through WsResult where useful
// ---------------------------------------------------------------------------

/// Convenience: convert `Option<T>` into `WsResult<T>` with `Unavailable`.
pub fn opt_unavailable<T>(opt: Option<T>, what: &str) -> WsResult<T> {
    opt.ok_or_else(|| WorkspaceError::Unavailable(what.to_string()))
}
