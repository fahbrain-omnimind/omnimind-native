// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Surface PyO3 compatível com o `omnimind_freud10d` do Kilombo.
//!
//! O core permanece em `omnimind-kernel-core` (Rust puro). Este módulo expõe
//! a classe `Freud10DApparatus` e `freudian_values_from_state` no raiz de
//! `omnimind_native`, replicando a surface PyO3 do Kilombo — inclusive a
//! convenção neutrosofica Kilombo (F de penalidade global, I=max(0,1-T-F)),
//! que é diferente do `neutrosophic()` independente do core.
//!
//! Contrato/limitacoes:
//! - `reset` reproduz o Kilombo (state/historicos; `prev_state` mantido).
//! - `neutrosophic_state` é a convenção Kilombo; o core `neutrosophic()`
//!   continua sendo a convenção de evidencia independente.
//! - A surface PyO3 ausente no core (state_dict, metrics, INRC, etc.) e
//!   implementada aqui sobre o core. Ver `docs/PARITY_DIVERGENCES.md`.

use omnimind_kernel_core::freud10d::{Freud10DApparatus, DIM_NAMES, FORWARD_ITERS, N_DIMS};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

#[derive(Debug, Clone)]
pub struct Metrics10D {
    pub state: [f32; N_DIMS],
    pub topographic: [f64; 5],
    pub structural: [f64; 4],
    pub transference: f64,
    pub sublimation: f64,
    pub tension: f64,
    pub pleasure: f64,
}

pub fn topographic_values(state: &[f32; N_DIMS], w: &[[f32; N_DIMS]; N_DIMS]) -> [f64; 5] {
    [
        state[2] as f64, // conscious = omega
        state[3] as f64, // preconscious = theta
        state[4] as f64, // unconscious = upsilon
        w[3][4] as f64,  // repression: theta -> upsilon
        w[4][1] as f64,  // return_repressed: upsilon -> psi
    ]
}

pub fn structural_values(state: &[f32; N_DIMS]) -> [f64; 4] {
    let conflict = (state[5] - state[7]).abs();
    [
        state[5] as f64, // id_drive = xi
        state[6] as f64, // ego_mediation = zeta
        state[7] as f64, // superego_censorship = eta
        conflict as f64,
    ]
}

/// Convenção Kilombo: F = penalidade global de tensao; I = max(0, 1-T-F).
pub fn neutrosophic_state_kilombo(state: &[f32; N_DIMS]) -> [(f64, f64, f64); N_DIMS] {
    let mean_abs: f32 = state.iter().map(|x| x.abs()).sum::<f32>() / N_DIMS as f32;
    let f = (mean_abs - 0.5).clamp(0.0, 0.5) as f64;
    let mut out = [(0.0f64, 0.0f64, 0.0f64); N_DIMS];
    for (i, slot) in out.iter_mut().enumerate() {
        let t = state[i].abs().min(1.0) as f64;
        let i_val = (1.0 - t - f).max(0.0);
        *slot = (t, i_val, f);
    }
    out
}

pub fn inrc_identity_values(state: &[f32; N_DIMS]) -> [f32; N_DIMS] {
    *state
}

pub fn inrc_negate_values(state: &[f32; N_DIMS]) -> [f32; N_DIMS] {
    let mut s = *state;
    for v in s.iter_mut() {
        *v = -*v;
    }
    s
}

pub fn inrc_reciprocate_values(state: &[f32; N_DIMS]) -> [f32; N_DIMS] {
    let mut s = *state;
    s.swap(6, 7); // zeta <-> eta
    s.swap(5, 9); // xi <-> lambda
    s.swap(0, 2); // phi <-> omega
    s
}

pub fn inrc_compensate_values(state: &[f32; N_DIMS]) -> [f32; N_DIMS] {
    let mut s = *state;
    let ego_super_mean = (s[6] + s[7]) / 2.0;
    s[6] = s[6] * 0.70 + ego_super_mean * 0.30;
    s[7] = s[7] * 0.70 + ego_super_mean * 0.30;
    let tension: f32 = s.iter().map(|x| x.abs()).sum::<f32>() / N_DIMS as f32;
    if tension > 0.7 {
        let scale = 0.7 / tension;
        for v in s.iter_mut() {
            *v *= scale;
        }
    }
    s
}

pub fn inrc_recommend_values(state: &[f32; N_DIMS]) -> (String, String) {
    let mean_abs: f32 = state.iter().map(|x| x.abs()).sum::<f32>() / N_DIMS as f32;
    let ego_super_diff = (state[6] - state[7]).abs();
    let id_val = state[5].abs();
    let omega_val = state[2].abs();

    if ego_super_diff > 0.4 {
        (
            "C".to_string(),
            format!("ego_superego_imbalance={:.3}", ego_super_diff),
        )
    } else if id_val > 0.7 && omega_val < 0.3 {
        (
            "R".to_string(),
            format!(
                "id_drive_high={:.3}_consciousness_low={:.3}",
                id_val, omega_val
            ),
        )
    } else if mean_abs < 0.15 {
        (
            "N".to_string(),
            format!("stagnant_field_mean_abs={:.3}", mean_abs),
        )
    } else {
        (
            "I".to_string(),
            format!("coherent_field_mean_abs={:.3}", mean_abs),
        )
    }
}

pub fn freudian_values_from_state_values(state: &[f32; N_DIMS]) -> [(&'static str, f64); 7] {
    [
        ("phi", state[0] as f64),
        ("psi", state[1] as f64),
        ("sigma", state[7] as f64),   // superego (lei)
        ("epsilon", state[5] as f64), // pulsao (id)
        ("omega", state[2] as f64),
        ("lambda_", state[9] as f64),
        ("zeta", state[6] as f64),
    ]
}

pub fn build_metrics10d(
    state: &[f32; N_DIMS],
    w: &[[f32; N_DIMS]; N_DIMS],
    tension_last: f32,
    pleasure_last: f32,
) -> Metrics10D {
    Metrics10D {
        state: *state,
        topographic: topographic_values(state, w),
        structural: structural_values(state),
        transference: state[8] as f64,
        sublimation: state[9] as f64,
        tension: tension_last as f64,
        pleasure: pleasure_last as f64,
    }
}

#[pyclass(name = "Freud10DApparatus", unsendable)]
pub struct PyFreud10DApparatus {
    inner: Freud10DApparatus,
}

#[pymethods]
impl PyFreud10DApparatus {
    #[new]
    #[pyo3(signature = (n_neurons_per_dim=128))]
    fn new(n_neurons_per_dim: usize) -> PyResult<Self> {
        Ok(Self {
            inner: Freud10DApparatus::new(n_neurons_per_dim),
        })
    }

    fn forward(&mut self, perception: Vec<f32>) -> PyResult<(f32, Vec<f32>)> {
        let (omega, state) = self.inner.forward(&perception);
        Ok((omega, state.to_vec()))
    }

    #[getter]
    fn state_vector(&self) -> Vec<f32> {
        self.inner.state.to_vec()
    }

    fn state_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let d = PyDict::new(py);
        for (i, name) in DIM_NAMES.iter().enumerate() {
            d.set_item(*name, self.inner.state[i] as f64)?;
        }
        Ok(d)
    }

    fn topographic_flow<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let w = self.inner.connectivity();
        let v = topographic_values(&self.inner.state, &w);
        let d = PyDict::new(py);
        d.set_item("conscious", v[0])?;
        d.set_item("preconscious", v[1])?;
        d.set_item("unconscious", v[2])?;
        d.set_item("repression", v[3])?;
        d.set_item("return_repressed", v[4])?;
        Ok(d)
    }

    fn structural_conflict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let v = structural_values(&self.inner.state);
        let d = PyDict::new(py);
        d.set_item("id_drive", v[0])?;
        d.set_item("ego_mediation", v[1])?;
        d.set_item("superego_censorship", v[2])?;
        d.set_item("conflict_intensity", v[3])?;
        Ok(d)
    }

    fn get_10d_metrics<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let w = self.inner.connectivity();
        let tension = self.inner.tension_history.last().copied().unwrap_or(0.0);
        let pleasure = self.inner.pleasure_history.last().copied().unwrap_or(0.0);
        let m = build_metrics10d(&self.inner.state, &w, tension, pleasure);

        let d = PyDict::new(py);
        let lst = PyList::empty(py);
        for v in m.state {
            lst.append(v as f64)?;
        }
        d.set_item("state_10d", lst)?;

        let topo = PyDict::new(py);
        topo.set_item("conscious", m.topographic[0])?;
        topo.set_item("preconscious", m.topographic[1])?;
        topo.set_item("unconscious", m.topographic[2])?;
        topo.set_item("repression", m.topographic[3])?;
        topo.set_item("return_repressed", m.topographic[4])?;
        d.set_item("topographic", topo)?;

        let structural = PyDict::new(py);
        structural.set_item("id_drive", m.structural[0])?;
        structural.set_item("ego_mediation", m.structural[1])?;
        structural.set_item("superego_censorship", m.structural[2])?;
        structural.set_item("conflict_intensity", m.structural[3])?;
        d.set_item("structural", structural)?;

        d.set_item("transference", m.transference)?;
        d.set_item("sublimation", m.sublimation)?;
        d.set_item("tension", m.tension)?;
        d.set_item("pleasure", m.pleasure)?;
        Ok(d)
    }

    #[getter]
    fn tension_history_len(&self) -> usize {
        self.inner.tension_history.len()
    }

    fn tension_window(&self, n: usize) -> Vec<f32> {
        let len = self.inner.tension_history.len();
        let start = len.saturating_sub(n);
        self.inner.tension_history[start..].to_vec()
    }

    fn reset(&mut self) {
        self.inner.reset();
    }

    #[staticmethod]
    fn version() -> &'static str {
        env!("CARGO_PKG_VERSION")
    }

    fn inrc_identity(&self) -> Vec<f32> {
        inrc_identity_values(&self.inner.state).to_vec()
    }

    fn inrc_negate(&self) -> Vec<f32> {
        inrc_negate_values(&self.inner.state).to_vec()
    }

    fn inrc_reciprocate(&self) -> Vec<f32> {
        inrc_reciprocate_values(&self.inner.state).to_vec()
    }

    fn inrc_compensate(&self) -> Vec<f32> {
        inrc_compensate_values(&self.inner.state).to_vec()
    }

    fn neutrosophic_state<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let values = neutrosophic_state_kilombo(&self.inner.state);
        let d = PyDict::new(py);
        for (i, name) in DIM_NAMES.iter().enumerate() {
            let triple = PyDict::new(py);
            triple.set_item("T", values[i].0)?;
            triple.set_item("I", values[i].1)?;
            triple.set_item("F", values[i].2)?;
            d.set_item(*name, triple)?;
        }
        Ok(d)
    }

    fn inrc_recommend(&self) -> (String, String) {
        inrc_recommend_values(&self.inner.state)
    }
}

#[pyfunction]
fn freudian_values_from_state<'py>(
    py: Python<'py>,
    state_vec: Vec<f32>,
) -> PyResult<Bound<'py, PyDict>> {
    if state_vec.len() < N_DIMS {
        return Err(PyValueError::new_err(format!(
            "state_vec must have at least {N_DIMS} elements"
        )));
    }
    let arr: [f32; N_DIMS] = state_vec[..N_DIMS]
        .try_into()
        .map_err(|_| PyValueError::new_err("failed to copy state_vec"))?;
    let d = PyDict::new(py);
    for (k, v) in freudian_values_from_state_values(&arr) {
        d.set_item(k, v)?;
    }
    Ok(d)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyFreud10DApparatus>()?;
    m.add_function(wrap_pyfunction!(freudian_values_from_state, m)?)?;
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add("N_DIMS", N_DIMS)?;
    m.add("FORWARD_ITERS", FORWARD_ITERS)?;
    Ok(())
}

#[cfg(test)]
#[allow(clippy::excessive_precision)] // golden fixtures intentionally carry full precision
mod tests {
    use super::*;
    use omnimind_kernel_core::freud10d::Freud10DApparatus;

    const STEP3: [f32; N_DIMS] = [
        -0.015179997310042381,
        -0.024123238399624825,
        -0.03897524252533913,
        -0.021094784140586853,
        -0.012234517373144627,
        -0.019483670592308044,
        -0.05267380550503731,
        -0.013050866313278675,
        -0.024126609787344933,
        -0.02408604323863983,
    ];

    fn app_with(state: [f32; N_DIMS]) -> (Freud10DApparatus, [[f32; N_DIMS]; N_DIMS]) {
        let mut app = Freud10DApparatus::new(128);
        app.state = state;
        let w = app.connectivity();
        (app, w)
    }

    fn close(a: f64, b: f64, tol: f64, label: &str) {
        assert!((a - b).abs() <= tol, "{label}: {a} != {b} (tol {tol})");
    }

    #[test]
    fn golden_topo_structural_metrics() {
        let (app, w) = app_with(STEP3);
        let topo = topographic_values(&app.state, &w);
        close(topo[0], -0.03897524252533913, 1e-6, "conscious");
        close(topo[1], -0.021094784140586853, 1e-6, "preconscious");
        close(topo[2], -0.012234517373144627, 1e-6, "unconscious");
        close(topo[3], 0.30000001192092896, 1e-6, "repression");
        close(topo[4], 0.20000000298023224, 1e-6, "return_repressed");

        let structural = structural_values(&app.state);
        close(structural[0], -0.019483670592308044, 1e-6, "id_drive");
        close(structural[1], -0.05267380550503731, 1e-6, "ego_mediation");
        close(
            structural[2],
            -0.013050866313278675,
            1e-6,
            "superego_censorship",
        );
        close(
            structural[3],
            0.006432804279029369,
            1e-6,
            "conflict_intensity",
        );

        let m = build_metrics10d(&app.state, &w, 0.2450287640094757, 0.36155810952186584);
        close(m.transference, -0.024126609787344933, 1e-6, "transference");
        close(m.sublimation, -0.02408604323863983, 1e-6, "sublimation");
        close(m.tension, 0.2450287640094757, 1e-12, "tension");
        close(m.pleasure, 0.36155810952186584, 1e-12, "pleasure");
        assert_eq!(m.state, STEP3);
    }

    #[test]
    fn golden_neutrosophic_kilombo() {
        let vals = neutrosophic_state_kilombo(&STEP3);
        for i in 0..N_DIMS {
            let t = STEP3[i].abs().min(1.0) as f64;
            close(vals[i].0, t, 1e-7, "T");
            // mean_abs ~0.025 < 0.5 -> F=0, I=1-T
            assert_eq!(vals[i].2, 0.0);
            close(vals[i].1, 1.0 - t, 1e-7, "I");
        }

        // F > 0 quando a media abs passa de 0.5; I colapsa em 0 se T+F>1.
        let high = [0.8f32; N_DIMS];
        let hv = neutrosophic_state_kilombo(&high);
        close(hv[0].0, 0.8, 1e-7, "high T");
        close(hv[0].1, 0.0, 1e-7, "high I");
        close(hv[0].2, 0.3, 1e-7, "high F");
    }

    #[test]
    fn golden_inrc_and_freudian_values() {
        let (app, _) = app_with(STEP3);

        assert_eq!(inrc_identity_values(&app.state), app.state);
        let neg = inrc_negate_values(&app.state);
        for i in 0..N_DIMS {
            close(neg[i] as f64, -(app.state[i] as f64), 1e-7, "negate");
        }

        let recip = inrc_reciprocate_values(&app.state);
        close(
            recip[0] as f64,
            -0.03897524252533913,
            1e-6,
            "recip phi<-omega",
        );
        close(
            recip[2] as f64,
            -0.015179997310042381,
            1e-6,
            "recip omega<-phi",
        );
        close(
            recip[5] as f64,
            -0.02408604323863983,
            1e-6,
            "recip xi<-lambda",
        );
        close(
            recip[9] as f64,
            -0.019483670592308044,
            1e-6,
            "recip lambda<-xi",
        );
        close(
            recip[6] as f64,
            -0.013050866313278675,
            1e-6,
            "recip zeta<-eta",
        );
        close(
            recip[7] as f64,
            -0.05267380550503731,
            1e-6,
            "recip eta<-zeta",
        );

        let comp = inrc_compensate_values(&app.state);
        close(
            comp[6] as f64,
            -0.046730365604162216,
            1e-6,
            "compensate zeta",
        );
        close(comp[7] as f64, -0.01899430714547634, 1e-6, "compensate eta");

        assert_eq!(
            inrc_recommend_values(&app.state),
            ("N".to_string(), "stagnant_field_mean_abs=0.025".to_string())
        );

        let f = freudian_values_from_state_values(&app.state);
        assert_eq!(f.len(), 7);
        assert_eq!(f[0].0, "phi");
        assert_eq!(f[1].0, "psi");
        assert_eq!(f[2].0, "sigma");
        assert_eq!(f[3].0, "epsilon");
        assert_eq!(f[4].0, "omega");
        assert_eq!(f[5].0, "lambda_");
        assert_eq!(f[6].0, "zeta");
        close(f[0].1, STEP3[0] as f64, 1e-7, "phi");
        close(f[1].1, STEP3[1] as f64, 1e-7, "psi");
        close(f[2].1, STEP3[7] as f64, 1e-7, "sigma=eta");
        close(f[3].1, STEP3[5] as f64, 1e-7, "epsilon=xi");
        close(f[4].1, STEP3[2] as f64, 1e-7, "omega");
        close(f[5].1, STEP3[9] as f64, 1e-7, "lambda_");
        close(f[6].1, STEP3[6] as f64, 1e-7, "zeta");
    }
}
