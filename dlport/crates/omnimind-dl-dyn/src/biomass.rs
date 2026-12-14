//! Modelo de biomassa do artigo 1 (Marwar et al., 2026).
//!
//! Sistema (eq. 1 do artigo):
//! ```text
//! dB/dt = s*(B - B^2/L) - s0*B + s1*theta1*B*F + s2*theta2*B^2*F
//! dT/dt = lambda*(L - B) - lambda0*T
//! dF/dt = theta*T - theta0*F - theta1*B*F - theta2*B^2*F
//! ```
//! Observação: a transcrição do sintese omite o fator `T` em `dF/dt`; a
//! transcrição do artigo (eq. 1) usa `theta*T`. Apenas com `theta*T` o
//! equilíbrio oracle `(75.88, 48.23, 12.04)` é reproduzido.

use std::cmp::Ordering;

use nalgebra::DMatrix;

use crate::ode::Rhs;
use crate::sensitivity::{prcc_from_outputs, PrccResult};
use crate::stability::eigenvalues;

use omnimind_dl_core::{Check, CheckVerdict, DlError, Provenance, Report, SourceId};

/// Parâmetros do modelo de biomassa (valores ilustrativos do artigo).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiomassParams {
    pub s: f64,
    pub l: f64,
    pub s0: f64,
    pub s1: f64,
    pub s2: f64,
    pub lambda: f64,
    pub lambda0: f64,
    pub theta: f64,
    pub theta0: f64,
    pub theta1: f64,
    pub theta2: f64,
}

impl Default for BiomassParams {
    /// Parâmetros ilustrativos da seção 5 do artigo.
    fn default() -> Self {
        Self {
            s: 1.2,
            l: 100.0,
            s0: 0.3,
            s1: 0.04,
            s2: 0.01,
            lambda: 0.8,
            lambda0: 0.4,
            theta: 1.5,
            theta0: 0.02,
            theta1: 0.003,
            theta2: 0.001,
        }
    }
}

impl BiomassParams {
    /// Alias explícito dos parâmetros ilustrativos.
    pub fn illustrative() -> Self {
        Self::default()
    }
}

/// Lado direito do modelo de biomassa com Jacobiano analítico.
#[derive(Debug, Clone, Copy)]
pub struct BiomassRhs {
    pub p: BiomassParams,
}

fn try_state(y: &[f64]) -> Result<[f64; 3], DlError> {
    if y.len() != 3 {
        return Err(DlError::InvalidInput {
            field: "y",
            reason: "estado de dimensão 3 esperado",
        });
    }
    if y.iter().any(|v| !v.is_finite()) {
        return Err(DlError::InvalidInput {
            field: "y",
            reason: "estado não finito",
        });
    }
    Ok([y[0], y[1], y[2]])
}

fn validate_params(p: &BiomassParams) -> Result<(), DlError> {
    let vals = [
        p.s, p.l, p.s0, p.s1, p.s2, p.lambda, p.lambda0, p.theta, p.theta0, p.theta1, p.theta2,
    ];
    if vals.iter().any(|v| !v.is_finite()) {
        return Err(DlError::InvalidInput {
            field: "params",
            reason: "parâmetro não finito",
        });
    }
    if p.l <= 0.0 {
        return Err(DlError::InvalidInput {
            field: "l",
            reason: "capacidade de suporte deve ser positiva",
        });
    }
    if p.lambda0 <= 0.0 {
        return Err(DlError::InvalidInput {
            field: "lambda0",
            reason: "deve ser positiva",
        });
    }
    if p.theta0 <= 0.0 {
        return Err(DlError::InvalidInput {
            field: "theta0",
            reason: "deve ser positiva",
        });
    }
    Ok(())
}

impl Rhs for BiomassRhs {
    fn rhs(&self, _t: f64, y: &[f64]) -> Result<Vec<f64>, DlError> {
        let [b, t, f] = try_state(y)?;
        let p = self.p;
        Ok(vec![
            p.s * (b - b * b / p.l) - p.s0 * b
                + p.s1 * p.theta1 * b * f
                + p.s2 * p.theta2 * b * b * f,
            p.lambda * (p.l - b) - p.lambda0 * t,
            p.theta * t - p.theta0 * f - p.theta1 * b * f - p.theta2 * b * b * f,
        ])
    }

    fn jacobian(&self, _t: f64, y: &[f64]) -> Result<Vec<Vec<f64>>, DlError> {
        let [b, _t, f] = try_state(y)?;
        let p = self.p;
        Ok(vec![
            vec![
                p.s - p.s0 - 2.0 * p.s * b / p.l
                    + p.s1 * p.theta1 * f
                    + 2.0 * p.s2 * p.theta2 * b * f,
                0.0,
                p.s1 * p.theta1 * b + p.s2 * p.theta2 * b * b,
            ],
            vec![-p.lambda, -p.lambda0, 0.0],
            vec![
                -p.theta1 * f - 2.0 * p.theta2 * f * b,
                p.theta,
                -p.theta0 - p.theta1 * b - p.theta2 * b * b,
            ],
        ])
    }
}

/// Esforço de maneiro em equilíbrio para um dado `B`: `F = theta*T/(...)`,
/// com `T = lambda*(L-B)/lambda0` (eqs. 5-6 do artigo).
fn effort_at(p: &BiomassParams, b: f64) -> f64 {
    let t = p.lambda * (p.l - b) / p.lambda0;
    let denom = p.theta0 + p.theta1 * b + p.theta2 * b * b;
    p.theta * t / denom
}

/// Resíduo da primeira equação dividido por B (B > 0), usado para achar B*.
fn g_of_b(p: &BiomassParams, b: f64) -> f64 {
    (p.s - p.s0) - p.s * b / p.l + (p.s1 * p.theta1 + p.s2 * p.theta2 * b) * effort_at(p, b)
}

fn push_equilibrium(p: &BiomassParams, b: f64, out: &mut Vec<[f64; 3]>) {
    if !(b.is_finite() && b > 0.0 && b < p.l) {
        return;
    }
    let t = p.lambda * (p.l - b) / p.lambda0;
    let f = effort_at(p, b);
    if !(t.is_finite() && f.is_finite() && t > 0.0 && f > 0.0) {
        return;
    }
    out.push([b, t, f]);
}

/// Equilíbrios interiores positivos `E* = (B*, T*, F*)`.
///
/// A raiz de `B*` é encontrada por escaneamento + bisseção em `(0, L)`;
/// retorna todas as raízes viáveis (normalmente uma). Se não houver raiz,
/// retorna `NonConvergence`.
pub fn biomass_equilibrium(p: &BiomassParams) -> Result<Vec<[f64; 3]>, DlError> {
    validate_params(p)?;

    const SCAN: usize = 512;
    let mut roots: Vec<[f64; 3]> = Vec::new();

    let mut lo = 1e-12 * p.l.max(1.0);
    let mut glo = g_of_b(p, lo);
    if !glo.is_finite() {
        return Err(DlError::InvalidInput {
            field: "params",
            reason: "função de equilíbrio não finita no início do intervalo",
        });
    }

    for i in 1..=SCAN {
        let b = p.l * i as f64 / SCAN as f64;
        let gb = g_of_b(p, b);
        if !gb.is_finite() {
            return Err(DlError::InvalidInput {
                field: "params",
                reason: "função de equilíbrio não finita no escaneamento",
            });
        }
        if glo == 0.0 {
            push_equilibrium(p, lo, &mut roots);
        }
        if glo * gb < 0.0 {
            let (mut a, mut fa) = (lo, glo);
            let mut bb = b;
            for _ in 0..200 {
                let mid = 0.5 * (a + bb);
                let fm = g_of_b(p, mid);
                if fm == 0.0 {
                    a = mid;
                    bb = mid;
                    break;
                }
                if fa * fm <= 0.0 {
                    bb = mid;
                } else {
                    a = mid;
                    fa = fm;
                }
            }
            push_equilibrium(p, 0.5 * (a + bb), &mut roots);
        }
        lo = b;
        glo = gb;
    }

    roots.sort_by(|x, y| x[0].partial_cmp(&y[0]).unwrap_or(Ordering::Equal));
    roots.dedup_by(|x, y| (x[0] - y[0]).abs() <= 1e-9 * (1.0 + x[0].abs()));

    if roots.is_empty() {
        return Err(DlError::NonConvergence {
            iterations: SCAN,
            residual: g_of_b(p, p.l),
        });
    }
    Ok(roots)
}

/// Nomes padrão das variáveis (os cinco primeiros seguem a sensibilidade do
/// artigo: s, s0, theta, lambda, theta0).
const PRCC_NAMES: [&str; 11] = [
    "s", "s0", "theta", "lambda", "theta0", "l", "s1", "s2", "lambda0", "theta1", "theta2",
];

/// Relatório de equilíbrio, estabilidade local e PRCC opcional.
#[derive(Debug, Clone)]
pub struct BiomassReport {
    pub equilibrium: [f64; 3],
    pub eigenvalues: [f64; 3],
    pub prcc: Option<PrccResult>,
}

/// Monta o `Report` do equilíbrio interior de maior biomassa, com autovalores
/// reais (parte real, ordenados decrescente) e checagens de positividade e
/// estabilidade local.
///
/// `y0` é validado como condição inicial (a API não devolve trajetória).
/// Se `prcc_inputs`/`prcc_outputs` forem fornecidos, ambos devem estar presentes.
pub fn biomass_report(
    p: &BiomassParams,
    y0: &[f64; 3],
    prcc_inputs: Option<&[Vec<f64>]>,
    prcc_outputs: Option<&[f64]>,
) -> Result<Report<BiomassReport>, DlError> {
    if y0.iter().any(|v| !v.is_finite()) {
        return Err(DlError::InvalidInput {
            field: "y0",
            reason: "condição inicial não finita",
        });
    }

    let equilibria = biomass_equilibrium(p)?;
    let equilibrium = equilibria
        .iter()
        .copied()
        .max_by(|x, y| x[0].partial_cmp(&y[0]).unwrap_or(Ordering::Equal))
        .ok_or(DlError::NonConvergence {
            iterations: 0,
            residual: f64::NAN,
        })?;

    let rhs = BiomassRhs { p: *p };
    let jac = rhs.jacobian(0.0, &equilibrium)?;
    let flat: Vec<f64> = jac.iter().flat_map(|row| row.iter().copied()).collect();
    let m = DMatrix::from_row_slice(3, 3, &flat);
    let ev = eigenvalues(&m)?;
    let mut reals: Vec<f64> = ev.iter().map(|c| c.re).collect();
    reals.sort_by(|a, b| b.partial_cmp(a).unwrap_or(Ordering::Equal));
    let eigenvalues3 = [reals[0], reals[1], reals[2]];

    let prcc = match (prcc_inputs, prcc_outputs) {
        (Some(inputs), Some(outputs)) => {
            if inputs.len() != outputs.len() {
                return Err(DlError::InvalidInput {
                    field: "prcc_inputs",
                    reason: "número de amostras diferente do de outputs",
                });
            }
            let names: Vec<String> = PRCC_NAMES
                .iter()
                .take(inputs.first().map(|r| r.len()).unwrap_or(0))
                .map(|s| (*s).to_string())
                .collect();
            Some(prcc_from_outputs(inputs, outputs, &names)?)
        }
        (None, None) => None,
        _ => {
            return Err(DlError::InvalidInput {
                field: "prcc_inputs",
                reason: "forneça inputs e outputs juntos",
            })
        }
    };

    let residual: Vec<f64> = rhs.rhs(0.0, &equilibrium)?;
    let max_residual = residual.iter().fold(0.0f64, |m, v| m.max(v.abs()));

    let mut checks = Vec::new();
    checks.push(Check {
        name: "equilibrium_positive",
        verdict: if equilibrium.iter().all(|v| v.is_finite() && *v > 0.0) {
            CheckVerdict::Pass
        } else {
            CheckVerdict::Fail
        },
        detail: format!(
            "E* = ({:.6}, {:.6}, {:.6})",
            equilibrium[0], equilibrium[1], equilibrium[2]
        ),
    });
    checks.push(Check {
        name: "equilibrium_rhs_residual",
        verdict: if max_residual <= 1e-9 {
            CheckVerdict::Pass
        } else {
            CheckVerdict::Fail
        },
        detail: format!("resíduo máximo {:.3e}", max_residual),
    });
    checks.push(Check {
        name: "equilibrium_local_stability",
        verdict: if eigenvalues3[0] < -1e-12 {
            CheckVerdict::Pass
        } else {
            CheckVerdict::Fail
        },
        detail: format!("max Re(lambda) = {:.6}", eigenvalues3[0]),
    });

    let report = BiomassReport {
        equilibrium,
        eigenvalues: eigenvalues3,
        prcc,
    };

    Ok(Report::measured(
        report,
        Provenance::observed(SourceId::Paper(
            "Marwar et al. (2026), Computational Ecology and Software 16(4):287-301",
        )),
        3,
    ))
}
