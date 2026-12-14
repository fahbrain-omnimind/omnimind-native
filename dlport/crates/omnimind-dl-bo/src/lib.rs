// SPDX-License-Identifier: Apache-2.0
//! `omnimind-dl-bo`: sequential GP-UCB trial coordination for the OmniMind DL-port.
//!
//! The crate owns what the article leaves out: budget gating, deterministic
//! trial ids, candidate pools, persistence with resume, and guard rails. The
//! surrogate itself is the existing `omnimind_bayesian::gpucb` implementation
//! ([`GpKernel`], [`GpUcbOptimizer`]) — no kernel or Cholesky is reimplemented.
//!
//! # Architecture
//!
//! - [`budget::Budget`]/[`budget::StopReason`]: hard trial/observation limits.
//!   Zero budget is a `Stop`, not an error.
//! - [`trial::CandidatePool`]/[`trial::TrialSpec`]: deterministic candidate
//!   pools and SHA-256 trial ids over `(params, data_sha256, seed, epochs)`.
//! - [`policy::Policy`]: UCB / fixed-budget / early-stopping strategies.
//! - [`storage`]: versioned JSON or SQLite persistence, replayable in order.
//! - [`report::TrialCoordinator`] / [`report::TrialCoordinator::run_with_trainer`]:
//!   the planning loop with an externally injected [`trial::Trainer`].
//!
//! The crate never runs a model, never measures wall-clock/cost, and never
//! silently reduces dimension: `dim > 8` is [`DlError::Unsupported`].

pub mod budget;
pub mod policy;
pub mod report;
pub mod storage;
pub mod trial;

// Re-exports: the GP API is the one from `omnimind-bayesian` (not reimplemented).
pub use omnimind_bayesian::gpucb::{GpKernel, GpUcbOptimizer};
pub use omnimind_dl_core::{DlError, Provenance};

pub use budget::{Budget, StopReason};
pub use policy::{CoordinatorConfig, GpConfig, Policy, StorageKind};
pub use report::TrialCoordinator;
pub use storage::{load_records, save_records, SCHEMA_VERSION};
pub use trial::{
    compute_trial_id, CandidatePool, NextAction, PoolKind, RunContext, TrialRecord, TrialSpec,
    TrialStatus, Trainer, MAX_SUPPORTED_DIM,
};

/// Crate version, exposed for artifact/reporting.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");