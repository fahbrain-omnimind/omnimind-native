// SPDX-License-Identifier: Apache-2.0
//! `omnimind-dl-mcda`: MATASS multi-attribute decision algebra (article 13)
//! plus explicit deferred stubs for fractal dimension, Pituk recurrences and
//! PSO.
//!
//! # Implemented (pure algebra, 9x10 oracle)
//!
//! - [`matass_normalize`]: seven attribute-type normalizations, `-Inf`
//!   disqualification, and re-normalization of the qualified subset with
//!   `idqua` (the correct step IV, not positional `1..p`).
//! - [`matass_topsis`]: weighted TOPSIS with ideals computed in the weighted
//!   space.
//! - [`copeland`]: Copeland aggregation with explicit pairwise ties.
//! - [`matass_assess`]: all five methods, Copeland, and an epistemic report
//!   that warns (never hard-errors) on unjustified weights and makes no
//!   stability claim without sensitivity analysis.
//!
//! # Deferred (blocking stubs, not plausible implementations)
//!
//! - [`deferred::fractal::box_counting_dimension`] requires physical scale,
//!   box-size range and empty-box convention; otherwise
//!   `NotIdentifiable(NoScaleMetadata)`. It does not implement
//!   `D = vulnerability`.
//! - [`deferred::recurrence::pituk_convergence_rate`] returns
//!   `NotReconstructed { artifact: "Pituk recurrence Eqs." }` because the
//!   article has no usable equations.
//! - [`deferred::pso::pso_not_limited_by_n_policy`] refuses the "not limited
//!   by n" claim before moment-estimator validation by `n` and grouping.
//!
//! # Source
//!
//! Zhang, W., Qi, Y. & Li, X. (2017). MATASS: the software for multi-attribute
//! assessment problems. *Computational Ecology and Software*, 7(2), 38-48.
//! The oracle table is reproduced from the hashed paper extract; where the
//! published code embeds a bug (unweighted TOPSIS ideals, positional
//! renormalization) the port implements the correct algebra and records
//! `ContradictsSource` rather than adjusting the code to the bug.

pub mod copeland;
pub mod deferred;
pub mod normalize;
pub mod topsis;

pub use copeland::{copeland, RankingResult};
pub use normalize::{
    matass_normalize, matass_normalize_with, renormalize_rows, AttributeType, DecisionMatrix,
    NormalizedMatrix,
};
pub use topsis::{
    matass_assess, matass_assess_with_provenance, matass_provenance, matass_topsis,
    rank_stability_claim, ranking_from_scores, robust_ranking_claim, sensitivity_analysis,
    ties_from_scores, topsis_ranking_with_weights, MatassOptions, McdaMethod, McdaResult,
    MethodScore, SensitivityReport, TopsisResult, MATASS_SOURCE_SHA256,
};

// Re-exported epistemic vocabulary.
pub use omnimind_dl_core::{
    Check, CheckVerdict, DegenerateReason, DlError, Epistemic, NotIdentifiableReason, Provenance,
    Report, SourceId,
};

/// Alias matching the P7 spec name for the core not-identifiable reasons.
pub use omnimind_dl_core::NotIdentifiableReason as IdentifiabilityReason;

/// Convenience result type used by the deferred stubs.
pub type DeferredResult<T> = Result<T, DlError>;
