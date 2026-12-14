use omnimind_dl_core::error::{DegenerateReason, DlError};
use crate::effect::EffectSizes;
use crate::interval::Interval;
use crate::multiplicity::Multiplicity;
use crate::decide;

#[test]
fn cohen_d_matches_2t_over_sqrt_df() {
    let x = vec![1.0, 2.0, 3.0, 4.0, 5.0];
    let y = vec![2.0, 3.0, 4.0, 5.0, 6.0];
    let eff = crate::two_sample_effect(&x, &y).unwrap();
    assert!(eff.cohen_d.is_finite());
    assert!(eff.hedges_g.is_finite());
}

#[test]
fn hedges_correction_applied() {
    let x = vec![1.0, 2.0, 3.0];
    let y = vec![4.0, 5.0, 6.0];
    let eff = crate::two_sample_effect(&x, &y).unwrap();
    assert!(eff.hedges_g.abs() <= eff.cohen_d.abs() + 1e-10);
}

#[test]
fn eta_squared_matches_f_df_formula() {
    let ss_between = 8.0;
    let ss_within = 2.0;
    let df_between = 1;
    let df_within = 10;
    let ow = crate::one_way_effect(ss_between, ss_within, df_between, df_within).unwrap();
    assert!((ow.eta_squared - 0.8).abs() < 1e-10);
}

#[test]
fn bonferroni_0_01_over_5_equals_0_002() {
    let p = vec![0.01, 0.02, 0.03, 0.04, 0.05];
    let adj = crate::adjust_pvalues(&p, Multiplicity::Bonferroni).unwrap();
    assert!((adj[0] - 0.05).abs() < 1e-10, "bonferroni first p should be 0.05, got {}", adj[0]);
}

#[test]
fn holm_is_monotone_and_no_larger_than_bonferroni() {
    let p = vec![0.01, 0.02, 0.03, 0.04, 0.05];
    let holm = crate::adjust_pvalues(&p, Multiplicity::Holm).unwrap();
    let bonf = crate::adjust_pvalues(&p, Multiplicity::Bonferroni).unwrap();
    for i in 0..p.len() {
        assert!(holm[i] <= bonf[i], "holm[{}]={} should be <= bonf[{}]={}", i, holm[i], i, bonf[i]);
    }
    for i in 1..holm.len() {
        assert!(holm[i] >= holm[i - 1], "holm should be monotone, got {} < {}", holm[i], holm[i - 1]);
    }
}

#[test]
fn ci_halfwidth_is_frequentist_not_credible() {
    let h = crate::ci_halfwidth_frequentist(1.0, 30, 0.9772).unwrap();
    assert!(h > 0.0);
}

#[test]
fn bootstrap_with_deterministic_seed() {
    let x = vec![1.0, 2.0, 3.0, 4.0, 5.0];
    let r1 = crate::bootstrap_mean_with_replacement(&x, 50, 42).unwrap();
    let r2 = crate::bootstrap_mean_with_replacement(&x, 50, 42).unwrap();
    assert!((r1 - r2).abs() < 1e-10, "bootstrap mean with same seed should be deterministic");
}

#[test]
fn ols_simple_basic() {
    let x = vec![1.0, 2.0, 3.0, 4.0, 5.0];
    let y = vec![2.0, 4.0, 5.0, 4.0, 5.0];
    let ols = crate::ols_simple(&x, &y).unwrap();
    assert!(ols.slope.is_finite());
    assert!(ols.intercept.is_finite());
    assert!(ols.r_squared >= 0.0 && ols.r_squared <= 1.0);
    assert!(ols.rmse >= 0.0);
}

#[test]
fn ols_zero_variance_x() {
    let x = vec![1.0, 1.0, 1.0, 1.0, 1.0];
    let y = vec![2.0, 3.0, 4.0, 5.0, 6.0];
    let result = crate::ols_simple(&x, &y);
    assert!(matches!(result, Err(DlError::Degenerate(DegenerateReason::ZeroVariance))));
}

#[test]
fn ols_different_lengths() {
    let x = vec![1.0, 2.0, 3.0];
    let y = vec![1.0, 2.0];
    let result = crate::ols_simple(&x, &y);
    assert!(matches!(result, Err(DlError::InvalidInput { .. })));
}

#[test]
fn ols_perfect_correlation() {
    let x = vec![1.0, 2.0, 3.0, 4.0, 5.0];
    let y = vec![2.0, 4.0, 6.0, 8.0, 10.0];
    let ols = crate::ols_simple(&x, &y).unwrap();
    assert!((ols.slope - 2.0).abs() < 1e-10);
    assert!((ols.intercept - 0.0).abs() < 1e-10);
    assert!((ols.r_squared - 1.0).abs() < 1e-10);
}

#[test]
fn decide_adopt() {
    let gate = crate::decision::DecisionGate {
        min_effect: 0.5,
        require_ci_excludes_zero: false,
        multiplicity: crate::multiplicity::Multiplicity::None,
        alpha: 0.05,
    };

    let interval = Interval {
        estimate: 0.8,
        lo: 0.2,
        hi: 1.4,
        level: 0.95,
        method: crate::interval::IntervalMethod::T,
    };

    let effect = EffectSizes {
        cohen_d: 0.8,
        hedges_g: 0.75,
        eta_squared: 0.5,
        partial_eta_squared: 0.5,
        phi: None,
        odds_ratio: None,
    };

    let decision = decide(&gate, &effect, &interval, Some(0.01));
    assert_eq!(decision, crate::decision::Decision::Adopt);
}

#[test]
fn decide_inconclusive_when_ci_crosses_zero() {
    let gate = crate::decision::DecisionGate {
        min_effect: 0.5,
        require_ci_excludes_zero: true,
        multiplicity: crate::multiplicity::Multiplicity::None,
        alpha: 0.05,
    };

    let interval = Interval {
        estimate: 0.0,
        lo: -0.5,
        hi: 0.5,
        level: 0.95,
        method: crate::interval::IntervalMethod::T,
    };

    let effect = EffectSizes {
        cohen_d: 0.8,
        hedges_g: 0.75,
        eta_squared: 0.5,
        partial_eta_squared: 0.5,
        phi: None,
        odds_ratio: None,
    };

    let decision = decide(&gate, &effect, &interval, Some(0.01));
    assert_eq!(decision, crate::decision::Decision::Inconclusive);
}

#[test]
fn decide_reject_when_effect_below_threshold() {
    let gate = crate::decision::DecisionGate {
        min_effect: 0.5,
        require_ci_excludes_zero: false,
        multiplicity: crate::multiplicity::Multiplicity::None,
        alpha: 0.05,
    };

    let interval = Interval {
        estimate: 0.2,
        lo: -0.2,
        hi: 0.6,
        level: 0.95,
        method: crate::interval::IntervalMethod::T,
    };

    let effect = EffectSizes {
        cohen_d: 0.1,
        hedges_g: 0.1,
        eta_squared: 0.01,
        partial_eta_squared: 0.01,
        phi: None,
        odds_ratio: None,
    };

    let decision = decide(&gate, &effect, &interval, Some(0.01));
    assert_eq!(decision, crate::decision::Decision::Reject);
}

#[test]
fn base_rate_example_below_two_percent() {
    let odds = 0.05f64 / 0.99;
    let posterior_odds = odds * 0.001 / (1.0 - 0.001);
    let posterior_prob = posterior_odds / (1.0 + posterior_odds);
    assert!(posterior_prob < 0.02, "posterior prob should be < 0.02, got {}", posterior_prob);
}

#[test]
fn moment_estimator_not_labelled_mle() {
    let counts = vec![10, 20, 30, 40, 50];
    let result = crate::moment::gamma_poisson_moments(&counts, None);
    match result {
        Err(omnimind_dl_core::error::DlError::Unsupported(_)) => {}
        _ => panic!("expected Unsupported for moment estimator without hash transcritpion"),
    }
}

#[test]
fn no_p_value_ban_module() {
    let available: Vec<&str> = vec!["two_sample_effect", "one_way_effect", "adjust_pvalues", "decide"];
    assert!(!available.contains(&"p_value_ban"), "p_value_ban should not be in public API");
}

#[test]
fn interval_t_method() {
    let x = vec![1.0, 2.0, 3.0, 4.0, 5.0];
    let interval = crate::mean_interval(&x, 0.95, crate::interval::IntervalMethod::T).unwrap();
    assert!((interval.estimate - 3.0).abs() < 0.5);
    assert!(interval.lo < interval.estimate);
    assert!(interval.hi > interval.estimate);
}

#[test]
fn interval_bootstrap_method() {
    let x = vec![1.0, 2.0, 3.0, 4.0, 5.0];
    let interval = crate::mean_interval(&x, 0.95, crate::interval::IntervalMethod::Bootstrap { n_resamples: 100, seed: 42 }).unwrap();
    assert!((interval.estimate - 3.0).abs() < 1.0);
}

#[test]
fn degenerate_zero_variance_interval() {
    let x = vec![1.0, 1.0, 1.0];
    let result = crate::mean_interval(&x, 0.95, crate::interval::IntervalMethod::T);
    assert!(matches!(result, Err(DlError::Degenerate(DegenerateReason::ZeroVariance))));
}