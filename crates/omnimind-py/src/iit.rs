// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Bindings PyO3 do crate `omnimind-iit` (Φ*/Φ_G gaussianos com MIP).
//!
//! Nomes DIFENTES dos exports já existentes (`gaussian_phi_star`,
//! `oizumi_phi_star` de `omnimind-bayesian`) para não colidir: aqui o motor
//! localiza a MIP e devolve o resultado completo, com paridade verificada
//! contra `scripts/mesh/mesh_continuous_phi.py` em `omnimind-iit` (teste
//! `gaussian_phi_parity.rs`).

use nalgebra::DMatrix;
use omnimind_iit::{
    cholesky_logdet as rs_logdet, compute_gaussian_phi_star as rs_compute, GaussianPhiStarConfig,
    PhiStarMethod,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

/// Φ*/Φ_G gaussianos sobre uma série temporal (T × D, row-major), com MIP.
///
/// `method`: "brute_force" | "spectral" | "auto" (mesma semântica do Python).
/// PyO3 binding mirroring the Python IIT API; the long signature is intentional.
#[allow(clippy::too_many_arguments)]
#[pyfunction]
#[pyo3(signature = (series_flat, t_steps, n_channels, tau=1, reg=1e-8, method="auto", max_exact_dim=10))]
fn iit_gaussian_phi_star<'py>(
    py: Python<'py>,
    series_flat: Vec<f64>,
    t_steps: usize,
    n_channels: usize,
    tau: usize,
    reg: f64,
    method: &str,
    max_exact_dim: usize,
) -> PyResult<Bound<'py, PyDict>> {
    if t_steps == 0 || n_channels == 0 {
        return Err(PyValueError::new_err("empty series"));
    }
    if series_flat.len() != t_steps * n_channels {
        return Err(PyValueError::new_err(format!(
            "series_flat tem {} elementos, esperado {} (= {}x{})",
            series_flat.len(),
            t_steps * n_channels,
            t_steps,
            n_channels
        )));
    }
    let x = DMatrix::from_row_slice(t_steps, n_channels, &series_flat);
    let method_enum = match method {
        "brute_force" => PhiStarMethod::BruteForce,
        "spectral" => PhiStarMethod::Spectral,
        "auto" => PhiStarMethod::Auto,
        other => {
            return Err(PyValueError::new_err(format!(
                "method inválido: {other} (use brute_force|spectral|auto)"
            )))
        }
    };
    let cfg = GaussianPhiStarConfig {
        tau,
        reg,
        method: method_enum,
        max_exact_dim,
    };
    let res = rs_compute(&x, &cfg)
        .map_err(|e| PyValueError::new_err(format!("iit_gaussian_phi_star: {e}")))?;

    let d = PyDict::new(py);
    d.set_item("phi_star", res.phi_star)?;
    d.set_item("phi_star_normalized", res.phi_star_normalized)?;
    d.set_item("mutual_information_full", res.mutual_information_full)?;
    d.set_item("n_variables", res.n_variables)?;
    d.set_item("n_samples", res.n_samples)?;
    d.set_item("lag", res.lag)?;
    d.set_item("partitions_evaluated", res.partitions_evaluated)?;
    d.set_item("bisection_method", res.bisection_method)?;
    d.set_item("spectral_lambda_2", res.spectral_lambda_2)?;
    d.set_item("reg_used", res.reg_used)?;
    d.set_item("sigma_00_cond", res.sigma_00_cond)?;
    d.set_item("gershgorin_bound", res.gershgorin_bound)?;
    d.set_item("var1_spectral_radius", res.var1_spectral_radius)?;
    d.set_item("var1_stationary", res.var1_stationary)?;
    let mip = PyDict::new(py);
    mip.set_item("m1_indices", res.mip.m1_indices.clone())?;
    mip.set_item("m2_indices", res.mip.m2_indices.clone())?;
    mip.set_item("phi", res.mip.phi)?;
    mip.set_item("phi_normalized", res.mip.phi_normalized)?;
    mip.set_item("K_p", res.mip.k_p)?;
    d.set_item("mip", mip)?;
    let parts: Vec<Bound<'py, PyDict>> = res
        .all_partitions
        .iter()
        .map(|p| {
            let pd = PyDict::new(py);
            pd.set_item("m1_indices", p.m1_indices.clone())?;
            pd.set_item("m2_indices", p.m2_indices.clone())?;
            pd.set_item("phi", p.phi)?;
            pd.set_item("phi_normalized", p.phi_normalized)?;
            pd.set_item("K_p", p.k_p)?;
            Ok(pd)
        })
        .collect::<PyResult<Vec<_>>>()?;
    d.set_item("all_partitions", parts)?;
    Ok(d)
}

/// ln|Cov| com regularização (Cholesky + fallback autovalores) — utilidade
/// exposta para depuração de paridade.
#[pyfunction]
#[pyo3(signature = (cov_flat, dim, reg=1e-9))]
fn iit_cholesky_logdet(cov_flat: Vec<f64>, dim: usize, reg: f64) -> PyResult<f64> {
    if dim == 0 || cov_flat.len() != dim * dim {
        return Err(PyValueError::new_err(format!(
            "cov_flat tem {} elementos, esperado {} (= {dim}x{dim})",
            cov_flat.len(),
            dim * dim
        )));
    }
    let cov = DMatrix::from_row_slice(dim, dim, &cov_flat);
    Ok(rs_logdet(&cov, reg))
}

pub fn register(m: &Bound<'_, pyo3::types::PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(iit_gaussian_phi_star, m)?)?;
    m.add_function(wrap_pyfunction!(iit_cholesky_logdet, m)?)?;
    Ok(())
}
