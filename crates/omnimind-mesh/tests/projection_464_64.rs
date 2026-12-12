// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Projeção 464 ↔ 64: `X64 X64ᵀ = I₆₄`, lift/fold, rejeição de entrada
//! inválida (`None`), não-expansão de norma e resíduo de subespaço.

use std::sync::OnceLock;

use omnimind_mesh::algebra;
use omnimind_mesh::mesh::{Mesh464, PROJ_DIM, SEED_W};
use omnimind_mesh::DIM;

fn mesh() -> &'static Mesh464 {
    static MESH: OnceLock<Mesh464> = OnceLock::new();
    MESH.get_or_init(|| Mesh464::new(SEED_W).expect("malha 464D"))
}

#[test]
fn x64_has_orthonormal_rows() {
    let m = mesh();
    let x = m.projection_matrix();
    assert_eq!((x.rows, x.cols), (PROJ_DIM, DIM));
    // X64·X64ᵀ = I64, calculado com produto matricial explícito.
    let gram = x.mul(&x.transpose());
    let dev = gram.max_abs_diff(&algebra::Mat::identity(PROJ_DIM));
    assert!(dev <= 1e-12, "X64 X64ᵀ != I64: {dev:e}");
}

#[test]
fn projection_of_lift_is_identity_on_the_64d_subspace() {
    let m = mesh();
    let mut rng = algebra::rng_from_seed(4242);
    let x64 = algebra::normal_vector(&mut rng, PROJ_DIM);
    let lifted = m.project_464(&x64).expect("lift");
    assert_eq!(lifted.len(), DIM);
    let back = m.project_64(&lifted).expect("fold");
    assert_eq!(back.len(), PROJ_DIM);
    let err = algebra::max_abs_diff(&back, &x64);
    assert!(err <= 1e-12, "X64 X64ᵀ x64 != x64: {err:e}");
    // Norma preservada dentro do subespaço.
    assert!((algebra::norm(&back) - algebra::norm(&x64)).abs() <= 1e-12);
}

#[test]
fn project_464_rejects_wrong_dim_and_non_finite() {
    let m = mesh();
    assert!(m.project_464(&vec![0.0; PROJ_DIM - 1]).is_none());
    assert!(m.project_464(&vec![0.0; PROJ_DIM + 1]).is_none());
    let mut nan = vec![0.0; PROJ_DIM];
    nan[3] = f64::NAN;
    assert!(m.project_464(&nan).is_none());
    let mut inf = vec![0.0; PROJ_DIM];
    inf[0] = f64::INFINITY;
    assert!(m.project_464(&inf).is_none());
    // Dimensão errada em project_64 é erro, não pânico.
    assert!(m.project_64(&[1.0, 2.0]).is_err());
}

#[test]
fn projection_does_not_expand_norm() {
    let m = mesh();
    for seed in 0..8u64 {
        let mut rng = algebra::rng_from_seed(seed);
        let s = algebra::normal_vector(&mut rng, DIM);
        let p = m.project_64(&s).unwrap();
        assert!(
            algebra::norm(&p) <= algebra::norm(&s) + 1e-9,
            "projeção expandiu a norma"
        );
        // Resíduo de subespaço é exatamente ||s - P s||, coerente com
        // max|s - X64ᵀX64 s| reportado pelo serviço.
        let residual = m.projection_residual(&s).unwrap();
        let lift = m.project_464(&p).unwrap();
        let diff: Vec<f64> = s.iter().zip(lift.iter()).map(|(a, b)| a - b).collect();
        // O resíduo é ortogonal ao subespaço (à parte projetada), não a s.
        let cross = algebra::dot(&diff, &lift);
        assert!(
            cross.abs() <= 1e-9,
            "resíduo não ortogonal ao subespaço: {cross:e}"
        );
        // Pitágoras: ||s||² = ||Ps||² + ||s−Ps||².
        let lhs = algebra::norm(&s).powi(2);
        let rhs = algebra::norm(&lift).powi(2) + algebra::norm(&diff).powi(2);
        assert!((lhs - rhs).abs() <= 1e-9, "Pitágoras violado: {lhs} vs {rhs}");
        assert!(residual <= algebra::norm(&diff) * 2.0 + 1e-9);
    }
}

#[test]
fn fold_lift_roundtrip_on_464d_state() {
    let m = mesh();
    let mut rng = algebra::rng_from_seed(777);
    let s = algebra::normal_vector(&mut rng, DIM);
    let p = m.project_64(&s).unwrap();
    let lifted = m.project_464(&p).unwrap();
    let again = m.project_64(&lifted).unwrap();
    assert!(
        algebra::max_abs_diff(&p, &again) <= 1e-12,
        "fold∘lift não fixa o subespaço 64D"
    );
    // O resíduo reportado é o max|s - lift|, não a norma do resíduo.
    let residual = m.projection_residual(&s).unwrap();
    let manual = algebra::max_abs_diff(&s, &lifted);
    assert!((residual - manual).abs() <= 1e-12);
    assert!(residual > 0.0, "estado genérico não está no subespaço 64D");
}
