// SPDX-License-Identifier: Apache-2.0
//! Budget accounting for the sequential Bayesian-optimization coordinator.
//!
//! A [`Budget`] is a set of hard limits on the number of trials and the number
//! of objective observations. Wall-clock and cost limits are recorded but are
//! *not* enforced internally: the coordinator does not own a wall clock and does
//! not know the cost of a trial, and the P5 specification explicitly forbids
//! measuring real time/cost without a supplied clock/cost. Callers that have a
//! clock or a cost model should enforce those limits before invoking the
//! trainer.

use omnimind_dl_core::DlError;

/// Why the coordinator stopped proposing new trials.
#[derive(Debug)]
pub enum StopReason {
    /// Trial or observation budget is exhausted (or was zero from the start).
    BudgetExhausted {
        /// Number of trials already recorded/consumed.
        trials: usize,
        /// Configured maximum number of trials.
        max: usize,
    },
    /// A convergence policy stopped the run (best objective available).
    Converged {
        /// Best objective seen so far.
        best: f64,
    },
    /// The candidate pool is empty or every candidate has already been evaluated.
    NoCandidates,
    /// The trainer failed in a way that terminates the run.
    Trainer(DlError),
}

impl StopReason {
    /// `true` for [`StopReason::BudgetExhausted`].
    pub fn is_budget(&self) -> bool {
        matches!(self, StopReason::BudgetExhausted { .. })
    }
}

/// Hard limits for one optimization run.
///
/// Zero budget means "stop immediately": either `max_trials == 0` or
/// `max_observations == 0`. This is a `Stop`, not an error.
#[derive(Debug, Clone, Copy)]
pub struct Budget {
    pub max_trials: usize,
    pub max_wall_seconds: f64,
    pub max_cost: Option<f64>,
    pub max_observations: usize,
}

impl Budget {
    pub fn new(
        max_trials: usize,
        max_wall_seconds: f64,
        max_cost: Option<f64>,
        max_observations: usize,
    ) -> Self {
        Self {
            max_trials,
            max_wall_seconds,
            max_cost,
            max_observations,
        }
    }

    /// `true` when no trial or no observation can ever be allowed.
    pub fn is_zero(&self) -> bool {
        self.max_trials == 0 || self.max_observations == 0
    }

    pub fn remaining_trials(&self, used_trials: usize) -> usize {
        self.max_trials.saturating_sub(used_trials)
    }

    pub fn remaining_observations(&self, used_observations: usize) -> usize {
        self.max_observations.saturating_sub(used_observations)
    }

    /// `true` if another trial may be started under the counting limits.
    ///
    /// Wall-clock and cost are intentionally not consulted here: they require a
    /// clock/cost provider that this crate does not have.
    pub fn allows_trial(&self, used_trials: usize, used_observations: usize) -> bool {
        !self.is_zero()
            && used_trials < self.max_trials
            && used_observations < self.max_observations
    }

    /// Returns the stop reason when the budget prevents another trial.
    pub fn exhausted_reason(
        &self,
        used_trials: usize,
        used_observations: usize,
    ) -> Option<StopReason> {
        if self.is_zero() {
            return Some(StopReason::BudgetExhausted {
                trials: used_trials,
                max: self.max_trials,
            });
        }
        if used_trials >= self.max_trials || used_observations >= self.max_observations {
            return Some(StopReason::BudgetExhausted {
                trials: used_trials,
                max: self.max_trials,
            });
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_budget_is_exhausted() {
        let b = Budget::new(0, 10.0, None, 10);
        assert!(b.is_zero());
        assert!(b.exhausted_reason(0, 0).is_some());
        let b2 = Budget::new(10, 10.0, None, 0);
        assert!(b2.is_zero());
        assert!(b2.exhausted_reason(0, 0).is_some());
    }

    #[test]
    fn budget_counts_observations() {
        let b = Budget::new(10, 10.0, None, 3);
        assert!(b.allows_trial(0, 0));
        assert!(!b.allows_trial(0, 3));
        assert!(!b.allows_trial(10, 0));
        assert!(b.exhausted_reason(3, 2).is_none());
        assert!(b.exhausted_reason(3, 3).is_some());
    }
}