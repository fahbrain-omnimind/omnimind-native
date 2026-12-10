//! Pure `state_builder` functions for slice 0/1.
//!
//! Injected inputs only: no filesystem, no sockets, no writes. The output is a
//! JSON object plus `absent_fields`; missing/invalid values are Null, never 0.

use serde_json::{Map, Value};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Default)]
pub struct StateInput {
    pub phi: Option<f64>,
    pub psi: Option<f64>,
    pub sigma: Option<f64>,
    pub epsilon: Option<f64>,
    pub axe_kernel: Option<f64>,
    pub axe_vitality_100: Option<f64>,
    pub dodeca_phi: Option<f64>,
    pub dodeca_maat: Option<f64>,
    pub dodeca_gamma: Option<f64>,
    pub maat_kernel: Option<f64>,
    pub gamma_kernel: Option<f64>,
    pub phi_unit_map: Option<Value>,
    pub writers_total: Option<u64>,
    pub writers_active: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateOutput {
    pub value: Value,
    pub absent_fields: Vec<String>,
}

fn finite(value: Option<f64>) -> Option<f64> {
    value.filter(|value| value.is_finite())
}

fn number(value: f64) -> Value {
    serde_json::Number::from_f64(value)
        .map(Value::Number)
        .unwrap_or(Value::Null)
}

fn mark(absent: &mut BTreeSet<String>, field: &str) {
    absent.insert(field.to_string());
}

pub fn build_state(input: &StateInput) -> StateOutput {
    let mut absent = BTreeSet::new();

    let phi_raw = finite(input.phi);
    let phi: Option<f64> = match phi_raw {
        Some(raw) if raw > 1.0 => match finite(input.dodeca_phi) {
            Some(dodeca) => Some(dodeca),
            None => Some((raw / 15.0).floor()),
        },
        Some(value) => Some(value),
        None => {
            mark(&mut absent, "phi");
            None
        }
    };

    let psi = finite(input.psi);
    let sigma = finite(input.sigma);
    let epsilon = finite(input.epsilon);
    if psi.is_none() {
        mark(&mut absent, "psi");
    }
    if sigma.is_none() {
        mark(&mut absent, "sigma");
    }
    if epsilon.is_none() {
        mark(&mut absent, "epsilon");
    }

    let expanded = match (phi, psi, sigma, epsilon) {
        (Some(phi), Some(psi), Some(sigma), Some(epsilon)) => Some(phi + psi + sigma + epsilon),
        _ => None,
    };

    let maat_kernel = finite(input.maat_kernel);
    let gamma_kernel = finite(input.gamma_kernel);
    let maat = finite(input.dodeca_maat).or(maat_kernel);
    let gamma = finite(input.dodeca_gamma).or(gamma_kernel);
    if maat.is_none() {
        mark(&mut absent, "maat");
    }
    if gamma.is_none() {
        mark(&mut absent, "gamma");
    }

    let axe_kernel = finite(input.axe_kernel);
    let axe_vitality_100 =
        finite(input.axe_vitality_100).or_else(|| axe_kernel.map(|value| value * 50.0));
    let blit_axe = match axe_vitality_100 {
        Some(value) if value > 0.0 => Some(100.0),
        Some(_) => Some(0.0),
        None => {
            mark(&mut absent, "blit_axe");
            None
        }
    };

    let mut object = Map::new();
    object.insert("phi".into(), phi.map(number).unwrap_or(Value::Null));
    object.insert("phi_raw".into(), phi_raw.map(number).unwrap_or(Value::Null));
    object.insert(
        "expanded_consciousness".into(),
        expanded.map(number).unwrap_or(Value::Null),
    );
    object.insert("maat".into(), maat.map(number).unwrap_or(Value::Null));
    object.insert(
        "maat_kernel_raw".into(),
        maat_kernel.map(number).unwrap_or(Value::Null),
    );
    object.insert("gamma".into(), gamma.map(number).unwrap_or(Value::Null));
    object.insert(
        "gamma_kernel_raw".into(),
        gamma_kernel.map(number).unwrap_or(Value::Null),
    );
    object.insert(
        "axe_kernel".into(),
        axe_kernel.map(number).unwrap_or(Value::Null),
    );
    object.insert(
        "axe_vitality_100".into(),
        axe_vitality_100.map(number).unwrap_or(Value::Null),
    );
    object.insert(
        "blit_axe".into(),
        blit_axe.map(number).unwrap_or(Value::Null),
    );
    object.insert(
        "phi_unit_map".into(),
        input.phi_unit_map.clone().unwrap_or(Value::Null),
    );
    object.insert(
        "writers_total".into(),
        input.writers_total.map(Value::from).unwrap_or(Value::Null),
    );
    object.insert(
        "writers_active".into(),
        input.writers_active.map(Value::from).unwrap_or(Value::Null),
    );

    StateOutput {
        value: Value::Object(object),
        absent_fields: absent.into_iter().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn input() -> StateInput {
        StateInput {
            phi: Some(0.5),
            psi: Some(0.2),
            sigma: Some(0.1),
            epsilon: Some(0.05),
            axe_kernel: Some(0.4),
            axe_vitality_100: None,
            dodeca_phi: None,
            dodeca_maat: Some(0.7),
            dodeca_gamma: Some(0.8),
            maat_kernel: Some(0.6),
            gamma_kernel: Some(0.9),
            phi_unit_map: Some(json!({"default": "unit"})),
            writers_total: Some(3),
            writers_active: Some(2),
        }
    }

    #[test]
    fn all_present_has_no_absent_fields() {
        let output = build_state(&input());
        assert!(
            output.absent_fields.is_empty(),
            "{:?}",
            output.absent_fields
        );
        assert_eq!(output.value["phi"], 0.5);
        assert_eq!(output.value["phi_raw"], 0.5);
        assert_eq!(output.value["expanded_consciousness"], 0.85);
        assert_eq!(output.value["maat"], 0.7);
        assert_eq!(output.value["maat_kernel_raw"], 0.6);
        assert_eq!(output.value["gamma"], 0.8);
        assert_eq!(output.value["gamma_kernel_raw"], 0.9);
        assert_eq!(output.value["axe_vitality_100"], 20.0);
        assert_eq!(output.value["blit_axe"], 100.0);
        assert_eq!(output.value["writers_total"], 3);
    }

    #[test]
    fn phi_nats_prefers_dodeca() {
        let mut value = input();
        value.phi = Some(15.0);
        value.dodeca_phi = Some(0.5);
        let output = build_state(&value);
        assert_eq!(output.value["phi"], 0.5);
        assert_eq!(output.value["phi_raw"], 15.0);
        assert!(output.absent_fields.is_empty());
    }

    #[test]
    fn phi_nats_without_dodeca_divides_by_15_floor() {
        let mut value = input();
        value.phi = Some(150.0);
        value.dodeca_phi = None;
        let output = build_state(&value);
        assert_eq!(output.value["phi"], 10.0);
        assert_eq!(output.value["phi_raw"], 150.0);
    }

    #[test]
    fn missing_psi_and_sigma_make_expansion_null() {
        let mut value = input();
        value.psi = None;
        value.sigma = None;
        let output = build_state(&value);
        assert_eq!(output.value["expanded_consciousness"], Value::Null);
        assert!(output.absent_fields.contains(&"psi".to_string()));
        assert!(output.absent_fields.contains(&"sigma".to_string()));
    }

    #[test]
    fn missing_axa_makes_blit_null_not_zero() {
        let mut value = input();
        value.axe_kernel = None;
        value.axe_vitality_100 = None;
        let output = build_state(&value);
        assert_eq!(output.value["blit_axe"], Value::Null);
        assert!(output.absent_fields.contains(&"blit_axe".to_string()));
    }
}
