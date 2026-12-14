//! Artigo 4 (Hamid & Sinha, 2023): modelo com 6 estados, fórmulas em
//! Eqs. (1)-(14) não recuperadas do artefato.
//!
//! Não há RHS inventado: `build_from_source` sempre falha com
//! `NotReconstructed` até que a fonte com as equações (e/ou hash) seja
//! fornecida. O validador de alegação de estabilidade sinaliza contradições
//! de sinal (autovalor positivo + claim "estável").

use omnimind_dl_core::DlError;

/// Handle de RHS do modelo de vetor. Intencionalmente sem campos: a
/// construção exige a fonte com Eqs. (1)-(14).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VectorborneRhs {
    _private: (),
}

/// Tentativa de reconstruir o RHS a partir de `source`.
///
/// Sempre retorna `Err(DlError::NotReconstructed)` neste artefato: as fórmulas
/// não estão disponíveis, e inventar um RHS seria uma alegação não apoiada.
pub fn build_from_source(_source: &str) -> Result<VectorborneRhs, DlError> {
    let _ = _source;
    Err(DlError::NotReconstructed {
        artifact: "vectorborne Eqs. (1)-(14)",
    })
}

/// Valida uma alegação de estabilidade contra os autovalores.
///
/// Retorna `ContradictsSource` se `claimed_stable` é true e algum autovalor é
/// positivo. Autovalor zero (marginal) não é tratado como positivo por esta
/// checagem de sinal; a decisão de estabilidade marginal fica com o chamador.
pub fn validate_eigenvalue_stability_claim(
    eigenvalues: &[f64],
    claimed_stable: bool,
) -> Result<(), DlError> {
    if eigenvalues.iter().any(|v| !v.is_finite()) {
        return Err(DlError::InvalidInput {
            field: "eigenvalues",
            reason: "autovalor não finito",
        });
    }
    if claimed_stable && eigenvalues.iter().any(|v| *v > 0.0) {
        return Err(DlError::ContradictsSource {
            field: "eigenvalues",
            source: "vectorborne Eqs. (1)-(14)",
        });
    }
    Ok(())
}
