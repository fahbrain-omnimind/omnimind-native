// SPDX-License-Identifier: Apache-2.0
//! PyO3 bindings exposing `omnimind_native` to Python 3.13+.

use omnimind_affect::{
    diagnose_panksepp_7 as rs_diagnose_panksepp_7, normalize_affect_frame_28d,
    soler_passion_verdict as rs_soler_passion_verdict,
    soler_product_neg_third as rs_soler_product_neg_third, PsychoAffectiveTrytes,
};
use omnimind_bayesian::{
    bayesian_risk_decide, compute_exact_elbo, compute_gaussian_phi_star, compute_granger_var1,
    compute_laplace_evidence, compute_oizumi_phi_star, normalize_embedding_and_variance,
};
use omnimind_consciousness::{
    analyze_vector_complexity, calibrate_temperature_scaling,
    compute_expected_calibration_error, compute_polyphonic_federation_coherence,
    compute_realization_metrics, convert_phi_unit_value, cv_pct, cv_pct_log,
    normalize_phi_unit_aware, validate_calibration_gate, validate_external_phi_source,
    PotencyBoot, RunningNormalizer, RunningStats, SharedWorkspaceCore, WriterBandSample,
};
use omnimind_septenary::{CycleType, ParallelSeptenaryNavigator, SeptenaryNavigator};
#[cfg(feature = "host-runtime")]
use omnimind_shm::{
    parse_omnihot1_slice, read_omnihot1_file, DEFAULT_HOT_MAX_BYTES, DEFAULT_HOT_OFFSET,
};
use omnimind_ternary::{
    decode_f32_to_trits, diagnose_15_sectors, diagnose_7_channels, encode_trits_to_f32, Trit,
    Tryte,
};
#[cfg(feature = "host-runtime")]
use omnimind_vector::{
    topk_cosine_f32, topk_ternary_quantized, ParquetVectorStore, TernaryIndex, VectorRecord,
};
#[cfg(feature = "host-runtime")]
use omnimind_integration_loop::{IntegrationLoop, IntegrationLoopConfig};
#[cfg(feature = "host-runtime")]
use omnimind_workspace_core::{CriticalSinkReader, SharedWorkspace, WorkspaceConfig};
use omnimind_kernel_core::transatlantic::{
    borisov_alma_profile, borisov_permutation_null_test, TransatlanticWeaver,
    COMET_MOLECULAR_GRAMMAR, D15_FACES,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;
#[cfg(feature = "host-runtime")]
use std::collections::HashMap;
#[cfg(feature = "host-runtime")]
use std::path::PathBuf;
#[cfg(feature = "host-runtime")]
use std::sync::Arc;

mod belief;
mod iit;
mod kernel_compute;
mod kernel_freud10d;
mod kernel_kuramoto;
mod kernel_shadow;
mod spiking;

fn parse_trits(vals: &[i8]) -> PyResult<Vec<Trit>> {
    vals.iter()
        .map(|&v| {
            Trit::from_i8(v).ok_or_else(|| PyValueError::new_err(format!("Invalid trit: {v}")))
        })
        .collect()
}

/// Kleene AND over two trit arrays (`-1`, `0`, `+1`).
#[pyfunction]
fn kleene_and(a: Vec<i8>, b: Vec<i8>) -> PyResult<Vec<i8>> {
    if a.len() != b.len() {
        return Err(PyValueError::new_err("Length mismatch"));
    }
    let ta = parse_trits(&a)?;
    let tb = parse_trits(&b)?;
    Ok(ta
        .into_iter()
        .zip(tb)
        .map(|(x, y)| x.k_and(y).as_i8())
        .collect())
}

/// Kleene OR over two trit arrays (`-1`, `0`, `+1`).
#[pyfunction]
fn kleene_or(a: Vec<i8>, b: Vec<i8>) -> PyResult<Vec<i8>> {
    if a.len() != b.len() {
        return Err(PyValueError::new_err("Length mismatch"));
    }
    let ta = parse_trits(&a)?;
    let tb = parse_trits(&b)?;
    Ok(ta
        .into_iter()
        .zip(tb)
        .map(|(x, y)| x.k_or(y).as_i8())
        .collect())
}

/// Encodes an integer in `[-364, 364]` into a 6-trit list (LSB first).
#[pyfunction]
fn tryte_from_int(val: i16) -> PyResult<Vec<i8>> {
    let t = Tryte::from_i16(val)
        .ok_or_else(|| PyValueError::new_err("Value out of tryte range [-364, 364]"))?;
    Ok(t.to_trits().into_iter().map(|x| x.as_i8()).collect())
}

/// Decodes a 6-trit list (LSB first) into an integer in `[-364, 364]`.
#[pyfunction]
fn tryte_to_int(trits: Vec<i8>) -> PyResult<i16> {
    if trits.len() != 6 {
        return Err(PyValueError::new_err("Tryte requires exactly 6 trits"));
    }
    let parsed = parse_trits(&trits)?;
    let arr: [Trit; 6] = parsed
        .try_into()
        .map_err(|_| PyValueError::new_err("Tryte requires 6 trits"))?;
    Ok(Tryte::from_trits(arr).to_i16())
}

/// Encodes trits (`-1`, `0`, `+1`) into a `float32[target_dim]` membrane embedding.
#[pyfunction]
#[pyo3(signature = (trits, target_dim, l2_normalize=true))]
fn encode_trits_membrane(trits: Vec<i8>, target_dim: usize, l2_normalize: bool) -> PyResult<Vec<f32>> {
    let parsed = parse_trits(&trits)?;
    Ok(encode_trits_to_f32(&parsed, target_dim, l2_normalize))
}

/// Quantizes a `float32` membrane embedding back into trits (`-1`, `0`, `+1`).
#[pyfunction]
#[pyo3(signature = (embedding, threshold=0.2))]
fn decode_membrane_to_trits(embedding: Vec<f32>, threshold: f32) -> Vec<i8> {
    decode_f32_to_trits(&embedding, threshold)
        .into_iter()
        .map(|t| t.as_i8())
        .collect()
}

/// Hamming `[7, 4, 3]` syndrome check over 7 boolean fault flags.
/// Returns `(syndrome, faulty_channel_or_None)`.
#[pyfunction]
fn diagnose_hamming_7(faults: Vec<bool>) -> PyResult<(u8, Option<usize>)> {
    let arr: [bool; 7] = faults
        .try_into()
        .map_err(|_| PyValueError::new_err("Expected exactly 7 channel flags"))?;
    let diag = diagnose_7_channels(&arr);
    Ok((diag.syndrome, diag.faulty_channel))
}

/// Hamming `[15, 11, 3]` syndrome check over 15 boolean sector fault flags.
/// Returns `(syndrome, faulty_sector_or_None)`.
#[pyfunction]
fn diagnose_hamming_15(faults: Vec<bool>) -> PyResult<(u8, Option<usize>)> {
    let arr: [bool; 15] = faults
        .try_into()
        .map_err(|_| PyValueError::new_err("Expected exactly 15 sector flags"))?;
    let diag = diagnose_15_sectors(&arr);
    Ok((diag.syndrome, diag.faulty_sector_or_none()))
}

trait FaultyHelper {
    fn faulty_sector_or_none(&self) -> Option<usize>;
}
impl FaultyHelper for omnimind_ternary::SyndromeDiagnosis {
    fn faulty_sector_or_none(&self) -> Option<usize> {
        self.faulty_channel
    }
}

/// Computes exact normalized ELBO + breakdown dict (`expected_recon_nll`, `likelihood_norm_const`, `kl_to_prior`, `elbo`, `neg_elbo`).
/// PyO3 binding mirroring the Python ELBO API; the long signature is intentional.
#[allow(clippy::too_many_arguments)]
#[pyfunction]
#[pyo3(signature = (x, w_flat, b, mu, sigma, tau_x=1.0, lambda_p=1.0))]
fn exact_elbo<'py>(
    py: Python<'py>,
    x: Vec<f64>,
    w_flat: Vec<f64>,
    b: Vec<f64>,
    mu: Vec<f64>,
    sigma: Vec<f64>,
    tau_x: f64,
    lambda_p: f64,
) -> PyResult<Bound<'py, PyDict>> {
    let res = compute_exact_elbo(&x, &w_flat, &b, &mu, &sigma, tau_x, lambda_p)
        .ok_or_else(|| PyValueError::new_err("Invalid dimensions or non-positive tau_x/lambda_p"))?;
    let dict = PyDict::new(py);
    dict.set_item("expected_recon_nll", res.expected_recon_nll)?;
    dict.set_item("likelihood_norm_const", res.likelihood_norm_const)?;
    dict.set_item("kl_to_prior", res.kl_to_prior)?;
    dict.set_item("elbo", res.elbo)?;
    dict.set_item("neg_elbo", res.neg_elbo)?;
    Ok(dict)
}

/// Normalizes an embedding to `target_dim` and returns `(embedding, variance)`.
#[pyfunction]
fn workspace_normalize_embedding(embedding: Vec<f32>, target_dim: usize) -> (Vec<f32>, f32) {
    normalize_embedding_and_variance(&embedding, target_dim)
}

/// Computes exact marginal log-evidence `log p(x)` and `mu_map` in `O(K^3 + D*K^2)`.
#[pyfunction]
#[pyo3(signature = (x, w_flat, b, tau_x=1.0, lambda_p=1.0))]
fn laplace_evidence<'py>(
    py: Python<'py>,
    x: Vec<f64>,
    w_flat: Vec<f64>,
    b: Vec<f64>,
    tau_x: f64,
    lambda_p: f64,
) -> PyResult<Bound<'py, PyDict>> {
    let res = compute_laplace_evidence(&x, &w_flat, &b, tau_x, lambda_p)
        .ok_or_else(|| PyValueError::new_err("Invalid dimensions or non-positive tau_x/lambda_p"))?;
    let d = PyDict::new(py);
    d.set_item("log_evidence_exact", res.log_evidence_exact)?;
    d.set_item("log_det_c", res.log_det_c)?;
    d.set_item("quad_form", res.quad_form)?;
    d.set_item("mu_map", res.mu_map)?;
    Ok(d)
}

/// Action-dependent Bayesian risk decision returning `(best_action, margin, risks)`.
#[pyfunction]
fn risk_decide(
    base_risks: Vec<f64>,
    risk_aversions: Vec<f64>,
    sigma: Vec<f64>,
    latent_sensitivities: Vec<f64>,
) -> PyResult<(usize, f64, Vec<f64>)> {
    let res = bayesian_risk_decide(&base_risks, &risk_aversions, &sigma, &latent_sensitivities)
        .ok_or_else(|| PyValueError::new_err("Invalid risk/sigma array lengths"))?;
    Ok((res.best_action, res.margin, res.risks))
}

/// Computes Gaussian Phi* (multi-information) from a row-major covariance matrix.
#[pyfunction]
#[pyo3(signature = (cov_flat, dim, ridge=1e-9))]
fn gaussian_phi_star(cov_flat: Vec<f64>, dim: usize, ridge: f64) -> PyResult<f64> {
    compute_gaussian_phi_star(&cov_flat, dim, ridge)
        .ok_or_else(|| PyValueError::new_err("Invalid or non-SPD covariance matrix"))
}

/// Computes VAR(1) Granger causality `src -> dst` returning `(log_ratio, f_stat, p_value)`.
#[pyfunction]
fn granger_var1(
    series_flat: Vec<f64>,
    t_steps: usize,
    n_channels: usize,
    src: usize,
    dst: usize,
) -> PyResult<(f64, f64, f64)> {
    let res = compute_granger_var1(&series_flat, t_steps, n_channels, src, dst)
        .ok_or_else(|| PyValueError::new_err("Invalid VAR(1) Granger inputs"))?;
    Ok((res.log_ratio, res.f_stat, res.p_value))
}

/// Computes Oizumi (2016) geometric Φ* via VAR(1) residual covariance + MIP bipartition.
#[pyfunction]
#[pyo3(signature = (series_flat, t_steps, n_channels, ridge=1e-6))]
fn oizumi_phi_star(
    series_flat: Vec<f64>,
    t_steps: usize,
    n_channels: usize,
    ridge: f64,
) -> PyResult<f64> {
    compute_oizumi_phi_star(&series_flat, t_steps, n_channels, ridge)
        .ok_or_else(|| PyValueError::new_err("Invalid series or non-SPD residual covariance"))
}

/// Vectorized batch `ParallelSeptenaryNavigator` backed by Rust.
#[pyclass(name = "ParallelSeptenaryNavigator")]
struct PyParallelSeptenaryNavigator {
    inner: ParallelSeptenaryNavigator,
}

#[pymethods]
impl PyParallelSeptenaryNavigator {
    #[new]
    #[pyo3(signature = (batch_size=20, base_seed=0x5E97E4A21337CAFE))]
    fn new(batch_size: usize, base_seed: u64) -> Self {
        Self {
            inner: ParallelSeptenaryNavigator::new(batch_size, base_seed),
        }
    }

    #[pyo3(signature = (input_signals=None))]
    fn run_parallel_cycle(&mut self, input_signals: Option<Vec<f64>>) -> Vec<String> {
        let sigs = input_signals.unwrap_or_default();
        self.inner
            .run_parallel_cycle(&sigs)
            .into_iter()
            .map(|r| r.action.as_str().to_string())
            .collect()
    }

    #[pyo3(signature = (target_dim=64))]
    fn to_membrane_batch(&self, target_dim: usize) -> Vec<f32> {
        self.inner.to_membrane_batch(target_dim)
    }
}

/// Shadow-substrate `SeptenaryNavigator` (`3+4=7`) backed by Rust.
#[pyclass(name = "SeptenaryNavigator")]
struct PySeptenaryNavigator {
    inner: SeptenaryNavigator,
}

#[pymethods]
impl PySeptenaryNavigator {
    #[new]
    #[pyo3(signature = (seed=0x5E97E4A21337CAFE))]
    fn new(seed: u64) -> Self {
        Self {
            inner: SeptenaryNavigator::new(seed),
        }
    }

    #[pyo3(signature = (input_signal=0.0, draw=None))]
    fn run_cycle<'py>(
        &mut self,
        py: Python<'py>,
        input_signal: f64,
        draw: Option<f64>,
    ) -> PyResult<Bound<'py, PyDict>> {
        let res = match draw {
            Some(u) => self.inner.run_cycle_with_draw(input_signal, u),
            None => self.inner.run_cycle(input_signal),
        };
        let cycle_type_str = match res.cycle_type {
            CycleType::Micro => "MICRO",
            CycleType::Meso => "MESO (Session)",
            CycleType::Macro => "MACRO (Recalibration)",
        };
        let d = PyDict::new(py);
        d.set_item("cycle", res.cycle)?;
        d.set_item("type", cycle_type_str)?;
        d.set_item("action", res.action.as_str())?;
        d.set_item("rsi_state", res.rsi_abs.to_vec())?;
        d.set_item("thermo_state", res.thermo_abs.to_vec())?;
        Ok(d)
    }

    #[pyo3(signature = (target_dim=64))]
    fn to_membrane_embedding(&self, target_dim: usize) -> Vec<f32> {
        self.inner.to_membrane_embedding(target_dim)
    }

    #[pyo3(signature = (deadzone=0.1))]
    fn to_ternary_shadow(&self, deadzone: f64) -> Vec<i8> {
        self.inner
            .to_ternary_shadow(deadzone)
            .into_iter()
            .map(|t| t.as_i8())
            .collect()
    }

    #[pyo3(signature = (target_dim=64, deadzone=0.1))]
    fn to_ternary_membrane(&self, target_dim: usize, deadzone: f64) -> Vec<f32> {
        self.inner.to_ternary_membrane(target_dim, deadzone)
    }
}

/// Top-K cosine similarity search over flat row-major `corpus_flat` (`n * dim` f32 values).
#[cfg(feature = "host-runtime")]
#[pyfunction]
fn topk_cosine_search(
    query: Vec<f32>,
    corpus_flat: Vec<f32>,
    dim: usize,
    k: usize,
) -> Vec<(usize, f32)> {
    topk_cosine_f32(&query, &corpus_flat, dim, k)
}

/// Top-K ternary-quantized cosine search over flat row-major `corpus_flat`.
#[cfg(feature = "host-runtime")]
#[pyfunction]
#[pyo3(signature = (query, corpus_flat, dim, k, threshold=0.2))]
fn topk_ternary_search(
    query: Vec<f32>,
    corpus_flat: Vec<f32>,
    dim: usize,
    k: usize,
    threshold: f32,
) -> Vec<(usize, f32)> {
    topk_ternary_quantized(&query, &corpus_flat, dim, k, threshold)
}

/// Parses and verifies an `OMNIHOT1` binary frame from bytes, returning `(cycle, module_count, sha256, payload_json_str)`.
#[cfg(feature = "host-runtime")]
#[pyfunction]
fn parse_omnihot1_bytes(raw: &[u8]) -> PyResult<(Option<u64>, Option<usize>, String, String)> {
    let snap = parse_omnihot1_slice(raw)
        .map_err(|e| PyValueError::new_err(format!("OMNIHOT1 parse error: {e}")))?;
    Ok((
        snap.header.cycle,
        snap.header.module_count,
        snap.payload_sha256,
        snap.payload_json.to_string(),
    ))
}

/// Strictly read-only `OMNIHOT1` shared-memory file reader (`mmap` + SHA-256 + gzip).
#[cfg(feature = "host-runtime")]
#[pyfunction]
#[pyo3(signature = (path, offset=DEFAULT_HOT_OFFSET, max_bytes=DEFAULT_HOT_MAX_BYTES))]
fn read_omnihot1_snapshot(
    path: String,
    offset: usize,
    max_bytes: usize,
) -> PyResult<(Option<u64>, Option<usize>, String, String)> {
    let snap = read_omnihot1_file(&path, offset, max_bytes)
        .map_err(|e| PyValueError::new_err(format!("OMNIHOT1 read error: {e}")))?;
    Ok((
        snap.header.cycle,
        snap.header.module_count,
        snap.payload_sha256,
        snap.payload_json.to_string(),
    ))
}

/// Pre-quantized ternary vector index for fast repeated top-K queries over `N x dim` corpora.
#[cfg(feature = "host-runtime")]
#[pyclass(name = "TernaryIndex")]
struct PyTernaryIndex {
    inner: TernaryIndex,
}

#[cfg(feature = "host-runtime")]
#[pymethods]
impl PyTernaryIndex {
    #[new]
    #[pyo3(signature = (corpus_flat, dim, threshold=0.03))]
    fn new(corpus_flat: Vec<f32>, dim: usize, threshold: f32) -> PyResult<Self> {
        let inner = TernaryIndex::from_f32_corpus(&corpus_flat, dim, threshold)
            .ok_or_else(|| PyValueError::new_err("Invalid corpus_flat length or dim == 0"))?;
        Ok(Self { inner })
    }

    fn __len__(&self) -> usize {
        self.inner.len()
    }

    fn search(&self, query: Vec<f32>, k: usize) -> Vec<(usize, f32)> {
        self.inner.search(&query, k)
    }
}

/// Unit-aware `phi` normalization (never infers unit from magnitude).
#[pyfunction]
#[pyo3(signature = (value, unit, scale_bound=15.0))]
fn phi_normalize_unit_aware(value: f64, unit: &str, scale_bound: f64) -> PyResult<f64> {
    normalize_phi_unit_aware(value, unit, scale_bound)
        .ok_or_else(|| PyValueError::new_err(format!("Unsupported unit or invalid bound: {unit}")))
}

/// Computes Shannon entropy (bits), normalized entropy, and active ratio for an embedding.
#[pyfunction]
#[pyo3(signature = (embedding, active_threshold=0.05))]
fn vector_complexity(embedding: Vec<f32>, active_threshold: f32) -> (f64, f64, f64) {
    let m = analyze_vector_complexity(&embedding, active_threshold);
    (m.shannon_entropy_bits, m.normalized_entropy, m.active_ratio)
}

/// Computes `(meaning_density, production_entropy, negative_synergy, realization_factor)`.
#[pyfunction]
#[pyo3(signature = (r2_values, module_counts, n_modules, clamp_density=true))]
fn realization_metrics(
    r2_values: Vec<f64>,
    module_counts: Vec<u64>,
    n_modules: usize,
    clamp_density: bool,
) -> (f64, f64, f64, f64) {
    let m = compute_realization_metrics(&r2_values, &module_counts, n_modules, clamp_density);
    (
        m.meaning_density,
        m.production_entropy,
        m.negative_synergy,
        m.realization_factor,
    )
}

/// Fits scalar temperature `T > 0` via 48-point log-grid + 30-step golden-section search.
#[pyfunction]
#[pyo3(signature = (logits_or_probs, outcomes, are_logits=true, t_min=0.1, t_max=10.0))]
fn temperature_scaling(
    logits_or_probs: Vec<f64>,
    outcomes: Vec<f64>,
    are_logits: bool,
    t_min: f64,
    t_max: f64,
) -> PyResult<(f64, Vec<f64>)> {
    calibrate_temperature_scaling(&logits_or_probs, &outcomes, are_logits, t_min, t_max)
        .ok_or_else(|| PyValueError::new_err("Invalid temperature_scaling inputs"))
}

/// Population coefficient of variation in percent (`cv_pct`).
#[pyfunction]
fn potency_cv_pct(values: Vec<f64>) -> f64 {
    cv_pct(&values)
}

/// Log-space coefficient of variation in percent (`cv_pct_log`).
#[pyfunction]
fn potency_cv_pct_log(values: Vec<f64>) -> f64 {
    cv_pct_log(&values)
}

/// Computes Expected Calibration Error (ECE) over equal-width bins (`phi_envelope.py`).
#[pyfunction]
#[pyo3(signature = (confidences, outcomes, n_bins=10))]
fn expected_calibration_error(
    confidences: Vec<f64>,
    outcomes: Vec<f64>,
    n_bins: usize,
) -> PyResult<f64> {
    compute_expected_calibration_error(&confidences, &outcomes, n_bins)
        .ok_or_else(|| PyValueError::new_err("Invalid ECE inputs"))
}

/// Validates empirical confidence calibration against `ECE < ece_threshold` (`phi_envelope.py`).
#[pyfunction]
#[pyo3(signature = (confidences, outcomes, ece_threshold=0.05, n_bins=10, apply_temperature_scaling=false, are_logits=false))]
fn calibration_gate<'py>(
    py: Python<'py>,
    confidences: Vec<f64>,
    outcomes: Vec<f64>,
    ece_threshold: f64,
    n_bins: usize,
    apply_temperature_scaling: bool,
    are_logits: bool,
) -> PyResult<Bound<'py, PyDict>> {
    let rep = validate_calibration_gate(
        &confidences,
        &outcomes,
        ece_threshold,
        n_bins,
        apply_temperature_scaling,
        are_logits,
    )
    .ok_or_else(|| PyValueError::new_err("Invalid calibration_gate inputs"))?;
    let d = PyDict::new(py);
    d.set_item("ece", rep.ece)?;
    d.set_item("brier_score", rep.brier_score)?;
    d.set_item("max_calibration_error", rep.max_calibration_error)?;
    d.set_item("n_samples", rep.n_samples)?;
    d.set_item("n_bins", rep.n_bins)?;
    d.set_item("temperature", rep.temperature)?;
    d.set_item("threshold", rep.threshold)?;
    d.set_item("passed", rep.passed)?;
    Ok(d)
}

/// Converts a metric value purely by declared unit (`phi_envelope.py::convert_phi_unit`).
#[pyfunction]
#[pyo3(signature = (value, src_unit, target_unit, scale_bound=None))]
fn convert_phi_unit(
    value: f64,
    src_unit: &str,
    target_unit: &str,
    scale_bound: Option<f64>,
) -> PyResult<f64> {
    convert_phi_unit_value(value, src_unit, target_unit, scale_bound)
        .map_err(PyValueError::new_err)
}

/// Validates external Phi source to prevent L1/L2 self-reingestion loops (`phi_envelope.py`).
#[pyfunction]
#[pyo3(signature = (payload_producer, payload_generation, consumer_id, last_seen_generation=None))]
fn validate_phi_source(
    payload_producer: Option<String>,
    payload_generation: Option<String>,
    consumer_id: String,
    last_seen_generation: Option<String>,
) -> (bool, String) {
    let (ok, reason) = validate_external_phi_source(
        payload_producer.as_deref(),
        payload_generation.as_deref(),
        &consumer_id,
        last_seen_generation.as_deref(),
    );
    (ok, reason.to_string())
}

/// Multi-Domainal `PotencyBoot` exposed to Python (`potency_boot.py`).
#[pyclass(name = "PotencyBoot")]
struct PyPotencyBoot {
    inner: PotencyBoot,
}

#[pymethods]
impl PyPotencyBoot {
    #[new]
    #[pyo3(signature = (enabled=false, alpha=0.15, target_cv=10.0, warmup_steps=100))]
    fn new(enabled: bool, alpha: f64, target_cv: f64, warmup_steps: u64) -> Self {
        Self {
            inner: PotencyBoot::new(enabled, alpha, target_cv, warmup_steps),
        }
    }

    fn step(&mut self) {
        self.inner.step();
    }

    fn reset(&mut self) {
        self.inner.reset();
    }

    #[getter]
    fn enabled(&self) -> bool {
        self.inner.enabled
    }

    #[getter]
    fn is_warmed_up(&self) -> bool {
        self.inner.is_warmed_up()
    }

    #[getter]
    fn step_count(&self) -> u64 {
        self.inner.step_count
    }

    #[pyo3(signature = (sector_weights, alpha=None))]
    fn boost_d15(
        &self,
        sector_weights: std::collections::HashMap<u32, f64>,
        alpha: Option<f64>,
    ) -> std::collections::HashMap<u32, f64> {
        self.inner.boost_d15(&sector_weights, alpha)
    }

    #[pyo3(signature = (sector_weights, alpha=None))]
    fn boost_d15_log(
        &self,
        sector_weights: std::collections::HashMap<u32, f64>,
        alpha: Option<f64>,
    ) -> std::collections::HashMap<u32, f64> {
        self.inner.boost_d15_log(&sector_weights, alpha)
    }

    #[pyo3(signature = (sector_weights, alpha=None))]
    fn compute_expected_cv_reduction(
        &self,
        sector_weights: std::collections::HashMap<u32, f64>,
        alpha: Option<f64>,
    ) -> (f64, f64) {
        self.inner.compute_expected_cv_reduction(&sector_weights, alpha)
    }

    #[pyo3(signature = (sector_weights, target_cv=None))]
    fn auto_alpha(
        &self,
        sector_weights: std::collections::HashMap<u32, f64>,
        target_cv: Option<f64>,
    ) -> (f64, f64) {
        self.inner.auto_alpha(&sector_weights, target_cv)
    }
}

/// Multi-metric `RunningNormalizer` exposed to Python (`running_normalizer.py`).
#[pyclass(name = "RunningNormalizer")]
struct PyRunningNormalizer {
    inner: RunningNormalizer,
}

#[pymethods]
impl PyRunningNormalizer {
    #[new]
    #[pyo3(signature = (warmup=10, clip_z=10.0))]
    fn new(warmup: u64, clip_z: f64) -> Self {
        Self {
            inner: RunningNormalizer::new(warmup, clip_z),
        }
    }

    fn update(&mut self, metric: &str, value: f64) {
        self.inner.update(metric, value);
    }

    fn normalize(&self, metric: &str, value: f64) -> f64 {
        self.inner.normalize(metric, value)
    }

    fn update_and_normalize_01(&mut self, metric: &str, value: f64) -> f64 {
        self.inner.update_and_normalize_01(metric, value)
    }
}

/// Solerian `product_neg_third`: `k_and(a, b, k_not(c))`.
#[pyfunction]
fn soler_product_neg_third(a: i8, b: i8, c: i8) -> PyResult<i8> {
    let ta = Trit::from_i8(a).ok_or_else(|| PyValueError::new_err("Invalid trit a"))?;
    let tb = Trit::from_i8(b).ok_or_else(|| PyValueError::new_err("Invalid trit b"))?;
    let tc = Trit::from_i8(c).ok_or_else(|| PyValueError::new_err("Invalid trit c"))?;
    Ok(rs_soler_product_neg_third(ta, tb, tc).as_i8())
}

/// Solerian passion verdict: `k_and(captured, k_not(didactic))`.
#[pyfunction]
fn soler_passion_verdict(captured: i8, didactic: i8) -> PyResult<i8> {
    let tc = Trit::from_i8(captured).ok_or_else(|| PyValueError::new_err("Invalid trit captured"))?;
    let td = Trit::from_i8(didactic).ok_or_else(|| PyValueError::new_err("Invalid trit didactic"))?;
    Ok(rs_soler_passion_verdict(tc, td).as_i8())
}

/// Hamming `[7,4,3]` syndrome over the 7 Panksepp affective systems.
#[pyfunction]
fn diagnose_panksepp_7(faults: Vec<bool>) -> PyResult<(u8, Option<usize>)> {
    let arr: [bool; 7] = faults
        .try_into()
        .map_err(|_| PyValueError::new_err("Expected 7 Panksepp system flags"))?;
    Ok(rs_diagnose_panksepp_7(&arr))
}

/// Packs 18 basal + 12 Solerian + 6 header trits into 6 trytes and projects to `float32[target_dim]`.
#[pyfunction]
#[pyo3(signature = (basal_18, soler_12, header_6, target_dim=64))]
fn pack_psychoaffective_membrane(
    basal_18: Vec<i8>,
    soler_12: Vec<i8>,
    header_6: Vec<i8>,
    target_dim: usize,
) -> PyResult<Vec<f32>> {
    let b: [Trit; 18] = parse_trits(&basal_18)?
        .try_into()
        .map_err(|_| PyValueError::new_err("Expected 18 basal trits"))?;
    let s: [Trit; 12] = parse_trits(&soler_12)?
        .try_into()
        .map_err(|_| PyValueError::new_err("Expected 12 soler trits"))?;
    let h: [Trit; 6] = parse_trits(&header_6)?
        .try_into()
        .map_err(|_| PyValueError::new_err("Expected 6 header trits"))?;
    Ok(PsychoAffectiveTrytes::pack(&b, &s, &h).to_membrane_embedding(target_dim))
}

/// Normalizes a 28D affect vector to `list[28]` (fixing `rust_fallback_28d` dict-vs-list contract).
#[pyfunction]
fn normalize_affect_28d(raw: Vec<f64>) -> Vec<f64> {
    normalize_affect_frame_28d(&raw)
}

/// `VecDeque`-backed circular `SharedWorkspaceCore` replacing the legacy O(N) C++ stub.
#[pyclass(name = "SharedWorkspaceCore")]
struct PySharedWorkspaceCore {
    inner: SharedWorkspaceCore,
}

#[pymethods]
impl PySharedWorkspaceCore {
    #[new]
    #[pyo3(signature = (embedding_dim=256, max_history=14700))]
    fn new(embedding_dim: usize, max_history: usize) -> Self {
        Self {
            inner: SharedWorkspaceCore::new(embedding_dim, max_history),
        }
    }

    fn write_module(&mut self, module_name: &str, embedding: Vec<f32>, now_epoch: f64, ttl_s: f64) {
        self.inner.write_module(module_name, &embedding, now_epoch, ttl_s);
    }

    fn prune_expired(&mut self, now_epoch: f64) -> usize {
        self.inner.prune_expired(now_epoch)
    }

    fn module_count(&self) -> usize {
        self.inner.modules.len()
    }

    fn history_len(&self) -> usize {
        self.inner.history.len()
    }

    fn get_embedding(&self, module_name: &str) -> Option<Vec<f32>> {
        self.inner.modules.get(module_name).map(|m| m.embedding.clone())
    }
}

/// Computes polyphonic federation coherence over a list of `(is_ecosystem, is_stale, sigma, phi, omega)` tuples.
#[pyfunction]
fn polyphonic_federation_coherence<'py>(
    py: Python<'py>,
    writers: Vec<(bool, bool, f64, f64, f64)>,
) -> PyResult<Bound<'py, PyDict>> {
    let samples: Vec<WriterBandSample> = writers
        .into_iter()
        .map(|(is_ecosystem, is_stale, sigma, phi, omega)| WriterBandSample {
            is_ecosystem,
            is_stale,
            sigma,
            phi,
            omega,
        })
        .collect();
    let res = compute_polyphonic_federation_coherence(&samples);
    let d = PyDict::new(py);
    d.set_item("coherence_full", res.coherence_full)?;
    d.set_item("coherence_sovereign_band", res.coherence_sovereign_band)?;
    d.set_item("writer_count_total", res.writer_count_total)?;
    d.set_item("writer_count_active", res.writer_count_active)?;
    d.set_item("writer_count_stale", res.writer_count_stale)?;
    d.set_item("federation_state", res.federation_state)?;
    Ok(d)
}

/// Canonical Welford `RunningStats` accumulator exposed to Python.
#[pyclass(name = "RunningStats")]
struct PyRunningStats {
    inner: RunningStats,
}

#[pymethods]
impl PyRunningStats {
    #[new]
    #[pyo3(signature = (warmup=10, clip_z=10.0))]
    fn new(warmup: u64, clip_z: f64) -> Self {
        Self {
            inner: RunningStats::new(warmup, clip_z),
        }
    }

    fn update(&mut self, x: f64) {
        self.inner.update(x);
    }

    fn zscore(&self, x: f64) -> f64 {
        self.inner.zscore(x)
    }

    #[getter]
    fn count(&self) -> u64 {
        self.inner.count
    }

    #[getter]
    fn mean(&self) -> f64 {
        self.inner.mean
    }

    #[getter]
    fn std_dev(&self) -> f64 {
        self.inner.std_dev()
    }
}

/// Full Rust `SharedWorkspace` exposed to Python (`omnimind-workspace-core`).
#[cfg(feature = "host-runtime")]
#[pyclass(name = "SharedWorkspace")]
struct PySharedWorkspace {
    inner: Arc<SharedWorkspace>,
}

#[cfg(feature = "host-runtime")]
#[pymethods]
impl PySharedWorkspace {
    #[new]
    #[pyo3(signature = (workspace_dir=None, embedding_dim=256, hot_memory_mirror_enabled=false, producer_id="omnimind_native_py", monitor_dir=None, runtime_config_dir=None))]
    fn new(
        workspace_dir: Option<String>,
        embedding_dim: usize,
        hot_memory_mirror_enabled: bool,
        producer_id: &str,
        monitor_dir: Option<String>,
        runtime_config_dir: Option<String>,
    ) -> Self {
        let mut cfg = WorkspaceConfig::default();
        if let Some(dir) = workspace_dir {
            let p = PathBuf::from(dir);
            cfg.phi_cache_file = p.join("phi_cache.json");
            cfg.phi_cache_sqlite = p.join("phi_cache_runtime.sqlite");
            cfg.phi_cache_audit = p.join("phi_cache_audit.jsonl");
            cfg.workspace_dir = p;
        }
        if let Some(dir) = monitor_dir {
            cfg.set_monitor_dir(PathBuf::from(dir));
        }
        if let Some(dir) = runtime_config_dir {
            cfg.set_runtime_config_dir(PathBuf::from(dir));
        }
        cfg.embedding_dim = embedding_dim;
        cfg.hot_memory_mirror_enabled = hot_memory_mirror_enabled;
        cfg.producer_id = producer_id.to_string();
        Self {
            inner: Arc::new(SharedWorkspace::new(cfg)),
        }
    }

    #[pyo3(signature = (module_name, embedding, metadata_json=None, producer=None, ttl_s=None))]
    fn write_module_state(
        &self,
        module_name: &str,
        embedding: Vec<f32>,
        metadata_json: Option<&str>,
        producer: Option<&str>,
        ttl_s: Option<f64>,
    ) -> PyResult<()> {
        let meta: Option<HashMap<String, serde_json::Value>> = match metadata_json {
            Some(raw) => Some(
                serde_json::from_str(raw)
                    .map_err(|e| PyValueError::new_err(format!("invalid metadata_json: {e}")))?,
            ),
            None => None,
        };
        self.inner
            .write_module_state(module_name, &embedding, meta, producer, None, ttl_s);
        Ok(())
    }

    fn read_module_state(&self, module_name: &str) -> Vec<f32> {
        self.inner.read_module_state(module_name)
    }

    fn get_all_modules(&self) -> Vec<String> {
        self.inner.get_all_modules()
    }

    fn prune_expired_modules(&self) -> usize {
        self.inner.prune_expired_modules()
    }

    #[pyo3(signature = (proc_root=None, write=true, ttl_s=None))]
    fn ingest_kernel_proc_organs(
        &self,
        proc_root: Option<&str>,
        write: bool,
        ttl_s: Option<f64>,
    ) -> PyResult<String> {
        let root_pb = proc_root.map(PathBuf::from);
        let val = self
            .inner
            .ingest_kernel_proc_organs(root_pb.as_deref(), write, ttl_s);
        serde_json::to_string(&val)
            .map_err(|e| PyValueError::new_err(format!("json serialize error: {e}")))
    }

    #[pyo3(signature = (write=true, min_interval_s=5.0))]
    fn ingest_lateral_organs_feedback(&self, write: bool, min_interval_s: f64) -> PyResult<String> {
        let val = self
            .inner
            .ingest_lateral_organs_feedback(write, min_interval_s);
        serde_json::to_string(&val)
            .map_err(|e| PyValueError::new_err(format!("json serialize error: {e}")))
    }

    #[pyo3(signature = (write=true, min_interval_s=15.0))]
    fn synthesize_critical_sinks_feedback(&self, write: bool, min_interval_s: f64) -> PyResult<String> {
        let val = self
            .inner
            .synthesize_critical_sinks_feedback(write, min_interval_s);
        serde_json::to_string(&val)
            .map_err(|e| PyValueError::new_err(format!("json serialize error: {e}")))
    }

    fn calculate_phi(&self) -> PyResult<String> {
        let phi = self.inner.calculate_phi();
        serde_json::to_string(&phi)
            .map_err(|e| PyValueError::new_err(format!("json serialize error: {e}")))
    }

    #[pyo3(signature = (step_id="step", step_content=None, goal=None, delta_value=None, cycle_count=None))]
    fn calculate_consciousness_triad(
        &self,
        step_id: &str,
        step_content: Option<&str>,
        goal: Option<&str>,
        delta_value: Option<f64>,
        cycle_count: Option<u64>,
    ) -> PyResult<String> {
        let triad = self.inner.calculate_consciousness_triad(
            step_id,
            step_content,
            None,
            goal,
            None,
            None,
            None,
            delta_value,
            cycle_count,
        );
        serde_json::to_string(&triad)
            .map_err(|e| PyValueError::new_err(format!("json serialize error: {e}")))
    }

    #[pyo3(signature = (cycle_id=0, ibm_available=false))]
    fn compute_sinthom_emergence(&self, cycle_id: u64, ibm_available: bool) -> PyResult<String> {
        let em = self.inner.compute_sinthom_emergence(cycle_id, ibm_available);
        serde_json::to_string(&em)
            .map_err(|e| PyValueError::new_err(format!("json serialize error: {e}")))
    }

    fn advance_cycle(&self) {
        self.inner.advance_cycle();
    }

    #[getter]
    fn history_len(&self) -> usize {
        self.inner.history.lock().len()
    }
}

/// Full Rust `IntegrationLoop` exposed to Python (`omnimind-integration-loop`).
#[cfg(feature = "host-runtime")]
#[pyclass(name = "IntegrationLoop", unsendable)]
struct PyIntegrationLoop {
    inner: IntegrationLoop,
}

#[cfg(feature = "host-runtime")]
#[pymethods]
impl PyIntegrationLoop {
    #[new]
    #[pyo3(signature = (workspace=None, state_dir=None, federation_dir=None))]
    fn new(
        workspace: Option<&PySharedWorkspace>,
        state_dir: Option<String>,
        federation_dir: Option<String>,
    ) -> Self {
        let mut cfg = IntegrationLoopConfig::default();
        if let Ok(raw) = std::env::var("OMNIMIND_NATIVE_MAX_STANDBY_CYCLES") {
            if let Ok(parsed) = raw.trim().parse::<u64>() {
                cfg.max_standby_cycles = parsed;
            }
        }
        if let Some(sd) = state_dir {
            cfg.state_dir = PathBuf::from(sd);
        }
        if let Some(fd) = federation_dir {
            let base = PathBuf::from(fd);
            cfg.federation.live_json_path = base.join("dodecatiad_live.json");
            cfg.federation.jsonl_path = base.join("dodecatiad_live.jsonl");
            cfg.federation.sqlite_path = base.join("dodecatiad_live.sqlite");
            cfg.federation.parquet_dir = base.join("parquet").join("dodecatiad_live");
        }
        let inner = match workspace {
            Some(ws) => IntegrationLoop::with_shared_workspace(cfg, Arc::clone(&ws.inner)),
            None => IntegrationLoop::new(cfg),
        };
        Self { inner }
    }

    #[pyo3(signature = (collect_metrics=true))]
    fn execute_cycle_sync(&mut self, collect_metrics: bool) -> PyResult<String> {
        let res = self.inner.execute_cycle_sync(collect_metrics);
        serde_json::to_string(&res)
            .map_err(|e| PyValueError::new_err(format!("json serialize error: {e}")))
    }

    fn run_n_cycles(&mut self, n: usize) -> PyResult<String> {
        let res = self.inner.run_n_cycles(n);
        serde_json::to_string(&res)
            .map_err(|e| PyValueError::new_err(format!("json serialize error: {e}")))
    }

    fn get_statistics(&self) -> PyResult<String> {
        let stats = self.inner.get_statistics();
        serde_json::to_string(&stats)
            .map_err(|e| PyValueError::new_err(format!("json serialize error: {e}")))
    }

    fn get_phi_progression(&self) -> Vec<f64> {
        self.inner.get_phi_progression().to_vec()
    }
}

/// Workspace-free `SynthesizedSystemDigest` over the critical sinks (bueiros).
/// For consumers that only need the digest JSON (kernel_v5 correlates, conky,
/// daemons) without constructing a `SharedWorkspace`.
#[cfg(feature = "host-runtime")]
#[pyfunction]
#[pyo3(signature = (monitor_dir=None, runtime_config_dir=None))]
fn synthesize_critical_sinks_digest(
    monitor_dir: Option<String>,
    runtime_config_dir: Option<String>,
) -> PyResult<String> {
    let mut cfg = WorkspaceConfig::default();
    if let Some(dir) = monitor_dir {
        cfg.set_monitor_dir(PathBuf::from(dir));
    }
    if let Some(dir) = runtime_config_dir {
        cfg.set_runtime_config_dir(PathBuf::from(dir));
    }
    let reader = CriticalSinkReader::new(&cfg);
    let (digest, _modules) = reader.build_system_digest();
    serde_json::to_string(&digest)
        .map_err(|e| PyValueError::new_err(format!("json serialize error: {e}")))
}

/// Decode `records_json` into `VectorRecord`s: first as canonical
/// `Vec<VectorRecord>`, then as a generic JSON array of objects (each object
/// becomes the payload; `id`/`vector`/`embedding`/`domain`/`collection`/`text`
/// fields are lifted when present, missing vectors become `[0.0]`).
#[cfg(feature = "host-runtime")]
fn decode_vector_records(records_json: &str, collection: &str) -> PyResult<Vec<VectorRecord>> {
    if let Ok(recs) = serde_json::from_str::<Vec<VectorRecord>>(records_json) {
        if !recs.is_empty() {
            return Ok(recs);
        }
    }
    let vals: Vec<serde_json::Value> = serde_json::from_str(records_json).map_err(|e| {
        PyValueError::new_err(format!(
            "records_json is not a Vec<VectorRecord> nor a JSON array: {e}"
        ))
    })?;
    let mut out = Vec::with_capacity(vals.len());
    for (i, v) in vals.into_iter().enumerate() {
        let obj = match v {
            serde_json::Value::Object(m) => m,
            other => {
                let mut m = serde_json::Map::new();
                m.insert("value".to_string(), other);
                m
            }
        };
        let id = obj
            .get("id")
            .or_else(|| obj.get("point_id"))
            .or_else(|| obj.get("doc_id"))
            .and_then(|x| x.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("row-{i}"));
        let vector = obj
            .get("vector")
            .or_else(|| obj.get("embedding"))
            .and_then(|x| x.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_f64().map(|f| f as f32))
                    .collect::<Vec<f32>>()
            })
            .filter(|v: &Vec<f32>| !v.is_empty())
            .unwrap_or_else(|| vec![0.0f32]);
        let domain = obj
            .get("domain")
            .and_then(|x| x.as_str())
            .unwrap_or("tabular")
            .to_string();
        let coll = obj
            .get("collection")
            .and_then(|x| x.as_str())
            .unwrap_or(collection)
            .to_string();
        let text = obj
            .get("text")
            .or_else(|| obj.get("texto"))
            .and_then(|x| x.as_str())
            .map(|s| s.to_string());
        let mut rec = VectorRecord::new(id, vector, serde_json::Value::Object(obj), domain, coll);
        rec.text = text;
        out.push(rec);
    }
    Ok(out)
}

#[pyfunction]
fn borisov_alma_profile_py<'py>(py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
    let p = borisov_alma_profile();
    let d = PyDict::new(py);
    d.set_item("object", p.object)?;
    d.set_item("iau_designation", p.iau_designation)?;
    d.set_item("origin", p.origin)?;
    d.set_item("eccentricity", p.eccentricity)?;
    d.set_item("co_h2o_ratio_pct", p.co_h2o_ratio_pct)?;
    d.set_item("c2_h2o_upper_bound_pct", p.c2_h2o_upper_bound_pct)?;
    d.set_item("transatlantic_identity", p.transatlantic_identity)?;
    d.set_item("tifinagh_identity", p.tifinagh_identity)?;
    d.set_item("dominant_face", p.dominant_face)?;
    d.set_item("secondary_face", p.secondary_face)?;
    d.set_item("suppressed_face", p.suppressed_face)?;
    d.set_item("d15_faces", D15_FACES.to_vec())?;
    d.set_item("d15_vector", p.d15_vector.to_vec())?;
    Ok(d)
}

#[pyfunction]
fn comet_molecular_grammar_py<'py>(py: Python<'py>) -> PyResult<Vec<Bound<'py, PyDict>>> {
    let mut out = Vec::with_capacity(COMET_MOLECULAR_GRAMMAR.len());
    for m in COMET_MOLECULAR_GRAMMAR {
        let d = PyDict::new(py);
        d.set_item("formula", m.formula)?;
        d.set_item("molecule_name", m.molecule_name)?;
        d.set_item("banto_prefix", m.banto_prefix)?;
        d.set_item("root", m.root)?;
        d.set_item("d15_face", m.d15_face)?;
        d.set_item("delta", m.delta)?;
        d.set_item("primary_freq_ghz", m.primary_freq_ghz)?;
        d.set_item("spectral_domain", m.spectral_domain)?;
        d.set_item("coma_zone", m.coma_zone)?;
        out.push(d);
    }
    Ok(out)
}

/// Append-only dual-write path for the Parquet lake: commits `records_json` as
/// a date-partitioned `<base_dir>/<collection>/dt=YYYY-MM-DD/part-*.parquet`
/// part (atomic temp+rename), returning the committed part path.
#[cfg(feature = "host-runtime")]
#[pyfunction]
#[pyo3(signature = (base_dir, collection, records_json))]
fn parquet_dual_append(
    base_dir: String,
    collection: String,
    records_json: &str,
) -> PyResult<String> {
    if collection.is_empty() {
        return Err(PyValueError::new_err("collection must not be empty"));
    }
    let records = decode_vector_records(records_json, &collection)?;
    if records.is_empty() {
        return Err(PyValueError::new_err("records_json decoded to 0 records"));
    }
    let path = ParquetVectorStore::write_partitioned_part(
        std::path::Path::new(&base_dir),
        &collection,
        &records,
    )
    .map_err(|e| PyValueError::new_err(format!("parquet_dual_append failed: {e}")))?;
    Ok(path.display().to_string())
}

/// PyO3 binding mirroring the Python transatlantic weaver API; long signature intentional.
#[allow(clippy::too_many_arguments)]
#[pyfunction]
#[pyo3(signature = (pl_name, hostname, ecc=None, smax_au=None, teq_k=None, mass_earth=None, disc_method="Transit"))]
fn weave_exoplanet_transatlantic_py<'py>(
    py: Python<'py>,
    pl_name: &str,
    hostname: &str,
    ecc: Option<f64>,
    smax_au: Option<f64>,
    teq_k: Option<f64>,
    mass_earth: Option<f64>,
    disc_method: &str,
) -> PyResult<Bound<'py, PyDict>> {
    let rec = TransatlanticWeaver::weave_exoplanet(
        pl_name, hostname, ecc, smax_au, teq_k, mass_earth, disc_method,
    );
    let d = PyDict::new(py);
    d.set_item("pl_name", rec.pl_name)?;
    d.set_item("hostname", rec.hostname)?;
    d.set_item("system_word", rec.lexeme.system_word)?;
    d.set_item("banto_prefix", rec.lexeme.banto_prefix)?;
    d.set_item("tifinagh", rec.lexeme.tifinagh)?;
    d.set_item("ontology_class", rec.lexeme.ontology_class)?;
    d.set_item("root", rec.lexeme.root)?;
    d.set_item("tupi_suffix", rec.lexeme.tupi_suffix)?;
    d.set_item("afro_house", rec.lexeme.afro_house)?;
    d.set_item("dominant_face", rec.lexeme.dominant_face)?;
    d.set_item("matrices", rec.lexeme.matrices)?;
    d.set_item("d15_vector", rec.d15_vector.to_vec())?;
    d.set_item("borisov_alma_cosine", rec.borisov_alma_cosine)?;
    d.set_item("pressure", rec.pressure)?;
    d.set_item("healthy", rec.healthy)?;
    d.set_item("hidden", rec.hidden)?;
    Ok(d)
}

#[pyfunction]
#[pyo3(signature = (classification, point_id, redshift_z=None, magnitude=None))]
fn weave_sdss_transatlantic_py<'py>(
    py: Python<'py>,
    classification: &str,
    point_id: &str,
    redshift_z: Option<f64>,
    magnitude: Option<f64>,
) -> PyResult<Bound<'py, PyDict>> {
    let lex = TransatlanticWeaver::weave_sdss_label(classification, point_id, redshift_z, magnitude);
    let d = PyDict::new(py);
    d.set_item("system_word", lex.system_word)?;
    d.set_item("banto_prefix", lex.banto_prefix)?;
    d.set_item("tifinagh", lex.tifinagh)?;
    d.set_item("ontology_class", lex.ontology_class)?;
    d.set_item("root", lex.root)?;
    d.set_item("tupi_suffix", lex.tupi_suffix)?;
    d.set_item("afro_house", lex.afro_house)?;
    d.set_item("dominant_face", lex.dominant_face)?;
    d.set_item("matrices", lex.matrices)?;
    Ok(d)
}

#[pyfunction]
#[pyo3(signature = (vectors, n_permutations=500, seed=42))]
fn borisov_permutation_null_test_py<'py>(
    py: Python<'py>,
    vectors: Vec<[f64; 15]>,
    n_permutations: usize,
    seed: u64,
) -> PyResult<Bound<'py, PyDict>> {
    let r = borisov_permutation_null_test(&vectors, n_permutations, seed);
    let d = PyDict::new(py);
    d.set_item("n_vectors", r.n_vectors)?;
    d.set_item("n_permutations", r.n_permutations)?;
    d.set_item("seed", r.seed)?;
    d.set_item("observed_mean_cosine", r.observed_mean_cosine)?;
    d.set_item("null_mean_cosine", r.null_mean_cosine)?;
    d.set_item("null_std_cosine", r.null_std_cosine)?;
    d.set_item("z_score", r.z_score)?;
    d.set_item("p_value_one_sided", r.p_value_one_sided)?;
    Ok(d)
}

#[pymodule]
fn omnimind_native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add_function(wrap_pyfunction!(kleene_and, m)?)?;
    m.add_function(wrap_pyfunction!(kleene_or, m)?)?;
    m.add_function(wrap_pyfunction!(tryte_from_int, m)?)?;
    m.add_function(wrap_pyfunction!(tryte_to_int, m)?)?;
    m.add_function(wrap_pyfunction!(encode_trits_membrane, m)?)?;
    m.add_function(wrap_pyfunction!(decode_membrane_to_trits, m)?)?;
    m.add_function(wrap_pyfunction!(diagnose_hamming_7, m)?)?;
    m.add_function(wrap_pyfunction!(diagnose_hamming_15, m)?)?;
    m.add_function(wrap_pyfunction!(exact_elbo, m)?)?;
    m.add_function(wrap_pyfunction!(laplace_evidence, m)?)?;
    m.add_function(wrap_pyfunction!(risk_decide, m)?)?;
    m.add_function(wrap_pyfunction!(gaussian_phi_star, m)?)?;
    m.add_function(wrap_pyfunction!(granger_var1, m)?)?;
    m.add_function(wrap_pyfunction!(oizumi_phi_star, m)?)?;
    m.add_function(wrap_pyfunction!(workspace_normalize_embedding, m)?)?;
    #[cfg(feature = "host-runtime")]
    {
        m.add_function(wrap_pyfunction!(topk_cosine_search, m)?)?;
        m.add_function(wrap_pyfunction!(topk_ternary_search, m)?)?;
        m.add_function(wrap_pyfunction!(parse_omnihot1_bytes, m)?)?;
        m.add_function(wrap_pyfunction!(read_omnihot1_snapshot, m)?)?;
    }
    m.add_function(wrap_pyfunction!(phi_normalize_unit_aware, m)?)?;
    m.add_function(wrap_pyfunction!(vector_complexity, m)?)?;
    m.add_function(wrap_pyfunction!(realization_metrics, m)?)?;
    m.add_function(wrap_pyfunction!(temperature_scaling, m)?)?;
    m.add_function(wrap_pyfunction!(potency_cv_pct, m)?)?;
    m.add_function(wrap_pyfunction!(potency_cv_pct_log, m)?)?;
    m.add_function(wrap_pyfunction!(expected_calibration_error, m)?)?;
    m.add_function(wrap_pyfunction!(calibration_gate, m)?)?;
    m.add_function(wrap_pyfunction!(convert_phi_unit, m)?)?;
    m.add_function(wrap_pyfunction!(validate_phi_source, m)?)?;
    m.add_function(wrap_pyfunction!(soler_product_neg_third, m)?)?;
    m.add_function(wrap_pyfunction!(soler_passion_verdict, m)?)?;
    m.add_function(wrap_pyfunction!(diagnose_panksepp_7, m)?)?;
    m.add_function(wrap_pyfunction!(pack_psychoaffective_membrane, m)?)?;
    m.add_function(wrap_pyfunction!(normalize_affect_28d, m)?)?;
    m.add_function(wrap_pyfunction!(polyphonic_federation_coherence, m)?)?;
    #[cfg(feature = "host-runtime")]
    {
        m.add_function(wrap_pyfunction!(synthesize_critical_sinks_digest, m)?)?;
        m.add_function(wrap_pyfunction!(parquet_dual_append, m)?)?;
    }
    m.add_function(wrap_pyfunction!(borisov_alma_profile_py, m)?)?;
    m.add_function(wrap_pyfunction!(comet_molecular_grammar_py, m)?)?;
    m.add_function(wrap_pyfunction!(weave_exoplanet_transatlantic_py, m)?)?;
    m.add_function(wrap_pyfunction!(weave_sdss_transatlantic_py, m)?)?;
    m.add_function(wrap_pyfunction!(borisov_permutation_null_test_py, m)?)?;
    m.add_class::<PySeptenaryNavigator>()?;
    m.add_class::<PyParallelSeptenaryNavigator>()?;
    #[cfg(feature = "host-runtime")]
    m.add_class::<PyTernaryIndex>()?;
    m.add_class::<PyRunningStats>()?;
    m.add_class::<PyRunningNormalizer>()?;
    m.add_class::<PyPotencyBoot>()?;
    m.add_class::<PySharedWorkspaceCore>()?;
    #[cfg(feature = "host-runtime")]
    {
        m.add_class::<PySharedWorkspace>()?;
        m.add_class::<PyIntegrationLoop>()?;
    }
    belief::register(m)?;
    iit::register(m)?;
    kernel_shadow::register(m)?;
    kernel_compute::register(m)?;
    kernel_freud10d::register(m)?;
    kernel_kuramoto::register(m)?;
    spiking::register(m)?;
    Ok(())
}
