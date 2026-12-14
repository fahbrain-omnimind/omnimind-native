// SPDX-License-Identifier: Apache-2.0
//! Deferred Pituk second-order rational recurrences (article 9).
//!
//! The published article contains no usable equations (the two "theorems"
//! 3.1/3.2 are redundant/unreconciled), so the recurrence cannot be
//! reconstructed. The intended form, when the equations arrive, is the
//! companion-matrix realization, the characteristic polynomial, the
//! |lambda| < 1 condition, and the Pituk convergence rate `max|lambda|`.
//! Until then this module blocks loudly instead of returning a plausible
//! number.

use omnimind_dl_core::DlError;

/// Coefficients/initial state of a second-order recurrence, only a placeholder
/// for the missing published equations.
#[derive(Debug, Clone, Copy)]
pub struct RecurrenceCoefficients {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub x0: f64,
    pub x1: f64,
}

/// Marker for the published recurrence equations.
///
/// The constructor is private and always returns `None`, because the equations
/// are not present in the source; this makes the block impossible to bypass by
/// accident.
#[derive(Debug, Clone, Copy)]
pub struct PitukEquations {
    _private: (),
}

impl PitukEquations {
    /// Always `None`: the equations are not available in the source.
    pub fn unavailable() -> Option<Self> {
        None
    }
}

/// Reconstruct the Pituk convergence rate for a second-order rational
/// recurrence.
///
/// Without the source equations (or a source hash plus the equation set) this
/// returns `Err(DlError::NotReconstructed { artifact: "Pituk recurrence Eqs." })`.
pub fn pituk_convergence_rate(
    _source_sha256: Option<&[u8; 32]>,
    _equations: Option<&PitukEquations>,
) -> Result<f64, DlError> {
    let _ = (_source_sha256, _equations);
    Err(DlError::NotReconstructed {
        artifact: "Pituk recurrence Eqs.",
    })
}

/// Human-readable status of the deferred artifact.
pub fn status() -> &'static str {
    "blocked: Pituk second-order recurrence equations are not in the source (3.1/3.2 redundant/unreconciled)"
}
