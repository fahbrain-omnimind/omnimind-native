// SPDX-License-Identifier: Apache-2.0
//! P7 falsification/oracle tests (F7.1-F7.7 plus the deferred stubs).
//!
//! The 9x10 matrix, attribute standards and published table come from the
//! hashed MATASS paper extract (`MATASS_SOURCE_SHA256`). Where the published
//! Matlab code embeds a bug, this suite records the divergence explicitly
//! (`ContradictsSource`) and never "corrects" the published numbers.

use omnimind_dl_core::{
    Check, CheckVerdict, DlError, Epistemic, NotIdentifiableReason, Provenance, Report,
};
use omnimind_dl_mcda::deferred::fractal::{
    box_counting_dimension, BoxCountingMeta, EmptyBoxConvention,
};
use omnimind_dl_mcda::deferred::pso::{pso_not_limited_by_n_policy, MomentValidation};
use omnimind_dl_mcda::deferred::recurrence::pituk_convergence_rate;
use omnimind_dl_mcda::{
    copeland, matass_assess, matass_assess_with_provenance, matass_normalize, matass_provenance,
    matass_topsis, ranking_from_scores, renormalize_rows, AttributeType, DecisionMatrix,
    IdentifiabilityReason, MatassOptions, McdaMethod, McdaResult, SensitivityReport, TopsisResult,
    MATASS_SOURCE_SHA256,
};

// ---------------------------------------------------------------------------
// 9x10 oracle (article 13, section 3, Table 1)
// ---------------------------------------------------------------------------

fn matrix_9x10() -> DecisionMatrix {
    let rows: Vec<Vec<f64>> = vec![
        vec![2.0, 2.0, 2.0, 3.0, 4.0, 9.0, 2.0, 12.0, 2.0], // object 1
        vec![2.0, 4.0, 2.0, 13.0, 7.0, 3.0, 2.0, 4.0, 3.0], // object 2
        vec![6.0, 2.0, 3.0, 2.0, 2.0, 6.0, 6.0, 2.0, 6.0],  // object 3
        vec![11.0, 6.0, 6.0, 5.0, 5.0, 4.0, 3.0, 6.0, 1.0], // object 4
        vec![5.0, 2.0, 2.0, 7.0, 2.0, 4.0, 2.0, 2.0, 2.0],  // object 5
        vec![2.0, 6.0, 2.0, 7.0, 2.0, 2.0, 4.0, 3.0, 2.0],  // object 6
        vec![8.0, 3.0, 2.0, 2.0, 3.0, 4.0, 2.0, 8.0, 3.0],  // object 7
        vec![5.0, 4.0, 10.0, 5.0, 2.0, 2.0, 3.0, 10.0, 7.0], // object 8
        vec![2.0, 7.0, 2.0, 3.0, 5.0, 3.0, 4.0, 10.0, 3.0], // object 9
        vec![2.0, 9.0, 5.0, 11.0, 3.0, 3.0, 2.0, 2.0, 4.0], // object 10
    ];
    let types: Vec<AttributeType> = vec![
        AttributeType::HigherIsBetter,   // 6
        AttributeType::LowerIsBetter,    // 7
        AttributeType::HigherIsBetter,   // 6
        AttributeType::Interval,         // 1
        AttributeType::LowerLimit,       // 3
        AttributeType::UpperLimit,       // 2
        AttributeType::WeaklyDetermined, // 4
        AttributeType::HigherIsBetter,   // 6
        AttributeType::LowerIsBetter,    // 7
    ];
    let weights = vec![0.15, 0.10, 0.15, 0.10, 0.10, 0.15, 0.10, 0.05, 0.10];
    // Attribute-information matrix rows 3-4: (lower/interval lower, upper/interval upper).
    // Types 2/3 use only their relevant side; the other entry is the source's filler.
    let bounds = vec![
        (1.0, 1.0),  // attr 1 (type 6, unused)
        (0.0, 0.0),  // attr 2 (type 7, unused)
        (1.0, 1.0),  // attr 3 (type 6, unused)
        (2.0, 10.0), // attr 4 (type 1 interval)
        (1.0, 0.0),  // attr 5 (type 3 lower limit = 1; 0 filler)
        (0.0, 8.0),  // attr 6 (type 2 upper limit = 8; 0 filler)
        (5.0, 5.0),  // attr 7 (type 4 weakly determined c = 5)
        (1.0, 1.0),  // attr 8 (type 6, unused)
        (0.0, 0.0),  // attr 9 (type 7, unused)
    ];
    DecisionMatrix::from_rows(&rows, &types, &weights, &bounds).expect("9x10 matrix must be valid")
}

/// Published SAWA / REVAWEA / MIXPREFER / TOPSIS / Copeland values, in the
/// qualified-object order (objects 3,4,5,6,7,8,9).
const PUB_SAWA: [f64; 7] = [0.3444, 0.7171, 0.4728, 0.4394, 0.5194, 0.6321, 0.4840];
const PUB_REVAWEA: [f64; 7] = [0.104, 0.337, 0.130, 0.129, 0.166, 0.293, 0.177];
const PUB_MIXPREFER: [f64; 7] = [-0.85, 2.20, -0.85, -0.15, -0.75, 1.05, -0.65];
const PUB_TOPSIS: [f64; 7] = [0.225, 0.236, 0.228, 0.225, 0.234, 0.234, 0.229];
const PUB_COPELAND: [f64; 7] = [-6.0, 6.0, -2.0, -4.0, 0.0, 4.0, 2.0];

fn method_scores(result: &McdaResult, method: McdaMethod) -> Vec<f64> {
    result
        .methods
        .iter()
        .find(|s| s.method == method)
        .map(|s| s.scores.clone())
        .expect("method present")
}

fn close(actual: &[f64], expected: &[f64], tol: f64) -> bool {
    actual.len() == expected.len()
        && actual
            .iter()
            .zip(expected)
            .all(|(a, e)| (a - e).abs() <= tol)
}

/// The published Matlab TOPSIS bug: ideals from unweighted `y`, distances from
/// weighted `z`. Reproduces the printed 0.236/0.234/... values and documents
/// why the correct implementation must differ.
fn topsis_unweighted_ideals(n: &omnimind_dl_mcda::NormalizedMatrix) -> Vec<f64> {
    let p = n.qualified_indices.len();
    let m = n.weights.len();
    let y = |i: usize, j: usize| n.values[i * m + j];
    let w = |j: usize| n.weights[j];
    let mut z = vec![0.0f64; p * m];
    for i in 0..p {
        for j in 0..m {
            z[i * m + j] = w(j) * y(i, j);
        }
    }
    let mut ideal = vec![f64::NEG_INFINITY; m];
    let mut anti = vec![f64::INFINITY; m];
    for j in 0..m {
        for i in 0..p {
            ideal[j] = ideal[j].max(y(i, j)); // BUG: unweighted y
            anti[j] = anti[j].min(y(i, j));
        }
    }
    let mut d = vec![0.0f64; p];
    for i in 0..p {
        let mut sp = 0.0;
        let mut sm = 0.0;
        for j in 0..m {
            let dp = z[i * m + j] - ideal[j];
            let dm = z[i * m + j] - anti[j];
            sp += dp * dp;
            sm += dm * dm;
        }
        d[i] = sm.sqrt() / (sp.sqrt() + sm.sqrt());
    }
    d
}

fn assess_9x10(weights_justified: bool) -> Report<McdaResult> {
    let options = MatassOptions {
        renormalize_qualified: true,
        weights_justified,
        methods: vec![
            McdaMethod::Sawa,
            McdaMethod::Revawea,
            McdaMethod::Topsis,
            McdaMethod::Mixprefer,
            McdaMethod::Relrank,
        ],
        sensitivity: None,
    };
    matass_assess(&matrix_9x10(), &options).expect("9x10 assessment")
}

/// Copeland scores keyed by original object index (0-based).
fn copeland_by_object(result: &McdaResult) -> Vec<f64> {
    let mut out = vec![0.0; result.normalized.qualified.len()];
    for (pos, &obj) in result.normalized.qualified_indices.iter().enumerate() {
        out[obj] = result.copeland.scores[pos];
    }
    out
}

/// Copeland ranking keyed by original object index.
fn copeland_ranking_objects(result: &McdaResult) -> Vec<usize> {
    result
        .copeland
        .ranking
        .iter()
        .map(|&pos| result.normalized.qualified_indices[pos])
        .collect()
}

// F7.1: the 9x10 oracle. Correct SAWA/REVAWEA/MIXPREFER/Copeland reproduce the
// published table exactly. Correct TOPSIS does not: the published table used
// unweighted ideals on the weighted matrix. The divergence is recorded as
// ContradictsSource and the published numbers are reproduced by the buggy
// variant, not adopted by the port.
#[test]
fn matass_9x10_oracle_topsis_and_copeland() {
    let matrix = matrix_9x10();
    let normalized = matass_normalize(&matrix).expect("normalization");
    assert_eq!(normalized.qualified_indices, vec![2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(
        normalized.qualified,
        vec![false, false, true, true, true, true, true, true, true, false]
    );

    let report = assess_9x10(true);
    let result = report.value.as_ref().expect("value");

    // Direct TOPSIS entry point agrees with the assessment's TOPSIS result.
    let direct = matass_topsis(&normalized).expect("direct TOPSIS");
    assert_eq!(direct.closeness, result.topsis.closeness);
    assert_eq!(direct.ranking, result.topsis.ranking);

    // SAWA / REVAWEA / MIXPREFER reproduce Table 1 at printed precision.
    assert!(
        close(&method_scores(result, McdaMethod::Sawa), &PUB_SAWA, 1e-3),
        "SAWA mismatch: {:?} vs {:?}",
        method_scores(result, McdaMethod::Sawa),
        PUB_SAWA
    );
    assert!(
        close(
            &method_scores(result, McdaMethod::Revawea),
            &PUB_REVAWEA,
            1e-3
        ),
        "REVAWEA mismatch: {:?} vs {:?}",
        method_scores(result, McdaMethod::Revawea),
        PUB_REVAWEA
    );
    assert!(
        close(
            &method_scores(result, McdaMethod::Mixprefer),
            &PUB_MIXPREFER,
            1e-9
        ),
        "MIXPREFER mismatch: {:?} vs {:?}",
        method_scores(result, McdaMethod::Mixprefer),
        PUB_MIXPREFER
    );

    // Copeland signals +6/+4/+2/0/-2/-4/-6 for objects 4/8/9/7/5/6/3.
    let by_object = copeland_by_object(result);
    assert_eq!(by_object[3], 6.0, "object 4 Copeland");
    assert_eq!(by_object[7], 4.0, "object 8 Copeland");
    assert_eq!(by_object[8], 2.0, "object 9 Copeland");
    assert_eq!(by_object[6], 0.0, "object 7 Copeland");
    assert_eq!(by_object[4], -2.0, "object 5 Copeland");
    assert_eq!(by_object[5], -4.0, "object 6 Copeland");
    assert_eq!(by_object[2], -6.0, "object 3 Copeland");
    assert_eq!(result.copeland.scores, PUB_COPELAND.to_vec());
    assert_eq!(
        copeland_ranking_objects(result),
        vec![3, 7, 8, 6, 4, 5, 2],
        "Copeland ranking 4,8,9,7,5,6,3 (0-based objects)"
    );
    assert!(
        result.copeland.ties.is_empty(),
        "published Copeland has no ties"
    );

    // TOPSIS: the correct weighted-ideal result. It reverses parts of the
    // published order because the published code used unweighted ideals.
    let correct: &TopsisResult = &result.topsis;
    let published_variant = topsis_unweighted_ideals(&normalized);
    assert!(
        !close(&correct.closeness, &PUB_TOPSIS, 1e-9),
        "correct TOPSIS unexpectedly equals the buggy published values"
    );
    assert!(
        close(&published_variant, &PUB_TOPSIS, 1e-3),
        "published TOPSIS values should be reproduced by the unweighted-ideal variant: {:?} vs {:?}",
        published_variant,
        PUB_TOPSIS
    );

    // Independent self-consistency of the correct TOPSIS: recompute s+ / s-.
    let p = normalized.qualified_indices.len();
    let m = normalized.weights.len();
    for i in 0..p {
        let mut sp = 0.0;
        let mut sm = 0.0;
        for j in 0..m {
            let z = normalized.weights[j] * normalized.values[i * m + j];
            let col: Vec<f64> = (0..p)
                .map(|r| normalized.weights[j] * normalized.values[r * m + j])
                .collect();
            let ideal = col.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            let anti = col.iter().cloned().fold(f64::INFINITY, f64::min);
            sp += (z - ideal) * (z - ideal);
            sm += (z - anti) * (z - anti);
        }
        let expected = sm.sqrt() / (sp.sqrt() + sm.sqrt());
        assert!((correct.closeness[i] - expected).abs() < 1e-12);
    }
    assert_eq!(
        ranking_from_scores(&correct.closeness),
        correct.ranking,
        "ranking helper must agree with TOPSIS"
    );
    // Correct weighted-ideal order (qualified positions): 4,8,7,5,9,6,3.
    assert_eq!(
        correct.ranking,
        vec![1, 5, 4, 2, 6, 3, 0],
        "correct TOPSIS ranking differs from the published 4,7,8,9,5,3,6"
    );

    // Record the divergence explicitly instead of adjusting the port to the bug.
    // Published TOPSIS order: objects 4,7,8,9,5,3,6 (0-based 3,6,7,8,4,2,5).
    let published_objects = [3usize, 6, 7, 8, 4, 2, 5];
    let published_positions: Vec<usize> = published_objects
        .iter()
        .map(|&o| {
            normalized
                .qualified_indices
                .iter()
                .position(|&x| x == o)
                .expect("published object is qualified")
        })
        .collect();
    let reversal = format!(
        "TOPSIS reversal: correct weighted-ideal ranking (qualified positions) {:?} vs published objects {:?} (positions {:?}); \
         correct closeness {:?}; published closeness {:?}. The published numbers are reproduced by the unweighted-ideal code bug, \
         so the port reports this instead of adjusting the result.",
        correct.ranking, published_objects, published_positions, correct.closeness, PUB_TOPSIS
    );
    let divergence_report = Report {
        value: Some(result.clone()),
        epistemic: Epistemic::ContradictsSource {
            field: "topsis",
            source: "MATASS 2017 Table 1",
        },
        provenance: omnimind_dl_mcda::matass_provenance(),
        checks: vec![Check {
            name: "topsis_oracle",
            verdict: CheckVerdict::Warn,
            detail: reversal.clone(),
        }],
    };
    assert!(
        matches!(
            divergence_report.epistemic,
            Epistemic::ContradictsSource {
                field: "topsis",
                ..
            }
        ),
        "divergence must be recorded as ContradictsSource"
    );
    assert_eq!(
        divergence_report.provenance.sha256,
        Some(MATASS_SOURCE_SHA256)
    );
    println!("\n=== F7.1 REVERSAL (recorded, not corrected) ===\n{reversal}\n");
}

// F7.2: -Inf disqualifies the row and renormalization uses only qualified rows.
#[test]
fn matass_neg_inf_disqualifies_and_renormalizes_qualified() {
    let rows = vec![
        vec![1.0, 5.0, 3.0],   // qualified
        vec![2.0, 6.0, 5.0],   // qualified
        vec![100.0, 7.0, 9.0], // disqualified: upper limit 8, value 9 (-Inf)
        vec![4.0, 8.0, 4.0],   // qualified
    ];
    let types = vec![
        AttributeType::HigherIsBetter,
        AttributeType::Interval,
        AttributeType::UpperLimit,
    ];
    let bounds = vec![(0.0, 0.0), (0.0, 10.0), (0.0, 8.0)];
    let matrix = DecisionMatrix::from_rows(&rows, &types, &[0.5, 0.25, 0.25], &bounds)
        .expect("valid matrix");

    let normalized = matass_normalize(&matrix).expect("normalization");
    assert_eq!(normalized.qualified, vec![true, true, false, true]);
    assert_eq!(normalized.qualified_indices, vec![0, 1, 3]);
    assert_eq!(normalized.values.len(), 3 * 3, "only qualified rows stored");

    // attr0 over qualified values [1,2,4] -> [0, 1/3, 1].
    let attr0: Vec<f64> = (0..3).map(|i| normalized.values[i * 3]).collect();
    assert!((attr0[0] - 0.0).abs() < 1e-12);
    assert!((attr0[1] - 1.0 / 3.0).abs() < 1e-12);
    assert!((attr0[2] - 1.0).abs() < 1e-12);

    // If the disqualified row (100) were included, attr0 would rescale and
    // object 4 would not reach 1.0.
    let all_rows = renormalize_rows(&matrix, &[0, 1, 2, 3]).expect("all rows");
    let all_attr0: Vec<f64> = (0..4).map(|i| all_rows[i * 3]).collect();
    assert!((all_attr0[0] - 0.0).abs() < 1e-12);
    assert!((all_attr0[3] - 3.0 / 99.0).abs() < 1e-12);
    assert!(
        (all_attr0[3] - 1.0).abs() > 0.9,
        "including the disqualified row must change the renormalization"
    );
}

// F7.2/F7.2b: renormalization uses idqua (non-contiguous qualified rows), not
// positional 1..p as in the published `xx=x(idqua(1:n-s),:)`.
#[test]
fn matass_renormalization_uses_idqua_not_positions() {
    let rows = vec![
        vec![1.0, 0.0],
        vec![100.0, 9.0], // disqualified: upper limit 8, value 9 (-Inf)
        vec![2.0, 1.0],
        vec![3.0, 2.0],
        vec![4.0, 3.0],
    ];
    let types = vec![AttributeType::HigherIsBetter, AttributeType::UpperLimit];
    let bounds = vec![(0.0, 0.0), (0.0, 8.0)];
    let matrix =
        DecisionMatrix::from_rows(&rows, &types, &[0.5, 0.5], &bounds).expect("valid matrix");

    let normalized = matass_normalize(&matrix).expect("normalization");
    assert_eq!(normalized.qualified_indices, vec![0, 2, 3, 4]);

    let idqua: Vec<f64> = (0..4).map(|i| normalized.values[i * 2]).collect();
    assert!((idqua[0] - 0.0).abs() < 1e-12);
    assert!((idqua[1] - 1.0 / 3.0).abs() < 1e-12);
    assert!((idqua[2] - 2.0 / 3.0).abs() < 1e-12);
    assert!((idqua[3] - 1.0).abs() < 1e-12);

    // The published positional variant would take rows 0..p = 0,1,2,3,
    // including the disqualified object 2 (100) and excluding object 5.
    let positional = renormalize_rows(&matrix, &[0, 1, 2, 3]).expect("positional rows");
    let positional_attr0: Vec<f64> = (0..4).map(|i| positional[i * 2]).collect();
    assert!((positional_attr0[0] - 0.0).abs() < 1e-12);
    assert!(
        (positional_attr0[1] - 1.0).abs() < 1e-12,
        "positional includes 100"
    );
    assert!((positional_attr0[2] - 1.0 / 99.0).abs() < 1e-12);
    assert!((positional_attr0[3] - 2.0 / 99.0).abs() < 1e-12);

    assert_ne!(
        idqua, positional_attr0,
        "idqua renormalization must differ from the positional 1..p variant"
    );

    // Explicit helper agrees with matass_normalize for the idqua set.
    let explicit = renormalize_rows(&matrix, &[0, 2, 3, 4]).expect("idqua rows");
    assert_eq!(normalized.values, explicit);
}

// F7.3: Copeland ties are explicit, scores equal, and ranking is stable.
#[test]
fn copeland_ties_explicit() {
    let tied = copeland(&[vec![0, 1, 2], vec![1, 0, 2]]).expect("tied Copeland");
    assert_eq!(tied.ties, vec![(0, 1)], "pair (0,1) is tied across methods");
    assert_eq!(tied.scores[0], tied.scores[1]);
    assert_eq!(tied.scores[0], 1.0);
    assert_eq!(tied.scores[2], -2.0);
    assert_eq!(
        &tied.ranking[..2],
        &[0, 1],
        "stable tie order by ascending index"
    );

    let untied = copeland(&[vec![0, 1, 2], vec![0, 2, 1], vec![1, 0, 2]]).expect("untied Copeland");
    assert!(untied.ties.is_empty());
    assert_eq!(untied.scores, vec![2.0, 0.0, -2.0]);
    assert_eq!(untied.ranking, vec![0, 1, 2]);
}

// F7.4 / policy: unjustified weights warn, never hard-error, and block a
// robust-ranking claim.
#[test]
fn weights_unjustified_warns() {
    let matrix = matrix_9x10();
    let stable = SensitivityReport {
        perturbations: 5,
        rank_changes: 0,
        stable: true,
    };

    let mut options = MatassOptions {
        renormalize_qualified: true,
        weights_justified: false,
        methods: vec![
            McdaMethod::Sawa,
            McdaMethod::Revawea,
            McdaMethod::Topsis,
            McdaMethod::Mixprefer,
            McdaMethod::Relrank,
        ],
        sensitivity: Some(stable.clone()),
    };
    let report = matass_assess(&matrix, &options).expect("unjustified weights must not error");
    assert!(
        report
            .checks
            .iter()
            .any(|c| c.name == "weights_justified" && c.verdict == CheckVerdict::Warn),
        "expected a weights_justified Warn"
    );
    assert!(
        !omnimind_dl_mcda::robust_ranking_claim(&report),
        "unjustified weights must block a robust ranking claim"
    );

    options.weights_justified = true;
    let justified = matass_assess(&matrix, &options).expect("justified weights");
    assert!(
        justified
            .checks
            .iter()
            .any(|c| c.name == "weights_justified" && c.verdict == CheckVerdict::Pass),
        "expected a weights_justified Pass"
    );
    assert!(omnimind_dl_mcda::robust_ranking_claim(&justified));
    assert!(matches!(justified.epistemic, Epistemic::Measured { .. }));

    // Synthetic provenance is never allowed to become an observed claim.
    let synthetic = Provenance {
        synthetic: true,
        ..matass_provenance()
    };
    let err = matass_assess_with_provenance(&matrix, &options, synthetic)
        .expect_err("synthetic provenance must be rejected");
    assert!(matches!(err, DlError::SyntheticNotAllowed), "got {err:?}");
}

// F7.4 / policy: without sensitivity analysis no stability claim is made.
#[test]
fn no_rank_stability_claim_without_sensitivity() {
    let matrix = matrix_9x10();
    let options = MatassOptions {
        renormalize_qualified: true,
        weights_justified: true,
        methods: vec![
            McdaMethod::Sawa,
            McdaMethod::Revawea,
            McdaMethod::Topsis,
            McdaMethod::Mixprefer,
            McdaMethod::Relrank,
        ],
        sensitivity: None,
    };
    let report = matass_assess(&matrix, &options).expect("assessment");
    assert!(
        report
            .checks
            .iter()
            .any(|c| c.name == "rank_stability" && c.verdict == CheckVerdict::Skipped),
        "expected a Skipped rank_stability check without sensitivity"
    );
    assert_eq!(omnimind_dl_mcda::rank_stability_claim(&report), None);
    assert!(!omnimind_dl_mcda::robust_ranking_claim(&report));
    assert!(
        !matches!(report.epistemic, Epistemic::Measured { .. }),
        "without sensitivity the report must not be Measured"
    );

    // With a stable sensitivity analysis the claim becomes explicit.
    let mut with_sensitivity = options.clone();
    with_sensitivity.sensitivity = Some(SensitivityReport {
        perturbations: 9,
        rank_changes: 0,
        stable: true,
    });
    let stable_report = matass_assess(&matrix, &with_sensitivity).expect("assessment");
    assert_eq!(
        omnimind_dl_mcda::rank_stability_claim(&stable_report),
        Some(true)
    );
    assert!(omnimind_dl_mcda::robust_ranking_claim(&stable_report));
    assert!(stable_report
        .checks
        .iter()
        .any(|c| c.name == "rank_stability" && c.verdict == CheckVerdict::Pass));
}

// F7.5: box-counting needs physical scale, box-size range and empty-box
// convention; otherwise it is NotIdentifiable(NoScaleMetadata). D is never
// equated with vulnerability.
#[test]
fn fractal_requires_scale_metadata() {
    let missing = box_counting_dimension(None);
    assert!(
        matches!(
            missing,
            Err(DlError::NotIdentifiable(
                IdentifiabilityReason::NoScaleMetadata
            ))
        ),
        "got {missing:?}"
    );

    let partial = BoxCountingMeta {
        physical_scale: None,
        scale_range: Some((1.0, 8.0)),
        empty_box_convention: Some(EmptyBoxConvention::Ignore),
        box_counts: Some(vec![(1.0, 8.0), (2.0, 4.0)]),
    };
    assert!(matches!(
        box_counting_dimension(Some(&partial)),
        Err(DlError::NotIdentifiable(
            NotIdentifiableReason::NoScaleMetadata
        ))
    ));

    // With complete metadata the metric is computable (D=1 for N=8/scale).
    let complete = BoxCountingMeta {
        physical_scale: Some(1.0),
        scale_range: Some((1.0, 8.0)),
        empty_box_convention: Some(EmptyBoxConvention::Ignore),
        box_counts: Some(vec![(1.0, 8.0), (2.0, 4.0), (4.0, 2.0), (8.0, 1.0)]),
    };
    let d = box_counting_dimension(Some(&complete)).expect("complete metadata");
    assert!((d - 1.0).abs() < 1e-12, "expected D=1, got {d}");
}

// F7.6: recurrence blocked without the source equations.
#[test]
fn recurrence_blocked_without_source() {
    let err = pituk_convergence_rate(None, None).expect_err("must be blocked");
    assert!(
        matches!(
            &err,
            DlError::NotReconstructed {
                artifact: "Pituk recurrence Eqs."
            }
        ),
        "got {err:?}"
    );

    // A source hash alone is not enough: the equations are still missing.
    let hash = [7u8; 32];
    let err2 = pituk_convergence_rate(Some(&hash), None).expect_err("must be blocked");
    assert!(
        matches!(
            &err2,
            DlError::NotReconstructed {
                artifact: "Pituk recurrence Eqs."
            }
        ),
        "got {err2:?}"
    );
}

// F7.7: PSO is not promoted to "not limited by n" before moment validation.
#[test]
fn pso_not_promoted_before_moment_validation() {
    let unvalidated = pso_not_limited_by_n_policy(&MomentValidation {
        n_validated: false,
        grouping_validated: true,
    })
    .expect_err("must refuse without n validation");
    assert!(
        matches!(
            unvalidated,
            DlError::NotIdentifiable(NotIdentifiableReason::SourceNotReconstructed(_))
        ),
        "got {unvalidated:?}"
    );

    let validated = pso_not_limited_by_n_policy(&MomentValidation {
        n_validated: true,
        grouping_validated: true,
    })
    .expect("validated moments may promote the policy");
    assert!(validated.not_limited_by_n);
    assert_eq!(validated.estimator, "moment");
    assert!(
        validated.note.contains("not MLE"),
        "must be labeled a moment estimator, not MLE"
    );
    assert!(
        validated.note.contains("no bias-free claim") || validated.note.contains("no bias"),
        "must not promise absence of bias"
    );
}
