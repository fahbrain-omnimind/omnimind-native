// SPDX-License-Identifier: Apache-2.0
//! Trial coordinator: budget-gated planning, duplicate-safe recording, resume,
//! and the injected-trainer execution loop.
//!
//! The coordinator never runs a model and never measures wall-clock/cost; it
//! only enforces trial/observation counts. The GP itself is the shared
//! `omnimind_bayesian::gpucb::GpUcbOptimizer` (kernel and Cholesky live there).

use std::path::Path;

use omnimind_bayesian::gpucb::GpUcbOptimizer;
use omnimind_dl_core::DlError;

use crate::budget::{Budget, StopReason};
use crate::policy::{CoordinatorConfig, GpConfig, Policy, StorageKind};
use crate::storage::{load_records_with_generation, save_state_fenced};
use crate::trial::{
    CandidatePool, NextAction, RunContext, Trainer, TrialRecord, TrialStatus, MAX_SUPPORTED_DIM,
};

/// Coordinates a sequential BO loop against an external [`Trainer`].
#[derive(Debug)]
pub struct TrialCoordinator {
    config: CoordinatorConfig,
    budget: Budget,
    pool: CandidatePool,
    context: RunContext,
    records: Vec<TrialRecord>,
    gp: GpUcbOptimizer,
    gp_config: GpConfig,
    /// Optimistic-concurrency handle from the last successful save/resume.
    /// Saves are rejected when the on-disk snapshot is newer.
    generation: u64,
}

impl TrialCoordinator {
    /// Create a coordinator with default GP hyper-parameters and the default
    /// (empty) run context.
    pub fn new(
        config: CoordinatorConfig,
        budget: Budget,
        pool: CandidatePool,
    ) -> Self {
        Self::with_context(config, budget, pool, RunContext::default())
    }

    /// Create a coordinator with an explicit dataset/configuration binding.
    pub fn with_context(
        config: CoordinatorConfig,
        budget: Budget,
        pool: CandidatePool,
        context: RunContext,
    ) -> Self {
        let gp_config = GpConfig::default();
        let dim = pool.dim().unwrap_or(1);
        let gp = gp_config.optimizer(dim);
        Self::from_parts(config, budget, pool, context, gp_config, gp)
    }

    /// Create a coordinator with explicit GP hyper-parameters.
    pub fn with_gp_config(
        config: CoordinatorConfig,
        budget: Budget,
        pool: CandidatePool,
        gp_config: GpConfig,
    ) -> Self {
        let dim = pool.dim().unwrap_or(1);
        let gp = gp_config.optimizer(dim);
        Self::from_parts(
            config,
            budget,
            pool,
            RunContext::default(),
            gp_config,
            gp,
        )
    }

    /// Build a coordinator from an explicit history (e.g. tests or custom
    /// persistence). The GP is rebuilt by replaying succeeded observations in
    /// the supplied order, so the posterior matches the original run.
    pub fn from_records(
        config: CoordinatorConfig,
        budget: Budget,
        pool: CandidatePool,
        context: RunContext,
        records: Vec<TrialRecord>,
        gp_config: GpConfig,
    ) -> Result<Self, DlError> {
        let dim = pool.dim().ok_or_else(|| DlError::InvalidInput {
            field: "pool",
            reason: "candidate pool must have a consistent, non-zero dimension",
        })?;
        if dim > MAX_SUPPORTED_DIM {
            return Err(DlError::Unsupported(
                "candidate dimension exceeds the supported maximum of 8 (dim > 8 is not supported)",
            ));
        }
        let mut gp = gp_config.optimizer(dim);
        for record in &records {
            if record.spec.dim() != dim {
                return Err(DlError::Artifact(format!(
                    "record {} has dimension {} but the pool has dimension {dim}",
                    record.spec.trial_id, record.spec.dim()
                )));
            }
            if record.status == TrialStatus::Succeeded {
                let objective = record.objective.ok_or_else(|| DlError::Artifact(format!(
                    "succeeded record {} has no objective",
                    record.spec.trial_id
                )))?;
                if !objective.is_finite() {
                    return Err(DlError::InvalidInput {
                        field: "objective",
                        reason: "stored objective is not finite",
                    });
                }
                gp.observe(record.spec.params.clone(), objective);
            }
        }
        Ok(Self {
            config,
            budget,
            pool,
            context,
            records,
            gp,
            gp_config,
            generation: 0,
        })
    }

    fn from_parts(
        config: CoordinatorConfig,
        budget: Budget,
        pool: CandidatePool,
        context: RunContext,
        gp_config: GpConfig,
        gp: GpUcbOptimizer,
    ) -> Self {
        Self {
            config,
            budget,
            pool,
            context,
            records: Vec::new(),
            gp,
            gp_config,
            generation: 0,
        }
    }

    /// Plan the next action without mutating state.
    ///
    /// `done` is the full history to consider; `gp` must reflect `done`.
    /// Zero budget, exhausted budget, or an empty/fully-evaluated pool yields
    /// `Ok(NextAction::Stop(..))` and never touches the trainer.
    pub fn plan(
        &self,
        gp: &GpUcbOptimizer,
        done: &[TrialRecord],
    ) -> Result<NextAction, DlError> {
        let used_trials = done.len();
        let done_observations = done
            .iter()
            .filter(|record| record.status == TrialStatus::Succeeded && record.objective.is_some())
            .count();
        // Prefer the larger count so a stale/partial GP or a stale `done`
        // slice cannot hide an exhausted observation budget.
        let used_observations = gp.n_obs().max(done_observations);
        if let Some(reason) = self.budget.exhausted_reason(used_trials, used_observations) {
            return Ok(NextAction::Stop(reason));
        }

        if gp.dim > MAX_SUPPORTED_DIM {
            return Err(DlError::Unsupported(
                "GP dimension exceeds the supported maximum of 8 (dim > 8 is not supported)",
            ));
        }
        let pool_dim = match self.pool.dim() {
            Some(dim) => {
                if dim > MAX_SUPPORTED_DIM {
                    return Err(DlError::Unsupported(
                        "candidate dimension exceeds the supported maximum of 8 (dim > 8 is not supported)",
                    ));
                }
                if dim != gp.dim {
                    return Err(DlError::InvalidInput {
                        field: "dim",
                        reason: "candidate pool dimension does not match GP dimension",
                    });
                }
                dim
            }
            None => {
                if self.pool.is_empty() {
                    // Handled below as NoCandidates.
                    0
                } else {
                    return Err(DlError::InvalidInput {
                        field: "dim",
                        reason: "candidate pool has mixed dimensions",
                    });
                }
            }
        };

        if self.pool.is_empty() {
            return Ok(NextAction::Stop(StopReason::NoCandidates));
        }

        let used_ids: std::collections::HashSet<&str> =
            done.iter().map(|record| record.spec.trial_id.as_str()).collect();
        let mut available: Vec<Vec<f64>> = Vec::new();
        for point in &self.pool.points {
            let spec = self.context.spec(point.clone());
            if !used_ids.contains(spec.trial_id.as_str()) {
                available.push(point.clone());
            }
        }
        if available.is_empty() {
            return Ok(NextAction::Stop(StopReason::NoCandidates));
        }
        debug_assert_eq!(pool_dim, gp.dim);

        if let Policy::EarlyStop {
            min_delta,
            patience,
        } = &self.config.policy
        {
            if let Some(best) = best_objective(done) {
                if early_stop_reached(done, *min_delta, *patience) {
                    return Ok(NextAction::Stop(StopReason::Converged { best }));
                }
            }
        }

        let chosen = gp.suggest_next(&available).ok_or_else(|| DlError::InvalidInput {
            field: "pool",
            reason: "no candidate has a dimension matching the GP",
        })?;
        Ok(NextAction::Run(self.context.spec(chosen.clone())))
    }

    /// Record a trial outcome.
    ///
    /// Duplicate `trial_id` values are rejected before any state is mutated, so
    /// no duplicate observation is inserted into the GP.
    pub fn record(&mut self, record: TrialRecord) -> Result<(), DlError> {
        if self.records.iter().any(|existing| existing.spec.trial_id == record.spec.trial_id)
        {
            return Err(DlError::InvalidInput {
                field: "trial_id",
                reason: "duplicate trial_id",
            });
        }
        if record.spec.dim() > MAX_SUPPORTED_DIM {
            return Err(DlError::Unsupported(
                "trial dimension exceeds the supported maximum of 8 (dim > 8 is not supported)",
            ));
        }
        if record.spec.dim() != self.gp.dim {
            return Err(DlError::InvalidInput {
                field: "dim",
                reason: "trial parameter dimension does not match GP dimension",
            });
        }
        if record.status == TrialStatus::Succeeded {
            let objective = record.objective.ok_or_else(|| DlError::InvalidInput {
                field: "objective",
                reason: "succeeded trial has no objective",
            })?;
            if !objective.is_finite() {
                return Err(DlError::InvalidInput {
                    field: "objective",
                    reason: "objective must be finite",
                });
            }
        }

        let params = record.spec.params.clone();
        let objective = record.objective;
        let succeeded = record.status == TrialStatus::Succeeded;
        self.records.push(record);
        if succeeded {
            self.gp.observe(params, objective.unwrap());
        }
        Ok(())
    }

    /// Persist the full history and GP configuration to `path`
    /// (`.json` for JSON, anything else for SQLite).
    ///
    /// The write is fenced: if the artifact was saved after this coordinator
    /// was last refreshed (`generation` is behind the on-disk value), the save
    /// is rejected with [`DlError::InvalidInput`] instead of clobbering it.
    /// On success the coordinator's generation handle advances.
    pub fn save(&mut self, path: &Path) -> Result<(), DlError> {
        let kind = StorageKind::from_path(path.to_path_buf());
        let generation = save_state_fenced(
            &kind,
            &self.records,
            self.gp_config,
            self.context,
            self.generation,
        )?;
        self.generation = generation;
        Ok(())
    }

    /// Rebuild a coordinator from a persisted snapshot, keeping the supplied
    /// budget/pool/config. Replaying observations in stored order reproduces the
    /// same GP posterior (and therefore the same `plan`) as the uninterrupted
    /// run.
    pub fn resume(&self, path: &Path) -> Result<Self, DlError> {
        let kind = StorageKind::from_path(path.to_path_buf());
        let (records, gp_config, context, generation) = load_records_with_generation(&kind)?;
        let dim = self.pool.dim().ok_or_else(|| DlError::InvalidInput {
            field: "pool",
            reason: "candidate pool must have a consistent dimension to resume",
        })?;
        if dim > MAX_SUPPORTED_DIM {
            return Err(DlError::Unsupported(
                "candidate dimension exceeds the supported maximum of 8 (dim > 8 is not supported)",
            ));
        }
        let mut gp = gp_config.optimizer(dim);
        for record in &records {
            if record.spec.dim() != dim {
                return Err(DlError::Artifact(format!(
                    "stored record {} has dimension {} but the pool has dimension {dim}",
                    record.spec.trial_id, record.spec.dim()
                )));
            }
            if record.status == TrialStatus::Succeeded {
                let objective = record.objective.ok_or_else(|| DlError::Artifact(format!(
                    "succeeded record {} has no objective",
                    record.spec.trial_id
                )))?;
                gp.observe(record.spec.params.clone(), objective);
            }
        }
        Ok(Self {
            config: self.config.clone(),
            budget: self.budget,
            pool: self.pool.clone(),
            context,
            records,
            gp,
            gp_config,
            generation,
        })
    }

    /// Run until a stop condition, recording every trial. Returns the terminal
    /// `NextAction::Stop(..)`. A trainer failure is recorded as `Failed` and the
    /// loop continues (the budget governs termination).
    pub fn run_with_trainer(&mut self, trainer: &dyn Trainer) -> Result<NextAction, DlError> {
        loop {
            let action = self.plan(self.gp(), self.records())?;
            match action {
                NextAction::Stop(reason) => return Ok(NextAction::Stop(reason)),
                NextAction::Run(spec) => {
                    // Logical tick, not a wall clock: the coordinator does not
                    // measure real time/cost (P5 rule).
                    let tick = self.records.len() as f64;
                    match trainer.run(&spec) {
                        Ok(objective) => {
                            let record = TrialRecord::succeeded(spec, objective, tick, Some(tick));
                            self.record(record)?;
                        }
                        Err(error) => {
                            let record = TrialRecord::failed(spec, error, tick, Some(tick));
                            self.record(record)?;
                        }
                    }
                }
            }
        }
    }

    pub fn records(&self) -> &[TrialRecord] {
        &self.records
    }

    pub fn gp(&self) -> &GpUcbOptimizer {
        &self.gp
    }

    pub fn budget(&self) -> Budget {
        self.budget
    }

    /// Generation of the last successful save or resume.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn pool(&self) -> &CandidatePool {
        &self.pool
    }

    pub fn config(&self) -> &CoordinatorConfig {
        &self.config
    }

    pub fn context(&self) -> RunContext {
        self.context
    }

    /// Best observed objective (maximization), if any succeeded trial exists.
    pub fn best_objective(&self) -> Option<f64> {
        best_objective(&self.records)
    }
}

fn best_objective(done: &[TrialRecord]) -> Option<f64> {
    let mut best: Option<f64> = None;
    for record in done {
        if record.status == TrialStatus::Succeeded {
            if let Some(objective) = record.objective {
                best = Some(match best {
                    Some(current) => current.max(objective),
                    None => objective,
                });
            }
        }
    }
    best
}

fn early_stop_reached(done: &[TrialRecord], min_delta: f64, patience: usize) -> bool {
    let mut best = f64::NEG_INFINITY;
    let mut streak = 0usize;
    let mut any_succeeded = false;
    for record in done {
        if record.status != TrialStatus::Succeeded {
            continue;
        }
        let Some(objective) = record.objective else {
            continue;
        };
        any_succeeded = true;
        if objective > best + min_delta {
            best = objective;
            streak = 0;
        } else {
            streak += 1;
        }
    }
    if patience == 0 {
        any_succeeded
    } else {
        streak >= patience
    }
}