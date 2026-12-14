//! P(k²), críticos de Turing, validação de metadados de figura e o óculo
//! reportado por Gupta et al. (2020), Fig. 1.
//!
//! A transcrição segue a Eq. (21) do artigo:
//!
//! ```text
//! P(s) = b0*s^3 - b1*s^2 + b2*s - Det(M)
//! b0 = d1*d2*d3
//! b1 = a11*d2*d3 + a22*d1*d3 + a33*d1*d2
//! b2 = d1*(a22*a33 - a23*a32) + d2*(a11*a33 - a13*a31) + d3*a11*a22
//! Det(M) = a11*(a22*a33 - a23*a32) - a22*a13*a31
//! ```
//!
//! onde `a_ij` é o Jacobiano da comunidade em E5 (a12=a21=0 neste modelo).
//! `critical_wavenumbers` devolve as raízes positivas de `P(s)=0` (s=k²), como
//! exige a spec P6; se houver menos de duas, retorna `InsufficientData`.

use omnimind_dl_core::{Check, CheckVerdict, DlError, Provenance, SourceId};

use crate::model::{
    plankton_equilibria, plankton_jacobian, PlanktonParams, EQ29_SOURCE_SHA256, FIGURE1,
};

/// Coeficientes da cúbica `P(s)` em E5.
#[derive(Debug, Clone, Copy)]
pub struct PCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub det_m: f64,
}

/// Coeficientes Eq. (21) avaliados no Jacobiano de E5.
pub fn plankton_p_coefficients(p: &PlanktonParams) -> Result<PCoeffs, DlError> {
    let eqs = plankton_equilibria(p)?;
    let e5 = eqs
        .iter()
        .find(|e| e.iter().all(|x| x.is_finite() && *x > 0.0))
        .ok_or(DlError::InsufficientData {
            observed: 0,
            required: 1,
            reason: "no interior equilibrium E5 for P(k²)",
        })?;
    let j = plankton_jacobian(p, e5)?;

    let a11 = j[(0, 0)];
    let a12 = j[(0, 1)];
    let a13 = j[(0, 2)];
    let a21 = j[(1, 0)];
    let a22 = j[(1, 1)];
    let a23 = j[(1, 2)];
    let a31 = j[(2, 0)];
    let a32 = j[(2, 1)];
    let a33 = j[(2, 2)];

    // Menores principais 2x2 (C11, C22, C33).
    let c11 = a22 * a33 - a23 * a32;
    let c22 = a11 * a33 - a13 * a31;
    let c33 = a11 * a22 - a12 * a21;

    let b0 = p.d1 * p.d2 * p.d3;
    // Eq. (21) como impressa no artigo (usa a11, a22, a33 em b1).
    let b1 = a11 * p.d2 * p.d3 + a22 * p.d1 * p.d3 + a33 * p.d1 * p.d2;
    let b2 = p.d1 * c11 + p.d2 * c22 + p.d3 * c33;
    // Eq. (21): a12=a21=0 neste modelo, então o termo cruzado da matriz
    // companheira desaparece e Det(M) = a11*c11 - a22*a13*a31.
    let det_m = a11 * c11 - a22 * a13 * a31;

    Ok(PCoeffs { b0, b1, b2, det_m })
}

/// `P(k²)` para um `k²` finito não negativo.
pub fn p_k_squared(k2: f64, p: &PlanktonParams) -> Result<f64, DlError> {
    if !k2.is_finite() {
        return Err(DlError::InvalidInput {
            field: "k2",
            reason: "non-finite k²",
        });
    }
    if k2 < 0.0 {
        return Err(DlError::InvalidInput {
            field: "k2",
            reason: "k² must be non-negative",
        });
    }
    let c = plankton_p_coefficients(p)?;
    Ok(c.b0 * k2.powi(3) - c.b1 * k2.powi(2) + c.b2 * k2 - c.det_m)
}

/// Raízes positivas de `P(k²)=0`, em ordem crescente.
///
/// A spec P6 exige pelo menos duas; com menos, `InsufficientData` (não
/// inventa pares). A cúbica é resolvida analiticamente (Cardano/trig).
pub fn critical_wavenumbers(p: &PlanktonParams) -> Result<Vec<f64>, DlError> {
    let c = plankton_p_coefficients(p)?;
    let roots = cubic_real_roots(c.b0, -c.b1, c.b2, -c.det_m)?;
    let positive: Vec<f64> = roots
        .into_iter()
        .filter(|r| r.is_finite() && *r > 1e-12)
        .collect();
    if positive.len() < 2 {
        return Err(DlError::InsufficientData {
            observed: positive.len(),
            required: 2,
            reason: "P(k²) has fewer than two positive roots",
        });
    }
    Ok(positive)
}

/// Valida que `figure_id` é compatível com `d3` (F6.4).
pub fn validate_figure_metadata(p: &PlanktonParams) -> Result<(), DlError> {
    p.validate_figure_metadata()
}

/// Óculo literal de Gupta et al. (2020), Fig. 1, Eq. (29) e texto de kcr/P.
#[derive(Debug, Clone)]
pub struct SourceOracleFig1 {
    pub e5: [f64; 3],
    pub kcr_squared: [f64; 2],
    pub p_at_kcr: [f64; 2],
    pub d3: f64,
    pub provenance: Provenance,
}

pub fn source_oracle_fig1() -> SourceOracleFig1 {
    SourceOracleFig1 {
        e5: [25.2811, 18.9343, 45.0654],
        kcr_squared: [5.0823, 19.5017],
        p_at_kcr: [0.02381, -0.05114],
        d3: 0.5,
        provenance: Provenance {
            source: SourceId::Paper("Gupta et al. 2020, Fig. 1 / Eq. (29)"),
            sha256: Some(EQ29_SOURCE_SHA256),
            rows: Some(802..805),
            code_commit: None,
            synthetic: false,
        },
    }
}

/// Compara o resultado calculado com o óculo da Fig. 1.
///
/// Retorna `Fail`/`ContradictsSource` quando a fonte e a implementação não
/// coincidem — nunca ajusta silenciosamente o cálculo ao óculo.
pub fn source_oracle_check(p: &PlanktonParams, kcr: &[f64], p_at_kcr: &[f64]) -> Check {
    let src = source_oracle_fig1();
    let name = "source_oracle_fig1";

    if p.figure_id != FIGURE1 || (p.d3 - src.d3).abs() > 1e-12 {
        return Check {
            name,
            verdict: CheckVerdict::Fail,
            detail: format!(
                "oracle Fig. 1 requires d3=0.5; got d3={} / figure_id={}",
                p.d3, p.figure_id
            ),
        };
    }
    if kcr.len() != 2 || p_at_kcr.len() != 2 {
        return Check {
            name,
            verdict: CheckVerdict::Fail,
            detail: format!(
                "expected 2 kcr²/P values, got {} / {}",
                kcr.len(),
                p_at_kcr.len()
            ),
        };
    }

    let kcr_ok = kcr
        .iter()
        .zip(src.kcr_squared.iter())
        .all(|(a, b)| (a - b).abs() <= 1e-3);
    let p_ok = p_at_kcr
        .iter()
        .zip(src.p_at_kcr.iter())
        .all(|(a, b)| (a - b).abs() <= 1e-4);

    if kcr_ok && p_ok {
        Check {
            name,
            verdict: CheckVerdict::Pass,
            detail: "computed kcr²/P match the Gupta 2020 Fig. 1 oracle".to_string(),
        }
    } else {
        Check {
            name,
            verdict: CheckVerdict::Fail,
            detail: format!(
                "Eq. 21/27 do not reproduce the Fig. 1 oracle: computed kcr²={:?}, P={:?}; \
                 source kcr²={:?}, P={:?}. The source values are not a forced match: \
                 for d1=d2=0.01 the cubic root sum b1/b0 ≈ 22.753 (a33≈0), but the \
                 source's two kcr² sum to 24.584. Treat as source inconsistency / \
                 investigate, not as a stable forced result.",
                kcr, p_at_kcr, src.kcr_squared, src.p_at_kcr
            ),
        }
    }
}

/// Raízes reais de `b0*s^3 + b1*s^2 + b2*s + b3 = 0`.
fn cubic_real_roots(b0: f64, b1: f64, b2: f64, b3: f64) -> Result<Vec<f64>, DlError> {
    let coeffs = [b0, b1, b2, b3];
    if coeffs.iter().any(|v| !v.is_finite()) {
        return Err(DlError::InvalidInput {
            field: "P coefficients",
            reason: "non-finite coefficient",
        });
    }

    if b0 == 0.0 {
        if b1 == 0.0 {
            if b2 == 0.0 {
                return Err(DlError::Degenerate(
                    omnimind_dl_core::DegenerateReason::SingularSystem,
                ));
            }
            return Ok(vec![-b3 / b2]);
        }
        // Quadrática.
        let disc = b2 * b2 - 4.0 * b1 * b3;
        if disc < 0.0 {
            return Ok(Vec::new());
        }
        if disc == 0.0 {
            return Ok(vec![-b2 / (2.0 * b1)]);
        }
        let s = disc.sqrt();
        return Ok(vec![(-b2 + s) / (2.0 * b1), (-b2 - s) / (2.0 * b1)]);
    }

    // Mónico: s^3 + a*s^2 + b*s + c.
    let a = b1 / b0;
    let b = b2 / b0;
    let c = b3 / b0;
    let p = b - a * a / 3.0;
    let q = 2.0 * a * a * a / 27.0 - a * b / 3.0 + c;
    let disc = (q / 2.0).powi(2) + (p / 3.0).powi(3);

    let mut roots: Vec<f64> = Vec::new();
    if disc > 0.0 {
        let sd = disc.sqrt();
        let u = (-q / 2.0 + sd).cbrt();
        let v = (-q / 2.0 - sd).cbrt();
        roots.push(u + v - a / 3.0);
    } else if disc == 0.0 {
        let u = (-q / 2.0).cbrt();
        roots.push(2.0 * u - a / 3.0);
        roots.push(-u - a / 3.0);
    } else {
        let m = (-p / 3.0).sqrt();
        let phi = (-q / (2.0 * m * m * m)).clamp(-1.0, 1.0).acos();
        for k in 0..3 {
            let angle = (phi + 2.0 * std::f64::consts::PI * k as f64) / 3.0;
            roots.push(2.0 * m * angle.cos() - a / 3.0);
        }
    }

    roots.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
    roots.dedup_by(|x, y| (*x - *y).abs() < 1e-12);
    Ok(roots)
}
