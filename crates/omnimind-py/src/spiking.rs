// SPDX-License-Identifier: Apache-2.0
//! PyO3 bindings for `omnimind-spiking::pulsional::FourthKnotRegister`.

use omnimind_spiking::pulsional::FourthKnotRegister;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

fn validate_finite(name: &str, val: f64) -> Result<(), String> {
    if !val.is_finite() {
        return Err(format!("{name} must be finite"));
    }
    Ok(())
}

fn validate_hysteresis(threshold_on: f64, threshold_off: f64, min_dwell_s: f64) -> Result<(), String> {
    validate_finite("threshold_on", threshold_on)?;
    validate_finite("threshold_off", threshold_off)?;
    validate_finite("min_dwell_s", min_dwell_s)?;
    if threshold_on < 0.0 || threshold_off < 0.0 {
        return Err("threshold_on and threshold_off must be >= 0.0".to_string());
    }
    if threshold_off >= threshold_on {
        return Err(format!(
            "threshold_off ({threshold_off}) must be < threshold_on ({threshold_on})"
        ));
    }
    if min_dwell_s < 0.0 {
        return Err(format!("min_dwell_s must be >= 0.0, got {min_dwell_s}"));
    }
    Ok(())
}

fn validate_min_dwell_s(min_dwell_s: f64) -> Result<(), String> {
    validate_finite("min_dwell_s", min_dwell_s)?;
    if min_dwell_s < 0.0 {
        return Err(format!("min_dwell_s must be >= 0.0, got {min_dwell_s}"));
    }
    Ok(())
}

fn validate_tension_ema_tau_s(tension_ema_tau_s: f64) -> Result<(), String> {
    validate_finite("tension_ema_tau_s", tension_ema_tau_s)?;
    if tension_ema_tau_s <= 0.0 {
        return Err(format!(
            "tension_ema_tau_s must be > 0.0, got {tension_ema_tau_s}"
        ));
    }
    Ok(())
}

/// 4th-knot (`sinthoma`) singular hysteresis register decoupled from the INRC orbit.
#[pyclass(name = "FourthKnotRegister", unsendable)]
pub struct PyFourthKnotRegister {
    inner: FourthKnotRegister,
}

#[pymethods]
impl PyFourthKnotRegister {
    #[new]
    fn new() -> Self {
        Self {
            inner: FourthKnotRegister::default(),
        }
    }

    #[staticmethod]
    #[pyo3(signature = (threshold_on, threshold_off, min_dwell_s=0.0))]
    fn with_hysteresis(
        threshold_on: f64,
        threshold_off: f64,
        min_dwell_s: f64,
    ) -> PyResult<Self> {
        validate_hysteresis(threshold_on, threshold_off, min_dwell_s)
            .map_err(PyValueError::new_err)?;
        Ok(Self {
            inner: FourthKnotRegister::with_hysteresis(threshold_on, threshold_off, min_dwell_s),
        })
    }

    fn with_min_dwell_s<'py>(
        mut slf: PyRefMut<'py, Self>,
        min_dwell_s: f64,
    ) -> PyResult<PyRefMut<'py, Self>> {
        validate_min_dwell_s(min_dwell_s).map_err(PyValueError::new_err)?;
        let taken = std::mem::take(&mut slf.inner);
        slf.inner = taken.with_min_dwell_s(min_dwell_s);
        Ok(slf)
    }

    fn with_tension_ema_tau_s<'py>(
        mut slf: PyRefMut<'py, Self>,
        tension_ema_tau_s: f64,
    ) -> PyResult<PyRefMut<'py, Self>> {
        validate_tension_ema_tau_s(tension_ema_tau_s).map_err(PyValueError::new_err)?;
        let taken = std::mem::take(&mut slf.inner);
        slf.inner = taken.with_tension_ema_tau_s(tension_ema_tau_s);
        Ok(slf)
    }

    fn step(
        &mut self,
        drive_xi: f64,
        ego_zeta: f64,
        sublimation_lambda: f64,
        inconsistency: f64,
    ) -> PyResult<f64> {
        for (name, val) in [
            ("drive_xi", drive_xi),
            ("ego_zeta", ego_zeta),
            ("sublimation_lambda", sublimation_lambda),
            ("inconsistency", inconsistency),
        ] {
            if !val.is_finite() {
                return Err(PyValueError::new_err(format!("{name} must be finite")));
            }
        }
        Ok(self
            .inner
            .step(drive_xi, ego_zeta, sublimation_lambda, inconsistency))
    }

    fn step_with_dt(
        &mut self,
        drive_xi: f64,
        ego_zeta: f64,
        sublimation_lambda: f64,
        inconsistency: f64,
        dt_s: f64,
    ) -> PyResult<f64> {
        for (name, val) in [
            ("drive_xi", drive_xi),
            ("ego_zeta", ego_zeta),
            ("sublimation_lambda", sublimation_lambda),
            ("inconsistency", inconsistency),
            ("dt_s", dt_s),
        ] {
            if !val.is_finite() {
                return Err(PyValueError::new_err(format!("{name} must be finite")));
            }
        }
        Ok(self.inner.step_with_dt(
            drive_xi,
            ego_zeta,
            sublimation_lambda,
            inconsistency,
            dt_s,
        ))
    }

    fn is_active(&self) -> bool {
        self.inner.active
    }

    fn tension_ema(&self) -> Option<f64> {
        self.inner.tension_ema
    }

    fn dwell_elapsed_s(&self) -> f64 {
        self.inner.active_elapsed_s
    }

    #[getter]
    fn state(&self) -> f64 {
        self.inner.state
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyFourthKnotRegister>()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hysteresis_rejects_non_finite_and_invalid_ranges() {
        assert!(validate_hysteresis(0.30, 0.06, 0.0).is_ok());
        assert!(validate_hysteresis(0.30, 0.06, 2.5).is_ok());

        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(validate_hysteresis(bad, 0.06, 0.0).is_err());
            assert!(validate_hysteresis(0.30, bad, 0.0).is_err());
            assert!(validate_hysteresis(0.30, 0.06, bad).is_err());
        }

        assert!(validate_hysteresis(-0.1, 0.06, 0.0).is_err());
        assert!(validate_hysteresis(0.30, -0.01, 0.0).is_err());
        assert!(validate_hysteresis(0.30, 0.30, 0.0).is_err());
        assert!(validate_hysteresis(0.20, 0.50, 0.0).is_err());
        assert!(validate_hysteresis(0.30, 0.06, -0.5).is_err());
    }

    #[test]
    fn min_dwell_s_rejects_non_finite_and_negative() {
        assert!(validate_min_dwell_s(0.0).is_ok());
        assert!(validate_min_dwell_s(15.0).is_ok());

        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.001] {
            assert!(validate_min_dwell_s(bad).is_err());
        }
    }

    #[test]
    fn tension_ema_tau_s_rejects_non_finite_and_non_positive() {
        assert!(validate_tension_ema_tau_s(0.01).is_ok());
        assert!(validate_tension_ema_tau_s(2.0).is_ok());

        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -1.5] {
            assert!(validate_tension_ema_tau_s(bad).is_err());
        }
    }
}
