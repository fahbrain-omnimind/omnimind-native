// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Golden tests portados dos testes inline do Kilombo
//! (`src/kernel/sovereign_kuramoto/src/kuramoto.rs`, commit c61f3fe).
//!
//! Objetivo: trazer de volta os casos que o nativo removeu do arquivo do solver
//! e fixar a contrato de `order_parameter_pair/triad`, `step/run`, determinismo
//! por seed e hiperarestro. Não substituem testes de LIF/Hopf (há cobertura em
//! `integration_tests.rs`), mas fecham o gap de regressão do solver.

use omnimind_integration_loop::kuramoto::SovereignKuramotoSolver;
use std::f64::consts::TAU;

#[test]
fn golden_order_parameter_pair_synchronized_is_one() {
    let solver = SovereignKuramotoSolver::new(
        vec![1.0, 1.0, 1.0, 1.0],
        vec![0.0; 16],
        vec![0.5, 0.5, 0.5, 0.5],
        0.0,
    );
    assert!((solver.order_parameter_pair() - 1.0).abs() < 1e-12);
}

#[test]
fn golden_order_parameter_pair_uniform_circle_is_zero() {
    let n = 8;
    let phases: Vec<f64> = (0..n).map(|k| TAU * (k as f64) / (n as f64)).collect();
    let solver = SovereignKuramotoSolver::new(
        vec![1.0; n],
        vec![0.0; n * n],
        phases,
        0.0,
    );
    assert!(solver.order_parameter_pair() < 1e-12);
}

#[test]
fn golden_strong_coupling_increases_synchrony() {
    let n = 4;
    let coupling = vec![2.5; n * n];
    let mut solver = SovereignKuramotoSolver::new(
        vec![1.0; n],
        coupling,
        vec![0.0, 0.8, 1.7, 2.6],
        0.0,
    );
    let r0 = solver.order_parameter_pair();
    let trace = solver.run(100, 0.02, 0);
    let r_end = *trace.last().unwrap();
    assert!(r_end > r0 && r_end > 0.99, "r0={r0}, r_end={r_end}");
}

#[test]
fn golden_step_is_deterministic_with_fixed_seed() {
    let omega = vec![1.0, 1.2, 0.9, 1.1];
    let coupling = vec![0.5; 16];
    let init = vec![0.1, 1.2, 2.3, 3.4];
    let mut s1 = SovereignKuramotoSolver::new(omega.clone(), coupling.clone(), init.clone(), 0.15);
    let mut s2 = SovereignKuramotoSolver::new(omega, coupling, init, 0.15);
    let r1 = s1.run(20, 0.01, 42);
    let r2 = s2.run(20, 0.01, 42);
    assert_eq!(r1, r2);
    assert_eq!(s1.get_phases(), s2.get_phases());
}

#[test]
fn golden_triad_order_parameter_handles_empty_and_bounded() {
    let mut solver = SovereignKuramotoSolver::new(
        vec![1.0, 1.0, 1.0],
        vec![0.0; 9],
        vec![0.0, 0.2, 0.4],
        0.0,
    );
    assert_eq!(solver.order_parameter_triad(), 0.0);
    solver.set_hypergraph(vec![(0, 1, 2)], vec![1.0], 0.5);
    let rt = solver.order_parameter_triad();
    assert!((0.0..=1.0).contains(&rt));
    let _ = solver.step(0.01, 0);
    for &p in solver.get_phases() {
        assert!((0.0..TAU).contains(&p));
    }
}

#[test]
fn golden_run_seed_zero_is_deterministic() {
    // Auditoria da revisão Erika: run(0) deve desabilitar ruído e ser
    // determinístico (step(0) também). run(seed!=0) usa seed+step_idx.
    let omega = vec![1.0, 1.2, 0.9, 1.1];
    let coupling = vec![0.5; 16];
    let init = vec![0.1, 1.2, 2.3, 3.4];
    let mut s1 = SovereignKuramotoSolver::new(omega.clone(), coupling.clone(), init.clone(), 0.15);
    let mut s2 = SovereignKuramotoSolver::new(omega, coupling, init, 0.15);
    let r1 = s1.run(20, 0.01, 0);
    let r2 = s2.run(20, 0.01, 0);
    assert_eq!(r1, r2);
    assert_eq!(s1.get_phases(), s2.get_phases());
}