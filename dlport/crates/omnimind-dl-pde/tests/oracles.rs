//! Órculos e critérios de falsificação P6 (F6.1–F6.6).
//!
//! # Aviso sobre o óculo da Fig. 1
//!
//! Gupta et al. (2020) reportam `kcr² ≈ (5.0823, 19.5017)` e
//! `P(kcr²) ≈ (0.02381, -0.05114)`. Esses valores **não** são reproduzidos
//! pelas Eqs. (21)/(27) com os parâmetros da Eq. (29): a soma das raízes da
//! cúbica é `b1/b0 ≈ 22.753` (para d1=d2=0.01 e a33≈0), enquanto as duas
//! kcr² reportadas somam 24.584 — impossível. O teste abaixo fixa a divergência
//! como `Check::Fail`/`ContradictsSource` em vez de fabricar um match.

use omnimind_dl_core::{CheckVerdict, DlError, Provenance, SourceId};
use omnimind_dl_pde::{
    char_poly_3, check_stability_claim, critical_wavenumbers, eigenvalues, eq29_figure1,
    eq29_figure2, p_k_squared, pattern_formation_check, plankton_equilibria, plankton_jacobian,
    routh_hurwitz_3, simulate_reaction_diffusion, validate_figure_metadata, Eq29Numeric,
    PlanktonParams, SimConfig, FIGURE2,
};

fn approx(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn plankton_e5_equilibrium_matches_source() {
    let p = eq29_figure2().expect("Fig. 2 params");
    let eqs = plankton_equilibria(&p).expect("equilibria");
    let e5 = eqs
        .iter()
        .find(|e| e.iter().all(|x| x.is_finite() && *x > 0.0))
        .expect("interior equilibrium E5");

    assert!(
        approx(e5[0], 25.2811, 2e-3),
        "u* = {} (esperado 25.2811)",
        e5[0]
    );
    assert!(
        approx(e5[1], 18.9343, 2e-3),
        "v* = {} (esperado 18.9343)",
        e5[1]
    );
    assert!(
        approx(e5[2], 45.0654, 2e-3),
        "w* = {} (esperado 45.0654)",
        e5[2]
    );

    // O jacobiano em E5 deve ser finito e o char poly coerente.
    let j = plankton_jacobian(&p, e5).expect("jacobian E5");
    let c = char_poly_3(&j).expect("char poly");
    assert!(c.iter().all(|x| x.is_finite()));
}

#[test]
fn plankton_kcr_and_p_match_source() {
    let p = eq29_figure1().expect("Fig. 1 params");
    let kcr = critical_wavenumbers(&p).expect("critical wavenumbers");
    let p_at: Vec<f64> = kcr
        .iter()
        .map(|&s| p_k_squared(s, &p).expect("P(k²)"))
        .collect();

    // As raízes calculadas são raízes reais de P: P ≈ 0 em cada uma.
    for (s, v) in kcr.iter().zip(p_at.iter()) {
        assert!(
            v.abs() < 1e-8,
            "P(kcr²) = {} em s = {} deveria ser ~0",
            v,
            s
        );
    }

    // Óculo literal do artigo, Fig. 1 / Eq. (29).
    let src = omnimind_dl_pde::source_oracle_fig1();
    assert_eq!(src.e5, [25.2811, 18.9343, 45.0654]);
    assert_eq!(src.kcr_squared, [5.0823, 19.5017]);
    assert_eq!(src.p_at_kcr, [0.02381, -0.05114]);
    assert_eq!(src.d3, 0.5);

    // A fonte e a Eq. 21/27 divergem; o teste exige que isso seja falado,
    // não ajustado. Use as duas primeiras raízes para a checagem de 2 valores.
    let check = omnimind_dl_pde::source_oracle_check(&p, &kcr[..2], &p_at[..2]);
    assert_eq!(
        check.verdict,
        CheckVerdict::Fail,
        "detail: {}",
        check.detail
    );
    assert!(
        check.detail.contains("22.753") && check.detail.contains("24.584"),
        "detalhe algébrico da inconsistência ausente: {}",
        check.detail
    );
}

#[test]
fn p_k_squared_sign_pattern_between_critical_wavenumbers() {
    // Fig. 2 (d3=0.1) tem três raízes positivas; o par que encerra a faixa
    // P<0 é o último par. P<0 entre eles, P>0 acima do superior, P<0 abaixo do
    // primeiro, e P>0 entre o primeiro e o segundo (padrão alternado da cúbica).
    let p = eq29_figure2().expect("Fig. 2 params");
    let roots = critical_wavenumbers(&p).expect("critical wavenumbers");
    assert!(roots.len() >= 2, "raízes: {:?}", roots);

    let (a, b) = (roots[roots.len() - 2], roots[roots.len() - 1]);
    let mid = 0.5 * (a + b);
    assert!(
        p_k_squared(mid, &p).unwrap() < 0.0,
        "P deveria ser negativo entre {} e {}",
        a,
        b
    );
    assert!(
        p_k_squared(b + 0.25 * (b - a), &p).unwrap() > 0.0,
        "P deveria ser positivo acima de {}",
        b
    );
    assert!(
        p_k_squared(0.5 * roots[0], &p).unwrap() < 0.0,
        "P deveria ser negativo abaixo de {}",
        roots[0]
    );
    if roots.len() >= 3 {
        let mid2 = 0.5 * (roots[0] + roots[1]);
        assert!(
            p_k_squared(mid2, &p).unwrap() > 0.0,
            "P deveria ser positivo entre {} e {}",
            roots[0],
            roots[1]
        );
    }
}

#[test]
fn routh_hurwitz_matches_e5_stability() {
    let p = eq29_figure2().expect("Fig. 2 params");
    let eqs = plankton_equilibria(&p).expect("equilibria");
    let e5 = eqs
        .iter()
        .find(|e| e.iter().all(|x| x.is_finite() && *x > 0.0))
        .expect("E5");
    let j = plankton_jacobian(&p, e5).expect("jacobian");
    let c = char_poly_3(&j).expect("char poly");
    let report = routh_hurwitz_3(c).expect("routh-hurwitz");

    let ev = eigenvalues(&j).expect("eigenvalues");
    let max_real = ev.iter().map(|z| z.re).fold(f64::NEG_INFINITY, f64::max);

    assert!(
        (report.max_real_part - max_real).abs() < 1e-9,
        "Routh max_real_part {} != eigenvalue max real {}",
        report.max_real_part,
        max_real
    );
    assert_eq!(
        report.stable,
        max_real < -1e-12,
        "Routh stable deve coincidir com a margem de autovalores"
    );

    // A fonte afirma que E5 é LAS para a Tabela 1; o cálculo dá instável.
    // F6.3: não forçar stable — expor ContradictsSource.
    assert!(
        check_stability_claim(&report, true).is_err(),
        "esperado ContradictsSource: fonte diz stable, Routh diz unstable"
    );
}

#[test]
fn figure_metadata_mismatch_is_rejected() {
    // Fig. 2 (d3=0.1) rotulado como Fig. 2 com d3=0.5 → recusa.
    let mut p = eq29_figure2().expect("Fig. 2 params");
    p.d3 = 0.5;
    p.figure_id = FIGURE2;
    assert!(matches!(
        validate_figure_metadata(&p),
        Err(DlError::ContradictsSource { .. })
    ));

    // Fig. 1 (d3=0.5) rotulado como Fig. 1 com d3=0.1 → recusa.
    let mut p1 = eq29_figure1().expect("Fig. 1 params");
    p1.d3 = 0.1;
    assert!(matches!(
        validate_figure_metadata(&p1),
        Err(DlError::ContradictsSource { .. })
    ));

    // Sem hash de fonte → NotReconstructed.
    let no_hash = Provenance {
        source: SourceId::Paper("sem hash"),
        sha256: None,
        rows: None,
        code_commit: None,
        synthetic: false,
    };
    assert!(matches!(
        PlanktonParams::from_verified_source(Eq29Numeric::FIGURE2, no_hash)
            .err()
            .expect("esperado erro sem hash"),
        DlError::NotReconstructed { .. }
    ));

    // Provenance sintética → SyntheticNotAllowed.
    let synthetic = Provenance {
        source: SourceId::SyntheticFixture,
        sha256: Some(omnimind_dl_pde::EQ29_SOURCE_SHA256),
        rows: None,
        code_commit: None,
        synthetic: true,
    };
    assert!(matches!(
        PlanktonParams::from_verified_source(Eq29Numeric::FIGURE2, synthetic)
            .err()
            .expect("esperado erro sintético"),
        DlError::SyntheticNotAllowed
    ));
}

#[test]
fn large_grid_returns_unsupported_without_sparse_solver() {
    let p = eq29_figure2().expect("Fig. 2 params");
    let cfg = SimConfig {
        grid: (200, 200),
        x_range: (0.0, 1.0),
        y_range: (0.0, 1.0),
        t_span: (0.0, 1.0),
        dt: 0.001,
        max_nodes: 1000,
    };
    let initial = [[1.0, 1.0, 1.0], [1.1, 0.9, 1.0]];
    let err = simulate_reaction_diffusion(&p, &initial, &cfg)
        .expect_err("grid grande deve falhar com Unsupported");
    assert!(
        matches!(err, DlError::Unsupported(_)),
        "esperado Unsupported, obtido: {:?}",
        err
    );
}

#[test]
fn no_pattern_claim_without_metric() {
    let p = eq29_figure2().expect("Fig. 2 params");
    let cfg = SimConfig {
        grid: (16, 16),
        x_range: (0.0, 1.0),
        y_range: (0.0, 1.0),
        t_span: (0.0, 1.0),
        dt: 0.001,
        max_nodes: 10_000,
    };
    let initial = [[1.0, 1.0, 1.0], [1.2, 0.8, 1.0]];
    let traj = simulate_reaction_diffusion(&p, &initial, &cfg).expect("simulação pequena");

    assert_eq!(traj.u.len(), traj.t.len());
    assert_eq!(traj.steps, traj.t.len() - 1);

    let check = pattern_formation_check(&traj);
    assert!(
        check.verdict == CheckVerdict::Skipped || check.verdict == CheckVerdict::Warn,
        "verdict: {:?}",
        check.verdict
    );
    assert!(
        check.detail.contains("métrica") || check.detail.contains("metric"),
        "detail deve dizer que não há métrica: {}",
        check.detail
    );

    // A API não expõe um campo/conclusão `pattern_formed`; o único veredito
    // de padrão é o Check Skipped acima.
    let checks = omnimind_dl_pde::simulation_checks(&traj);
    assert_eq!(checks.len(), 1);
    assert_eq!(checks[0].verdict, CheckVerdict::Skipped);
}
