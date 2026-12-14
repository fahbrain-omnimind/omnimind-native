// SPDX-License-Identifier: Apache-2.0
//! Weighted TOPSIS and the five-method MCDA assessment (article 13).
//!
//! TOPSIS is implemented in the mathematically consistent form: the weighted
//! matrix is `z_ij = w_j * y_ij` and the ideal/anti-ideal are the column
//! maxima/minima **of `z`**. The published Matlab code computes the ideals from
//! the unweighted `y` while distances use weighted `z`; that dimensional
//! mismatch is a source bug. This port does not copy it. The 9x10 oracle test
//! reproduces the published table and records the resulting `ContradictsSource`
//! explicitly instead of "fixing" the published numbers.

use omnimind_dl_core::{Check, CheckVerdict, DlError, Epistemic, Provenance, Report, SourceId};

use crate::copeland::RankingResult;
use crate::normalize::{matass_normalize, matass_normalize_with, DecisionMatrix, NormalizedMatrix};

/// The five MATASS assessment methods (section V).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McdaMethod {
    /// Simple additive weighting: `d_k = sum_j w_j y_kj`.
    Sawa,
    /// Revised equivalent of the weighted sum of benefits (REVAWEA).
    Revawea,
    /// Technique for Order of Preference by Similarity to Ideal Solution.
    Topsis,
    /// Modified preference ranking organization (MIXPREFER).
    Mixprefer,
    /// Relative ranking via pairwise similarity thresholds (RELRANK).
    Relrank,
}

/// Options for a full MATASS assessment.
#[derive(Debug, Clone)]
pub struct MatassOptions {
    /// Re-normalize the qualified subset with `idqua` (correct default).
    pub renormalize_qualified: bool,
    /// Whether the weights are documented/justified (false -> `Check::Warn`,
    /// never a hard error, but no robustness claim).
    pub weights_justified: bool,
    /// Methods included in the Copeland aggregation.
    pub methods: Vec<McdaMethod>,
    /// Pre-computed weight sensitivity; `None` means no stability claim.
    pub sensitivity: Option<SensitivityReport>,
}

impl Default for MatassOptions {
    fn default() -> Self {
        Self {
            renormalize_qualified: true,
            weights_justified: false,
            methods: vec![
                McdaMethod::Sawa,
                McdaMethod::Revawea,
                McdaMethod::Topsis,
                McdaMethod::Mixprefer,
                McdaMethod::Relrank,
            ],
            sensitivity: None,
        }
    }
}

/// TOPSIS result over qualified objects (0-based qualified order).
#[derive(Debug, Clone)]
pub struct TopsisResult {
    pub closeness: Vec<f64>,
    pub ranking: Vec<usize>,
    pub ties: Vec<(usize, usize)>,
}

/// Weighted TOPSIS with ideals computed in the weighted space.
pub fn matass_topsis(n: &NormalizedMatrix) -> Result<TopsisResult, DlError> {
    let p = n.qualified_indices.len();
    let m = n.weights.len();
    if p == 0 || m == 0 {
        return Err(DlError::InvalidInput {
            field: "normalized",
            reason: "empty matrix",
        });
    }
    if n.values.len() != p * m {
        return Err(DlError::InvalidInput {
            field: "values",
            reason: "normalized values length must equal qualified_rows * cols",
        });
    }
    let mut z = vec![0.0f64; p * m];
    for i in 0..p {
        for j in 0..m {
            z[i * m + j] = n.weights[j] * n.values[i * m + j];
        }
    }
    let mut ideal = vec![f64::NEG_INFINITY; m];
    let mut anti = vec![f64::INFINITY; m];
    for j in 0..m {
        for i in 0..p {
            ideal[j] = ideal[j].max(z[i * m + j]);
            anti[j] = anti[j].min(z[i * m + j]);
        }
    }
    let mut closeness = Vec::with_capacity(p);
    for i in 0..p {
        let mut sp = 0.0f64;
        let mut sm = 0.0f64;
        for j in 0..m {
            let dp = z[i * m + j] - ideal[j];
            let dm = z[i * m + j] - anti[j];
            sp += dp * dp;
            sm += dm * dm;
        }
        let sp = sp.sqrt();
        let sm = sm.sqrt();
        if sp + sm == 0.0 {
            return Err(DlError::Degenerate(
                omnimind_dl_core::DegenerateReason::ZeroVariance,
            ));
        }
        closeness.push(sm / (sp + sm));
    }
    let ranking = ranking_from_scores(&closeness);
    let ties = ties_from_scores(&closeness, 1e-12);
    Ok(TopsisResult {
        closeness,
        ranking,
        ties,
    })
}

/// Ranking of objects by descending scores; stable, ties by ascending index.
pub fn ranking_from_scores(scores: &[f64]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..scores.len()).collect();
    order.sort_by(|&a, &b| {
        scores[b]
            .partial_cmp(&scores[a])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.cmp(&b))
    });
    order
}

/// Pairs with (numerically) equal scores, in ascending order.
pub fn ties_from_scores(scores: &[f64], tol: f64) -> Vec<(usize, usize)> {
    let mut ties = Vec::new();
    for i in 0..scores.len() {
        for j in (i + 1)..scores.len() {
            if (scores[i] - scores[j]).abs() <= tol {
                ties.push((i, j));
            }
        }
    }
    ties
}

/// One method's benefit scores over qualified objects (0-based qualified order).
#[derive(Debug, Clone)]
pub struct MethodScore {
    pub method: McdaMethod,
    pub scores: Vec<f64>,
    pub ranking: Vec<usize>,
}

/// Sensitivity of the ranking to weight perturbations.
#[derive(Debug, Clone, PartialEq)]
pub struct SensitivityReport {
    pub perturbations: usize,
    pub rank_changes: usize,
    pub stable: bool,
}

/// Full MCDA result: normalized matrix, all method scores, Copeland, TOPSIS.
#[derive(Debug, Clone)]
pub struct McdaResult {
    pub normalized: NormalizedMatrix,
    pub methods: Vec<MethodScore>,
    pub copeland: RankingResult,
    pub topsis: TopsisResult,
    pub sensitivity: Option<SensitivityReport>,
    pub weights_justified: bool,
}

/// Is a robust ranking claim supported by the report?
///
/// Requires both justified weights and a stable sensitivity analysis. Without
/// sensitivity the answer is always `false` (never a silent "stable").
pub fn robust_ranking_claim(report: &Report<McdaResult>) -> bool {
    report
        .value
        .as_ref()
        .map(|r| r.weights_justified && r.sensitivity.as_ref().map(|s| s.stable).unwrap_or(false))
        .unwrap_or(false)
}

/// Stability claim, or `None` when no sensitivity analysis was supplied.
pub fn rank_stability_claim(report: &Report<McdaResult>) -> Option<bool> {
    report
        .value
        .as_ref()
        .and_then(|r| r.sensitivity.as_ref())
        .map(|s| s.stable)
}

/// Run all selected methods, aggregate with Copeland, and build an epistemic
/// report. Unjustified weights produce a `Check::Warn`, never a hard error.
/// Without sensitivity analysis the report is `Insufficient` and makes no
/// stability claim.
pub fn matass_assess(
    m: &DecisionMatrix,
    options: &MatassOptions,
) -> Result<Report<McdaResult>, DlError> {
    matass_assess_with_provenance(m, options, matass_provenance())
}

/// Full assessment with explicit provenance; synthetic provenance is rejected.
pub fn matass_assess_with_provenance(
    m: &DecisionMatrix,
    options: &MatassOptions,
    provenance: Provenance,
) -> Result<Report<McdaResult>, DlError> {
    if provenance.synthetic {
        return Err(DlError::SyntheticNotAllowed);
    }
    let normalized = if options.renormalize_qualified {
        matass_normalize(m)?
    } else {
        matass_normalize_with(m, false)?
    };
    if normalized.qualified_indices.len() < 2 {
        return Err(DlError::InsufficientData {
            observed: normalized.qualified_indices.len(),
            required: 2,
            reason: "Copeland needs at least two qualified objects",
        });
    }
    let mut methods = Vec::new();
    for method in [
        McdaMethod::Sawa,
        McdaMethod::Revawea,
        McdaMethod::Topsis,
        McdaMethod::Mixprefer,
        McdaMethod::Relrank,
    ] {
        let scores = method_scores(&normalized, method)?;
        let ranking = ranking_from_scores(&scores);
        methods.push(MethodScore {
            method,
            scores,
            ranking,
        });
    }
    let selected: Vec<&MethodScore> = options
        .methods
        .iter()
        .map(|w| {
            methods
                .iter()
                .find(|s| s.method == *w)
                .ok_or(DlError::InvalidInput {
                    field: "methods",
                    reason: "unknown MCDA method",
                })
        })
        .collect::<Result<Vec<_>, DlError>>()?;
    let rankings: Vec<Vec<usize>> = selected.iter().map(|s| s.ranking.clone()).collect();
    let copeland = crate::copeland::copeland(&rankings)?;
    let topsis_method = methods
        .iter()
        .find(|s| s.method == McdaMethod::Topsis)
        .ok_or(DlError::InvalidInput {
            field: "methods",
            reason: "TOPSIS not computed",
        })?;
    let topsis_result = TopsisResult {
        closeness: topsis_method.scores.clone(),
        ranking: topsis_method.ranking.clone(),
        ties: ties_from_scores(&topsis_method.scores, 1e-12),
    };

    let mut checks = Vec::new();
    checks.push(Check {
        name: "normalization",
        verdict: CheckVerdict::Pass,
        detail: format!(
            "{} qualified of {} objects; -Inf rows disqualified; renormalized with idqua",
            normalized.qualified_indices.len(),
            normalized.qualified.len()
        ),
    });
    checks.push(Check {
        name: "weights_justified",
        verdict: if options.weights_justified {
            CheckVerdict::Pass
        } else {
            CheckVerdict::Warn
        },
        detail: if options.weights_justified {
            "weights documented as justified".to_string()
        } else {
            "weights not justified; robustness claims are not supported".to_string()
        },
    });
    checks.push(Check {
        name: "renormalization",
        verdict: if options.renormalize_qualified {
            CheckVerdict::Pass
        } else {
            CheckVerdict::Warn
        },
        detail: if options.renormalize_qualified {
            "qualified subset re-normalized with idqua".to_string()
        } else {
            "renormalization disabled; ranking is not comparable across disqualified sets"
                .to_string()
        },
    });

    let sensitivity = options.sensitivity.clone();
    let stability = match &sensitivity {
        None => {
            checks.push(Check {
                name: "rank_stability",
                verdict: CheckVerdict::Skipped,
                detail: "no sensitivity analysis supplied; stability not claimable".to_string(),
            });
            None
        }
        Some(s) if s.stable => {
            checks.push(Check {
                name: "rank_stability",
                verdict: CheckVerdict::Pass,
                detail: format!(
                    "{} perturbations, {} rank changes, stable",
                    s.perturbations, s.rank_changes
                ),
            });
            Some(s.clone())
        }
        Some(s) => {
            checks.push(Check {
                name: "rank_stability",
                verdict: CheckVerdict::Warn,
                detail: format!(
                    "{} perturbations, {} rank changes, unstable",
                    s.perturbations, s.rank_changes
                ),
            });
            Some(s.clone())
        }
    };

    let epistemic = match (&sensitivity, options.weights_justified) {
        (Some(s), true) if s.stable => Epistemic::Measured {
            n: normalized.qualified_indices.len(),
        },
        _ => Epistemic::Insufficient {
            observed: 0,
            required: 1,
            reason: if sensitivity.is_none() {
                "no sensitivity analysis; rank stability not claimable"
            } else if !options.weights_justified {
                "weights not justified; robust ranking not claimable"
            } else {
                "rank instability under weight perturbation"
            },
        },
    };

    let result = McdaResult {
        normalized,
        methods,
        copeland,
        topsis: topsis_result,
        sensitivity: stability,
        weights_justified: options.weights_justified,
    };
    Ok(Report {
        value: Some(result),
        epistemic,
        provenance,
        checks,
    })
}

/// SHA-256 of the MATASS paper extract used as the oracle.
pub const MATASS_SOURCE_SHA256: [u8; 32] = [
    0x8c, 0x03, 0xfd, 0x97, 0xf6, 0x53, 0x2f, 0xa9, 0x16, 0xf0, 0x00, 0x79, 0xf2, 0x6d, 0xca, 0x99,
    0xe7, 0x53, 0x9e, 0xce, 0x07, 0xaf, 0xbc, 0xf2, 0x89, 0xe8, 0x33, 0xff, 0xd7, 0x7c, 0xa4, 0x62,
];

/// Provenance for the MATASS 2017 source (hashed extract, not synthetic).
pub fn matass_provenance() -> Provenance {
    Provenance {
        source: SourceId::Paper(
            "MATASS: the software for multi-attribute assessment problems (Zhang, Qi & Li, 2017)",
        ),
        sha256: Some(MATASS_SOURCE_SHA256),
        rows: None,
        code_commit: None,
        synthetic: false,
    }
}

fn method_scores(n: &NormalizedMatrix, method: McdaMethod) -> Result<Vec<f64>, DlError> {
    let p = n.qualified_indices.len();
    let m = n.weights.len();
    let y = |i: usize, j: usize| n.values[i * m + j];
    let w = |j: usize| n.weights[j];
    match method {
        McdaMethod::Sawa => Ok((0..p)
            .map(|i| (0..m).map(|j| w(j) * y(i, j)).sum())
            .collect()),
        McdaMethod::Revawea => {
            let mut z = vec![0.0f64; p * p];
            for i in 0..p {
                for j in 0..p {
                    let mut s = 0.0;
                    for k in 0..m {
                        let diff = y(i, k) - y(j, k);
                        if diff > 0.0 {
                            s += w(k) * diff;
                        }
                    }
                    z[i * p + j] = s;
                }
            }
            if p <= 1 {
                return Err(DlError::InsufficientData {
                    observed: p,
                    required: 2,
                    reason: "REVAWEA needs at least two objects",
                });
            }
            Ok((0..p)
                .map(|k| {
                    let sum: f64 = (0..p).filter(|&j| j != k).map(|j| z[k * p + j]).sum();
                    sum / (p - 1) as f64
                })
                .collect())
        }
        McdaMethod::Topsis => matass_topsis(n).map(|r| r.closeness),
        McdaMethod::Mixprefer => {
            let mut s = vec![0.0f64; p * p];
            for j in 0..p {
                for k in 0..p {
                    let mut acc = 0.0;
                    for i in 0..m {
                        let diff = y(j, i) - y(k, i);
                        if diff > 0.0 {
                            acc += w(i);
                        } else if diff < 0.0 {
                            acc -= w(i);
                        }
                    }
                    s[j * p + k] = acc;
                }
            }
            Ok((0..p).map(|j| (0..p).map(|k| s[j * p + k]).sum()).collect())
        }
        McdaMethod::Relrank => {
            let alpha = 1.0;
            let mut cmp = vec![vec![vec![0i32; p]; p]; m];
            for i in 0..m {
                for j in 0..p {
                    for k in 0..p {
                        cmp[i][j][k] = if y(j, i) > y(k, i) {
                            1
                        } else if y(j, i) < y(k, i) {
                            -1
                        } else {
                            0
                        };
                    }
                }
            }
            let mut a = vec![0.0f64; p * p];
            for i in 0..p {
                for j in 0..p {
                    let mut t = 0.0;
                    let mut s = 0.0;
                    let mut r = 0.0;
                    for k in 0..m {
                        match cmp[k][i][j] {
                            1 => t += w(k),
                            -1 => s += w(k),
                            _ => r += w(k),
                        }
                    }
                    a[i * p + j] = if s + alpha * r == 0.0 {
                        1.0
                    } else {
                        (t + alpha * r) / (s + alpha * r)
                    };
                }
            }
            let mut a1 = f64::INFINITY;
            let mut a2 = f64::NEG_INFINITY;
            for j in 0..p {
                for i in 0..p {
                    if i == j {
                        continue;
                    }
                    if a[j * p + i] >= 1.0 && a[j * p + i] < a1 {
                        a1 = a[j * p + i];
                    }
                    if a[j * p + i] <= 1.0 && a[j * p + i] > a2 {
                        a2 = a[j * p + i];
                    }
                }
            }
            let mut pcount = vec![0usize; p];
            let mut qcount = vec![0usize; p];
            for j in 0..p {
                for i in 0..p {
                    if i == j {
                        continue;
                    }
                    let mut s = 0.0;
                    let mut r = 0.0;
                    for k in 0..m {
                        match cmp[k][j][i] {
                            -1 => s += w(k),
                            _ => r += w(k),
                        }
                    }
                    let u = s + alpha * r == 0.0;
                    if a[j * p + i] > a1 || u {
                        pcount[j] += 1;
                    }
                    if a[j * p + i] < a2 {
                        qcount[j] += 1;
                    }
                }
            }
            Ok((0..p)
                .map(|j| pcount[j] as f64 - qcount[j] as f64)
                .collect())
        }
    }
}

/// Recompute the TOPSIS ranking under alternative weights.
pub fn topsis_ranking_with_weights(
    m: &DecisionMatrix,
    weights: &[f64],
) -> Result<Vec<usize>, DlError> {
    if weights.len() != m.cols {
        return Err(DlError::InvalidInput {
            field: "weights",
            reason: "weight vector length must equal the number of attributes",
        });
    }
    let sum: f64 = weights.iter().sum();
    if (sum - 1.0).abs() > 1e-9 {
        return Err(DlError::InvalidInput {
            field: "weights",
            reason: "weights must sum to 1",
        });
    }
    let mut cloned = m.clone();
    cloned.weights = weights.to_vec();
    cloned.validate()?;
    let normalized = matass_normalize(&cloned)?;
    Ok(matass_topsis(&normalized)?.ranking)
}

/// Weight sensitivity of the TOPSIS ranking.
///
/// `perturbations` are alternative weight vectors (each summing to 1). The
/// report is `stable` only when at least one perturbation leaves every object's
/// rank position unchanged. Without perturbations the answer is `false` (no
/// evidence, never a silent "stable").
pub fn sensitivity_analysis(
    m: &DecisionMatrix,
    base_weights: &[f64],
    perturbations: &[Vec<f64>],
) -> Result<SensitivityReport, DlError> {
    let base = topsis_ranking_with_weights(m, base_weights)?;
    let mut rank_changes = 0usize;
    for weights in perturbations {
        let ranked = topsis_ranking_with_weights(m, weights)?;
        rank_changes += base
            .iter()
            .zip(ranked.iter())
            .filter(|(a, b)| a != b)
            .count();
    }
    Ok(SensitivityReport {
        perturbations: perturbations.len(),
        rank_changes,
        stable: !perturbations.is_empty() && rank_changes == 0,
    })
}
