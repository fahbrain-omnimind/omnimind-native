// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Paridade algébrica da malha 464D com os contratos da referência Python
//! (`mesh_464d.py`): `N²=I`, `N∘R=C`, `R∘C=−I`, `W` ortogonal, isometria,
//! órbitas e `assert_contracts` com `atol = 1e-9`.
//!
//! A malha 464D é construída uma vez por binário de teste (`OnceLock`),
//! porque a QR de 464×464 é o custo dominante.

use std::sync::OnceLock;

use omnimind_mesh::algebra::{self, Mat};
use omnimind_mesh::mesh::{MeshMetrics, Operator, PROJ_DIM, RESIDUAL_ATOL, SEED_W};
use omnimind_mesh::{Mesh464, DIM};

fn mesh() -> &'static Mesh464 {
    static MESH: OnceLock<Mesh464> = OnceLock::new();
    MESH.get_or_init(|| Mesh464::new(SEED_W).expect("malha 464D"))
}

fn probe(seed: u64) -> Vec<f64> {
    let mut rng = algebra::rng_from_seed(seed);
    algebra::normal_vector(&mut rng, DIM)
}

#[test]
fn mesh_dimensions_and_seeds_match_reference() {
    let m = mesh();
    assert_eq!(m.dim(), 464);
    assert_eq!(m.proj_dim(), 64);
    assert_eq!(m.dim(), DIM);
    assert_eq!(m.proj_dim(), PROJ_DIM);
    assert_eq!(m.seed_w(), 0x2026_1102);
    assert_eq!(m.seed_p(), 0x2026_1103);
    assert_eq!(m.w_matrix().rows, 464);
    assert_eq!(m.w_matrix().cols, 464);
    assert_eq!(m.projection_matrix().rows, 64);
    assert_eq!(m.projection_matrix().cols, 464);
}

#[test]
fn n_squared_is_identity_exactly() {
    let m = mesh();
    let s = probe(1);
    let n2 = m.n(&m.n(&s).unwrap()).unwrap();
    assert_eq!(n2, s, "N(N(s)) deve ser bit a bit s");
    for k in [0i64, 2, 4, 100, 1001] {
        let orbit = m.orbit(&s, "N", k).unwrap();
        let want = if k % 2 == 0 { s.clone() } else { m.n(&s).unwrap() };
        assert_eq!(orbit, want, "orbita N^{k}");
    }
    assert!(m.orbit(&s, "N", -1).is_err());
}

#[test]
fn group_relations_between_n_r_and_c() {
    let m = mesh();
    let s = probe(2);
    let r = m.r(&s).unwrap();
    let c = m.c(&s).unwrap();
    let nr = m.n(&r).unwrap();
    assert_eq!(nr, c, "N(R(s)) deve ser bit a bit C(s)");
    assert_eq!(m.n(&c).unwrap(), r, "N(C(s)) == R(s)");
    // C é −R: soma exata zero.
    let sum: Vec<f64> = c.iter().zip(r.iter()).map(|(a, b)| a + b).collect();
    assert!(sum.iter().all(|v| *v == 0.0));
    // R é isometria; R² é rotação (não involução) e C² = R².
    let rr = m.r(&r).unwrap();
    let cc = m.c(&c).unwrap();
    assert!(algebra::max_abs_diff(&rr, &cc) <= 1e-12, "C² == R²");
    assert!(
        algebra::max_abs_diff(&rr, &s) > 1e-6,
        "R não deve ser involutiva (W ortogonal genérica)"
    );
    // I é identidade.
    assert_eq!(m.i(&s).unwrap(), s);
    // Operador tipado idem ao nome.
    for op in [Operator::I, Operator::N, Operator::R, Operator::C] {
        assert_eq!(m.apply_op(&s, op).unwrap(), m.apply(&s, op.name()).unwrap());
    }
}

#[test]
fn r_preserves_norms_and_inner_products() {
    let m = mesh();
    for seed in [3u64, 4, 5] {
        let s = probe(seed);
        let r = m.r(&s).unwrap();
        let ratio = algebra::norm(&r) / algebra::norm(&s);
        assert!((ratio - 1.0).abs() <= 1e-12, "isometria: {ratio}");
        let t = probe(seed + 100);
        let rt = m.r(&t).unwrap();
        let inner_s = algebra::dot(&s, &t);
        let inner_r = algebra::dot(&r, &rt);
        assert!((inner_s - inner_r).abs() <= 1e-10, "produto interno");
    }
}

#[test]
fn w_is_orthogonal_at_contract_tolerance() {
    let m = mesh();
    let dev = m.w_orth();
    assert!(dev <= RESIDUAL_ATOL, "w_orth={dev:e}");
    // Verificação independente: W·Wᵀ via produto matricial explícito.
    let w = m.w_matrix();
    let mut worst = 0.0f64;
    for i in 0..8 {
        let row = w.row(i);
        for j in 0..8 {
            let dot = algebra::dot(row, w.row(j));
            let target = if i == j { 1.0 } else { 0.0 };
            worst = worst.max((dot - target).abs());
        }
    }
    assert!(worst <= RESIDUAL_ATOL, "amostra W·Wᵀ: {worst:e}");
}

#[test]
fn assert_contracts_reports_reference_metrics() {
    let m = mesh();
    let metrics: MeshMetrics = m.assert_contracts().expect("contratos");
    assert_eq!(metrics.res_n2, 0.0, "res_N2 exato");
    assert_eq!(metrics.res_rc, 0.0, "res_RC exato");
    assert!(metrics.w_orth <= RESIDUAL_ATOL);
    assert!((metrics.norm_ratio - 1.0).abs() <= RESIDUAL_ATOL);
    assert!(metrics.contracts_ok());
    // Mesmos quatro campos que `Mesh464.verify()` expõe em Python.
    let json = metrics.to_json();
    for key in ["res_N2", "res_RC", "w_orth", "norm_ratio"] {
        assert!(json.get(key).is_some(), "campo {key}");
        assert!(json[key].as_f64().unwrap().is_finite());
    }
    // `verify(12345)` é o vetor de prova canônico do contrato.
    let v = m.verify(12345);
    assert!(v.contracts_ok());
}

#[test]
fn contracts_hold_on_many_probe_vectors() {
    let m = mesh();
    for seed in 10..25u64 {
        let s = probe(seed);
        let metrics = m.contracts_for(&s).expect("contratos por vetor");
        assert!(metrics.res_n2 <= RESIDUAL_ATOL);
        assert!(metrics.res_rc <= RESIDUAL_ATOL);
        assert!(metrics.w_orth <= RESIDUAL_ATOL);
        assert!((metrics.norm_ratio - 1.0).abs() <= RESIDUAL_ATOL);
    }
}

#[test]
fn orbit_semantics_match_reference() {
    let m = mesh();
    let s = probe(7);
    // R^0 = I, R^1 = R, R^2 = R∘R, C^1 = C.
    assert_eq!(m.orbit(&s, "R", 0).unwrap(), s);
    assert_eq!(m.orbit(&s, "R", 1).unwrap(), m.r(&s).unwrap());
    let r2 = m.r(&m.r(&s).unwrap()).unwrap();
    assert_eq!(m.orbit(&s, "R", 2).unwrap(), r2);
    assert_eq!(m.orbit(&s, "C", 3).unwrap(), m.c(&m.c(&m.c(&s).unwrap()).unwrap()).unwrap());
    // Operador desconhecido é erro (não silêncio).
    assert!(m.apply(&s, "X").is_err());
    assert!(Operator::parse("x").is_err());
    // Dimensão errada é erro.
    assert!(m.r(&s[..463]).is_err());
}

#[test]
fn independent_qr_cross_check() {
    // A mesma matriz gaussiana gera W por Householder. Uma QR por Gram–Schmidt
    // (implementação independente) deve produzir as mesmas colunas a menos de
    // sinal — prova de que a fatoração ortogonal está correta.
    let dim = 96;
    let a = algebra::gaussian_matrix(dim, SEED_W);
    let w = algebra::seed_matrix(dim, SEED_W);
    let mut gs = Mat::zeros(dim, dim);
    for j in 0..dim {
        let mut v = a.col(j);
        for k in 0..j {
            let qk = gs.col(k);
            let d = algebra::dot(&qk, &v);
            for i in 0..dim {
                v[i] -= d * qk[i];
            }
        }
        let n = algebra::norm(&v);
        for i in 0..dim {
            gs.set(i, j, v[i] / n);
        }
    }
    for j in 0..dim {
        let a_col = w.col(j);
        let b_col = gs.col(j);
        let d = algebra::dot(&a_col, &b_col);
        assert!((d.abs() - 1.0).abs() <= 1e-9, "coluna {j} não é ±a mesma: {d}");
        let delta: Vec<f64> = a_col
            .iter()
            .zip(b_col.iter())
            .map(|(x, y)| x - d.signum() * y)
            .collect();
        assert!(algebra::norm(&delta) <= 1e-9, "coluna {j} divergente");
    }
    assert!(w.gram_identity_deviation() <= 1e-12);
}

#[test]
fn to_list_matches_percent_12g() {
    let m = mesh();
    let vals = [0.1, 1.0 / 3.0, 1e-5, 1e20, 464.0, -0.0, 123456789012345.0];
    let out = m.to_list(&vals);
    let want = [
        "0.1",
        "0.333333333333",
        "1e-05",
        "1e+20",
        "464",
        "-0",
        "1.23456789012e+14",
    ];
    for (i, w) in want.iter().enumerate() {
        assert_eq!(omnimind_mesh::g12(vals[i]), *w);
        assert_eq!(out[i], w.parse::<f64>().unwrap());
    }
}
