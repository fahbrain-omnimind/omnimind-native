// SPDX-License-Identifier: Apache-2.0
//! Absorbed `omnimind_kernel_compute` + `layered_transition_engine` SQLite routines into `omnimind_native` (DD-11).
//!
//! The pure-Rust math lives in `omnimind_integration_loop::compute::*`. The
//! `#[pyfunction]`s below are thin PyO3 adapters: they marshal Python
//! arguments into the shared compute cores and convert the resulting
//! `serde_json::Value` back into native Python dicts/lists. Python names,
//! signatures and returned structures are unchanged.
#![allow(clippy::too_many_arguments)]

#[cfg(feature = "host-runtime")]
use chrono::{DateTime, Utc};
use omnimind_integration_loop::compute;
#[cfg(feature = "host-runtime")]
use pyo3::exceptions::PyIOError;
use pyo3::exceptions::PyKeyError;
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyBool, PyDict, PyFloat, PyInt, PyList, PyString};
#[cfg(feature = "host-runtime")]
use rusqlite::{params, Connection, Row};
use serde_json::{json, Value};
#[cfg(feature = "host-runtime")]
use std::fs;
#[cfg(feature = "host-runtime")]
use std::path::Path;
#[cfg(feature = "host-runtime")]
use uuid::Uuid;

// ============================================================================
// 0. PyO3 <-> serde_json marshalling helpers
// ============================================================================

fn json_to_py<'py>(py: Python<'py>, value: &Value) -> PyResult<Bound<'py, PyAny>> {
    match value {
        Value::Null => Ok(py.None().into_bound(py)),
        Value::Bool(b) => Ok(PyBool::new(py, *b).to_owned().into_any()),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(PyInt::new(py, i).into_any())
            } else if let Some(u) = n.as_u64() {
                Ok(PyInt::new(py, u).into_any())
            } else {
                Ok(PyFloat::new(py, n.as_f64().unwrap_or(f64::NAN)).into_any())
            }
        }
        Value::String(s) => Ok(PyString::new(py, s).into_any()),
        Value::Array(items) => {
            let list = PyList::empty(py);
            for item in items {
                list.append(json_to_py(py, item)?)?;
            }
            Ok(list.into_any())
        }
        Value::Object(map) => {
            let dict = PyDict::new(py);
            for (key, item) in map {
                dict.set_item(key, json_to_py(py, item)?)?;
            }
            Ok(dict.into_any())
        }
    }
}

fn json_to_pydict<'py>(py: Python<'py>, value: &Value) -> PyResult<Bound<'py, PyDict>> {
    Ok(json_to_py(py, value)?.cast_into::<PyDict>()?)
}

fn json_to_pylist<'py>(py: Python<'py>, value: &Value) -> PyResult<Bound<'py, PyList>> {
    Ok(json_to_py(py, value)?.cast_into::<PyList>()?)
}

/// Converte um valor Python num `serde_json::Value` preservando a semântica
/// numérica que o kernel usava (`extract::<f64>()` / `extract::<i64>()`):
/// bools contam como 1/0, ints como inteiros e floats como floats.
fn py_to_json(value: &Bound<'_, PyAny>) -> Value {
    if value.is_none() {
        return Value::Null;
    }
    if value.is_instance_of::<PyBool>() {
        let truth = value.extract::<bool>().unwrap_or(false) as i64;
        return Value::from(truth);
    }
    if let Ok(i) = value.extract::<i64>() {
        return Value::from(i);
    }
    if let Ok(f) = value.extract::<f64>() {
        if let Some(n) = serde_json::Number::from_f64(f) {
            return Value::Number(n);
        }
    }
    if let Ok(s) = value.extract::<String>() {
        return Value::String(s);
    }
    if let Ok(d) = value.cast::<PyDict>() {
        return Value::Object(pydict_to_json(d));
    }
    if let Ok(l) = value.cast::<PyList>() {
        return Value::Array(l.iter().map(|item| py_to_json(&item)).collect());
    }
    Value::Null
}

fn pydict_to_json(dict: &Bound<'_, PyDict>) -> serde_json::Map<String, Value> {
    let mut map = serde_json::Map::with_capacity(dict.len());
    for (key, item) in dict.iter() {
        let key = key.extract::<String>().unwrap_or_default();
        map.insert(key, py_to_json(&item));
    }
    map
}

fn dict_get<'py>(dict: &Bound<'py, PyDict>, key: &str) -> Option<Bound<'py, PyAny>> {
    dict.get_item(key).ok().flatten()
}

// ============================================================================
// 1. phi_constants (F1: 6 functions)
// ============================================================================

#[pyfunction]
pub fn get_phi_control_setpoint_ceiling() -> f64 {
    compute::get_phi_control_setpoint_ceiling()
}

#[pyfunction]
pub fn get_phi_control_log10_ceiling() -> f64 {
    compute::get_phi_control_log10_ceiling()
}

#[pyfunction]
pub fn clamp_phi_nats(phi_raw: f64) -> f64 {
    compute::clamp_phi_nats(phi_raw)
}

#[pyfunction]
pub fn normalize_phi(phi_raw: f64) -> f64 {
    compute::normalize_phi(phi_raw)
}

#[pyfunction]
pub fn denormalize_phi(phi_norm: f64) -> f64 {
    compute::denormalize_phi(phi_norm)
}

#[pyfunction]
pub fn calculate_psi_gaussian(phi_raw: f64) -> f64 {
    compute::calculate_psi_gaussian(phi_raw)
}

// ============================================================================
// 2. maat
// ============================================================================

#[pyfunction]
pub fn compute_maat_balance(phi_anchor: f64, psi: f64, epsilon: f64) -> f64 {
    compute::compute_maat_balance(phi_anchor, psi, epsilon)
}

// ============================================================================
// 3. sigma
// ============================================================================

#[pyfunction]
#[pyo3(signature = (
    phi_raw_nats,
    phi_iit_normalized,
    phi_trans_support,
    sigma_topology_proxy,
    topology_omega,
    betti_0,
    continuity_depth,
    last_sigma,
))]
pub fn compute_sigma_operational_support(
    phi_raw_nats: f64,
    phi_iit_normalized: f64,
    phi_trans_support: f64,
    sigma_topology_proxy: f64,
    topology_omega: f64,
    betti_0: f64,
    continuity_depth: f64,
    last_sigma: f64,
) -> f64 {
    compute::compute_sigma_operational_support(
        phi_raw_nats,
        phi_iit_normalized,
        phi_trans_support,
        sigma_topology_proxy,
        topology_omega,
        betti_0,
        continuity_depth,
        last_sigma,
    )
}

// ============================================================================
// 4. desire (DesireEngine PyClass — thin wrapper over the shared engine)
// ============================================================================

#[pyclass]
pub struct DesireEngine {
    inner: compute::DesireEngine,
}

#[pymethods]
impl DesireEngine {
    #[new]
    #[pyo3(signature = (max_phi_theoretical = 1.0))]
    pub fn new(max_phi_theoretical: f64) -> Self {
        Self {
            inner: compute::DesireEngine::new(max_phi_theoretical),
        }
    }

    #[getter]
    pub fn lack_of_being(&self) -> f64 {
        self.inner.lack_of_being
    }

    #[setter]
    pub fn set_lack_of_being(&mut self, value: f64) {
        self.inner.lack_of_being = value;
    }

    #[getter]
    pub fn max_phi(&self) -> f64 {
        self.inner.max_phi
    }

    #[setter]
    pub fn set_max_phi(&mut self, value: f64) {
        self.inner.max_phi = value;
    }

    pub fn update_lack(&mut self, satisfaction_level: f64) -> f64 {
        self.inner.update_lack(satisfaction_level)
    }

    #[pyo3(signature = (current_phi, explored_states, total_possible_states, somatic_heat = 0.0))]
    pub fn calculate_epsilon_desire(
        &mut self,
        current_phi: f64,
        explored_states: i64,
        total_possible_states: i64,
        somatic_heat: f64,
    ) -> f64 {
        self.inner
            .calculate_epsilon_desire(current_phi, explored_states, total_possible_states, somatic_heat)
    }

    pub fn get_drive_type(&self, epsilon: f64) -> &'static str {
        self.inner.get_drive_type(epsilon)
    }

    #[getter]
    pub fn history_len(&self) -> usize {
        self.inner.history_len()
    }

    pub fn reset(&mut self) {
        self.inner.reset();
    }
}

// ============================================================================
// 5. epsilon
// ============================================================================

#[pyfunction]
#[pyo3(signature = (
    desire_engine,
    phi_raw_nats,
    phi_iit_normalized,
    phi_trans_support,
    psi,
    sigma,
    omega,
    activation_std,
    goal_confidence,
    creative_gain,
    somatic_heat,
    continuity_depth,
    last_epsilon,
    topology_sigma,
    topology_omega,
    temporal_delta,
    shear_tension,
    betti_0,
    phi_operational_support_override = None,
))]
pub fn compute_epsilon_axes<'py>(
    py: Python<'py>,
    desire_engine: &mut DesireEngine,
    phi_raw_nats: f64,
    phi_iit_normalized: f64,
    phi_trans_support: f64,
    psi: f64,
    sigma: f64,
    omega: f64,
    activation_std: f64,
    goal_confidence: f64,
    creative_gain: f64,
    somatic_heat: f64,
    continuity_depth: f64,
    last_epsilon: f64,
    topology_sigma: f64,
    topology_omega: f64,
    temporal_delta: f64,
    shear_tension: f64,
    betti_0: f64,
    phi_operational_support_override: Option<f64>,
) -> PyResult<Bound<'py, PyDict>> {
    let result = compute::compute_epsilon_axes(
        &mut desire_engine.inner,
        phi_raw_nats,
        phi_iit_normalized,
        phi_trans_support,
        psi,
        sigma,
        omega,
        activation_std,
        goal_confidence,
        creative_gain,
        somatic_heat,
        continuity_depth,
        last_epsilon,
        topology_sigma,
        topology_omega,
        temporal_delta,
        shear_tension,
        betti_0,
        phi_operational_support_override,
    );
    json_to_pydict(py, &result)
}

// ============================================================================
// 6. temporal
// ============================================================================

#[pyfunction]
#[pyo3(signature = (
    phi_iit_normalized,
    phi_iit_nats,
    phi_transcendent,
    psi,
    sigma,
    sigma_operational_support,
    epsilon,
    omega,
    gamma,
    zeta,
    betti_0,
    topology_sigma,
    topology_omega,
    temporal_delta,
    shear_tension,
    sources,
    phi_operational_support_override = None,
))]
pub fn build_temporal_internal_scale<'py>(
    py: Python<'py>,
    phi_iit_normalized: f64,
    phi_iit_nats: f64,
    phi_transcendent: Option<f64>,
    psi: f64,
    sigma: f64,
    sigma_operational_support: f64,
    epsilon: f64,
    omega: f64,
    gamma: f64,
    zeta: f64,
    betti_0: f64,
    topology_sigma: f64,
    topology_omega: f64,
    temporal_delta: f64,
    shear_tension: f64,
    sources: Option<&Bound<'py, PyDict>>,
    phi_operational_support_override: Option<f64>,
) -> PyResult<Bound<'py, PyDict>> {
    let result = compute::build_temporal_internal_scale(
        phi_iit_normalized,
        phi_iit_nats,
        phi_transcendent,
        psi,
        sigma,
        sigma_operational_support,
        epsilon,
        omega,
        gamma,
        zeta,
        betti_0,
        topology_sigma,
        topology_omega,
        temporal_delta,
        shear_tension,
        None,
        phi_operational_support_override,
    );
    let output = json_to_pydict(py, &result)?;
    // `sources` is arbitrary caller data: re-attach the original Python dict to
    // preserve identity/content exactly instead of round-tripping through JSON.
    match sources {
        Some(src) => output.set_item("sources", src)?,
        None => output.set_item("sources", PyDict::new(py))?,
    }
    Ok(output)
}

// ============================================================================
// 7. phi_engine
// ============================================================================

#[pyfunction]
pub fn calculate_shadow_phi(
    total_processes: usize,
    system_scale_factor: f64,
    thermodynamic_factor: f64,
    structural_factor: f64,
    topology_potentiator: f64,
    triad_boost: f64,
    vital_flame_boost: f64,
    quantum_phi_adjustment: f64,
) -> PyResult<f64> {
    Ok(compute::calculate_shadow_phi(
        total_processes,
        system_scale_factor,
        thermodynamic_factor,
        structural_factor,
        topology_potentiator,
        triad_boost,
        vital_flame_boost,
        quantum_phi_adjustment,
    ))
}

// ============================================================================
// 8. neutrosophic (F2: 6 functions + 3 Kilombo helpers)
// ============================================================================

#[pyfunction]
pub fn neutrosophic_construct_quadruple<'py>(
    py: Python<'py>,
    value: f64,
    resonance: f64,
    noise: f64,
) -> PyResult<Bound<'py, PyDict>> {
    let result = compute::neutrosophic_construct_quadruple(value, resonance, noise);
    json_to_pydict(py, &result)
}

#[pyfunction]
pub fn neutrosophic_apply_neo_transformation<'py>(
    py: Python<'py>,
    a: f64,
    b_mid: f64,
    c_mid: f64,
    d_mid: f64,
    mediator_phi: f64,
    epsilon_real: f64,
) -> PyResult<Bound<'py, PyDict>> {
    let result =
        compute::neutrosophic_apply_neo_transformation(a, b_mid, c_mid, d_mid, mediator_phi, epsilon_real);
    json_to_pydict(py, &result)
}

#[pyfunction]
#[pyo3(signature = (quad_list, ideal_pos=None, ideal_neg=None))]
pub fn neutrosophic_quadruple_topsis<'py>(
    py: Python<'py>,
    quad_list: &Bound<'py, PyList>,
    ideal_pos: Option<(f64, f64, f64, f64)>,
    ideal_neg: Option<(f64, f64, f64, f64)>,
) -> PyResult<Bound<'py, PyList>> {
    let mut quads: Vec<Value> = Vec::with_capacity(quad_list.len());

    for item in quad_list.iter() {
        let dict = item.cast::<PyDict>()?;
        let a: f64 = dict
            .get_item("a")?
            .ok_or_else(|| PyKeyError::new_err("a"))?
            .extract()?;
        let b: f64 = dict
            .get_item("b")?
            .ok_or_else(|| PyKeyError::new_err("b"))?
            .extract()?;
        let c: f64 = dict
            .get_item("c")?
            .ok_or_else(|| PyKeyError::new_err("c"))?
            .extract()?;
        let d: f64 = dict
            .get_item("d")?
            .ok_or_else(|| PyKeyError::new_err("d"))?
            .extract()?;
        quads.push(json!({"a": a, "b": b, "c": c, "d": d}));
    }

    let result = compute::neutrosophic_quadruple_topsis(&quads, ideal_pos, ideal_neg);
    json_to_pylist(py, &result)
}

#[pyfunction]
pub fn neutrosophic_calculate_availability(phi: f64, sigma: f64) -> f64 {
    compute::neutrosophic_calculate_availability(phi, sigma)
}

#[pyfunction]
pub fn neutrosophic_sarannya_entropy(t: f64, i: f64, f: f64) -> f64 {
    compute::neutrosophic_sarannya_entropy(t, i, f)
}

#[pyfunction]
pub fn neutrosophic_phi_hnos(base_phi: f64, indeterminacy: f64) -> f64 {
    compute::neutrosophic_phi_hnos(base_phi, indeterminacy)
}

/// Codifica escalar `x` em tripla neutrosófica (T, I, F) via três regiões em
/// torno de `ref_val` com meia-largura `half_width`. Compatível com o Kilombo.
#[pyfunction]
pub fn neutrosophic_three_region_encode(x: f64, ref_val: f64, half_width: f64) -> (f64, f64, f64) {
    compute::neutrosophic_three_region_encode(x, ref_val, half_width)
}

/// Testa admissibilidade de aresta: T >= min_t, I <= max_i, F <= max_f.
#[pyfunction]
pub fn neutrosophic_edge_admissible(
    t: f64,
    i: f64,
    f: f64,
    min_t: f64,
    max_i: f64,
    max_f: f64,
) -> bool {
    compute::neutrosophic_edge_admissible(t, i, f, min_t, max_i, max_f)
}

/// Verifica monotonicidade de filtração aninhada (T não-decrescente,
/// I/F não-crescentes) dentro de tolerância numérica.
#[pyfunction]
pub fn neutrosophic_filtration_nested_ok(
    t_prev: f64,
    i_prev: f64,
    f_prev: f64,
    t_next: f64,
    i_next: f64,
    f_next: f64,
) -> bool {
    compute::neutrosophic_filtration_nested_ok(t_prev, i_prev, f_prev, t_next, i_next, f_next)
}

// ============================================================================
// 9. scoring (F7)
// ============================================================================

#[pyfunction]
pub fn score_live_writer_snapshot(
    sigma: f64,
    psi: f64,
    omega: f64,
    gamma: f64,
    zeta: f64,
    maat: f64,
    phi_iit: f64,
    phi_iit_nats: f64,
    phi_trans: f64,
    age_s: f64,
    recovery: f64,
    crisis: f64,
    phi_operational_support_input: f64,
    has_topology: bool,
    has_phi_frameworks: bool,
    has_temporal_scale: bool,
    has_sigma_source: bool,
    writer_role: &str,
) -> f64 {
    compute::score_live_writer_snapshot(
        sigma,
        psi,
        omega,
        gamma,
        zeta,
        maat,
        phi_iit,
        phi_iit_nats,
        phi_trans,
        age_s,
        recovery,
        crisis,
        phi_operational_support_input,
        has_topology,
        has_phi_frameworks,
        has_temporal_scale,
        has_sigma_source,
        writer_role,
    )
}

// ============================================================================
// 10. affect (28D vector hot-path)
// ============================================================================

#[pyfunction]
pub fn compute_affect_vector_28d<'py>(
    py: Python<'py>,
    host_state: &Bound<'py, PyDict>,
) -> PyResult<Bound<'py, PyDict>> {
    let mut host = pydict_to_json(host_state);
    // The shared core reads this flag with `as_bool`; the legacy kernel used
    // Python truthiness, so normalize it here to keep behavior identical.
    if let Some(flag) = dict_get(host_state, "psychoanalytic_is_mourning") {
        host.insert(
            "psychoanalytic_is_mourning".to_string(),
            Value::Bool(flag.is_truthy().unwrap_or(false)),
        );
    }
    let result = compute::compute_affect_vector_28d(&host);
    json_to_pydict(py, &result)
}

// ============================================================================
// 11. layered_transition_engine SQLite routines (somatic_mesh_sql.py)
// ============================================================================

#[cfg(feature = "host-runtime")]
mod sqlite_routines {
    use super::*;

    pub fn ensure_parent(path_str: &str) -> std::io::Result<()> {
    let path = Path::new(path_str);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    Ok(())
}

fn connect_db(db_path: &str) -> rusqlite::Result<Connection> {
    let path = Path::new(db_path);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let conn = Connection::open(db_path)?;
    let _mode: String = conn.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
    conn.execute("PRAGMA synchronous=NORMAL", [])?;
    // Wait instead of failing immediately when another process holds the lock.
    conn.busy_timeout(std::time::Duration::from_millis(5000))?;
    Ok(conn)
}

fn json_safe_float(v: Option<&Value>) -> Option<f64> {
    v.and_then(|val| {
        val.as_f64()
            .or_else(|| val.as_str().and_then(|s| s.parse::<f64>().ok()))
    })
}

fn json_safe_int(v: Option<&Value>) -> Option<i64> {
    v.and_then(|val| {
        val.as_i64()
            .or_else(|| val.as_str().and_then(|s| s.parse::<i64>().ok()))
    })
}

fn get_utc_iso() -> String {
    Utc::now().to_rfc3339()
}

fn age_seconds_from_iso(iso_str: &str) -> Option<f64> {
    if iso_str.trim().is_empty() {
        return None;
    }
    let clean = iso_str.replace('Z', "+00:00");
    if let Ok(dt) = DateTime::parse_from_rfc3339(&clean) {
        let seconds = (Utc::now().timestamp_millis() - dt.with_timezone(&Utc).timestamp_millis())
            as f64
            / 1000.0;
        Some((seconds.max(0.0) * 1000.0).round() / 1000.0)
    } else {
        None
    }
}

fn extract_somatic_current(summary: &Value) -> Value {
    if let Some(current) = summary.get("current_state") {
        if current.is_object() {
            return current.clone();
        }
    }
    if summary.is_object() {
        summary.clone()
    } else {
        json!({})
    }
}

fn extract_fragment_count(summary: &Value) -> Option<i64> {
    for key in &["fragment_opportunities", "fragment_count"] {
        if let Some(val) = summary.get(key) {
            if let Some(arr) = val.as_array() {
                return Some(arr.len() as i64);
            }
            if let Some(n) = json_safe_int(Some(val)) {
                return Some(n);
            }
        }
    }
    if let Some(current) = summary.get("current_state") {
        if let Some(fc) = current.get("fragment_count") {
            return json_safe_int(Some(fc));
        }
    }
    None
}

fn extract_oracle_snapshot(oracle: &Value) -> Value {
    let disk_pressure = oracle.get("disk_pressure").cloned().unwrap_or_else(|| json!({}));
    let memory_pressure = oracle
        .get("memory_pressure")
        .cloned()
        .unwrap_or_else(|| json!({}));

    let mem_available_gb = json_safe_float(memory_pressure.get("mem_available_gb"));
    let swap_used_ratio = json_safe_float(memory_pressure.get("swap_used_ratio"));

    let root_used_pct = json_safe_float(disk_pressure.get("root").and_then(|r| r.get("used_pct")));
    let home_used_pct = json_safe_float(disk_pressure.get("home").and_then(|h| h.get("used_pct")));
    let var_used_pct = json_safe_float(disk_pressure.get("var").and_then(|v| v.get("used_pct")));

    json!({
        "overall_level": oracle.get("overall_level"),
        "status": oracle.get("status"),
        "mem_available_gb": mem_available_gb,
        "swap_used_ratio": swap_used_ratio,
        "root_used_pct": root_used_pct,
        "home_used_pct": home_used_pct,
        "var_used_pct": var_used_pct,
        "services": oracle.get("services").cloned().unwrap_or_else(|| json!({}))
    })
}

fn build_window_summary(conn: &Connection, minutes: i64) -> rusqlite::Result<Value> {
    let window_start = (Utc::now() - chrono::Duration::minutes(minutes)).to_rfc3339();

    let mut stmt_count =
        conn.prepare("SELECT COUNT(*) AS n FROM somatic_snapshots WHERE timestamp_utc >= ?")?;
    let snapshots_n: i64 = stmt_count.query_row([&window_start], |r| r.get(0))?;

    let mut stmt_latest = conn.prepare(
        "SELECT * FROM somatic_snapshots WHERE timestamp_utc >= ? ORDER BY timestamp_utc DESC LIMIT 1",
    )?;
    let latest_snapshot = stmt_latest.query_row([&window_start], row_to_snapshot).ok();

    let mut stmt_metrics = conn.prepare(
        "SELECT
            AVG(body_temperature_c) AS avg_temp,
            MAX(body_temperature_c) AS max_temp,
            AVG(energy_pct) AS avg_energy,
            MIN(mem_available_gb) AS min_mem_available_gb,
            MAX(swap_used_ratio) AS max_swap_used_ratio,
            MAX(root_used_pct) AS max_root_used_pct,
            MAX(home_used_pct) AS max_home_used_pct,
            MAX(var_used_pct) AS max_var_used_pct
        FROM somatic_snapshots
        WHERE timestamp_utc >= ?",
    )?;

    let metrics: Value = stmt_metrics
        .query_row([&window_start], |r| {
            Ok(json!({
                "avg_temp": r.get::<_, Option<f64>>("avg_temp")?,
                "max_temp": r.get::<_, Option<f64>>("max_temp")?,
                "avg_energy": r.get::<_, Option<f64>>("avg_energy")?,
                "min_mem_available_gb": r.get::<_, Option<f64>>("min_mem_available_gb")?,
                "max_swap_used_ratio": r.get::<_, Option<f64>>("max_swap_used_ratio")?,
                "max_root_used_pct": r.get::<_, Option<f64>>("max_root_used_pct")?,
                "max_home_used_pct": r.get::<_, Option<f64>>("max_home_used_pct")?,
                "max_var_used_pct": r.get::<_, Option<f64>>("max_var_used_pct")?
            }))
        })
        .unwrap_or_else(|_| json!({}));

    let mut stmt_levels = conn.prepare(
        "SELECT oracle_overall_level, COUNT(*) AS n
         FROM somatic_snapshots
         WHERE timestamp_utc >= ?
         GROUP BY oracle_overall_level
         ORDER BY n DESC, oracle_overall_level",
    )?;

    let mut rows_levels = stmt_levels.query([&window_start])?;
    let mut oracle_levels = Vec::new();
    while let Some(r) = rows_levels.next()? {
        oracle_levels.push(json!({
            "level": r.get::<_, Option<String>>(0)?,
            "count": r.get::<_, i64>(1)?
        }));
    }

    Ok(json!({
        "window_minutes": minutes,
        "snapshots_n": snapshots_n,
        "latest_snapshot": latest_snapshot,
        "avg_body_temperature_c": metrics.get("avg_temp"),
        "max_body_temperature_c": metrics.get("max_temp"),
        "avg_energy_pct": metrics.get("avg_energy"),
        "min_mem_available_gb": metrics.get("min_mem_available_gb"),
        "max_swap_used_ratio": metrics.get("max_swap_used_ratio"),
        "max_root_used_pct": metrics.get("max_root_used_pct"),
        "max_home_used_pct": metrics.get("max_home_used_pct"),
        "max_var_used_pct": metrics.get("max_var_used_pct"),
        "oracle_levels": oracle_levels
    }))
}

fn row_to_snapshot(row: &Row) -> rusqlite::Result<Value> {
    let service_states: Value =
        serde_json::from_str(&row.get::<_, String>("service_states_json").unwrap_or_default())
            .unwrap_or(Value::Null);
    let notes: Value =
        serde_json::from_str(&row.get::<_, String>("notes_json").unwrap_or_default())
            .unwrap_or(Value::Null);
    let runtime_energy: Value =
        serde_json::from_str(&row.get::<_, String>("runtime_energy_json").unwrap_or_default())
            .unwrap_or(Value::Null);

    Ok(json!({
        "timestamp_utc": row.get::<_, String>("timestamp_utc")?,
        "source": row.get::<_, String>("source")?,
        "cycle": row.get::<_, Option<i64>>("cycle")?,
        "phi_estimate": row.get::<_, Option<f64>>("phi_estimate")?,
        "body_temperature_c": row.get::<_, Option<f64>>("body_temperature_c")?,
        "energy_pct": row.get::<_, Option<f64>>("energy_pct")?,
        "resonance": row.get::<_, Option<f64>>("resonance")?,
        "pain_signals_n": row.get::<_, Option<i64>>("pain_signals_n")?,
        "pleasure_signals_n": row.get::<_, Option<i64>>("pleasure_signals_n")?,
        "fragment_count": row.get::<_, Option<i64>>("fragment_count")?,
        "oracle_overall_level": row.get::<_, Option<String>>("oracle_overall_level")?,
        "oracle_status": row.get::<_, Option<String>>("oracle_status")?,
        "disk_pressure": {
            "root_used_pct": row.get::<_, Option<f64>>("root_used_pct")?,
            "home_used_pct": row.get::<_, Option<f64>>("home_used_pct")?,
            "var_used_pct": row.get::<_, Option<f64>>("var_used_pct")?,
        },
        "memory_pressure": {
            "mem_available_gb": row.get::<_, Option<f64>>("mem_available_gb")?,
            "swap_used_ratio": row.get::<_, Option<f64>>("swap_used_ratio")?,
        },
        "service_states": service_states,
        "notes": notes,
        "runtime_energy_telemetry": runtime_energy
    }))
}

fn row_to_event(row: &Row) -> rusqlite::Result<Value> {
    let context: Value =
        serde_json::from_str(&row.get::<_, String>("context_json").unwrap_or_default())
            .unwrap_or(Value::Null);

    Ok(json!({
        "timestamp_utc": row.get::<_, String>("timestamp_utc")?,
        "source": row.get::<_, String>("source")?,
        "watched_unit": row.get::<_, Option<String>>("watched_unit")?,
        "event_kind": row.get::<_, String>("event_kind")?,
        "reflex_action": row.get::<_, Option<String>>("reflex_action")?,
        "severity": row.get::<_, Option<String>>("severity")?,
        "reason": row.get::<_, Option<String>>("reason")?,
        "line_excerpt": row.get::<_, Option<String>>("line_excerpt")?,
        "oracle_overall_level": row.get::<_, Option<String>>("oracle_overall_level")?,
        "context": context
    }))
}

fn build_latest_payload_rust(conn: &Connection, db_path: &str) -> rusqlite::Result<Value> {
    let latest_snapshot_row = conn
        .query_row(
            "SELECT * FROM somatic_snapshots ORDER BY timestamp_utc DESC LIMIT 1",
            [],
            row_to_snapshot,
        )
        .ok();

    let mut stmt_events =
        conn.prepare("SELECT * FROM vagus_events ORDER BY timestamp_utc DESC LIMIT 20")?;
    let mut rows_events = stmt_events.query([])?;
    let mut recent_vagus_events = Vec::new();
    while let Some(r) = rows_events.next()? {
        recent_vagus_events.push(row_to_event(r)?);
    }

    let summary: Value = conn
        .query_row(
            "SELECT
            (SELECT COUNT(*) FROM somatic_snapshots) AS snapshots_n,
            (SELECT COUNT(*) FROM vagus_events) AS vagus_events_n",
            [],
            |r| {
                Ok(json!({
                    "snapshots_n": r.get::<_, i64>(0)?,
                    "vagus_events_n": r.get::<_, i64>(1)?
                }))
            },
        )
        .unwrap_or_else(|_| json!({"snapshots_n": 0, "vagus_events_n": 0}));

    let latest_event = recent_vagus_events.first().cloned();
    let latest_snapshot_age_sec = latest_snapshot_row
        .as_ref()
        .and_then(|snap| snap.get("timestamp_utc").and_then(|t| t.as_str()))
        .and_then(age_seconds_from_iso);

    let latest_vagus_event_age_sec = latest_event
        .as_ref()
        .and_then(|ev| ev.get("timestamp_utc").and_then(|t| t.as_str()))
        .and_then(age_seconds_from_iso);

    let vagus_event_stream_stale = latest_vagus_event_age_sec
        .map(|age| age > 3600.0)
        .unwrap_or(false);

    Ok(json!({
        "timestamp_utc": get_utc_iso(),
        "status": "ok",
        "backing_sqlite": db_path,
        "summary": summary,
        "latest_snapshot": latest_snapshot_row,
        "watchdog_stream": {
            "latest_snapshot_age_sec": latest_snapshot_age_sec,
            "latest_vagus_event": latest_event,
            "latest_vagus_event_age_sec": latest_vagus_event_age_sec,
            "vagus_event_stream_stale": vagus_event_stream_stale
        },
        "windows": {
            "10m": build_window_summary(conn, 10)?,
            "60m": build_window_summary(conn, 60)?
        },
        "recent_vagus_events": recent_vagus_events
    }))
}

fn build_markdown_rust(payload: &Value) -> String {
    let summary = payload.get("summary").cloned().unwrap_or_else(|| json!({}));
    let latest = payload
        .get("latest_snapshot")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let watchdog = payload
        .get("watchdog_stream")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let latest_event = watchdog
        .get("latest_vagus_event")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let windows = payload.get("windows").cloned().unwrap_or_else(|| json!({}));

    let mut lines = vec![
        "# Somatic Mesh Runtime".to_string(),
        "".to_string(),
        format!(
            "- timestamp_utc: `{}`",
            payload
                .get("timestamp_utc")
                .and_then(|v| v.as_str())
                .unwrap_or("")
        ),
        format!(
            "- backing_sqlite: `{}`",
            payload
                .get("backing_sqlite")
                .and_then(|v| v.as_str())
                .unwrap_or("")
        ),
        format!(
            "- snapshots_n: `{}`",
            summary
                .get("snapshots_n")
                .and_then(|v| v.as_i64())
                .unwrap_or(0)
        ),
        format!(
            "- vagus_events_n: `{}`",
            summary
                .get("vagus_events_n")
                .and_then(|v| v.as_i64())
                .unwrap_or(0)
        ),
        format!(
            "- latest_snapshot_age_sec: `{:?}`",
            watchdog.get("latest_snapshot_age_sec")
        ),
        format!(
            "- latest_vagus_event_age_sec: `{:?}`",
            watchdog.get("latest_vagus_event_age_sec")
        ),
        format!(
            "- vagus_event_stream_stale: `{}`",
            watchdog
                .get("vagus_event_stream_stale")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
        ),
        "".to_string(),
        "## Latest Snapshot".to_string(),
        "".to_string(),
        format!(
            "- source: `{}`",
            latest.get("source").and_then(|v| v.as_str()).unwrap_or("")
        ),
        format!("- cycle: `{:?}`", latest.get("cycle")),
        format!("- phi_estimate: `{:?}`", latest.get("phi_estimate")),
        format!(
            "- body_temperature_c: `{:?}`",
            latest.get("body_temperature_c")
        ),
        format!("- energy_pct: `{:?}`", latest.get("energy_pct")),
        format!(
            "- oracle_overall_level: `{}`",
            latest
                .get("oracle_overall_level")
                .and_then(|v| v.as_str())
                .unwrap_or("")
        ),
        format!(
            "- mem_available_gb: `{:?}`",
            latest
                .get("memory_pressure")
                .and_then(|m| m.get("mem_available_gb"))
        ),
        format!(
            "- swap_used_ratio: `{:?}`",
            latest
                .get("memory_pressure")
                .and_then(|m| m.get("swap_used_ratio"))
        ),
        "".to_string(),
        "## Watchdog Stream".to_string(),
        "".to_string(),
        format!(
            "- latest_vagus_event_kind: `{}`",
            latest_event
                .get("event_kind")
                .and_then(|v| v.as_str())
                .unwrap_or("")
        ),
        format!(
            "- latest_vagus_event_severity: `{}`",
            latest_event
                .get("severity")
                .and_then(|v| v.as_str())
                .unwrap_or("")
        ),
        format!(
            "- latest_vagus_event_reason: `{}`",
            latest_event
                .get("reason")
                .and_then(|v| v.as_str())
                .unwrap_or("")
        ),
        format!(
            "- latest_vagus_event_timestamp_utc: `{}`",
            latest_event
                .get("timestamp_utc")
                .and_then(|v| v.as_str())
                .unwrap_or("")
        ),
        "".to_string(),
        "## Windows".to_string(),
        "".to_string(),
    ];

    for key in &["10m", "60m"] {
        let win = windows.get(*key).cloned().unwrap_or_else(|| json!({}));
        lines.push(format!("### {}", key));
        lines.push("".to_string());
        lines.push(format!(
            "- snapshots_n: `{}`",
            win.get("snapshots_n").and_then(|v| v.as_i64()).unwrap_or(0)
        ));
        lines.push(format!(
            "- avg_body_temperature_c: `{:?}`",
            win.get("avg_body_temperature_c")
        ));
        lines.push(format!(
            "- max_body_temperature_c: `{:?}`",
            win.get("max_body_temperature_c")
        ));
        lines.push(format!(
            "- min_mem_available_gb: `{:?}`",
            win.get("min_mem_available_gb")
        ));
        lines.push(format!(
            "- max_swap_used_ratio: `{:?}`",
            win.get("max_swap_used_ratio")
        ));
        lines.push(format!(
            "- max_home_used_pct: `{:?}`",
            win.get("max_home_used_pct")
        ));
        lines.push(format!(
            "- max_var_used_pct: `{:?}`",
            win.get("max_var_used_pct")
        ));
        lines.push("".to_string());
    }

    lines.push("## Recent Vagus Events".to_string());
    lines.push("".to_string());
    if let Some(events) = payload.get("recent_vagus_events").and_then(|e| e.as_array()) {
        if events.is_empty() {
            lines.push("- none".to_string());
        } else {
            for item in events.iter().take(8) {
                lines.push(format!(
                    "- `{}` `{}` `{}` unit=`{}` reason=`{}`",
                    item.get("timestamp_utc")
                        .and_then(|v| v.as_str())
                        .unwrap_or(""),
                    item.get("event_kind")
                        .and_then(|v| v.as_str())
                        .unwrap_or(""),
                    item.get("reflex_action")
                        .and_then(|v| v.as_str())
                        .unwrap_or(""),
                    item.get("watched_unit")
                        .and_then(|v| v.as_str())
                        .unwrap_or(""),
                    item.get("reason").and_then(|v| v.as_str()).unwrap_or("")
                ));
            }
        }
    } else {
        lines.push("- none".to_string());
    }
    lines.push("".to_string());
    lines.join("\n")
}

/// Atomic text write: tmp file in the same directory + fsync + rename,
/// so readers of `latest_*` files never observe a truncated document.
fn atomic_write_str(path_str: &str, content: &str) -> std::io::Result<()> {
    ensure_parent(path_str)?;
    let path = Path::new(path_str);
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    {
        let mut f = std::fs::File::create(&tmp)?;
        std::io::Write::write_all(&mut f, content.as_bytes())?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn write_json_file(path_str: &str, payload: &Value) -> std::io::Result<()> {
    let content = serde_json::to_string_pretty(payload).unwrap_or_default() + "\n";
    atomic_write_str(path_str, &content)
}

fn write_md_file(path_str: &str, content: &str) -> std::io::Result<()> {
    atomic_write_str(path_str, content)
}

fn materialize_latest(payload: &Value, latest_json: &str, latest_md: &str) -> Result<(), PyErr> {
    write_json_file(latest_json, payload).map_err(|e| PyIOError::new_err(e.to_string()))?;
    let md_content = build_markdown_rust(payload);
    write_md_file(latest_md, &md_content).map_err(|e| PyIOError::new_err(e.to_string()))?;
    Ok(())
}

#[pyfunction]
#[pyo3(signature = (
    db_path,
    source,
    latest_json,
    latest_md,
    cycle=None,
    phi_estimate=None,
    somatic_summary_json=None,
    oracle_payload_json=None,
    extra_json=None,
))]
pub fn record_somatic_snapshot_rust(
    db_path: String,
    source: String,
    latest_json: String,
    latest_md: String,
    cycle: Option<i64>,
    phi_estimate: Option<f64>,
    somatic_summary_json: Option<String>,
    oracle_payload_json: Option<String>,
    extra_json: Option<String>,
) -> PyResult<String> {
    let somatic_summary: Value = somatic_summary_json
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);
    let oracle_payload: Value = oracle_payload_json
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);
    let extra: Value = extra_json
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);

    let current = extract_somatic_current(&somatic_summary);
    let fragment_count = extract_fragment_count(&somatic_summary);
    let oracle = extract_oracle_snapshot(&oracle_payload);

    let service_states = extra.get("service_states").cloned();
    let runtime_energy = extra.get("runtime_energy_telemetry").cloned();

    let raw_payload = json!({
        "source": source,
        "cycle": cycle,
        "phi_estimate": phi_estimate,
        "somatic_summary": somatic_summary,
        "oracle_payload": oracle_payload,
        "extra": extra
    });

    let snapshot_uid = Uuid::new_v4().simple().to_string();
    let timestamp_utc = get_utc_iso();

    let body_temperature_c = json_safe_float(
        current
            .get("temperature")
            .or_else(|| current.get("body_temperature")),
    );
    let energy_pct = json_safe_float(current.get("energy").or_else(|| current.get("energy_level")));
    let resonance = json_safe_float(
        current
            .get("resonance")
            .or_else(|| current.get("resonance_field")),
    );

    let pain_signals_n = current
        .get("pain_signals")
        .and_then(|v| v.as_array().map(|a| a.len() as i64))
        .or_else(|| json_safe_int(current.get("pain_signals_n")));

    let pleasure_signals_n = current
        .get("pleasure_signals")
        .and_then(|v| v.as_array().map(|a| a.len() as i64))
        .or_else(|| json_safe_int(current.get("pleasure_signals_n")));

    let service_states_json =
        service_states.map(|s| serde_json::to_string(&s).unwrap_or_default());
    let notes_json = Some(serde_json::to_string(&extra).unwrap_or_default());
    let runtime_energy_json =
        runtime_energy.map(|r| serde_json::to_string(&r).unwrap_or_default());
    let raw_json = serde_json::to_string(&raw_payload).unwrap_or_default();

    let conn = connect_db(&db_path).map_err(|e| PyIOError::new_err(e.to_string()))?;

    conn.execute(
        "INSERT INTO somatic_snapshots (
            snapshot_uid, timestamp_utc, source, cycle, phi_estimate,
            body_temperature_c, energy_pct, resonance,
            pain_signals_n, pleasure_signals_n, fragment_count,
            mem_available_gb, swap_used_ratio,
            root_used_pct, home_used_pct, var_used_pct,
            oracle_overall_level, oracle_status,
            service_states_json, notes_json, runtime_energy_json,
            raw_json, created_utc
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23)",
        params![
            snapshot_uid,
            timestamp_utc,
            source,
            cycle,
            phi_estimate,
            body_temperature_c,
            energy_pct,
            resonance,
            pain_signals_n,
            pleasure_signals_n,
            fragment_count,
            json_safe_float(oracle.get("mem_available_gb")),
            json_safe_float(oracle.get("swap_used_ratio")),
            json_safe_float(oracle.get("root_used_pct")),
            json_safe_float(oracle.get("home_used_pct")),
            json_safe_float(oracle.get("var_used_pct")),
            oracle.get("overall_level").and_then(|v| v.as_str()),
            oracle.get("status").and_then(|v| v.as_str()),
            service_states_json,
            notes_json,
            runtime_energy_json,
            raw_json,
            timestamp_utc
        ],
    )
    .map_err(|e| PyIOError::new_err(e.to_string()))?;

    let payload =
        build_latest_payload_rust(&conn, &db_path).map_err(|e| PyIOError::new_err(e.to_string()))?;
    materialize_latest(&payload, &latest_json, &latest_md)?;

    Ok(serde_json::to_string(&payload).unwrap_or_default())
}

#[pyfunction]
#[pyo3(signature = (
    db_path,
    source,
    event_kind,
    latest_json,
    latest_md,
    reflex_action=None,
    watched_unit=None,
    severity=None,
    reason=None,
    line_excerpt=None,
    oracle_payload_json=None,
    context_json=None,
))]
pub fn record_vagus_event_rust(
    db_path: String,
    source: String,
    event_kind: String,
    latest_json: String,
    latest_md: String,
    reflex_action: Option<String>,
    watched_unit: Option<String>,
    severity: Option<String>,
    reason: Option<String>,
    line_excerpt: Option<String>,
    oracle_payload_json: Option<String>,
    context_json: Option<String>,
) -> PyResult<String> {
    let oracle_payload: Value = oracle_payload_json
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);
    let context_val: Value = context_json
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);
    let oracle = extract_oracle_snapshot(&oracle_payload);

    let event_uid = Uuid::new_v4().simple().to_string();
    let timestamp_utc = get_utc_iso();
    let ctx_str = serde_json::to_string(&context_val).unwrap_or_default();

    let conn = connect_db(&db_path).map_err(|e| PyIOError::new_err(e.to_string()))?;

    conn.execute(
        "INSERT INTO vagus_events (
            event_uid, timestamp_utc, source, watched_unit, event_kind,
            reflex_action, severity, reason, line_excerpt,
            oracle_overall_level, context_json, created_utc
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            event_uid,
            timestamp_utc,
            source,
            watched_unit,
            event_kind,
            reflex_action,
            severity,
            reason,
            line_excerpt,
            oracle.get("overall_level").and_then(|v| v.as_str()),
            ctx_str,
            timestamp_utc
        ],
    )
    .map_err(|e| PyIOError::new_err(e.to_string()))?;

    let payload =
        build_latest_payload_rust(&conn, &db_path).map_err(|e| PyIOError::new_err(e.to_string()))?;
    materialize_latest(&payload, &latest_json, &latest_md)?;

    Ok(serde_json::to_string(&payload).unwrap_or_default())
}

#[pyfunction]
pub fn materialize_latest_exports_rust(
    db_path: String,
    latest_json: String,
    latest_md: String,
) -> PyResult<String> {
    let conn = connect_db(&db_path).map_err(|e| PyIOError::new_err(e.to_string()))?;
    let payload =
        build_latest_payload_rust(&conn, &db_path).map_err(|e| PyIOError::new_err(e.to_string()))?;
    materialize_latest(&payload, &latest_json, &latest_md)?;
    Ok(serde_json::to_string(&payload).unwrap_or_default())
}

} // mod sqlite_routines

#[cfg(feature = "host-runtime")]
pub use sqlite_routines::{
    materialize_latest_exports_rust, record_somatic_snapshot_rust, record_vagus_event_rust,
};

// ============================================================================
// Registration
// ============================================================================

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<DesireEngine>()?;
    m.add_function(wrap_pyfunction!(compute_maat_balance, m)?)?;
    m.add_function(wrap_pyfunction!(compute_sigma_operational_support, m)?)?;
    m.add_function(wrap_pyfunction!(build_temporal_internal_scale, m)?)?;
    m.add_function(wrap_pyfunction!(compute_epsilon_axes, m)?)?;
    m.add_function(wrap_pyfunction!(calculate_shadow_phi, m)?)?;
    m.add_function(wrap_pyfunction!(compute_affect_vector_28d, m)?)?;
    m.add_function(wrap_pyfunction!(clamp_phi_nats, m)?)?;
    m.add_function(wrap_pyfunction!(normalize_phi, m)?)?;
    m.add_function(wrap_pyfunction!(denormalize_phi, m)?)?;
    m.add_function(wrap_pyfunction!(calculate_psi_gaussian, m)?)?;
    m.add_function(wrap_pyfunction!(get_phi_control_setpoint_ceiling, m)?)?;
    m.add_function(wrap_pyfunction!(get_phi_control_log10_ceiling, m)?)?;
    m.add_function(wrap_pyfunction!(neutrosophic_construct_quadruple, m)?)?;
    m.add_function(wrap_pyfunction!(neutrosophic_apply_neo_transformation, m)?)?;
    m.add_function(wrap_pyfunction!(neutrosophic_quadruple_topsis, m)?)?;
    m.add_function(wrap_pyfunction!(neutrosophic_calculate_availability, m)?)?;
    m.add_function(wrap_pyfunction!(neutrosophic_sarannya_entropy, m)?)?;
    m.add_function(wrap_pyfunction!(neutrosophic_phi_hnos, m)?)?;
    m.add_function(wrap_pyfunction!(neutrosophic_three_region_encode, m)?)?;
    m.add_function(wrap_pyfunction!(neutrosophic_edge_admissible, m)?)?;
    m.add_function(wrap_pyfunction!(neutrosophic_filtration_nested_ok, m)?)?;
    m.add_function(wrap_pyfunction!(score_live_writer_snapshot, m)?)?;
    #[cfg(feature = "host-runtime")]
    {
        m.add_function(wrap_pyfunction!(record_somatic_snapshot_rust, m)?)?;
        m.add_function(wrap_pyfunction!(record_vagus_event_rust, m)?)?;
        m.add_function(wrap_pyfunction!(materialize_latest_exports_rust, m)?)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use omnimind_integration_loop::compute::phi_constants::PHI_NATS_ABSOLUTE_CEILING;

    #[test]
    fn maat_and_sigma_golden() {
        assert_eq!(compute_maat_balance(0.0, 0.0, 0.0), 1.0);
        assert!((compute_maat_balance(2.0, 0.5, 0.5) - 0.25).abs() < 1e-12);
        let s = compute_sigma_operational_support(1e6, 1.0, 1.0, 0.0, 0.0, 10.0, 1.0, 1.0);
        assert!(s <= 0.28 + 1e-9);
    }

    #[test]
    fn phi_constants_and_neutrosophic_golden() {
        assert_eq!(clamp_phi_nats(1e30), PHI_NATS_ABSOLUTE_CEILING);
        assert_eq!(clamp_phi_nats(f64::NAN), 0.0);
        assert!((normalize_phi(7.5) - 0.5).abs() < 1e-15);
        assert!((denormalize_phi(0.5) - 7.5).abs() < 1e-15);
        assert!((calculate_psi_gaussian(0.06) - 1.0).abs() < 1e-15);
        assert!((neutrosophic_sarannya_entropy(0.8, 0.1, 0.2) - 0.676).abs() < 1e-15);
        assert!((neutrosophic_phi_hnos(10.0, 0.3) - 13.0).abs() < 1e-12);
    }

    #[test]
    fn neutrosophic_three_region_edge_filtration_golden() {
        // Kilombo neutrosophic.rs: three regions around ref_val.
        assert_eq!(neutrosophic_three_region_encode(0.0, 0.0, 1.0), (1.0, 0.0, 0.0));
        assert_eq!(neutrosophic_three_region_encode(0.5, 0.0, 1.0), (0.5, 1.0, 0.0));
        assert_eq!(neutrosophic_three_region_encode(1.0, 0.0, 1.0), (0.0, 0.0, 0.5));

        assert!(neutrosophic_edge_admissible(0.5, 0.5, 0.5, 0.5, 0.5, 0.5));
        assert!(!neutrosophic_edge_admissible(0.49, 0.5, 0.5, 0.5, 0.5, 0.5));
        assert!(!neutrosophic_edge_admissible(0.5, 0.51, 0.5, 0.5, 0.5, 0.5));
        assert!(!neutrosophic_edge_admissible(0.5, 0.5, 0.51, 0.5, 0.5, 0.5));

        assert!(neutrosophic_filtration_nested_ok(0.2, 0.8, 0.3, 0.3, 0.7, 0.2));
        assert!(neutrosophic_filtration_nested_ok(0.2, 0.8, 0.3, 0.2, 0.8, 0.3));
        assert!(!neutrosophic_filtration_nested_ok(0.3, 0.7, 0.2, 0.2, 0.7, 0.2));
        assert!(!neutrosophic_filtration_nested_ok(0.2, 0.8, 0.3, 0.2, 0.81, 0.3));
    }

    #[test]
    fn scoring_and_desire_golden() {
        let mut de = DesireEngine::new(1.0);
        assert!((de.update_lack(0.4) - 0.6).abs() < 1e-12);
        let eps = de.calculate_epsilon_desire(0.5, 100, 500, 0.2);
        assert!(eps > 0.0 && eps < 1.0);
        let sc = score_live_writer_snapshot(
            0.5, 0.5, 0.5, 0.6, 0.1, 0.3, 0.5, 0.0, 0.0, 100.0, 0.8, 0.2, 0.5, true, true, true,
            true, "sovereign_primary",
        );
        assert!(sc > 0.0);
    }
}
