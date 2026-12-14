//! Polinômio característico 3x3, Routh-Hurwitz e estabilidade de E5.
//!
//! Convenções:
//! - `char_poly_3` devolve `[rho1, rho2, rho3]` de `det(sI - A) =
//!   s^3 + rho1*s^2 + rho2*s + rho3`.
//! - `routh_hurwitz_3` valida a ordem/sinal e delega a construção da tabela
//!   (e aos autovalores da matriz companheira) ao crate `omnimind-dl-dyn`.
//! - Um veredicto `stable` exige primeira coluna de Routh positiva **e**
//!   `max(real(eigenvalue)) < -1e-12`. Marginal não é estável.

use nalgebra::DMatrix;
use omnimind_dl_core::DlError;
use omnimind_dl_dyn::{routh_hurwitz, StabilityReport};

use crate::model::{plankton_equilibria, plankton_jacobian, PlanktonParams};

/// Coeficientes `[rho1, rho2, rho3]` de `det(sI - A)` para uma matriz 3x3.
pub fn char_poly_3(a: &DMatrix<f64>) -> Result<[f64; 3], DlError> {
    if a.nrows() != 3 || a.ncols() != 3 {
        return Err(DlError::InvalidInput {
            field: "matrix",
            reason: "3x3 matrix expected",
        });
    }
    if a.iter().any(|v| !v.is_finite()) {
        return Err(DlError::InvalidInput {
            field: "matrix",
            reason: "non-finite entry",
        });
    }

    let a00 = a[(0, 0)];
    let a01 = a[(0, 1)];
    let a02 = a[(0, 2)];
    let a10 = a[(1, 0)];
    let a11 = a[(1, 1)];
    let a12 = a[(1, 2)];
    let a20 = a[(2, 0)];
    let a21 = a[(2, 1)];
    let a22 = a[(2, 2)];

    // Soma dos menores principais 2x2.
    let r = (a00 * a11 - a01 * a10) + (a00 * a22 - a02 * a20) + (a11 * a22 - a12 * a21);
    let det = a00 * (a11 * a22 - a12 * a21) - a01 * (a10 * a22 - a12 * a20)
        + a02 * (a10 * a21 - a11 * a20);

    Ok([-a.trace(), r, -det])
}

/// Routh-Hurwitz para `s^3 + rho1*s^2 + rho2*s + rho3`.
///
/// A ordem é a do polinômio mónico; o líder é fixado em 1.0. Coeficientes
/// não finitos falham com `InvalidInput` (nunca retornam `stable`).
pub fn routh_hurwitz_3(c: [f64; 3]) -> Result<StabilityReport, DlError> {
    if c.iter().any(|v| !v.is_finite()) {
        return Err(DlError::InvalidInput {
            field: "char_poly",
            reason: "non-finite coefficient",
        });
    }
    routh_hurwitz(&[1.0, c[0], c[1], c[2]])
}

/// `(char_poly, jacobian)` de E5, o equilíbrio interior positivo.
pub fn e5_char_poly(p: &PlanktonParams) -> Result<([f64; 3], DMatrix<f64>), DlError> {
    let eqs = plankton_equilibria(p)?;
    let e5 = eqs
        .iter()
        .find(|e| e.iter().all(|x| x.is_finite() && *x > 0.0))
        .ok_or(DlError::InsufficientData {
            observed: 0,
            required: 1,
            reason: "no interior equilibrium E5",
        })?;
    let j = plankton_jacobian(p, e5)?;
    let c = char_poly_3(&j)?;
    Ok((c, j))
}

/// Estabilidade de E5 por Routh-Hurwitz (com autovalores da companheira).
pub fn e5_stability(p: &PlanktonParams) -> Result<StabilityReport, DlError> {
    let (c, _) = e5_char_poly(p)?;
    routh_hurwitz_3(c)
}

/// Compara o veredicto computado com a estabilidade afirmada pela fonte.
///
/// Se divergir, retorna `ContradictsSource` em vez de forçar `stable`.
pub fn check_stability_claim(
    report: &StabilityReport,
    source_claims_stable: bool,
) -> Result<(), DlError> {
    if source_claims_stable != report.stable {
        return Err(DlError::ContradictsSource {
            field: "e5_stability",
            source: "Gupta 2020 (Theorem 1/text)",
        });
    }
    Ok(())
}
