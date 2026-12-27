// SPDX-License-Identifier: Apache-2.0
//! PyO3 bindings for the `omnimind-integration-loop` Kuramoto gear:
//! `SovereignKuramotoSolver` (hyper-Kuramoto + INRC + psychoanalytic coupling),
//! `PsychoanalyticLIF`/`PsychoanalyticLIFBatch` (neutrosophic threshold LIF),
//! and `HopfBifurcationMonitor` (power-iteration spectral radius + regime).
//!
//! Python-side consumer: `src/kernel/sovereign_kuramoto/__init__.py`, which
//! tries `omnimind_native` first, then the legacy `omnimind_sovereign_kuramoto`
//! cdylib, then the NumPy fallback — same public API in all three tiers.

use ndarray::{Array1, Array2};
use omnimind_integration_loop::kuramoto::hopf::{real_schur_spectrum, WkbRampAccumulator};
use omnimind_integration_loop::kuramoto::{
    HopfBifurcationMonitor, PsychoanalyticLif, PsychoanalyticLifBatch,
    SovereignKuramotoSolver,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

const MAX_STEPS: usize = 1_000_000;
const MAX_NEURONS: usize = 100_000;

fn check_non_empty(n: usize, what: &str) -> PyResult<()> {
    if n == 0 {
        return Err(PyValueError::new_err(format!(
            "{what} must be non-empty (n > 0)"
        )));
    }
    Ok(())
}

fn check_finite_slice(vals: &[f64], what: &str) -> PyResult<()> {
    if vals.iter().any(|v| !v.is_finite()) {
        return Err(PyValueError::new_err(format!(
            "{what} contains non-finite value (NaN or Inf)"
        )));
    }
    Ok(())
}

fn check_finite_scalar(val: f64, what: &str) -> PyResult<()> {
    if !val.is_finite() {
        return Err(PyValueError::new_err(format!(
            "{what} must be finite (got {val})"
        )));
    }
    Ok(())
}

fn check_positive_finite_dt(dt: f64) -> PyResult<()> {
    if !dt.is_finite() || dt <= 0.0 {
        return Err(PyValueError::new_err(format!(
            "dt must be finite and > 0 (got {dt})"
        )));
    }
    Ok(())
}

fn check_square(len: usize, n: usize, what: &str) -> PyResult<()> {
    let expected = n
        .checked_mul(n)
        .ok_or_else(|| PyValueError::new_err(format!("{what} dimension overflow for n={n}")))?;
    if len != expected {
        return Err(PyValueError::new_err(format!(
            "{what} length mismatch: got {len}, expected {}",
            expected
        )));
    }
    Ok(())
}

fn check_len(len: usize, n: usize, what: &str) -> PyResult<()> {
    if len != n {
        return Err(PyValueError::new_err(format!(
            "{what} length mismatch: got {len}, expected {n}"
        )));
    }
    Ok(())
}

/// Rust `SovereignKuramotoSolver` exposed to Python.
#[pyclass(name = "SovereignKuramotoSolver", unsendable)]
pub struct PySovereignKuramotoSolver {
    inner: SovereignKuramotoSolver,
}

#[pymethods]
impl PySovereignKuramotoSolver {
    #[new]
    #[pyo3(signature = (omega, coupling_flat, initial_phases, noise_amp=0.0))]
    fn new(
        omega: Vec<f64>,
        coupling_flat: Vec<f64>,
        initial_phases: Vec<f64>,
        noise_amp: f64,
    ) -> PyResult<Self> {
        let n = omega.len();
        check_non_empty(n, "omega")?;
        if n > MAX_NEURONS {
            return Err(PyValueError::new_err(format!(
                "n={n} exceeds MAX_NEURONS={MAX_NEURONS}"
            )));
        }
        check_len(initial_phases.len(), n, "initial_phases")?;
        check_square(coupling_flat.len(), n, "coupling_flat")?;
        check_finite_slice(&omega, "omega")?;
        check_finite_slice(&coupling_flat, "coupling_flat")?;
        check_finite_slice(&initial_phases, "initial_phases")?;
        check_finite_scalar(noise_amp, "noise_amp")?;
        Ok(Self {
            inner: SovereignKuramotoSolver::new(omega, coupling_flat, initial_phases, noise_amp),
        })
    }

    fn set_geometry(&mut self, w_flat: Vec<f64>, sigma_g: f64) -> PyResult<()> {
        check_square(w_flat.len(), self.inner.n, "geometry matrix")?;
        check_finite_slice(&w_flat, "geometry matrix")?;
        check_finite_scalar(sigma_g, "sigma_g")?;
        self.inner.set_geometry(w_flat, sigma_g);
        Ok(())
    }

    fn set_psychoanalytic(&mut self, psi_flat: Vec<f64>, sigma_psi: f64) -> PyResult<()> {
        check_square(psi_flat.len(), self.inner.n, "psychoanalytic matrix")?;
        check_finite_slice(&psi_flat, "psychoanalytic matrix")?;
        check_finite_scalar(sigma_psi, "sigma_psi")?;
        self.inner.set_psychoanalytic(psi_flat, sigma_psi);
        Ok(())
    }

    fn set_hypergraph(
        &mut self,
        edges: Vec<(usize, usize, usize)>,
        weights: Vec<f64>,
        k_hyper: f64,
    ) -> PyResult<()> {
        if edges.len() != weights.len() {
            return Err(PyValueError::new_err(
                "hyperedges and weights length mismatch",
            ));
        }
        check_finite_slice(&weights, "weights")?;
        check_finite_scalar(k_hyper, "k_hyper")?;
        for &(i, j, k) in &edges {
            if i >= self.inner.n || j >= self.inner.n || k >= self.inner.n {
                return Err(PyValueError::new_err("hyperedge index out of bounds"));
            }
        }
        self.inner.set_hypergraph(edges, weights, k_hyper);
        Ok(())
    }

    fn set_inrc_field_pressure(&mut self, f: f64) -> PyResult<()> {
        check_finite_scalar(f, "inrc_field_pressure")?;
        self.inner.set_inrc_field_pressure(f);
        Ok(())
    }

    #[pyo3(signature = (dt, seed=0))]
    fn step(&mut self, dt: f64, seed: u64) -> PyResult<f64> {
        check_positive_finite_dt(dt)?;
        Ok(self.inner.step(dt, seed))
    }

    #[pyo3(signature = (n_steps, dt, seed=0))]
    fn run(&mut self, n_steps: usize, dt: f64, seed: u64) -> PyResult<Vec<f64>> {
        if n_steps > MAX_STEPS {
            return Err(PyValueError::new_err(format!(
                "n_steps={n_steps} exceeds MAX_STEPS={MAX_STEPS}"
            )));
        }
        check_positive_finite_dt(dt)?;
        Ok(self.inner.run(n_steps, dt, seed))
    }

    fn order_parameter_pair(&self) -> f64 {
        self.inner.order_parameter_pair()
    }

    fn order_parameter_triad(&self) -> f64 {
        self.inner.order_parameter_triad()
    }

    fn get_phases(&self) -> Vec<f64> {
        self.inner.get_phases().to_vec()
    }

    fn set_phases(&mut self, phases: Vec<f64>) -> PyResult<()> {
        check_len(phases.len(), self.inner.n, "phases")?;
        check_finite_slice(&phases, "phases")?;
        self.inner.set_phases(phases);
        Ok(())
    }

    fn set_coupling(&mut self, coupling_flat: Vec<f64>) -> PyResult<()> {
        check_square(coupling_flat.len(), self.inner.n, "coupling")?;
        check_finite_slice(&coupling_flat, "coupling")?;
        self.inner.set_coupling(coupling_flat);
        Ok(())
    }

    #[getter]
    fn n(&self) -> usize {
        self.inner.n
    }

    fn __repr__(&self) -> String {
        format!(
            "SovereignKuramotoSolver(n={}, R_pair={:.4}, R_triad={:.4}, F_inrc={:.3}, sigma_geo={:.3}, sigma_psi={:.3}, K_hyper={:.3})",
            self.inner.n,
            self.inner.order_parameter_pair(),
            self.inner.order_parameter_triad(),
            self.inner.inrc_field_pressure,
            self.inner.sigma_geo,
            self.inner.sigma_psi,
            self.inner.k_hyper,
        )
    }
}

/// Rust `PsychoanalyticLif` exposed to Python (name kept as LIF for parity
/// with the legacy `omnimind_sovereign_kuramoto` cdylib and the NumPy fallback).
#[pyclass(name = "PsychoanalyticLIF", unsendable)]
pub struct PyPsychoanalyticLif {
    inner: PsychoanalyticLif,
}

#[pymethods]
impl PyPsychoanalyticLif {
    #[new]
    #[pyo3(signature = (v_rest=-65.0, v_reset=-70.0, v_threshold=-50.0, refractory_period=3, leak_rate=0.1))]
    fn new(
        v_rest: f64,
        v_reset: f64,
        v_threshold: f64,
        refractory_period: i32,
        leak_rate: f64,
    ) -> PyResult<Self> {
        check_finite_scalar(v_rest, "v_rest")?;
        check_finite_scalar(v_reset, "v_reset")?;
        check_finite_scalar(v_threshold, "v_threshold")?;
        check_finite_scalar(leak_rate, "leak_rate")?;
        Ok(Self {
            inner: PsychoanalyticLif::new(
                v_rest,
                v_reset,
                v_threshold,
                refractory_period,
                leak_rate,
            ),
        })
    }

    fn set_neutrosophic(&mut self, t: f64, i: f64, f: f64) -> PyResult<()> {
        check_finite_scalar(t, "t")?;
        check_finite_scalar(i, "i")?;
        check_finite_scalar(f, "f")?;
        self.inner.set_neutrosophic(t, i, f);
        Ok(())
    }

    fn dynamic_threshold(&self) -> f64 {
        self.inner.dynamic_threshold()
    }

    fn dynamic_reset(&self) -> f64 {
        self.inner.dynamic_reset()
    }

    fn step(&mut self, input_current: f64) -> PyResult<f64> {
        check_finite_scalar(input_current, "input_current")?;
        Ok(self.inner.step(input_current))
    }

    fn reset(&mut self) {
        self.inner.reset();
    }

    #[getter]
    fn v(&self) -> f64 {
        self.inner.v
    }
}

/// Rust `PsychoanalyticLifBatch` exposed to Python.
#[pyclass(name = "PsychoanalyticLIFBatch", unsendable)]
pub struct PyPsychoanalyticLifBatch {
    inner: PsychoanalyticLifBatch,
}

#[pymethods]
impl PyPsychoanalyticLifBatch {
    #[new]
    #[pyo3(signature = (n, v_rest=-65.0, v_reset=-70.0, v_threshold=-50.0, refractory=3, leak=0.1))]
    fn new(
        n: usize,
        v_rest: f64,
        v_reset: f64,
        v_threshold: f64,
        refractory: i32,
        leak: f64,
    ) -> PyResult<Self> {
        if n > MAX_NEURONS {
            return Err(PyValueError::new_err(format!(
                "n={n} exceeds MAX_NEURONS={MAX_NEURONS}"
            )));
        }
        check_finite_scalar(v_rest, "v_rest")?;
        check_finite_scalar(v_reset, "v_reset")?;
        check_finite_scalar(v_threshold, "v_threshold")?;
        check_finite_scalar(leak, "leak")?;
        Ok(Self {
            inner: PsychoanalyticLifBatch::new(n, v_rest, v_reset, v_threshold, refractory, leak),
        })
    }

    fn set_neutrosophic_batch(&mut self, triples: Vec<(f64, f64, f64)>) -> PyResult<()> {
        check_len(triples.len(), self.inner.neurons.len(), "triples")?;
        for (idx, &(t, i, f)) in triples.iter().enumerate() {
            if !t.is_finite() || !i.is_finite() || !f.is_finite() {
                return Err(PyValueError::new_err(format!(
                    "triples[{idx}] contains non-finite value (NaN or Inf)"
                )));
            }
        }
        self.inner.set_neutrosophic_batch(&triples);
        Ok(())
    }

    fn step_batch(&mut self, inputs: Vec<f64>) -> PyResult<Vec<f64>> {
        check_len(inputs.len(), self.inner.neurons.len(), "inputs")?;
        check_finite_slice(&inputs, "inputs")?;
        Ok(self.inner.step_batch(&inputs))
    }

    fn get_potentials(&self) -> Vec<f64> {
        self.inner.get_potentials()
    }

    fn get_thresholds(&self) -> Vec<f64> {
        self.inner.get_thresholds()
    }

    fn reset_all(&mut self) {
        self.inner.reset_all();
    }

    #[getter]
    fn n(&self) -> usize {
        self.inner.neurons.len()
    }
}

/// Rust `HopfBifurcationMonitor` exposed to Python.
#[pyclass(name = "HopfBifurcationMonitor", unsendable)]
pub struct PyHopfBifurcationMonitor {
    inner: HopfBifurcationMonitor,
    n: usize,
}

#[pymethods]
impl PyHopfBifurcationMonitor {
    #[new]
    fn new(n: usize) -> PyResult<Self> {
        check_non_empty(n, "HopfBifurcationMonitor n")?;
        if n > MAX_NEURONS {
            return Err(PyValueError::new_err(format!(
                "n={n} exceeds MAX_NEURONS={MAX_NEURONS}"
            )));
        }
        Ok(Self {
            inner: HopfBifurcationMonitor::new(n),
            n,
        })
    }

    fn spectral_radius(&self, w_flat: Vec<f64>, state: Vec<f64>) -> PyResult<f64> {
        check_square(w_flat.len(), self.n, "w_flat")?;
        check_len(state.len(), self.n, "state")?;
        check_finite_slice(&w_flat, "w_flat")?;
        check_finite_slice(&state, "state")?;
        let w = Array2::from_shape_vec((self.n, self.n), w_flat)
            .map_err(|e| PyValueError::new_err(format!("w_flat reshape failed: {e}")))?;
        let s = Array1::from_vec(state);
        Ok(self.inner.spectral_radius(&w, &s))
    }

    fn update(&mut self, w_flat: Vec<f64>, state: Vec<f64>) -> PyResult<(String, f64)> {
        check_square(w_flat.len(), self.n, "w_flat")?;
        check_len(state.len(), self.n, "state")?;
        check_finite_slice(&w_flat, "w_flat")?;
        check_finite_slice(&state, "state")?;
        let w = Array2::from_shape_vec((self.n, self.n), w_flat)
            .map_err(|e| PyValueError::new_err(format!("w_flat reshape failed: {e}")))?;
        let s = Array1::from_vec(state);
        let (regime, sr) = self.inner.update(&w, &s);
        Ok((regime.as_str().to_string(), sr))
    }

    fn classify_regime(&self, spectral_radius: f64) -> PyResult<String> {
        check_finite_scalar(spectral_radius, "spectral_radius")?;
        Ok(self.inner.classify_regime(spectral_radius).as_str().to_string())
    }

    fn bifurcation_just_occurred(&self) -> bool {
        self.inner.bifurcation_just_occurred()
    }

    fn spectral_radius_trend(&self) -> i32 {
        self.inner.spectral_radius_trend()
    }

    fn summary(&self, py: Python<'_>) -> PyResult<Py<PyDict>> {
        let s = self.inner.summary();
        let d = PyDict::new(py);
        d.set_item("spectral_radius", s.spectral_radius)?;
        d.set_item("regime", s.regime.as_str())?;
        d.set_item("psychoanalytic_reading", s.psychoanalytic_reading)?;
        d.set_item("bifurcation_just_occurred", s.bifurcation_just_occurred)?;
        d.set_item("trend", s.trend)?;
        d.set_item("history_len", s.history_len)?;
        Ok(d.unbind())
    }

    fn evaluate_shadow(
        &mut self,
        py: Python<'_>,
        jacobian: Vec<Vec<f64>>,
        control_param: f64,
    ) -> PyResult<Py<PyDict>> {
        check_finite_scalar(control_param, "control_param")?;
        if jacobian.len() != self.n {
            return Err(PyValueError::new_err(format!(
                "jacobian row count mismatch: expected {}, got {}",
                self.n,
                jacobian.len()
            )));
        }
        let mut flat = Vec::with_capacity(self.n * self.n);
        for (i, row) in jacobian.iter().enumerate() {
            if row.len() != self.n {
                return Err(PyValueError::new_err(format!(
                    "jacobian row {i} length mismatch: expected {}, got {}",
                    self.n,
                    row.len()
                )));
            }
            check_finite_slice(row, "jacobian row")?;
            flat.extend_from_slice(row);
        }
        let mat = Array2::from_shape_vec((self.n, self.n), flat)
            .map_err(|e| PyValueError::new_err(format!("jacobian reshape failed: {e}")))?;
        let report = self
            .inner
            .evaluate_shadow(&mat, control_param)
            .map_err(PyValueError::new_err)?;
        let d = PyDict::new(py);
        d.set_item("legacy_sr", report.legacy_sr)?;
        d.set_item("schur_sr", report.schur_sr)?;
        d.set_item("dominant_real", report.dominant_real)?;
        d.set_item("dominant_imag", report.dominant_imag)?;
        d.set_item("has_flip_eigenvalue", report.has_flip_eigenvalue)?;
        d.set_item("wkb_integral", report.wkb_integral)?;
        d.set_item("wkb_onset_predicted", report.wkb_onset_predicted)?;
        Ok(d.unbind())
    }
}

/// Exact Real Schur spectrum of a square matrix (`<= 32x32`).
#[pyfunction]
fn real_schur_spectrum_py(py: Python<'_>, matrix: Vec<Vec<f64>>) -> PyResult<Py<PyDict>> {
    let n = matrix.len();
    check_non_empty(n, "matrix")?;
    let mut flat = Vec::with_capacity(n * n);
    for (i, row) in matrix.iter().enumerate() {
        if row.len() != n {
            return Err(PyValueError::new_err(format!(
                "matrix row {i} length mismatch: expected {n}, got {}",
                row.len()
            )));
        }
        check_finite_slice(row, "matrix row")?;
        flat.extend_from_slice(row);
    }
    let mat = Array2::from_shape_vec((n, n), flat)
        .map_err(|e| PyValueError::new_err(format!("matrix reshape failed: {e}")))?;
    let spec = real_schur_spectrum(&mat).map_err(PyValueError::new_err)?;
    let d = PyDict::new(py);
    d.set_item("dominant_modulus", spec.dominant_modulus)?;
    d.set_item("dominant_real", spec.dominant_real)?;
    d.set_item("dominant_imag", spec.dominant_imag)?;
    d.set_item("has_flip_eigenvalue", spec.has_flip_eigenvalue)?;
    d.set_item("eigenvalues", spec.eigenvalues)?;
    Ok(d.unbind())
}

/// WKB delayed-Hopf ramp accumulator exposed to Python.
#[pyclass(name = "WkbRampAccumulator", unsendable)]
pub struct PyWkbRampAccumulator {
    inner: WkbRampAccumulator,
}

#[pymethods]
impl PyWkbRampAccumulator {
    #[new]
    fn new() -> Self {
        Self {
            inner: WkbRampAccumulator::new(),
        }
    }

    fn step(&mut self, dominant_modulus: f64, control_param: f64) -> bool {
        self.inner.step(dominant_modulus, control_param)
    }

    fn reset(&mut self) {
        self.inner.reset();
    }

    fn integral(&self) -> f64 {
        self.inner.integral()
    }

    fn onset_predicted(&self) -> bool {
        self.inner.onset_predicted()
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PySovereignKuramotoSolver>()?;
    m.add_class::<PyPsychoanalyticLif>()?;
    m.add_class::<PyPsychoanalyticLifBatch>()?;
    m.add_class::<PyHopfBifurcationMonitor>()?;
    m.add_class::<PyWkbRampAccumulator>()?;
    m.add_function(wrap_pyfunction!(real_schur_spectrum_py, m)?)?;
    Ok(())
}
