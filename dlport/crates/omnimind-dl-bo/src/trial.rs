// SPDX-License-Identifier: Apache-2.0
//! Candidate pools, trial specifications, records, and the `Trainer` port.
//!
//! A [`TrialSpec`] is identified by a deterministic SHA-256 over the canonical
//! serialization of `(params, data_sha256, seed, epochs)`. Re-running the same
//! trial therefore produces the same `trial_id`, and recording the same id twice
//! is rejected by the coordinator instead of duplicating a GP observation.

use omnimind_dl_core::DlError;
use sha2::{Digest, Sha256};

use crate::budget::StopReason;

/// Maximum input dimension supported by the GP-UCB coordinator (P5 rule F5.7).
///
/// The GP core itself is dimension-agnostic, but the article's 19
/// hyperparameters must not be silently fed to a GP as a 19-D surrogate.
pub const MAX_SUPPORTED_DIM: usize = 8;

/// How a [`CandidatePool`] was produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoolKind {
    /// Full grid over `dims` dimensions with `n_per_dim` values per dimension
    /// (values are `i / n_per_dim` for `i in 0..n_per_dim`).
    Grid { dims: usize, n_per_dim: usize },
    /// Deterministic pseudo-random points in `[0, 1)^dims`.
    Uniform { seed: u64, n: usize },
}

/// A pool of candidate hyperparameter vectors.
#[derive(Debug, Clone)]
pub struct CandidatePool {
    pub points: Vec<Vec<f64>>,
    pub kind: PoolKind,
}

impl CandidatePool {
    /// Wrap an explicit point list (e.g. loaded from a configuration file).
    pub fn new(points: Vec<Vec<f64>>, kind: PoolKind) -> Self {
        Self { points, kind }
    }

    /// Deterministic full grid in `[0, 1)^dims`, last dimension varying fastest.
    pub fn grid(dims: usize, n_per_dim: usize) -> Self {
        let mut points = Vec::new();
        if dims == 0 || n_per_dim == 0 {
            return Self {
                points,
                kind: PoolKind::Grid {
                    dims,
                    n_per_dim,
                },
            };
        }
        let total = match n_per_dim.checked_pow(dims as u32) {
            Some(t) => t,
            None => return Self {
                points,
                kind: PoolKind::Grid {
                    dims,
                    n_per_dim,
                },
            },
        };
        for idx in 0..total {
            let mut point = vec![0.0f64; dims];
            let mut rem = idx;
            for d in (0..dims).rev() {
                point[d] = (rem % n_per_dim) as f64 / n_per_dim as f64;
                rem /= n_per_dim;
            }
            points.push(point);
        }
        Self {
            points,
            kind: PoolKind::Grid {
                dims,
                n_per_dim,
            },
        }
    }

    /// Deterministic uniform pseudo-random pool in `[0, 1)^dims`.
    pub fn uniform(seed: u64, n: usize, dims: usize) -> Self {
        let mut points = Vec::with_capacity(n);
        if dims == 0 {
            return Self {
                points,
                kind: PoolKind::Uniform { seed, n },
            };
        }
        let mut rng = SplitMix64::new(seed);
        for _ in 0..n {
            let point: Vec<f64> = (0..dims).map(|_| rng.next_f64()).collect();
            points.push(point);
        }
        Self {
            points,
            kind: PoolKind::Uniform { seed, n },
        }
    }

    /// Dimension of the pool, or `None` when empty/ambiguous.
    pub fn dim(&self) -> Option<usize> {
        let first = self.points.first()?.len();
        if self.points.iter().all(|p| p.len() == first) {
            Some(first)
        } else {
            None
        }
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }
}

/// SplitMix64: small, deterministic, dependency-free PRNG for uniform pools.
struct SplitMix64(u64);

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_f64(&mut self) -> f64 {
        // 53 random bits, mapped to [0, 1).
        ((self.next_u64() >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))
    }
}

/// Per-run context used to build [`TrialSpec`]s.
///
/// `data_sha256` binds the trial to a dataset, `seed`/`epochs` bind the training
/// configuration. [`Self::default`] uses zero placeholders; production callers
/// should use [`Self::new`] (or `TrialCoordinator::new_with_context`) so that
/// the same hyperparameters evaluated on different datasets do not collide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunContext {
    pub data_sha256: [u8; 32],
    pub seed: u64,
    pub epochs: usize,
}

impl Default for RunContext {
    fn default() -> Self {
        Self {
            data_sha256: [0u8; 32],
            seed: 0,
            epochs: 0,
        }
    }
}

impl RunContext {
    pub fn new(data_sha256: [u8; 32], seed: u64, epochs: usize) -> Self {
        Self {
            data_sha256,
            seed,
            epochs,
        }
    }

    pub fn spec(&self, params: Vec<f64>) -> TrialSpec {
        TrialSpec::new(params, self.data_sha256, self.seed, self.epochs)
    }
}

/// A single candidate trial.
#[derive(Debug, Clone, PartialEq)]
pub struct TrialSpec {
    /// Deterministic hash of `(params, data_sha256, seed, epochs)`.
    pub trial_id: String,
    pub params: Vec<f64>,
    pub data_sha256: [u8; 32],
    pub seed: u64,
    pub epochs: usize,
}

impl TrialSpec {
    pub fn new(
        params: Vec<f64>,
        data_sha256: [u8; 32],
        seed: u64,
        epochs: usize,
    ) -> Self {
        let trial_id = compute_trial_id(&params, &data_sha256, seed, epochs);
        Self {
            trial_id,
            params,
            data_sha256,
            seed,
            epochs,
        }
    }

    pub fn dim(&self) -> usize {
        self.params.len()
    }
}

/// Canonical trial id: SHA-256 over length-prefixed, fixed-width fields.
pub fn compute_trial_id(
    params: &[f64],
    data_sha256: &[u8; 32],
    seed: u64,
    epochs: usize,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"omnimind-dl-bo/trial-id/v1\0");
    hasher.update((params.len() as u64).to_le_bytes());
    for value in params {
        hasher.update(value.to_le_bytes());
    }
    hasher.update(b"data_sha256\0");
    hasher.update(data_sha256);
    hasher.update(b"seed\0");
    hasher.update(seed.to_le_bytes());
    hasher.update(b"epochs\0");
    hasher.update((epochs as u64).to_le_bytes());
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{:02x}", byte));
    }
    out
}

/// Lifecycle state of a trial.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrialStatus {
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

impl TrialStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            TrialStatus::Running => "running",
            TrialStatus::Succeeded => "succeeded",
            TrialStatus::Failed => "failed",
            TrialStatus::Cancelled => "cancelled",
        }
    }

    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "running" => Some(TrialStatus::Running),
            "succeeded" => Some(TrialStatus::Succeeded),
            "failed" => Some(TrialStatus::Failed),
            "cancelled" => Some(TrialStatus::Cancelled),
            _ => None,
        }
    }
}

/// Immutable-ish record of one trial attempt.
#[derive(Debug)]
pub struct TrialRecord {
    pub spec: TrialSpec,
    pub status: TrialStatus,
    pub objective: Option<f64>,
    pub started_at: f64,
    pub ended_at: Option<f64>,
    pub error: Option<DlError>,
}

impl TrialRecord {
    pub fn running(spec: TrialSpec, started_at: f64) -> Self {
        Self {
            spec,
            status: TrialStatus::Running,
            objective: None,
            started_at,
            ended_at: None,
            error: None,
        }
    }

    pub fn succeeded(
        spec: TrialSpec,
        objective: f64,
        started_at: f64,
        ended_at: Option<f64>,
    ) -> Self {
        Self {
            spec,
            status: TrialStatus::Succeeded,
            objective: Some(objective),
            started_at,
            ended_at,
            error: None,
        }
    }

    pub fn failed(
        spec: TrialSpec,
        error: DlError,
        started_at: f64,
        ended_at: Option<f64>,
    ) -> Self {
        Self {
            spec,
            status: TrialStatus::Failed,
            objective: None,
            started_at,
            ended_at,
            error: Some(error),
        }
    }

    pub fn is_succeeded(&self) -> bool {
        self.status == TrialStatus::Succeeded
    }
}

/// Decision returned by the coordinator.
#[derive(Debug)]
pub enum NextAction {
    /// Train exactly this trial.
    Run(TrialSpec),
    /// Stop, with the reason.
    Stop(StopReason),
}

/// External training port. The coordinator never runs a model itself.
pub trait Trainer {
    fn run(&self, trial: &TrialSpec) -> Result<f64, DlError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trial_id_is_deterministic_and_sensitive() {
        let data = [7u8; 32];
        let a = compute_trial_id(&[0.1, 0.2], &data, 3, 10);
        let b = compute_trial_id(&[0.1, 0.2], &data, 3, 10);
        assert_eq!(a, b);
        assert_eq!(a.len(), 64);
        assert_ne!(a, compute_trial_id(&[0.1, 0.2000001], &data, 3, 10));
        assert_ne!(a, compute_trial_id(&[0.1, 0.2], &data, 4, 10));
        assert_ne!(a, compute_trial_id(&[0.1, 0.2], &data, 3, 11));
        assert_ne!(a, compute_trial_id(&[0.1, 0.2], &[8u8; 32], 3, 10));
    }

    #[test]
    fn uniform_pool_is_deterministic() {
        let a = CandidatePool::uniform(42, 5, 3);
        let b = CandidatePool::uniform(42, 5, 3);
        assert_eq!(a.points, b.points);
        assert_eq!(a.dim(), Some(3));
        assert_ne!(a.points, CandidatePool::uniform(43, 5, 3).points);
    }

    #[test]
    fn grid_pool_is_deterministic_and_ordered() {
        let pool = CandidatePool::grid(2, 3);
        assert_eq!(pool.points.len(), 9);
        assert_eq!(pool.points[0], vec![0.0, 0.0]);
        assert_eq!(pool.points[1], vec![0.0, 1.0 / 3.0]);
        assert_eq!(pool.points[3], vec![1.0 / 3.0, 0.0]);
        assert_eq!(pool.dim(), Some(2));
    }
}