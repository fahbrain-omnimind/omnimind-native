// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Paridade Rust × Python para Φ*/Φ_G gaussianos.
//!
//! CONTRATO DE HONESTIDADE: os valores esperados vêm de
//! `tests/fixtures/gaussian_phi_parity.json`, gerado por
//! `tests/fixtures/generate_gaussian_phi_parity_fixture.py` a partir da
//! implementação Python DE PRODUÇÃO (`scripts/mesh/mesh_continuous_phi.py`).
//! Nenhum número esperado foi digitado à mão. O fixture é dado de paridade,
//! não evidência empírica sobre a malha.
//!
//! Para regenerar (repo omnimind acessível):
//!   .venv/bin/python crates/omnimind-iit/tests/fixtures/generate_gaussian_phi_parity_fixture.py

use nalgebra::DMatrix;
use omnimind_iit::{compute_gaussian_phi_star, GaussianPhiStarConfig, PhiStarMethod};
use serde_json::Value;
use std::path::PathBuf;

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("gaussian_phi_parity.json")
}

fn load_fixture() -> Value {
    let raw = std::fs::read_to_string(fixture_path()).unwrap_or_else(|e| {
        panic!(
            "fixture não encontrado em {}: {e}\n\
             regenere com .venv/bin/python crates/omnimind-iit/tests/fixtures/generate_gaussian_phi_parity_fixture.py",
            fixture_path().display()
        )
    });
    serde_json::from_str(&raw).expect("fixture JSON inválido")
}

fn close(a: f64, b: f64, tol: f64, what: &str) {
    let diff = (a - b).abs();
    let scale = a.abs().max(b.abs()).max(1.0);
    assert!(
        diff <= tol * scale,
        "{what}: rust={a} python={b} diff={diff} (tol={tol})"
    );
}

fn usize_vec(v: &Value, key: &str) -> Vec<usize> {
    v[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_u64().unwrap() as usize)
        .collect()
}

#[test]
fn parity_with_python_production_implementation() {
    let fx = load_fixture();
    let cases = fx["cases"].as_array().expect("cases ausente");
    assert!(!cases.is_empty(), "fixture sem casos");

    for case in cases {
        let name = case["name"].as_str().unwrap();
        let d = case["n_vars"].as_u64().unwrap() as usize;
        let t = case["n_samples"].as_u64().unwrap() as usize;

        let mut rows = Vec::with_capacity(t);
        for r in case["X"].as_array().unwrap() {
            let row: Vec<f64> = r
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap())
                .collect();
            assert_eq!(row.len(), d, "{name}: largura de linha inesperada");
            rows.push(row);
        }
        let flat: Vec<f64> = rows.into_iter().flatten().collect();
        let x = DMatrix::from_row_slice(t, d, &flat);

        let method = match case["method"].as_str().unwrap() {
            "brute_force" => PhiStarMethod::BruteForce,
            "spectral" => PhiStarMethod::Spectral,
            "auto" => PhiStarMethod::Auto,
            other => panic!("{name}: método desconhecido {other}"),
        };
        let cfg = GaussianPhiStarConfig {
            tau: 1,
            reg: 1e-8,
            method,
            max_exact_dim: 10,
        };
        let res = compute_gaussian_phi_star(&x, &cfg)
            .unwrap_or_else(|e| panic!("{name}: cálculo falhou: {e}"));

        let exp = &case["expected"];
        let tol = 1e-9;

        close(
            res.phi_star,
            exp["phi_star"].as_f64().unwrap(),
            tol,
            &format!("{name}: phi_star"),
        );
        close(
            res.phi_star_normalized,
            exp["phi_star_normalized"].as_f64().unwrap(),
            tol,
            &format!("{name}: phi_star_normalized"),
        );
        close(
            res.mutual_information_full,
            exp["mutual_information_full"].as_f64().unwrap(),
            tol,
            &format!("{name}: mutual_information_full"),
        );
        close(
            res.reg_used,
            exp["reg_used"].as_f64().unwrap(),
            tol,
            &format!("{name}: reg_used"),
        );
        close(
            res.gershgorin_bound,
            exp["gershgorin_bound"].as_f64().unwrap(),
            tol,
            &format!("{name}: gershgorin_bound"),
        );
        close(
            res.var1_spectral_radius,
            exp["var1_spectral_radius"].as_f64().unwrap(),
            tol,
            &format!("{name}: var1_spectral_radius"),
        );
        assert_eq!(
            res.var1_stationary,
            exp["var1_stationary"].as_bool().unwrap(),
            "{name}: var1_stationary"
        );
        assert_eq!(
            res.bisection_method,
            exp["bisection_method"].as_str().unwrap(),
            "{name}: bisection_method"
        );
        assert_eq!(
            res.partitions_evaluated,
            exp["partitions_evaluated"].as_u64().unwrap() as usize,
            "{name}: partitions_evaluated"
        );
        assert_eq!(res.n_variables, d, "{name}: n_variables");
        assert_eq!(res.n_samples, t - 1, "{name}: n_samples (pares t, t+tau)");

        // λ₂ só existe no caminho espectral
        match (res.spectral_lambda_2, exp["spectral_lambda_2"].as_f64()) {
            (Some(got), Some(want)) => close(got, want, tol, &format!("{name}: spectral_lambda_2")),
            (None, None) => {}
            (got, want) => panic!("{name}: spectral_lambda_2 rust={got:?} python={want:?}"),
        }

        // MIP: o valor é o contrato; os índices só são comparados quando o
        // mínimo é único (empates teriam o mesmo φ normalizado).
        let mip_exp = &exp["mip"];
        let want_norm = mip_exp["phi_normalized"].as_f64().unwrap();
        close(
            res.mip.phi_normalized,
            want_norm,
            tol,
            &format!("{name}: mip.phi_normalized"),
        );
        close(
            res.mip.phi,
            mip_exp["phi"].as_f64().unwrap(),
            tol,
            &format!("{name}: mip.phi"),
        );
        close(
            res.mip.k_p,
            mip_exp["K_p"].as_f64().unwrap(),
            tol,
            &format!("{name}: mip.K_p"),
        );

        let n_at_min = res
            .all_partitions
            .iter()
            .filter(|p| (p.phi_normalized - want_norm).abs() <= tol * want_norm.abs().max(1.0))
            .count();
        if n_at_min == 1 {
            assert_eq!(
                res.mip.m1_indices,
                usize_vec(mip_exp, "m1_indices"),
                "{name}: mip.m1_indices"
            );
            assert_eq!(
                res.mip.m2_indices,
                usize_vec(mip_exp, "m2_indices"),
                "{name}: mip.m2_indices"
            );
        }

        // Top-5 das partições ordenadas: φ e φ normalizado casa a casa
        let top = exp["all_partitions_top"].as_array().unwrap();
        assert_eq!(
            res.all_partitions.len(),
            exp["n_partitions_total"].as_u64().unwrap() as usize,
            "{name}: total de partições"
        );
        for (i, p) in top.iter().enumerate() {
            close(
                res.all_partitions[i].phi,
                p["phi"].as_f64().unwrap(),
                tol,
                &format!("{name}: all_partitions[{i}].phi"),
            );
            close(
                res.all_partitions[i].phi_normalized,
                p["phi_normalized"].as_f64().unwrap(),
                tol,
                &format!("{name}: all_partitions[{i}].phi_normalized"),
            );
        }

        println!(
            "OK {name}: D={d} método={} φ*={:.9} φ*_norm={:.9} MIP={}×{} partições={}",
            res.bisection_method,
            res.phi_star,
            res.phi_star_normalized,
            res.mip.m1_indices.len(),
            res.mip.m2_indices.len(),
            res.partitions_evaluated
        );
    }
}
