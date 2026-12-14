// SPDX-License-Identifier: Apache-2.0
//! Deferred artifacts: explicit blockers, not plausible implementations.
//!
//! Every item here stays a stub with a blocking error until the source
//! equations/metadata are supplied. They must never masquerade as results.

pub mod fractal;
pub mod pso;
pub mod recurrence;

use omnimind_dl_core::DlError;

/// Status of a deferred artifact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeferredStatus {
    /// The artifact is blocked and returns a specific `DlError`.
    Blocked(&'static str),
    /// The artifact is optional/labeled and may run only under conditions.
    Stub(&'static str),
}

/// All deferred artifacts and their current status.
pub fn blocked_artifacts() -> [(&'static str, DeferredStatus); 3] {
    [
        (
            "fractal box-counting dimension",
            DeferredStatus::Blocked(
                "requires physical scale, box-size range and empty-box convention",
            ),
        ),
        (
            "Pituk second-order recurrence",
            DeferredStatus::Blocked("equations not present in the source"),
        ),
        (
            "PSO Gamma-Poisson",
            DeferredStatus::Stub("requires moment-estimator validation by n and grouping"),
        ),
    ]
}

/// Human-readable summary of deferred status.
pub fn status() -> String {
    blocked_artifacts()
        .iter()
        .map(|(name, status)| match status {
            DeferredStatus::Blocked(reason) => format!("{name}: BLOCKED ({reason})"),
            DeferredStatus::Stub(reason) => format!("{name}: stub ({reason})"),
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// Guard used by callers that must not treat a deferred artifact as available.
pub fn ensure_not_claimed(artifact: &'static str) -> Result<(), DlError> {
    Err(DlError::NotReconstructed { artifact })
}
