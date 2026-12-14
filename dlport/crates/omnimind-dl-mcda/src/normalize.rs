// SPDX-License-Identifier: Apache-2.0
//! MATASS attribute-type normalization (article 13).
//!
//! The seven MATASS attribute types, in the paper's order (section II, cases
//! 1-7):
//!
//! 1. `Interval` — allowed interval `[a, b]`, best at the midpoint `c=(a+b)/2`.
//! 2. `UpperLimit` — upper limit `b`; larger is better after rescaling.
//! 3. `LowerLimit` — lower limit `a`; larger is better after rescaling.
//! 4. `WeaklyDetermined` — value `c`; closer is better.
//! 5. `StronglyDetermined` — value `c`; exactly `c` is acceptable, otherwise `-Inf`.
//! 6. `HigherIsBetter` — no limits; larger is better.
//! 7. `LowerIsBetter` — no limits; smaller is better.
//!
//! Normalization follows the published MATASS code: the first pass uses the
//! column extrema of all objects to decide qualification, and step IV then
//! re-normalizes **only the qualified rows** using extrema recomputed over that
//! subset (`x(idqua, :)`, not the positional `1..p`).

use omnimind_dl_core::{DegenerateReason, DlError};

/// The seven MATASS attribute types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttributeType {
    /// 1. Interval `[a, b]`, best at the midpoint `c=(a+b)/2`; outside is `-Inf`.
    Interval,
    /// 2. Upper limit `b`; `x > b` is `-Inf`, larger is better.
    UpperLimit,
    /// 3. Lower limit `a`; `x < a` is `-Inf`, larger is better.
    LowerLimit,
    /// 4. Weakly determined `c`; closer to `c` is better (never `-Inf`).
    WeaklyDetermined,
    /// 5. Strongly determined `c`; `x == c` gives `1`, otherwise `-Inf`.
    StronglyDetermined,
    /// 6. No limits, larger is better.
    HigherIsBetter,
    /// 7. No limits, smaller is better.
    LowerIsBetter,
}

impl AttributeType {
    /// MATASS attribute ID from the paper's attribute-information matrix (1-7).
    pub fn from_matass_id(id: u8) -> Option<Self> {
        match id {
            1 => Some(Self::Interval),
            2 => Some(Self::UpperLimit),
            3 => Some(Self::LowerLimit),
            4 => Some(Self::WeaklyDetermined),
            5 => Some(Self::StronglyDetermined),
            6 => Some(Self::HigherIsBetter),
            7 => Some(Self::LowerIsBetter),
            _ => None,
        }
    }

    /// MATASS attribute ID (1-7).
    pub fn matass_id(self) -> u8 {
        match self {
            Self::Interval => 1,
            Self::UpperLimit => 2,
            Self::LowerLimit => 3,
            Self::WeaklyDetermined => 4,
            Self::StronglyDetermined => 5,
            Self::HigherIsBetter => 6,
            Self::LowerIsBetter => 7,
        }
    }
}

/// A MATASS decision matrix plus the attribute standards needed by types 1-5.
///
/// `values` is row-major (`rows * cols`). `bounds[j] = (a, b)` is the
/// per-attribute standard from the paper's attribute-information matrix:
/// lower limit / interval lower bound in `.0`, upper limit / interval upper
/// bound in `.1`. For type 5 both entries equal the strongly determined value
/// `c`; for types 6-7 the bounds are unused.
#[derive(Debug, Clone)]
pub struct DecisionMatrix {
    pub values: Vec<f64>,
    pub rows: usize,
    pub cols: usize,
    pub types: Vec<AttributeType>,
    pub weights: Vec<f64>,
    pub bounds: Vec<(f64, f64)>,
}

impl DecisionMatrix {
    /// Build and validate a decision matrix.
    pub fn new(
        values: Vec<f64>,
        rows: usize,
        cols: usize,
        types: Vec<AttributeType>,
        weights: Vec<f64>,
        bounds: Vec<(f64, f64)>,
    ) -> Result<Self, DlError> {
        let m = Self {
            values,
            rows,
            cols,
            types,
            weights,
            bounds,
        };
        m.validate()?;
        Ok(m)
    }

    /// Build from row vectors, inferring `rows`/`cols` and validating lengths.
    pub fn from_rows(
        rows: &[Vec<f64>],
        types: &[AttributeType],
        weights: &[f64],
        bounds: &[(f64, f64)],
    ) -> Result<Self, DlError> {
        let values: Vec<f64> = rows.iter().flat_map(|r| r.iter().copied()).collect();
        Self::new(
            values,
            rows.len(),
            types.len(),
            types.to_vec(),
            weights.to_vec(),
            bounds.to_vec(),
        )
    }

    pub fn validate(&self) -> Result<(), DlError> {
        if self.rows == 0 || self.cols == 0 {
            return Err(DlError::InvalidInput {
                field: "dimensions",
                reason: "matrix must have at least one row and one column",
            });
        }
        if self.values.len() != self.rows * self.cols {
            return Err(DlError::InvalidInput {
                field: "values",
                reason: "values length must equal rows * cols (row-major)",
            });
        }
        if self.types.len() != self.cols {
            return Err(DlError::InvalidInput {
                field: "types",
                reason: "one attribute type per column is required",
            });
        }
        if self.weights.len() != self.cols {
            return Err(DlError::InvalidInput {
                field: "weights",
                reason: "one weight per attribute is required",
            });
        }
        if self.bounds.len() != self.cols {
            return Err(DlError::InvalidInput {
                field: "bounds",
                reason: "one (lower, upper) standard per attribute is required",
            });
        }
        if self.weights.iter().any(|w| !w.is_finite()) {
            return Err(DlError::InvalidInput {
                field: "weights",
                reason: "weights must be finite",
            });
        }
        let sum: f64 = self.weights.iter().sum();
        if (sum - 1.0).abs() > 1e-9 {
            return Err(DlError::InvalidInput {
                field: "weights",
                reason: "weights must sum to 1",
            });
        }
        if self.values.iter().any(|v| v.is_nan()) {
            return Err(DlError::InvalidInput {
                field: "values",
                reason: "NaN is not allowed (-Inf is a valid disqualification)",
            });
        }
        if self.values.iter().any(|v| *v == f64::INFINITY) {
            return Err(DlError::InvalidInput {
                field: "values",
                reason: "+Inf is not a valid assessment value",
            });
        }
        for j in 0..self.cols {
            let (a, b) = self.bounds[j];
            if !a.is_finite() || !b.is_finite() {
                return Err(DlError::InvalidInput {
                    field: "bounds",
                    reason: "standards must be finite",
                });
            }
            // Types 2 and 3 use only one side of the pair (the other is the
            // paper's filler row); types 1, 4 and 5 use both and need a <= b.
            match self.types[j] {
                AttributeType::Interval
                | AttributeType::WeaklyDetermined
                | AttributeType::StronglyDetermined => {
                    if a > b {
                        return Err(DlError::InvalidInput {
                            field: "bounds",
                            reason: "lower standard must not exceed upper standard",
                        });
                    }
                }
                AttributeType::UpperLimit
                | AttributeType::LowerLimit
                | AttributeType::HigherIsBetter
                | AttributeType::LowerIsBetter => {}
            }
        }
        Ok(())
    }
}

/// Normalized matrix for the qualified objects only.
#[derive(Debug, Clone)]
pub struct NormalizedMatrix {
    /// Row-major values for qualified objects only (`p * cols`).
    pub values: Vec<f64>,
    /// Qualification flag per ORIGINAL object (`n` entries).
    pub qualified: Vec<bool>,
    /// Original indices of qualified objects, ascending (`idqua`).
    pub qualified_indices: Vec<usize>,
    /// Weights carried from the decision matrix (needed by TOPSIS).
    pub weights: Vec<f64>,
}

/// Normalize a MATASS matrix, disqualifying `-Inf` rows and re-normalizing the
/// qualified subset with `idqua` (correct step IV).
pub fn matass_normalize(m: &DecisionMatrix) -> Result<NormalizedMatrix, DlError> {
    matass_normalize_with(m, true)
}

/// Normalize with optional step-IV renormalization.
///
/// With `renormalize_qualified = false` the first-pass extrema over all objects
/// are kept; with `true` (the correct MATASS default) extrema are recomputed
/// over the qualified subset with `idqua`.
pub fn matass_normalize_with(
    m: &DecisionMatrix,
    renormalize_qualified: bool,
) -> Result<NormalizedMatrix, DlError> {
    let qualified = qualify(m)?;
    let qualified_indices: Vec<usize> = (0..m.rows).filter(|&i| qualified[i]).collect();
    if qualified_indices.is_empty() {
        return Err(DlError::Degenerate(DegenerateReason::EmptyAfterFilter));
    }
    let (mins, maxs) = if renormalize_qualified {
        column_minmax(m, Some(&qualified_indices))?
    } else {
        column_minmax(m, None)?
    };
    let values = normalize_subset_with(m, &qualified_indices, &mins, &maxs)?;
    Ok(NormalizedMatrix {
        values,
        qualified,
        qualified_indices,
        weights: m.weights.clone(),
    })
}

/// Re-normalize the rows selected by `idqua` (explicit, correct step IV).
///
/// Exposed so the positional `1..p` variant of the published code can be
/// tested against it without duplicating the algebra.
pub fn renormalize_rows(m: &DecisionMatrix, idqua: &[usize]) -> Result<Vec<f64>, DlError> {
    let (mins, maxs) = column_minmax(m, Some(idqua))?;
    normalize_subset_with(m, idqua, &mins, &maxs)
}

/// Qualification flags: a row is disqualified if any cell is `-Inf`.
fn qualify(m: &DecisionMatrix) -> Result<Vec<bool>, DlError> {
    let p = m.cols;
    let (mins, maxs) = column_minmax(m, None)?;
    let mut qualified = vec![true; m.rows];
    for i in 0..m.rows {
        for j in 0..p {
            let x = m.values[i * p + j];
            let disqualified = match m.types[j] {
                AttributeType::Interval => {
                    let (a, b) = m.bounds[j];
                    x < a || x > b
                }
                AttributeType::UpperLimit => x > m.bounds[j].1,
                AttributeType::LowerLimit => x < m.bounds[j].0,
                AttributeType::WeaklyDetermined => false,
                AttributeType::StronglyDetermined => x != m.bounds[j].0,
                AttributeType::HigherIsBetter | AttributeType::LowerIsBetter => false,
            };
            if disqualified {
                qualified[i] = false;
            }
            let _ = (mins[j], maxs[j]);
        }
    }
    if qualified.iter().all(|&q| !q) {
        return Err(DlError::Degenerate(DegenerateReason::EmptyAfterFilter));
    }
    Ok(qualified)
}

/// Per-column min/max over `rows` (`None` = all rows).
fn column_minmax(
    m: &DecisionMatrix,
    rows: Option<&[usize]>,
) -> Result<(Vec<f64>, Vec<f64>), DlError> {
    let p = m.cols;
    let mut mins = vec![f64::INFINITY; p];
    let mut maxs = vec![f64::NEG_INFINITY; p];
    let mut seen = vec![false; p];
    match rows {
        Some(idx) => {
            if idx.is_empty() {
                return Err(DlError::Degenerate(DegenerateReason::EmptyAfterFilter));
            }
            for &i in idx {
                if i >= m.rows {
                    return Err(DlError::InvalidInput {
                        field: "idqua",
                        reason: "qualified index out of range",
                    });
                }
                for j in 0..p {
                    let v = m.values[i * p + j];
                    if !v.is_finite() {
                        return Err(DlError::InvalidInput {
                            field: "values",
                            reason: "a qualified row contains a non-finite value",
                        });
                    }
                    mins[j] = mins[j].min(v);
                    maxs[j] = maxs[j].max(v);
                    seen[j] = true;
                }
            }
        }
        None => {
            for i in 0..m.rows {
                for j in 0..p {
                    let v = m.values[i * p + j];
                    if v.is_finite() {
                        mins[j] = mins[j].min(v);
                        maxs[j] = maxs[j].max(v);
                        seen[j] = true;
                    }
                }
            }
        }
    }
    for j in 0..p {
        if !seen[j] {
            return Err(DlError::Degenerate(DegenerateReason::ZeroVariance));
        }
    }
    Ok((mins, maxs))
}

/// Normalize the selected rows using precomputed column extrema.
fn normalize_subset_with(
    m: &DecisionMatrix,
    rows: &[usize],
    mins: &[f64],
    maxs: &[f64],
) -> Result<Vec<f64>, DlError> {
    let p = m.cols;
    let mut out = Vec::with_capacity(rows.len() * p);
    for &i in rows {
        if i >= m.rows {
            return Err(DlError::InvalidInput {
                field: "idqua",
                reason: "row index out of range",
            });
        }
        for j in 0..p {
            let x = m.values[i * p + j];
            if !x.is_finite() {
                return Err(DlError::InvalidInput {
                    field: "values",
                    reason: "qualified row contains a non-finite value",
                });
            }
            let y = match m.types[j] {
                AttributeType::Interval => {
                    let (a, b) = m.bounds[j];
                    if b <= a {
                        return Err(DlError::InvalidInput {
                            field: "bounds",
                            reason: "interval must have positive width",
                        });
                    }
                    let c = (a + b) / 2.0;
                    1.0 - (x - c).abs() / (b - a)
                }
                AttributeType::UpperLimit => {
                    let span = maxs[j] - mins[j];
                    if span == 0.0 {
                        return Err(DlError::Degenerate(DegenerateReason::ZeroVariance));
                    }
                    (maxs[j] - x) / span
                }
                AttributeType::LowerLimit => {
                    let span = maxs[j] - mins[j];
                    if span == 0.0 {
                        return Err(DlError::Degenerate(DegenerateReason::ZeroVariance));
                    }
                    (x - mins[j]) / span
                }
                AttributeType::WeaklyDetermined => {
                    let c = m.bounds[j].0;
                    let denom = maxs[j] + mins[j] + c;
                    if denom == 0.0 {
                        return Err(DlError::Degenerate(DegenerateReason::ZeroVariance));
                    }
                    1.0 - (x - c).abs() / denom
                }
                AttributeType::StronglyDetermined => {
                    if x != m.bounds[j].0 {
                        return Err(DlError::InvalidInput {
                            field: "values",
                            reason: "qualified row violates the strong constraint",
                        });
                    }
                    1.0
                }
                AttributeType::HigherIsBetter => {
                    let span = maxs[j] - mins[j];
                    if span == 0.0 {
                        return Err(DlError::Degenerate(DegenerateReason::ZeroVariance));
                    }
                    (x - mins[j]) / span
                }
                AttributeType::LowerIsBetter => {
                    let span = maxs[j] - mins[j];
                    if span == 0.0 {
                        return Err(DlError::Degenerate(DegenerateReason::ZeroVariance));
                    }
                    (maxs[j] - x) / span
                }
            };
            if !y.is_finite() {
                return Err(DlError::Degenerate(DegenerateReason::ZeroVariance));
            }
            out.push(y);
        }
    }
    Ok(out)
}
