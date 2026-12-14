// SPDX-License-Identifier: Apache-2.0
//! Deferred PSO for the Gamma-Poisson moment estimator (article 12).
//!
//! The article claims the method is "not constrained by sample size", but its
//! 300 runs vary `k` and grouping degree, not `n`. The estimator is a moment
//! estimator (beta cancels in sigma^2/r^2), not MLE. PSO is optional and must
//! be labeled. The "not limited by n" claim is refused until the moment
//! estimator has been validated by both `n` and grouping degree.

use omnimind_dl_core::{DlError, NotIdentifiableReason};

/// Validation status of the moment estimator by sample size and grouping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MomentValidation {
    pub n_validated: bool,
    pub grouping_validated: bool,
}

/// Policy that may be promoted only after moment validation.
#[derive(Debug, Clone, PartialEq)]
pub struct PsoPolicy {
    pub not_limited_by_n: bool,
    /// The estimator is a moment estimator, not MLE.
    pub estimator: &'static str,
    pub note: &'static str,
}

/// PSO artifact identifier (article 12, Gamma-Poisson).
pub const PSO_ARTIFACT: &str = "PSO Gamma-Poisson (article 12)";

/// The port labels a moment estimator, never an MLE, and promises no
/// absence of bias.
pub const PSO_MOMENT_NOT_MLE: &str =
    "moment estimator (beta cancels in sigma^2/r^2); not MLE; no bias-free claim";

/// Build the PSO policy, refusing to promote the "not limited by n" claim
/// before moment validation by `n` and grouping.
pub fn pso_not_limited_by_n_policy(validation: &MomentValidation) -> Result<PsoPolicy, DlError> {
    if !(validation.n_validated && validation.grouping_validated) {
        return Err(DlError::NotIdentifiable(
            NotIdentifiableReason::SourceNotReconstructed(
                "PSO moment estimator validation by n and grouping",
            ),
        ));
    }
    Ok(PsoPolicy {
        not_limited_by_n: true,
        estimator: "moment",
        note: PSO_MOMENT_NOT_MLE,
    })
}

/// Human-readable status of the deferred artifact.
pub fn status() -> &'static str {
    "optional/labeled: PSO for Gamma-Poisson requires moment-estimator validation by n and grouping; 'not limited by n' is not promised before that"
}
