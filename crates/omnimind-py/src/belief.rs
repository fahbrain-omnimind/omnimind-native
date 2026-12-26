// SPDX-License-Identifier: Apache-2.0
// See LICENSE for additional ethical restrictions (non-military, non-governmental, no derivatives).
//! Bindings PyO3 0.30 para Belief Functions (Cuzzolin/Dempster/Yager) e
//! Camada Neutrosófica Passiva (Smarandache) em `omnimind-integration-loop::compute::belief`.
//!
//! Como registrar em `crates/omnimind-py/src/lib.rs`:
//!   mod belief;
//!   ...
//!   belief::register(m)?;

use omnimind_integration_loop::compute::belief::{
    effective_sample_size_bartlett, BinaryBpa, EpistemicVerdict, NeutrosophicTripletPassive,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

fn verdict_to_str(v: EpistemicVerdict) -> &'static str {
    match v {
        EpistemicVerdict::Accept => "accept",
        EpistemicVerdict::Reject => "reject",
        EpistemicVerdict::Abstain => "abstain",
    }
}

fn bpa_to_pydict<'py>(py: Python<'py>, bpa: BinaryBpa, conflict_k: Option<f64>) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    d.set_item("p", bpa.p)?;
    d.set_item("q", bpa.q)?;
    d.set_item("r", bpa.r)?;
    d.set_item("bel", bpa.bel())?;
    d.set_item("pl", bpa.pl())?;
    if let Some(k) = conflict_k {
        d.set_item("conflict_k", k)?;
    }
    Ok(d)
}

/// Combinação de Dempster (⊕) sobre duas BPAs binárias (p1, q1, r1) e (p2, q2, r2).
#[pyfunction]
fn belief_dempster_combine<'py>(
    py: Python<'py>,
    p1: f64,
    q1: f64,
    r1: f64,
    p2: f64,
    q2: f64,
    r2: f64,
) -> PyResult<Bound<'py, PyDict>> {
    let m1 = BinaryBpa::new(p1, q1, r1).map_err(PyValueError::new_err)?;
    let m2 = BinaryBpa::new(p2, q2, r2).map_err(PyValueError::new_err)?;
    let (comb, k) = m1
        .dempster_combine(&m2)
        .map_err(|e| PyValueError::new_err(format!("Total conflict K={:.6}", e.conflict_mass)))?;
    bpa_to_pydict(py, comb, Some(k))
}

/// Combinação de Yager (transfere massa de conflito K para ignorância r).
#[pyfunction]
fn belief_yager_combine<'py>(
    py: Python<'py>,
    p1: f64,
    q1: f64,
    r1: f64,
    p2: f64,
    q2: f64,
    r2: f64,
) -> PyResult<Bound<'py, PyDict>> {
    let m1 = BinaryBpa::new(p1, q1, r1).map_err(PyValueError::new_err)?;
    let m2 = BinaryBpa::new(p2, q2, r2).map_err(PyValueError::new_err)?;
    let (comb, k) = m1.yager_combine(&m2);
    bpa_to_pydict(py, comb, Some(k))
}

/// Regra adaptativa para o dispatcher da Erika: usa Dempster se K <= conflict_threshold,
/// e chaveia automaticamente para Yager quando K > conflict_threshold (evita sobreconfiança).
#[pyfunction]
#[pyo3(signature = (p1, q1, r1, p2, q2, r2, conflict_threshold=0.50))]
fn belief_adaptive_combine<'py>(
    py: Python<'py>,
    p1: f64,
    q1: f64,
    r1: f64,
    p2: f64,
    q2: f64,
    r2: f64,
    conflict_threshold: f64,
) -> PyResult<Bound<'py, PyDict>> {
    let m1 = BinaryBpa::new(p1, q1, r1).map_err(PyValueError::new_err)?;
    let m2 = BinaryBpa::new(p2, q2, r2).map_err(PyValueError::new_err)?;
    let k_raw = m1.conflict_with(&m2);
    let (comb, k, rule) = if k_raw > conflict_threshold {
        let (c, k) = m1.yager_combine(&m2);
        (c, k, "yager")
    } else {
        let (c, k) = m1
            .dempster_combine(&m2)
            .map_err(|e| PyValueError::new_err(format!("Total conflict K={:.6}", e.conflict_mass)))?;
        (c, k, "dempster")
    };
    let d = bpa_to_pydict(py, comb, Some(k))?;
    d.set_item("rule_used", rule)?;
    Ok(d)
}

/// Constrói BPA credal de Wilson corrigida por tamanho amostral efetivo `n_eff`.
#[pyfunction]
#[pyo3(signature = (p_hat, n_eff, z=1.959963984540054))]
fn belief_wilson_neff<'py>(py: Python<'py>, p_hat: f64, n_eff: f64, z: f64) -> PyResult<Bound<'py, PyDict>> {
    let bpa = BinaryBpa::from_wilson_neff(p_hat, n_eff, z);
    bpa_to_pydict(py, bpa, None)
}

/// Constrói BPA consonante do contorno de verossimilhança Bernoulli (Cuzzolin §4.1).
#[pyfunction]
#[pyo3(signature = (p_hat, n_eff, alpha_cut=0.1465001105820996))]
fn belief_likelihood_contour<'py>(
    py: Python<'py>,
    p_hat: f64,
    n_eff: f64,
    alpha_cut: f64,
) -> PyResult<Bound<'py, PyDict>> {
    let bpa = BinaryBpa::from_bernoulli_likelihood_contour(p_hat, n_eff, alpha_cut);
    bpa_to_pydict(py, bpa, None)
}

/// Estima `(n_eff, deff)` via kernel de Bartlett / Newey-West para série temporal.
#[pyfunction]
#[pyo3(signature = (series, max_lag=None))]
fn belief_effective_sample_size(series: Vec<f64>, max_lag: Option<usize>) -> (f64, f64) {
    effective_sample_size_bartlett(&series, max_lag)
}

/// Teste de hipótese nula intervalar ("dull null", Denœux–Dempster §7.2): "accept" | "reject" | "abstain".
#[pyfunction]
fn belief_dull_null_verdict(p: f64, q: f64, r: f64, null_lo: f64, null_hi: f64) -> PyResult<&'static str> {
    let bpa = BinaryBpa::new(p, q, r).map_err(PyValueError::new_err)?;
    Ok(verdict_to_str(bpa.dull_null_verdict(null_lo, null_hi)))
}

/// Composição neutrosófica passiva de Smarandache (operador produto associativo/comutativo ⊙).
#[pyfunction]
fn neutrosophic_passive_compose_product(
    t1: f64,
    i1: f64,
    f1: f64,
    t2: f64,
    i2: f64,
    f2: f64,
) -> (f64, f64, f64) {
    let a = NeutrosophicTripletPassive::from_independent_channels(t1, i1, f1);
    let b = NeutrosophicTripletPassive::from_independent_channels(t2, i2, f2);
    let c = a.compose_product(&b);
    (c.t, c.i, c.f)
}

/// Composição neutrosófica passiva min/max (associativa, comutativa, idempotente).
#[pyfunction]
fn neutrosophic_passive_compose_minmax(
    t1: f64,
    i1: f64,
    f1: f64,
    t2: f64,
    i2: f64,
    f2: f64,
) -> (f64, f64, f64) {
    let a = NeutrosophicTripletPassive::from_independent_channels(t1, i1, f1);
    let b = NeutrosophicTripletPassive::from_independent_channels(t2, i2, f2);
    let c = a.compose_minmax(&b);
    (c.t, c.i, c.f)
}

/// Projeção explícita de (T, I, F) livre para o simplex normalizado N3 (t + i + f = 1).
#[pyfunction]
fn neutrosophic_passive_project_n3(t: f64, i: f64, f: f64) -> (f64, f64, f64) {
    NeutrosophicTripletPassive::from_independent_channels(t, i, f).project_to_n3()
}

pub fn register(m: &Bound<'_, pyo3::types::PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(belief_dempster_combine, m)?)?;
    m.add_function(wrap_pyfunction!(belief_yager_combine, m)?)?;
    m.add_function(wrap_pyfunction!(belief_adaptive_combine, m)?)?;
    m.add_function(wrap_pyfunction!(belief_wilson_neff, m)?)?;
    m.add_function(wrap_pyfunction!(belief_likelihood_contour, m)?)?;
    m.add_function(wrap_pyfunction!(belief_effective_sample_size, m)?)?;
    m.add_function(wrap_pyfunction!(belief_dull_null_verdict, m)?)?;
    m.add_function(wrap_pyfunction!(neutrosophic_passive_compose_product, m)?)?;
    m.add_function(wrap_pyfunction!(neutrosophic_passive_compose_minmax, m)?)?;
    m.add_function(wrap_pyfunction!(neutrosophic_passive_project_n3, m)?)?;
    Ok(())
}