// SPDX-License-Identifier: Apache-2.0
//! PyO3 bindings for `omnimind-kernel-core` and `omnimind-shadow`.

#[cfg(feature = "host-runtime")]
use omnimind_kernel_core::thermal::SomaticSensor;
#[cfg(feature = "host-runtime")]
use omnimind_kernel_core::TranscendentKernel;
#[cfg(feature = "host-runtime")]
use omnimind_shadow::{evaluate_shadow_verdict as rs_eval_shadow, ShadowTelemetry, SystemSensorsSnapshot};
#[cfg(feature = "host-runtime")]
use omnimind_ternary::Trit;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
#[cfg(feature = "host-runtime")]
use pyo3::types::PyDict;

#[cfg(feature = "host-runtime")]
fn parse_trit(v: i8) -> PyResult<Trit> {
    Trit::from_i8(v).ok_or_else(|| PyValueError::new_err(format!("Invalid trit (expected -1, 0, +1): {v}")))
}

/// Pure-Rust `TranscendentKernel` exposed to Python.
#[cfg(feature = "host-runtime")]
#[pyclass(name = "TranscendentKernel", unsendable)]
pub struct PyTranscendentKernel {
    inner: TranscendentKernel,
}

#[cfg(feature = "host-runtime")]
#[pymethods]
impl PyTranscendentKernel {
    #[new]
    #[pyo3(signature = (sovereign_bond=false))]
    fn new(sovereign_bond: bool) -> Self {
        Self {
            inner: TranscendentKernel::new(sovereign_bond),
        }
    }

    fn sovereign_bond(&self) -> bool {
        self.inner.sovereign_bond()
    }

    #[pyo3(signature = (sensory_input=None))]
    fn compute_physics(&mut self, sensory_input: Option<Vec<f32>>) -> PyResult<String> {
        let state = self.inner.compute_physics(sensory_input.as_deref());
        serde_json::to_string(&state)
            .map_err(|e| PyValueError::new_err(format!("SystemState json error: {e}")))
    }

    fn load_stable_state(&mut self) -> bool {
        self.inner.load_stable_state()
    }
}

/// Collect live thermal/lattice cohesion telemetry from `omnimind-kernel-core`.
#[cfg(feature = "host-runtime")]
#[pyfunction]
fn kernel_sense_soma_json() -> PyResult<String> {
    let mut sensor = SomaticSensor::new();
    sensor.sense_soma();
    let payload = serde_json::json!({
        "cpu_temp": sensor.cpu_temp,
        "cpu_load": sensor.cpu_load,
        "mem_percent": sensor.mem_percent,
        "vibration": sensor.vibration,
        "lattice_cohesion": sensor.lattice_cohesion,
        "silicon_diffusion": sensor.silicon_diffusion,
        "copper_diffusion": sensor.copper_diffusion,
        "cumulative_wear": sensor.cumulative_wear,
        "thermal_memory": sensor.thermal_memory,
    });
    serde_json::to_string(&payload)
        .map_err(|e| PyValueError::new_err(format!("json serialize error: {e}")))
}

/// Evaluate advisory `ShadowVerdict` from 7-channel fault flags and 4 Kleene gates.
#[cfg(feature = "host-runtime")]
#[pyfunction]
fn evaluate_shadow_verdict<'py>(
    py: Python<'py>,
    channel_faults: Vec<bool>,
    pressure_trit: i8,
    thermal_trit: i8,
    il_fresh_trit: i8,
    shm_ok_trit: i8,
    integrity_flags: Vec<bool>,
) -> PyResult<Bound<'py, PyDict>> {
    if channel_faults.len() != 7 {
        return Err(PyValueError::new_err("channel_faults must have length 7"));
    }
    if integrity_flags.len() != 4 {
        return Err(PyValueError::new_err("integrity_flags must have length 4"));
    }
    let mut cf = [false; 7];
    cf.copy_from_slice(&channel_faults);
    let mut iflags = [false; 4];
    iflags.copy_from_slice(&integrity_flags);

    let telemetry = ShadowTelemetry {
        channel_faults: cf,
        pressure_trit: parse_trit(pressure_trit)?,
        thermal_trit: parse_trit(thermal_trit)?,
        il_fresh_trit: parse_trit(il_fresh_trit)?,
        shm_ok_trit: parse_trit(shm_ok_trit)?,
        integrity_flags: iflags,
    };
    let verdict = rs_eval_shadow(&telemetry);
    let d = PyDict::new(py);
    d.set_item("kleene_gate", verdict.kleene_gate.as_i8())?;
    d.set_item("syndrome_7", verdict.syndrome_7)?;
    d.set_item("faulty_channel", verdict.faulty_channel)?;
    d.set_item("advisory_hold", verdict.advisory_hold)?;
    d.set_item("packed_tryte", verdict.packed_tryte.to_i16())?;
    d.set_item("integrity_corrected", verdict.integrity_corrected.to_vec())?;
    Ok(d)
}

/// Collect real `/proc` + `/sys` snapshot via `omnimind-shadow`.
#[cfg(feature = "host-runtime")]
#[pyfunction]
fn shadow_collect_sensors_json() -> PyResult<String> {
    let snap = SystemSensorsSnapshot::collect();
    serde_json::to_string(&snap)
        .map_err(|e| PyValueError::new_err(format!("SystemSensorsSnapshot json error: {e}")))
}

/// Fast native directory scan returning matching paths sorted by mtime descending.
#[cfg(feature = "host-runtime")]
#[pyfunction]
#[pyo3(signature = (dir_path, prefix="", suffix="", limit=None))]
fn scan_dir_mtime_desc(
    dir_path: &str,
    prefix: &str,
    suffix: &str,
    limit: Option<usize>,
) -> PyResult<Vec<String>> {
    let read_dir = match std::fs::read_dir(dir_path) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(PyValueError::new_err(format!("read_dir error: {e}"))),
    };

    let mut entries: Vec<(u128, String)> = Vec::new();
    for entry_res in read_dir {
        let Ok(entry) = entry_res else { continue };
        let fname = entry.file_name();
        let Some(name_str) = fname.to_str() else { continue };
        if !prefix.is_empty() && !name_str.starts_with(prefix) {
            continue;
        }
        if !suffix.is_empty() && !name_str.ends_with(suffix) {
            continue;
        }
        let mtime_ns = entry
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let full_path = entry.path().to_string_lossy().into_owned();
        entries.push((mtime_ns, full_path));
    }

    entries.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    if let Some(lim) = limit {
        entries.truncate(lim);
    }
    Ok(entries.into_iter().map(|(_, p)| p).collect())
}

/// Absorbed from `omnimind_nsh`: shared-memory float buffer backed by a file (e.g. `/dev/shm/*`).
/// Uses safe positioned I/O (`pread`/`pwrite`) — zero `unsafe` blocks.
#[cfg(feature = "host-runtime")]
#[pyclass(name = "NativeSharedWorkspace")]
pub struct PyNativeSharedWorkspace {
    file: std::fs::File,
    size_bytes: usize,
}

#[cfg(feature = "host-runtime")]
#[pymethods]
impl PyNativeSharedWorkspace {
    #[new]
    fn new(path_str: &str, size_bytes: usize) -> PyResult<Self> {
        if size_bytes == 0 {
            return Err(pyo3::exceptions::PyValueError::new_err("size_bytes must be > 0"));
        }
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path_str)
            .map_err(|e| pyo3::exceptions::PyIOError::new_err(format!("open error: {e}")))?;
        let current_len = file
            .metadata()
            .map_err(|e| pyo3::exceptions::PyIOError::new_err(format!("metadata error: {e}")))?
            .len();
        if current_len < size_bytes as u64 {
            file.set_len(size_bytes as u64)
                .map_err(|e| pyo3::exceptions::PyIOError::new_err(format!("set_len error: {e}")))?;
        }
        Ok(Self { file, size_bytes })
    }

    fn write_float_at(&self, offset: usize, value: f32) -> PyResult<()> {
        use std::os::unix::fs::FileExt;
        if offset.checked_add(4).is_none_or(|end| end > self.size_bytes) {
            return Err(pyo3::exceptions::PyIndexError::new_err("Offset out of bounds"));
        }
        self.file
            .write_all_at(&value.to_ne_bytes(), offset as u64)
            .map_err(|e| pyo3::exceptions::PyIOError::new_err(format!("write_float_at error: {e}")))
    }

    fn read_float_at(&self, offset: usize) -> PyResult<f32> {
        use std::os::unix::fs::FileExt;
        if offset.checked_add(4).is_none_or(|end| end > self.size_bytes) {
            return Err(pyo3::exceptions::PyIndexError::new_err("Offset out of bounds"));
        }
        let mut bytes = [0u8; 4];
        self.file
            .read_exact_at(&mut bytes, offset as u64)
            .map_err(|e| pyo3::exceptions::PyIOError::new_err(format!("read_float_at error: {e}")))?;
        Ok(f32::from_ne_bytes(bytes))
    }

    fn flush(&self) -> PyResult<()> {
        self.file
            .sync_data()
            .map_err(|e| pyo3::exceptions::PyIOError::new_err(format!("flush error: {e}")))
    }

    #[getter]
    fn size(&self) -> usize {
        self.size_bytes
    }
}

/// Absorbed from `layered_transition_engine`: trigonometric lineage sync over 16 harmonics.
#[pyfunction]
fn compute_lineage_sync(cycle_count: i32) -> f64 {
    let mut sum = 0.0;
    for i in 0..16 {
        sum += ((cycle_count as f64) / ((i + 1) as f64)).sin();
    }
    sum / 16.0
}

/// Absorbed from `layered_transition_engine`: L2 Euclidean norm.
#[pyfunction]
fn compute_vector_norm(vector: Vec<f64>) -> f64 {
    vector.iter().map(|&x| x * x).sum::<f64>().sqrt()
}

/// Absorbed from `layered_transition_engine`: mean + deterministic noise + L2 normalize.
#[pyfunction]
fn aggregate_embeddings(embeddings: Vec<Vec<f64>>, noise_scale: f64) -> PyResult<Vec<f64>> {
    if embeddings.is_empty() {
        return Ok(Vec::new());
    }
    let dim = embeddings[0].len();
    let count = embeddings.len() as f64;
    for emb in &embeddings {
        if emb.len() != dim {
            return Err(PyValueError::new_err(
                "All embeddings must have the same dimension",
            ));
        }
    }
    let mut mean_vector = vec![0.0; dim];
    for emb in &embeddings {
        for (i, &val) in emb.iter().enumerate() {
            mean_vector[i] += val;
        }
    }
    for val in &mut mean_vector {
        *val /= count;
    }
    let hash_seed: f64 = mean_vector.iter().map(|v| v.abs()).sum();
    for (i, val) in mean_vector.iter_mut().enumerate() {
        let pseudo_random = ((i as f64 + hash_seed).sin() * 10000.0).fract();
        *val += pseudo_random * noise_scale;
    }
    let norm = mean_vector.iter().map(|&x| x * x).sum::<f64>().sqrt();
    if norm > 1e-12 {
        for val in &mut mean_vector {
            *val /= norm;
        }
    }
    Ok(mean_vector)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    #[cfg(feature = "host-runtime")]
    {
        m.add_class::<PyTranscendentKernel>()?;
        m.add_class::<PyNativeSharedWorkspace>()?;
        m.add_function(wrap_pyfunction!(kernel_sense_soma_json, m)?)?;
        m.add_function(wrap_pyfunction!(evaluate_shadow_verdict, m)?)?;
        m.add_function(wrap_pyfunction!(shadow_collect_sensors_json, m)?)?;
        m.add_function(wrap_pyfunction!(scan_dir_mtime_desc, m)?)?;
    }
    m.add_function(wrap_pyfunction!(compute_lineage_sync, m)?)?;
    m.add_function(wrap_pyfunction!(compute_vector_norm, m)?)?;
    m.add_function(wrap_pyfunction!(aggregate_embeddings, m)?)?;
    Ok(())
}

#[cfg(test)]
mod dd11_tests {
    use super::*;

    #[test]
    fn vector_norm_golden() {
        assert_eq!(compute_vector_norm(vec![3.0, 4.0]), 5.0);
        assert_eq!(compute_vector_norm(vec![]), 0.0);
        assert!(compute_vector_norm(vec![f64::NAN]).is_nan());
    }

    #[test]
    fn lineage_sync_golden() {
        assert_eq!(compute_lineage_sync(0), 0.0);
        let v = compute_lineage_sync(100);
        assert!(v.is_finite() && v.abs() <= 1.0);
        assert_eq!(v, compute_lineage_sync(100));
    }

    #[test]
    fn aggregate_embeddings_contract() {
        assert!(aggregate_embeddings(vec![], 0.1).unwrap().is_empty());
        let out = aggregate_embeddings(vec![vec![1.0, 2.0], vec![3.0, 4.0]], 0.0).unwrap();
        let norm: f64 = out.iter().map(|x| x * x).sum::<f64>().sqrt();
        assert!((norm - 1.0).abs() < 1e-12);
        assert!(aggregate_embeddings(vec![vec![1.0], vec![1.0, 2.0]], 0.0).is_err());
    }

    #[cfg(feature = "host-runtime")]
    #[test]
    fn workspace_roundtrip_and_bounds() {
        let path = std::env::temp_dir().join(format!("nsh_dd11_{}.bin", std::process::id()));
        let ws = PyNativeSharedWorkspace::new(path.to_str().unwrap(), 16).unwrap();
        ws.write_float_at(4, 1.5).unwrap();
        assert_eq!(ws.read_float_at(4).unwrap(), 1.5);
        assert_eq!(ws.read_float_at(0).unwrap(), 0.0);
        assert!(ws.write_float_at(13, 1.0).is_err());
        assert!(ws.read_float_at(usize::MAX).is_err());
        assert_eq!(ws.size(), 16);
        ws.flush().unwrap();
        let _ = std::fs::remove_file(path);
    }
}
