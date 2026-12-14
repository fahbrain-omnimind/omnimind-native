// SPDX-License-Identifier: Apache-2.0
//! Deferred fractal dimension (article 8): box-counting requires scale metadata.
//!
//! The paper reports negative means ("-1,5085") and a 10-image triplication vs
//! df 33/35 (36 observations), so its numbers are not an exact oracle. The
//! metric itself is implementable, but `D` depends on the physical scale, the
//! box-size range, and the empty-box convention. Without that metadata the
//! dimension is `NotIdentifiable(NoScaleMetadata)`; it is never silently
//! equated with "vulnerability" (the article's inference is not tested here).

use omnimind_dl_core::NotIdentifiableReason as IdentifiabilityReason;
use omnimind_dl_core::{DegenerateReason, DlError};

/// Convention used for empty boxes when counting occupied boxes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmptyBoxConvention {
    /// Ignore empty boxes (count only occupied boxes).
    Ignore,
    /// Count an empty box as one occupied box.
    CountAsOne,
    /// Count an empty box as zero occupied boxes (explicit zero).
    CountAsZero,
}

/// Physical metadata required for a box-counting dimension.
#[derive(Debug, Clone)]
pub struct BoxCountingMeta {
    /// Physical size of one box (same units as the signal/field).
    pub physical_scale: Option<f64>,
    /// Inclusive box-size range `(min, max)` used for the log-log fit.
    pub scale_range: Option<(f64, f64)>,
    /// How empty boxes are counted.
    pub empty_box_convention: Option<EmptyBoxConvention>,
    /// `(scale, occupied_boxes)` observations.
    pub box_counts: Option<Vec<(f64, f64)>>,
}

/// Box-counting dimension from `log(N(boxes))` vs `log(1/scale)`.
///
/// Returns `Err(DlError::NotIdentifiable(IdentifiabilityReason::NoScaleMetadata))`
/// unless physical scale, box-size range, empty-box convention and counts are
/// all present. A valid fit returns the slope magnitude (non-negative).
pub fn box_counting_dimension(meta: Option<&BoxCountingMeta>) -> Result<f64, DlError> {
    let meta = meta.ok_or(DlError::NotIdentifiable(
        IdentifiabilityReason::NoScaleMetadata,
    ))?;
    let scale = meta.physical_scale.ok_or(DlError::NotIdentifiable(
        IdentifiabilityReason::NoScaleMetadata,
    ))?;
    let (min_scale, max_scale) = meta.scale_range.ok_or(DlError::NotIdentifiable(
        IdentifiabilityReason::NoScaleMetadata,
    ))?;
    let _convention = meta.empty_box_convention.ok_or(DlError::NotIdentifiable(
        IdentifiabilityReason::NoScaleMetadata,
    ))?;
    let counts = meta.box_counts.as_ref().ok_or(DlError::NotIdentifiable(
        IdentifiabilityReason::NoScaleMetadata,
    ))?;

    if !scale.is_finite() || scale <= 0.0 {
        return Err(DlError::InvalidInput {
            field: "physical_scale",
            reason: "must be finite and positive",
        });
    }
    if !(min_scale.is_finite() && max_scale.is_finite())
        || min_scale <= 0.0
        || max_scale <= min_scale
    {
        return Err(DlError::InvalidInput {
            field: "scale_range",
            reason: "must be finite, positive and increasing",
        });
    }

    let mut points: Vec<(f64, f64)> = counts
        .iter()
        .copied()
        .filter(|(s, n)| {
            *s > 0.0
                && *n > 0.0
                && s.is_finite()
                && n.is_finite()
                && *s >= min_scale
                && *s <= max_scale
        })
        .collect();
    points.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    if points.len() < 2 {
        return Err(DlError::InsufficientData {
            observed: points.len(),
            required: 2,
            reason: "box-counting needs at least two scale/box-count observations",
        });
    }
    // Guard against duplicate scales producing a singular regression.
    for w in points.windows(2) {
        if (w[0].0 - w[1].0).abs() <= f64::EPSILON * w[0].0.max(1.0) {
            return Err(DlError::Degenerate(DegenerateReason::ZeroVariance));
        }
    }

    let xs: Vec<f64> = points.iter().map(|(s, _)| (1.0 / s).ln()).collect();
    let ys: Vec<f64> = points.iter().map(|(_, n)| n.ln()).collect();
    let n = xs.len() as f64;
    let mean_x = xs.iter().sum::<f64>() / n;
    let mean_y = ys.iter().sum::<f64>() / n;
    let mut cov = 0.0;
    let mut var_x = 0.0;
    for i in 0..xs.len() {
        cov += (xs[i] - mean_x) * (ys[i] - mean_y);
        var_x += (xs[i] - mean_x) * (xs[i] - mean_x);
    }
    if var_x == 0.0 {
        return Err(DlError::Degenerate(DegenerateReason::ZeroVariance));
    }
    let slope = cov / var_x; // d log N / d log(1/s) = D for N ~ (1/s)^D
    let dimension = slope;
    if !dimension.is_finite() || dimension < 0.0 {
        return Err(DlError::Degenerate(DegenerateReason::ZeroVariance));
    }
    Ok(dimension)
}
