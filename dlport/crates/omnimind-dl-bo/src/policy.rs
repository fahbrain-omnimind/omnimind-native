// SPDX-License-Identifier: Apache-2.0
//! Coordination policy, storage backend selection, and GP hyper-parameters.
//!
//! The coordinator owns *when* to stop and *what* to run next; the kernel,
//! Cholesky factorization, and GP updates live in `omnimind_bayesian::gpucb`.

use std::path::{Path, PathBuf};

use omnimind_bayesian::gpucb::{GpKernel, GpUcbOptimizer};

/// Hyper-parameters of the surrogate GP. These are stored with the artifact so
/// that `resume` reconstructs the exact same posterior.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GpConfig {
    pub kernel: GpKernel,
    pub noise_var: f64,
    pub delta: f64,
}

impl Default for GpConfig {
    fn default() -> Self {
        Self {
            kernel: GpKernel::Matern52 {
                lengthscale: 0.5,
                signal_var: 1.0,
            },
            noise_var: 1e-6,
            delta: 0.1,
        }
    }
}

impl GpConfig {
    pub fn new(kernel: GpKernel, noise_var: f64, delta: f64) -> Self {
        Self {
            kernel,
            noise_var,
            delta,
        }
    }

    pub fn optimizer(&self, dim: usize) -> GpUcbOptimizer {
        GpUcbOptimizer::new(dim, self.kernel, self.noise_var, self.delta)
    }
}

/// Stopping policy.
#[derive(Debug, Clone)]
pub enum Policy {
    /// Standard GP-UCB proposal until the budget is exhausted.
    MaximizeUcb,
    /// Fixed-budget mode: keep proposing until the budget is exhausted and do
    /// not apply early convergence stopping.
    FixedBudget,
    /// GP-UCB with early stopping: stop after `patience` consecutive trials
    /// that improve the best objective by less than `min_delta`.
    EarlyStop { min_delta: f64, patience: usize },
}

impl Policy {
    pub fn early_stop(min_delta: f64, patience: usize) -> Self {
        Policy::EarlyStop {
            min_delta,
            patience,
        }
    }
}

/// Persistence backend.
#[derive(Debug, Clone)]
pub enum StorageKind {
    /// In-memory only (no path).
    Memory,
    /// SQLite database with a versioned schema.
    Sqlite(PathBuf),
    /// JSON document with a versioned envelope (fallback/simple backend).
    Json(PathBuf),
}

impl StorageKind {
    pub fn path(&self) -> Option<&Path> {
        match self {
            StorageKind::Memory => None,
            StorageKind::Sqlite(path) | StorageKind::Json(path) => Some(path),
        }
    }

    /// Build a storage kind from a path extension: `.json` -> Json, else Sqlite.
    pub fn from_path(path: PathBuf) -> Self {
        let is_json = path
            .extension()
            .map(|ext| ext.eq_ignore_ascii_case("json"))
            .unwrap_or(false);
        if is_json {
            StorageKind::Json(path)
        } else {
            StorageKind::Sqlite(path)
        }
    }
}

/// Coordinator configuration.
#[derive(Debug, Clone)]
pub struct CoordinatorConfig {
    pub policy: Policy,
    pub storage: StorageKind,
}

impl CoordinatorConfig {
    pub fn new(policy: Policy, storage: StorageKind) -> Self {
        Self { policy, storage }
    }
}