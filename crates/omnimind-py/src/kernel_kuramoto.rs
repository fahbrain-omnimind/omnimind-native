// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! PyO3 bindings for the `omnimind-integration-loop` Kuramoto gear:
//! `SovereignKuramotoSolver` (hyper-Kuramoto + INRC + psychoanalytic coupling),
//! `PsychoanalyticLIF`/`PsychoanalyticLIFBatch` (neutrosophic threshold LIF),
//! and `HopfBifurcationMonitor` (power-iteration spectral radius + regime).
//!
//! Python-side consumer: `src/kernel/sovereign_kuramoto/__init__.py`, which
//! tries `omnimind_native` first, then the legacy `omnimind_sovereign_kuramoto`
//! cdylib, then the NumPy fallback — same public API in all three tiers.

use ndarray::{Array1, Array2};
use omnimind_integration_loop::kuramoto::{
    HopfBifurcationMonitor, PsychoanalyticLif, PsychoanalyticLifBatch, SovereignKuramotoSolver,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

fn check_square(len: usize, n: usize, what: &str) -> PyResult<()> {
    if len != n * n {
        return Err(PyValueError::new_err(format!(
            "{what} length mismatch: got {len}, expected {}",
            n * n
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
        check_len(initial_phases.len(), n, "initial_phases")?;
        check_square(coupling_flat.len(), n, "coupling_flat")?;
        Ok(Self {
            inner: SovereignKuramotoSolver::new(omega, coupling_flat, initial_phases, noise_amp),
        })
    }

    fn set_geometry(&mut self, w_flat: Vec<f64>, sigma_g: f64) -> PyResult<()> {
        check_square(w_flat.len(), self.inner.n, "geometry matrix")?;
        self.inner.set_geometry(w_flat, sigma_g);
        Ok(())
    }

    fn set_psychoanalytic(&mut self, psi_flat: Vec<f64>, sigma_psi: f64) -> PyResult<()> {
        check_square(psi_flat.len(), self.inner.n, "psychoanalytic matrix")?;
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
        for &(i, j, k) in &edges {
            if i >= self.inner.n || j >= self.inner.n || k >= self.inner.n {
                return Err(PyValueError::new_err("hyperedge index out of bounds"));
            }
        }
        self.inner.set_hypergraph(edges, weights, k_hyper);
        Ok(())
    }

    fn set_inrc_field_pressure(&mut self, f: f64) {
        self.inner.set_inrc_field_pressure(f);
    }

    #[pyo3(signature = (dt, seed=0))]
    fn step(&mut self, dt: f64, seed: u64) -> f64 {
        self.inner.step(dt, seed)
    }

    #[pyo3(signature = (n_steps, dt, seed=0))]
    fn run(&mut self, n_steps: usize, dt: f64, seed: u64) -> Vec<f64> {
        self.inner.run(n_steps, dt, seed)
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
        self.inner.set_phases(phases);
        Ok(())
    }

    fn set_coupling(&mut self, coupling_flat: Vec<f64>) -> PyResult<()> {
        check_square(coupling_flat.len(), self.inner.n, "coupling")?;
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
    ) -> Self {
        Self {
            inner: PsychoanalyticLif::new(
                v_rest,
                v_reset,
                v_threshold,
                refractory_period,
                leak_rate,
            ),
        }
    }

    fn set_neutrosophic(&mut self, t: f64, i: f64, f: f64) {
        self.inner.set_neutrosophic(t, i, f);
    }

    fn dynamic_threshold(&self) -> f64 {
        self.inner.dynamic_threshold()
    }

    fn dynamic_reset(&self) -> f64 {
        self.inner.dynamic_reset()
    }

    fn step(&mut self, input_current: f64) -> f64 {
        self.inner.step(input_current)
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
    ) -> Self {
        Self {
            inner: PsychoanalyticLifBatch::new(n, v_rest, v_reset, v_threshold, refractory, leak),
        }
    }

    fn set_neutrosophic_batch(&mut self, triples: Vec<(f64, f64, f64)>) -> PyResult<()> {
        check_len(triples.len(), self.inner.neurons.len(), "triples")?;
        self.inner.set_neutrosophic_batch(&triples);
        Ok(())
    }

    fn step_batch(&mut self, inputs: Vec<f64>) -> PyResult<Vec<f64>> {
        check_len(inputs.len(), self.inner.neurons.len(), "inputs")?;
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
    fn new(n: usize) -> Self {
        Self {
            inner: HopfBifurcationMonitor::new(n),
            n,
        }
    }

    fn spectral_radius(&self, w_flat: Vec<f64>, state: Vec<f64>) -> PyResult<f64> {
        check_square(w_flat.len(), self.n, "w_flat")?;
        check_len(state.len(), self.n, "state")?;
        let w = Array2::from_shape_vec((self.n, self.n), w_flat)
            .map_err(|e| PyValueError::new_err(format!("w_flat reshape failed: {e}")))?;
        let s = Array1::from_vec(state);
        Ok(self.inner.spectral_radius(&w, &s))
    }

    fn update(&mut self, w_flat: Vec<f64>, state: Vec<f64>) -> PyResult<(String, f64)> {
        check_square(w_flat.len(), self.n, "w_flat")?;
        check_len(state.len(), self.n, "state")?;
        let w = Array2::from_shape_vec((self.n, self.n), w_flat)
            .map_err(|e| PyValueError::new_err(format!("w_flat reshape failed: {e}")))?;
        let s = Array1::from_vec(state);
        let (regime, sr) = self.inner.update(&w, &s);
        Ok((regime.as_str().to_string(), sr))
    }

    fn classify_regime(&self, spectral_radius: f64) -> String {
        self.inner
            .classify_regime(spectral_radius)
            .as_str()
            .to_string()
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
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PySovereignKuramotoSolver>()?;
    m.add_class::<PyPsychoanalyticLif>()?;
    m.add_class::<PyPsychoanalyticLifBatch>()?;
    m.add_class::<PyHopfBifurcationMonitor>()?;
    Ok(())
}
