//! Órculos e testes da Parte 4 (P4).
//!
//! Os testes de biomasa usam os parâmetros da seção 5 do artigo e os valores
//! oracle de `E*` e autovalores transcritos no artigo. A integração DOPRI5 é
//! verificada contra a solução analítica; o jacobiano contra diferença finita;
//! Routh-Hurwitz contra raízes conhecidas; e o artigo 4 contra o bloqueio/
//! contradição de sinal.

use nalgebra::DMatrix;

use omnimind_dl_core::{CheckVerdict, DlError, Tol};
use omnimind_dl_dyn::{
    biomass_equilibrium, biomass_report, integrate, lyapunov_certificate, routh_hurwitz,
    validate_eigenvalue_stability_claim, BiomassParams, BiomassRhs, Method, Rhs, SolverConfig,
};

struct Decay {
    lambda: f64,
}

impl Rhs for Decay {
    fn rhs(&self, _t: f64, y: &[f64]) -> Result<Vec<f64>, DlError> {
        Ok(vec![-self.lambda * y[0]])
    }
    fn jacobian(&self, _t: f64, _y: &[f64]) -> Result<Vec<Vec<f64>>, DlError> {
        Ok(vec![vec![-self.lambda]])
    }
}

#[test]
fn dopri5_matches_analytic_exponential_decay() {
    let cfg = SolverConfig {
        method: Method::Dopri5,
        t0: 0.0,
        t1: 5.0,
        rtol: 1e-10,
        atol: 1e-12,
        max_steps: 100_000,
    };
    let traj = integrate(&Decay { lambda: 0.7 }, &[1.0], &cfg).expect("DOPRI5 deve integrar");
    let exact = (-3.5f64).exp();
    assert!(
        (traj.t.last().unwrap() - 5.0).abs() < 1e-12,
        "final t = {}",
        traj.t.last().unwrap()
    );
    assert!(
        (traj.y.last().unwrap()[0] - exact).abs() < 1e-8,
        "DOPRI5: got {:.12}, exact {:.12}",
        traj.y.last().unwrap()[0],
        exact
    );
    assert!(traj.y.iter().all(|y| y.iter().all(|v| v.is_finite())));
    assert!(traj.t.windows(2).all(|w| w[0] < w[1]));

    // RK4 passo fixo refinado converge para o mesmo valor.
    let cfg4 = SolverConfig {
        method: Method::Rk4,
        t0: 0.0,
        t1: 5.0,
        rtol: 1e-10,
        atol: 1e-12,
        max_steps: 4000,
    };
    let traj4 = integrate(&Decay { lambda: 0.7 }, &[1.0], &cfg4).expect("RK4 deve integrar");
    assert_eq!(traj4.steps, 4000, "RK4 deve usar max_steps passos");
    assert!(
        (traj4.t.last().unwrap() - 5.0).abs() < 1e-12,
        "final t = {}",
        traj4.t.last().unwrap()
    );
    assert!(
        (traj4.y.last().unwrap()[0] - exact).abs() < 1e-8,
        "RK4: got {:.12}, exact {:.12}",
        traj4.y.last().unwrap()[0],
        exact
    );
}

#[test]
fn jacobian_matches_finite_difference() {
    let p = BiomassParams::illustrative();
    let rhs = BiomassRhs { p };
    let eq = biomass_equilibrium(&p).expect("equilíbrio ilustrativo")[0];

    for &y in &[[20.0, 30.0, 5.0], eq] {
        let analytic = rhs.jacobian(0.0, &y).expect("jacobiano analítico");
        let h = 1e-6;
        let mut max_err = 0.0f64;
        for i in 0..3 {
            let mut yp = y;
            let mut ym = y;
            yp[i] += h;
            ym[i] -= h;
            let fp = rhs.rhs(0.0, &yp).expect("rhs +");
            let fm = rhs.rhs(0.0, &ym).expect("rhs -");
            for r in 0..3 {
                let fd = (fp[r] - fm[r]) / (2.0 * h);
                max_err = max_err.max((fd - analytic[r][i]).abs());
            }
        }
        assert!(
            max_err < 1e-6,
            "jacobiano vs diferença finita: erro {:.3} em y={:?}",
            max_err,
            y
        );
    }

    // Forma simplificada do artigo no equilíbrio (usa a condição de equilíbrio).
    let j = rhs.jacobian(0.0, &eq).expect("jacobiano no equilíbrio");
    let paper = [
        [
            -p.s * eq[0] / p.l + p.s2 * p.theta2 * eq[2] * eq[0],
            0.0,
            p.s1 * p.theta1 * eq[0] + p.s2 * p.theta2 * eq[0] * eq[0],
        ],
        [-p.lambda, -p.lambda0, 0.0],
        [
            -p.theta1 * eq[2] - 2.0 * p.theta2 * eq[2] * eq[0],
            p.theta,
            -p.theta0 - p.theta1 * eq[0] - p.theta2 * eq[0] * eq[0],
        ],
    ];
    for i in 0..3 {
        for k in 0..3 {
            assert!(
                (j[i][k] - paper[i][k]).abs() < 1e-9,
                "J[{i}][{k}]: {} vs {}",
                j[i][k],
                paper[i][k]
            );
        }
    }
}

#[test]
fn eigenvalues_sign_stability_known_matrices() {
    let stable = DMatrix::from_row_slice(2, 2, &[-1.0, 0.0, 0.0, -2.0]);
    let ev = omnimind_dl_dyn::eigenvalues(&stable).expect("autovalores");
    assert_eq!(ev.len(), 2);
    let rep = omnimind_dl_dyn::stability_from_eigenvalues(&ev);
    assert!(
        rep.stable,
        "matriz estável deve ser reportada estável: {:?}",
        rep
    );
    assert!(rep.max_real_part < 0.0);

    let unstable = DMatrix::from_row_slice(2, 2, &[1.0, 0.0, 0.0, -2.0]);
    let rep_u = omnimind_dl_dyn::stability_from_eigenvalues(
        &omnimind_dl_dyn::eigenvalues(&unstable).unwrap(),
    );
    assert!(!rep_u.stable, "autovalor positivo deve marcar instável");
    assert!(rep_u.max_real_part > 0.0);

    // Marginal: ±i, parte real zero -> não estável pela margem explícita.
    let marginal = DMatrix::from_row_slice(2, 2, &[0.0, -1.0, 1.0, 0.0]);
    let rep_m = omnimind_dl_dyn::stability_from_eigenvalues(
        &omnimind_dl_dyn::eigenvalues(&marginal).unwrap(),
    );
    assert!(!rep_m.stable, "marginal não pode ser estável por padrão");
    assert!(
        rep_m.max_real_part.abs() < 1e-12,
        "max Re = {}",
        rep_m.max_real_part
    );

    // Par complexo com parte real negativa.
    let complex = DMatrix::from_row_slice(3, 3, &[-1.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, -3.0]);
    let rep_c = omnimind_dl_dyn::stability_from_eigenvalues(
        &omnimind_dl_dyn::eigenvalues(&complex).unwrap(),
    );
    assert!(rep_c.stable);
    assert_eq!(rep_c.eigenvalues.len(), 3);

    // Erros de entrada.
    assert!(
        matches!(
            omnimind_dl_dyn::eigenvalues(&DMatrix::from_row_slice(2, 3, &[0.0; 6])),
            Err(DlError::InvalidInput { .. })
        ),
        "matriz não quadrada deve falhar"
    );
    let bad = DMatrix::from_row_slice(2, 2, &[1.0, f64::NAN, 0.0, 1.0]);
    assert!(
        matches!(
            omnimind_dl_dyn::eigenvalues(&bad),
            Err(DlError::InvalidInput { .. })
        ),
        "entrada não finita deve falhar"
    );
}

#[test]
fn routh_hurwitz_cubic_known_roots() {
    // (s+1)(s+2)(s+3) = s^3 + 6s^2 + 11s + 6 -> raízes -1, -2, -3.
    let rep = routh_hurwitz(&[1.0, 6.0, 11.0, 6.0]).expect("Routh cúbica estável");
    assert!(rep.stable, "cúbica com raízes negativas deve ser estável");
    let mut roots: Vec<f64> = rep
        .eigenvalues
        .iter()
        .filter(|c| c.im.abs() < 1e-9)
        .map(|c| c.re)
        .collect();
    assert_eq!(roots.len(), 3, "raízes: {:?}", rep.eigenvalues);
    roots.sort_by(|a, b| a.partial_cmp(b).unwrap());
    for (r, expected) in roots.iter().zip([-3.0, -2.0, -1.0]) {
        assert!((r - expected).abs() < 1e-9, "raiz {} != {}", r, expected);
    }

    // (s-1)(s-2)(s-3) = s^3 - 6s^2 + 11s - 6 -> raízes positivas.
    let unstable = routh_hurwitz(&[1.0, -6.0, 11.0, -6.0]).expect("Routh cúbica instável");
    assert!(
        !unstable.stable,
        "cúbica com raízes positivas deve ser instável"
    );

    // Ordem invertida (líder negativo) falha em vez de virar "instável".
    assert!(
        matches!(
            routh_hurwitz(&[-6.0, 11.0, -6.0, 1.0]),
            Err(DlError::InvalidInput { .. })
        ),
        "ordem/sinal invertido deve retornar InvalidInput"
    );
}

#[test]
fn biomass_equilibrium_and_eigenvalues_match_source_oracle() {
    let p = BiomassParams::illustrative();
    let eqs = biomass_equilibrium(&p).expect("equilíbrio do artigo");
    assert_eq!(
        eqs.len(),
        1,
        "equilíbrio interior deve ser único: {:?}",
        eqs
    );
    let e = eqs[0];

    // Órculo preciso (equações do artigo com os parâmetros da seção 5).
    let tol = Tol::any(1e-3, 1e-4);
    assert!(tol.passes(e[0], 75.882285112666), "B* = {}", e[0]);
    assert!(tol.passes(e[1], 48.235429774668), "T* = {}", e[1]);
    assert!(tol.passes(e[2], 12.047275896867), "F* = {}", e[2]);

    // Valores arredondados/truncados no artigo: (75.88, 48.23, 12.04).
    assert!((e[0] - 75.88).abs() < 0.01, "B* artigo = {}", e[0]);
    assert!((e[1] - 48.23).abs() < 0.01, "T* artigo = {}", e[1]);
    assert!((e[2] - 12.04).abs() < 0.01, "F* artigo = {}", e[2]);

    let rhs = BiomassRhs { p };

    // O RHS se anula no equilíbrio.
    let f = rhs.rhs(0.0, &e).expect("rhs no equilíbrio");
    for v in &f {
        assert!(v.abs() < 1e-9, "resíduo do RHS no equilíbrio: {}", v);
    }

    // Jacobiano analítico consistente (diferença finita) e com a forma do artigo.
    let analytic = rhs.jacobian(0.0, &e).expect("jacobiano");
    let h = 1e-6;
    let mut max_err = 0.0f64;
    for i in 0..3 {
        let mut yp = e;
        let mut ym = e;
        yp[i] += h;
        ym[i] -= h;
        let fp = rhs.rhs(0.0, &yp).unwrap();
        let fm = rhs.rhs(0.0, &ym).unwrap();
        for r in 0..3 {
            let fd = (fp[r] - fm[r]) / (2.0 * h);
            max_err = max_err.max((fd - analytic[r][i]).abs());
        }
    }
    assert!(
        max_err < 1e-6,
        "Jacobiano no equilíbrio: erro {:.3}",
        max_err
    );

    let paper_j = [
        [
            -p.s * e[0] / p.l + p.s2 * p.theta2 * e[2] * e[0],
            0.0,
            p.s1 * p.theta1 * e[0] + p.s2 * p.theta2 * e[0] * e[0],
        ],
        [-p.lambda, -p.lambda0, 0.0],
        [
            -p.theta1 * e[2] - 2.0 * p.theta2 * e[2] * e[0],
            p.theta,
            -p.theta0 - p.theta1 * e[0] - p.theta2 * e[0] * e[0],
        ],
    ];
    for i in 0..3 {
        for k in 0..3 {
            assert!((analytic[i][k] - paper_j[i][k]).abs() < 1e-9);
        }
    }

    // Autovalores do jacobiano no equilíbrio: (-0.894022, -0.4290083, -5.9837865).
    let flat: Vec<f64> = analytic
        .iter()
        .flat_map(|row| row.iter().copied())
        .collect();
    let ev =
        omnimind_dl_dyn::eigenvalues(&DMatrix::from_row_slice(3, 3, &flat)).expect("autovalores");
    let mut reals: Vec<f64> = ev.iter().map(|c| c.re).collect();
    reals.sort_by(|a, b| b.partial_cmp(a).unwrap());
    assert!(reals.len() == 3);
    assert!(
        tol.passes(reals[0], -0.4290083),
        "lambda max = {}",
        reals[0]
    );
    assert!(tol.passes(reals[1], -0.894022), "lambda = {}", reals[1]);
    assert!(
        tol.passes(reals[2], -5.9837865),
        "lambda min = {}",
        reals[2]
    );

    // Relatório epistêmico: medido, sem checks falhando, com o mesmo equilíbrio.
    let report = biomass_report(&p, &[1.0, 1.0, 1.0], None, None).expect("biomass_report");
    let rep = report.observed().expect("relatório medido");
    assert!((rep.equilibrium[0] - e[0]).abs() < 1e-12);
    assert!((rep.equilibrium[1] - e[1]).abs() < 1e-12);
    assert!((rep.equilibrium[2] - e[2]).abs() < 1e-12);
    assert!(rep.prcc.is_none());
    assert!(
        report
            .checks
            .iter()
            .all(|c| c.verdict != CheckVerdict::Fail),
        "checks: {:?}",
        report.checks
    );

    // Caminho com PRCC dentro do relatório (5 variáveis, nomes padrão do artigo).
    let mut prcc_inputs: Vec<Vec<f64>> = Vec::new();
    let mut prcc_outputs: Vec<f64> = Vec::new();
    let mut st = 7u64;
    for _ in 0..200 {
        let s = lcg(&mut st);
        let s0 = lcg(&mut st);
        let th = lcg(&mut st);
        let la = lcg(&mut st);
        let t0 = lcg(&mut st);
        prcc_inputs.push(vec![s, s0, th, la, t0]);
        prcc_outputs.push(2.0 * s - 3.0 * s0 + 0.5 * th + 1.5 * la - 1.0 * t0);
    }
    let report_prcc = biomass_report(
        &p,
        &[1.0, 1.0, 1.0],
        Some(&prcc_inputs),
        Some(&prcc_outputs),
    )
    .expect("biomass_report com PRCC");
    let prcc = report_prcc
        .observed()
        .expect("relatório medido com PRCC")
        .prcc
        .as_ref()
        .expect("prcc deve estar presente");
    assert!(
        prcc.coefficients[0] > 0.5,
        "PRCC(s) = {}",
        prcc.coefficients[0]
    );
    assert!(
        prcc.coefficients[1] < -0.5,
        "PRCC(s0) = {}",
        prcc.coefficients[1]
    );
    assert!(
        prcc.coefficients[3] > 0.5,
        "PRCC(lambda) = {}",
        prcc.coefficients[3]
    );
}

#[test]
fn vectorborne_blocked_without_source() {
    let err = omnimind_dl_dyn::build_from_source("qualquer fonte sem as Eqs. (1)-(14)")
        .expect_err("deve ficar bloqueado");
    assert!(
        matches!(
            err,
            DlError::NotReconstructed {
                artifact: "vectorborne Eqs. (1)-(14)"
            }
        ),
        "erro inesperado: {:?}",
        err
    );
}

#[test]
fn vectorborne_eigenvalue_contradiction_flagged() {
    // Artigo 4 lista autovalores positivos e afirma estabilidade.
    let positive = [0.015996, 0.018797, 0.130198, 0.2, 0.35894, 3.483126];
    let err = validate_eigenvalue_stability_claim(&positive, true).expect_err("deve contraditar");
    assert!(
        matches!(err, DlError::ContradictsSource { .. }),
        "erro inesperado: {:?}",
        err
    );

    // Sem autovalor positivo, a alegação de estabilidade é aceita.
    assert!(validate_eigenvalue_stability_claim(&[-1.0, -0.5, -2.0], true).is_ok());
    // Alegação de instabilidade com autovalores positivos não é contradição de sinal.
    assert!(validate_eigenvalue_stability_claim(&positive, false).is_ok());
    // Não finito é entrada inválida, não veredito de estabilidade.
    assert!(
        matches!(
            validate_eigenvalue_stability_claim(&[1.0, f64::NAN], true),
            Err(DlError::InvalidInput { .. })
        ),
        "NaN deve ser InvalidInput"
    );
}

fn lcg(state: &mut u64) -> f64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    ((*state >> 11) as f64) / ((1u64 << 53) as f64)
}

#[test]
fn prcc_signs_recover_on_monotone_model() {
    // Modelo sintético monótono (marcado como fixture): Y = 3X1 - 2X2 + 2X3.
    let n = 300;
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    let mut inputs: Vec<Vec<f64>> = Vec::with_capacity(n);
    let mut outputs = Vec::with_capacity(n);
    for _ in 0..n {
        let x1 = lcg(&mut state);
        let x2 = lcg(&mut state);
        let x3 = lcg(&mut state);
        let noise = 0.01 * (lcg(&mut state) - 0.5);
        inputs.push(vec![x1, x2, x3]);
        outputs.push(3.0 * x1 - 2.0 * x2 + 2.0 * x3 + noise);
    }
    let names: Vec<String> = ["x1", "x2", "x3"]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    let r = omnimind_dl_dyn::prcc_from_outputs(&inputs, &outputs, &names).expect("PRCC");
    assert_eq!(r.n, n);
    assert_eq!(r.inputs, names);
    assert!(
        r.coefficients[0] > 0.6,
        "PRCC(x1) = {} deve ser positivo e forte",
        r.coefficients[0]
    );
    assert!(
        r.coefficients[1] < -0.5,
        "PRCC(x2) = {} deve ser negativo e forte",
        r.coefficients[1]
    );
    assert!(
        r.coefficients[2] > 0.25,
        "PRCC(x3) = {} deve ser positivo",
        r.coefficients[2]
    );
    assert!(r
        .coefficients
        .iter()
        .all(|c| c.is_finite() && c.abs() <= 1.0));
}

struct NaNAfter {
    threshold: f64,
}

impl Rhs for NaNAfter {
    fn rhs(&self, t: f64, y: &[f64]) -> Result<Vec<f64>, DlError> {
        if t > self.threshold {
            Ok(vec![f64::NAN, -y[1]])
        } else {
            Ok(vec![-y[0], -y[1]])
        }
    }
    fn jacobian(&self, _t: f64, _y: &[f64]) -> Result<Vec<Vec<f64>>, DlError> {
        Ok(vec![vec![-1.0, 0.0], vec![0.0, -1.0]])
    }
}

#[test]
fn non_finite_trajectory_is_rejected() {
    let cfg = SolverConfig {
        method: Method::Dopri5,
        t0: 0.0,
        t1: 5.0,
        rtol: 1e-8,
        atol: 1e-10,
        max_steps: 10_000,
    };

    // Estado não finito gerado pelo RHS: nunca retorna trajetória com NaN.
    let err = integrate(&NaNAfter { threshold: 1.0 }, &[1.0, 1.0], &cfg)
        .expect_err("deve rejeitar trajetória não finita");
    assert!(
        matches!(err, DlError::NonConvergence { .. }),
        "erro inesperado: {:?}",
        err
    );

    // Estado inicial não finito é entrada inválida.
    let err = integrate(&Decay { lambda: 1.0 }, &[f64::NAN], &cfg)
        .expect_err("deve rejeitar y0 não finito");
    assert!(
        matches!(err, DlError::InvalidInput { .. }),
        "erro inesperado: {:?}",
        err
    );

    // Configurações inválidas.
    let err = integrate(
        &Decay { lambda: 1.0 },
        &[1.0],
        &SolverConfig { t1: 0.0, ..cfg },
    )
    .expect_err("t1 <= t0 deve falhar");
    assert!(
        matches!(err, DlError::InvalidInput { .. }),
        "erro inesperado: {:?}",
        err
    );
    let err = integrate(
        &Decay { lambda: 1.0 },
        &[1.0],
        &SolverConfig {
            max_steps: 0,
            ..cfg
        },
    )
    .expect_err("max_steps == 0 deve falhar");
    assert!(
        matches!(err, DlError::InvalidInput { .. }),
        "erro inesperado: {:?}",
        err
    );
}

struct Slow {
    rate: f64,
}

impl Rhs for Slow {
    fn rhs(&self, _t: f64, y: &[f64]) -> Result<Vec<f64>, DlError> {
        Ok(vec![self.rate * y[0]])
    }
    fn jacobian(&self, _t: f64, _y: &[f64]) -> Result<Vec<Vec<f64>>, DlError> {
        Ok(vec![vec![self.rate]])
    }
}

#[test]
fn max_steps_exhaustion_returns_non_convergence() {
    let cfg = SolverConfig {
        method: Method::Dopri5,
        t0: 0.0,
        t1: 100.0,
        rtol: 1e-8,
        atol: 1e-10,
        max_steps: 2,
    };
    let err = integrate(&Slow { rate: 0.001 }, &[1.0], &cfg)
        .expect_err("deve falhar ao esgotar max_steps");
    assert!(
        matches!(err, DlError::NonConvergence { .. }),
        "erro inesperado: {:?}",
        err
    );
}

#[test]
fn lyapunov_certificate_positive_definite() {
    // A diagonal estável com Q diagonal: P_ii = Q_ii / (-2 A_ii).
    let a = DMatrix::from_row_slice(3, 3, &[-1.0, 0.0, 0.0, 0.0, -2.0, 0.0, 0.0, 0.0, -3.0]);
    let q = DMatrix::from_row_slice(3, 3, &[4.0, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 2.0]);
    let rep = lyapunov_certificate(&a, &q).expect("certificado Lyapunov");
    assert!(rep.stable, "P deve ser definido positivo");
    assert!(rep.max_eigenvalue > 0.0);
    assert!((rep.matrix[(0, 0)] - 2.0).abs() < 1e-12);
    assert!((rep.matrix[(1, 1)] - 0.75).abs() < 1e-12);
    assert!((rep.matrix[(2, 2)] - 1.0 / 3.0).abs() < 1e-12);

    // A instável com Q = I produz P indefinido -> stable = false (Ok).
    let u = DMatrix::from_row_slice(2, 2, &[1.0, 0.0, 0.0, -2.0]);
    let q2 = DMatrix::from_row_slice(2, 2, &[1.0, 0.0, 0.0, 1.0]);
    let rep_u = lyapunov_certificate(&u, &q2).expect("solve deve funcionar");
    assert!(
        !rep_u.stable,
        "P indefinido não é certificado de estabilidade"
    );
}
