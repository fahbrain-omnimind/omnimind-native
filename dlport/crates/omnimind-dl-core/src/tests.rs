use crate::check::{Check, CheckVerdict};
use crate::error::{DlError, Epistemic, NotIdentifiableReason};
use crate::oracle::{check_scalar, OracleSpec, Tol, check_vec};
use crate::provenance::{Provenance, SourceId};
use crate::report::Report;
use sha2::Digest;

#[test]
fn epistemic_measured_create() {
    let e = Epistemic::Measured { n: 42 };
    assert_eq!(
        format!("{:?}", e),
        "Measured { n: 42 }"
    );
}

#[test]
fn epistemic_insufficient_create() {
    let e = Epistemic::Insufficient {
        observed: 5,
        required: 10,
        reason: "not enough data",
    };
    match e {
        Epistemic::Insufficient { observed, required, reason } => {
            assert_eq!(observed, 5);
            assert_eq!(required, 10);
            assert_eq!(reason, "not enough data");
        }
        _ => panic!("wrong variant"),
    }
}

#[test]
fn epistemic_degenerate_all_variants() {
    let e = Epistemic::Degenerate(crate::error::DegenerateReason::SingleClass);
    match &e {
        Epistemic::Degenerate(reason) => assert_eq!(format!("{:?}", reason), "SingleClass"),
        _ => panic!("wrong variant"),
    }

    let e2 = Epistemic::Degenerate(crate::error::DegenerateReason::ZeroVariance);
    match &e2 {
        Epistemic::Degenerate(reason) => assert_eq!(format!("{:?}", reason), "ZeroVariance"),
        _ => panic!("wrong variant"),
    }

    let e3 = Epistemic::Degenerate(crate::error::DegenerateReason::NonFiniteInput);
    match &e3 {
        Epistemic::Degenerate(reason) => assert_eq!(format!("{:?}", reason), "NonFiniteInput"),
        _ => panic!("wrong variant"),
    }
}

#[test]
fn epistemic_not_identifiable_all_variants() {
    let e = Epistemic::NotIdentifiable(NotIdentifiableReason::WeibullNegativeDomain);
    match &e {
        Epistemic::NotIdentifiable(reason) => assert_eq!(format!("{:?}", reason), "WeibullNegativeDomain"),
        _ => panic!("wrong variant"),
    }

    let e2 = Epistemic::NotIdentifiable(NotIdentifiableReason::NoScaleMetadata);
    match &e2 {
        Epistemic::NotIdentifiable(reason) => assert_eq!(format!("{:?}", reason), "NoScaleMetadata"),
        _ => panic!("wrong variant"),
    }

    let e3 = Epistemic::NotIdentifiable(NotIdentifiableReason::SourceNotReconstructed("test"));
    match &e3 {
        Epistemic::NotIdentifiable(reason) => assert_eq!(
            format!("{:?}", reason),
            "SourceNotReconstructed(\"test\")"
        ),
        _ => panic!("wrong variant"),
    }

    let e4 = Epistemic::NotIdentifiable(NotIdentifiableReason::RankDeficientDesign);
    match &e4 {
        Epistemic::NotIdentifiable(reason) => assert_eq!(format!("{:?}", reason), "RankDeficientDesign"),
        _ => panic!("wrong variant"),
    }
}

#[test]
fn epistemic_non_convergent_create() {
    let e = Epistemic::NonConvergent {
        iterations: 100,
        residual: 1e-3,
    };
    match &e {
        Epistemic::NonConvergent { iterations, residual } => {
            assert_eq!(*iterations, 100);
            assert!((*residual - 1e-3).abs() < f64::EPSILON);
        }
        _ => panic!("wrong variant"),
    }
}

#[test]
fn epistemic_contradicts_source_create() {
    let e = Epistemic::ContradictsSource {
        field: "k_inf",
        source: "prior",
    };
    match &e {
        Epistemic::ContradictsSource { field, source } => {
            assert_eq!(*field, "k_inf");
            assert_eq!(*source, "prior");
        }
        _ => panic!("wrong variant"),
    }
}

#[test]
fn epistemic_not_reconstructed_create() {
    let e = Epistemic::NotReconstructed {
        artifact: "model.bin",
    };
    match &e {
        Epistemic::NotReconstructed { artifact } => {
            assert_eq!(*artifact, "model.bin");
        }
        _ => panic!("wrong variant"),
    }
}

#[test]
fn provenance_observed() {
    let p = Provenance::observed(SourceId::Paper("testpaper"));
    assert!(!p.synthetic);
    match &p.source {
        SourceId::Paper(s) => assert_eq!(*s, "testpaper"),
        _ => panic!("wrong source variant"),
    }
}

#[test]
fn provenance_synthetic_fixture() {
    let p = Provenance::synthetic_fixture();
    assert!(p.synthetic);
    match &p.source {
        SourceId::SyntheticFixture => {}
        _ => panic!("wrong source variant"),
    }
}

#[test]
fn provenance_sha256_of() {
    let data = b"hello world";
    let p = Provenance::sha256_of(data);
    assert!(p.sha256.is_some());
    let expected = sha2::Sha256::digest(data);
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&expected[..32]);
    assert_eq!(p.sha256, Some(arr));
}

#[test]
fn provenance_source_id_variants() {
    let p1 = Provenance::observed(SourceId::Path("/path/to/file".to_string()));
    match p1.source {
        SourceId::Path(s) => assert_eq!(s, "/path/to/file"),
        _ => panic!("wrong variant"),
    }

    let p2 = Provenance::observed(SourceId::Paper(" static paper "));
    match p2.source {
        SourceId::Paper(s) => assert_eq!(s, " static paper "),
        _ => panic!("wrong variant"),
    }

    let p3 = Provenance::observed(SourceId::Runtime { build: "v1.0".to_string() });
    match p3.source {
        SourceId::Runtime { build } => assert_eq!(build, "v1.0"),
        _ => panic!("wrong variant"),
    }
}

#[test]
fn check_verdict_variants() {
    let p = CheckVerdict::Pass;
    let w = CheckVerdict::Warn;
    let f = CheckVerdict::Fail;
    let s = CheckVerdict::Skipped;
    assert!(format!("{:?}", p).contains("Pass"));
    assert!(format!("{:?}", w).contains("Warn"));
    assert!(format!("{:?}", f).contains("Fail"));
    assert!(format!("{:?}", s).contains("Skipped"));
}

#[test]
fn check_creation() {
    let c = Check {
        name: "test_check",
        verdict: CheckVerdict::Pass,
        detail: "all good".to_string(),
    };
    assert_eq!(c.name, "test_check");
    assert_eq!(c.verdict, CheckVerdict::Pass);
    assert_eq!(c.detail, "all good");
}

#[test]
fn oracle_tol_passes() {
    let tol = Tol::rel(1e-6);
    assert!(tol.passes(1.000001, 1.0));
    assert!(!tol.passes(1.001, 1.0));
    assert!(tol.passes(1.0, 1.0));
}

#[test]
fn oracle_tol_abs() {
    let tol = Tol::abs(0.01);
    assert!(tol.passes(1.005, 1.0));
    assert!(!tol.passes(1.1, 1.0));
}

#[test]
fn oracle_spec_check_scalar_pass() {
    let spec = OracleSpec {
        id: "test",
        source: "src",
        expected: 2.5,
        tol: Tol::rel(1e-4),
        unit: "units",
    };
    let check = check_scalar(2.5001, &spec);
    assert_eq!(check.verdict, CheckVerdict::Pass);
    assert_eq!(check.name, "test");
}

#[test]
fn oracle_spec_check_scalar_fail() {
    let spec = OracleSpec {
        id: "test",
        source: "src",
        expected: 2.5,
        tol: Tol::rel(1e-4),
        unit: "units",
    };
    let check = check_scalar(2.6, &spec);
    assert_eq!(check.verdict, CheckVerdict::Fail);
    assert_eq!(check.name, "test");
}

#[test]
fn oracle_vec_check_pass() {
    let spec = crate::oracle::OracleVecSpec {
        id: "vec_test",
        source: "src",
        expected: vec![1.0, 2.0, 3.0],
        tol: Tol::rel(1e-4),
        unit: "units",
    };
    let actual = vec![1.0, 2.0, 3.0];
    let check = check_vec(&actual, &spec);
    assert_eq!(check.verdict, CheckVerdict::Pass);
    assert_eq!(check.name, "vec_test");
}

#[test]
fn oracle_vec_check_fail() {
    let spec = crate::oracle::OracleVecSpec {
        id: "vec_test",
        source: "src",
        expected: vec![1.0, 2.0, 3.0],
        tol: Tol::rel(1e-4),
        unit: "units",
    };
    let actual = vec![1.0, 2.0, 4.0];
    let check = check_vec(&actual, &spec);
    assert_eq!(check.verdict, CheckVerdict::Fail);
    assert_eq!(check.name, "vec_test");
}

#[test]
fn report_measured() {
    let p = Provenance::observed(SourceId::Paper("test"));
    let r = crate::report::Report::measured(42.0, p, 10);
    assert_eq!(r.value, Some(42.0));
    assert_eq!(r.epistemic, Epistemic::Measured { n: 10 });
    assert!(!r.provenance.synthetic);
}

#[test]
fn report_blocked() {
    let p = Provenance::synthetic_fixture();
    let e = Epistemic::Degenerate(crate::error::DegenerateReason::ZeroVariance);
    let r: Report<f64> = Report::blocked(e, p);
    assert!(r.value.is_none());
    assert!(r.provenance.synthetic);
}

#[test]
fn report_observed_synthetic_refuse() {
    let p = Provenance::synthetic_fixture();
    let r = crate::report::Report::measured(42.0, p, 10);
    let result = r.observed();
    assert!(result.is_err());
    match result.unwrap_err() {
        DlError::SyntheticNotAllowed => {}
        _ => panic!("expected SyntheticNotAllowed"),
    }
}

#[test]
fn report_observed_non_measured_refuse() {
    let p = Provenance::observed(SourceId::Paper("test"));
    let r: Report<f64> = crate::report::Report::blocked(
        Epistemic::NotIdentifiable(NotIdentifiableReason::WeibullNegativeDomain),
        p,
    );
    let result = r.observed();
    assert!(result.is_err());
    let err = result.unwrap_err();
    let reason_str = format!("{:?}", err);
    assert!(
        reason_str.contains("WeibullNegativeDomain"),
        "expected WeibullNegativeDomain in error, got: {}",
        reason_str
    );
}

#[test]
fn report_observed_measured_value() {
    let p = Provenance::observed(SourceId::Paper("test"));
    let r = crate::report::Report::measured(42.0, p, 10);
    let val = r.observed();
    assert!(val.is_ok());
    assert_eq!(*val.unwrap(), 42.0);
}