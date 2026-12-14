use crate::check::{Check, CheckVerdict};

#[derive(Debug, Clone, Copy)]
pub struct Tol {
    pub abs: f64,
    pub rel: f64,
}

impl Tol {
    pub fn rel(rel: f64) -> Self {
        Self { abs: 0.0, rel }
    }
    pub fn abs(abs: f64) -> Self {
        Self { abs, rel: 0.0 }
    }
    pub fn any(abs: f64, rel: f64) -> Self {
        Self { abs, rel }
    }
    pub fn passes(&self, actual: f64, expected: f64) -> bool {
        if !actual.is_finite() || !expected.is_finite() {
            return false;
        }
        (actual - expected).abs() <= self.abs + self.rel * expected.abs()
    }
}

#[derive(Debug, Clone)]
pub struct OracleSpec {
    pub id: &'static str,
    pub source: &'static str,
    pub expected: f64,
    pub tol: Tol,
    pub unit: &'static str,
}

#[derive(Debug, Clone)]
pub struct OracleVecSpec {
    pub id: &'static str,
    pub source: &'static str,
    pub expected: Vec<f64>,
    pub tol: Tol,
    pub unit: &'static str,
}

pub fn check_scalar(actual: f64, spec: &OracleSpec) -> Check {
    let passes = Tol::any(spec.tol.abs, spec.tol.rel).passes(actual, spec.expected);
    let tol_str = format!("{:.4e}", spec.tol.abs + spec.tol.rel * spec.expected);
    Check {
        name: spec.id,
        verdict: if passes {
            CheckVerdict::Pass
        } else {
            CheckVerdict::Fail
        },
        detail: format!(
            "scalar check {} vs expected {} with tol {} {}",
            spec.id,
            spec.expected,
            tol_str,
            if passes { "pass" } else { "fail" }
        ),
    }
}

pub fn check_vec(actual: &[f64], spec: &OracleVecSpec) -> Check {
    let all_pass = actual
        .iter()
        .zip(&spec.expected)
        .all(|(&a, &e)| Tol::any(spec.tol.abs, spec.tol.rel).passes(a, e));
    let tol_str = format!("{:.4e}", spec.tol.abs + spec.tol.rel * 1.0);
    Check {
        name: spec.id,
        verdict: if all_pass {
            CheckVerdict::Pass
        } else {
            CheckVerdict::Fail
        },
        detail: format!(
            "vec check {} with tol {} {}",
            spec.id,
            tol_str,
            if all_pass { "pass" } else { "fail" }
        ),
    }
}
