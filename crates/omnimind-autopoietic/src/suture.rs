//! Porte fiel de `LacanianSuture` (`src/autopoietic/lacanian_suture.py`).
//!
//! Contrato (Python):
//! - `gap = causal_phi - iit_phi`
//! - `gap < 0.1` ⇒ `{"status": "stable", "action": "none"}`, sem mudar strength
//! - senão: `absorbed = gap * 0.8`, `capiton = int(absorbed * 10)`,
//!   `structural_gain = absorbed * 0.5`, e `suture_strength += absorbed`
//! - `apply_suture(real, symbolic)` é alias de `suture_gap(real, symbolic)`
//!
//! Guardas Rust (desvio documentado): entradas NaN/±∞ e `gap` não-finito por
//! overflow retornam `Err` sem mutar `suture_strength`. Em Python, `int(NaN)`
//! e `int(inf)` lançam exceção; o guard apenas torna isso explícito na assinatura.

use std::error::Error;
use std::fmt;

/// Resultado de uma sutura, espelhando os dicts retornados em Python.
///
/// - `Stable` corresponde a `{"status": "stable", "action": "none"}`.
/// - `Sutured` corresponde ao dict com `original_gap`, `absorbed_energy`,
///   `structural_gain` e `capiton_points`.
#[derive(Debug, Clone, PartialEq)]
pub enum SutureOutcome {
    Stable,
    Sutured {
        original_gap: f64,
        absorbed_energy: f64,
        structural_gain: f64,
        capiton_points: i64,
    },
}

impl SutureOutcome {
    /// `status` do dict Python: `"stable"` ou `"sutured"`.
    pub fn status(&self) -> &'static str {
        match self {
            SutureOutcome::Stable => "stable",
            SutureOutcome::Sutured { .. } => "sutured",
        }
    }

    pub fn is_stable(&self) -> bool {
        matches!(self, SutureOutcome::Stable)
    }

    pub fn is_sutured(&self) -> bool {
        matches!(self, SutureOutcome::Sutured { .. })
    }

    /// `Some(gap)` apenas no caso sutured (ausente no dict stable).
    pub fn original_gap(&self) -> Option<f64> {
        match self {
            SutureOutcome::Stable => None,
            SutureOutcome::Sutured { original_gap, .. } => Some(*original_gap),
        }
    }

    pub fn absorbed_energy(&self) -> Option<f64> {
        match self {
            SutureOutcome::Stable => None,
            SutureOutcome::Sutured { absorbed_energy, .. } => Some(*absorbed_energy),
        }
    }

    pub fn structural_gain(&self) -> Option<f64> {
        match self {
            SutureOutcome::Stable => None,
            SutureOutcome::Sutured { structural_gain, .. } => Some(*structural_gain),
        }
    }

    pub fn capiton_points(&self) -> Option<i64> {
        match self {
            SutureOutcome::Stable => None,
            SutureOutcome::Sutured { capiton_points, .. } => Some(*capiton_points),
        }
    }
}

/// Metadados de `get_phylogenesis_metadata()` em Python.
#[derive(Debug, Clone, PartialEq)]
pub struct PhylogenesisMetadata {
    pub origin: &'static str,
    pub intent: &'static str,
    pub total_strength: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SutureError {
    /// Entrada NaN ou ±∞ (em Python resultaria em exceção de `int()`/NaN silencioso).
    NonFiniteInput { field: &'static str, value: f64 },
    /// `causal_phi - iit_phi` estourou para ±∞ com entradas finitas extremas.
    NonFiniteGap { gap: f64 },
    /// Acumular a energia faria `suture_strength` estourar para ∞.
    StrengthOverflow,
}

impl fmt::Display for SutureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SutureError::NonFiniteInput { field, value } => {
                write!(f, "{field} deve ser finito, recebido: {value}")
            }
            SutureError::NonFiniteGap { gap } => {
                write!(f, "gap não-finito após subtração: {gap}")
            }
            SutureError::StrengthOverflow => {
                write!(f, "acumular absorbed_energy estouraria suture_strength")
            }
        }
    }
}

impl Error for SutureError {}

/// Porte de `LacanianSuture`. O `workspace` opcional do `__init__` Python era
/// apenas armazenado e nunca lido pelo núcleo; por isso não é portado.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LacanianSuture {
    suture_strength: f64,
}

impl LacanianSuture {
    pub fn new() -> Self {
        LacanianSuture { suture_strength: 0.0 }
    }

    /// Strength acumulada (`self.suture_strength` em Python).
    pub fn suture_strength(&self) -> f64 {
        self.suture_strength
    }

    /// Alias para compatibilidade com o Kernel, como em Python:
    /// `apply_suture(real_phi, symbolic_phi)` delega a `suture_gap(real, symbolic)`.
    pub fn apply_suture(
        &mut self,
        real_phi: f64,
        symbolic_phi: f64,
    ) -> Result<SutureOutcome, SutureError> {
        self.suture_gap(real_phi, symbolic_phi)
    }

    /// Porte de `suture_gap(iit_phi, causal_phi)`.
    pub fn suture_gap(
        &mut self,
        iit_phi: f64,
        causal_phi: f64,
    ) -> Result<SutureOutcome, SutureError> {
        if !iit_phi.is_finite() {
            return Err(SutureError::NonFiniteInput { field: "iit_phi", value: iit_phi });
        }
        if !causal_phi.is_finite() {
            return Err(SutureError::NonFiniteInput { field: "causal_phi", value: causal_phi });
        }

        let gap = causal_phi - iit_phi;
        if !gap.is_finite() {
            return Err(SutureError::NonFiniteGap { gap });
        }

        if gap < 0.1 {
            return Ok(SutureOutcome::Stable);
        }

        let absorbed_energy = gap * 0.8;
        // Python: int(absorbed_energy * 10) — trunca em direção a zero.
        // Em Rust, `as i64` também trunca e satura fora do range (documentado).
        let capiton_points = (absorbed_energy * 10.0) as i64;
        let structural_gain = absorbed_energy * 0.5;

        let new_strength = self.suture_strength + absorbed_energy;
        if !new_strength.is_finite() {
            return Err(SutureError::StrengthOverflow);
        }
        self.suture_strength = new_strength;

        Ok(SutureOutcome::Sutured {
            original_gap: gap,
            absorbed_energy,
            structural_gain,
            capiton_points,
        })
    }

    /// Porte de `get_phylogenesis_metadata()`.
    pub fn phylogenesis_metadata(&self) -> PhylogenesisMetadata {
        PhylogenesisMetadata {
            origin: "OmniMind_Kernel",
            intent: "structural_suture",
            total_strength: self.suture_strength,
        }
    }

    /// Nome idêntico ao de Python, mantido como alias.
    pub fn get_phylogenesis_metadata(&self) -> PhylogenesisMetadata {
        self.phylogenesis_metadata()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-12,
            "esperado {expected}, obtido {actual}"
        );
    }

    #[test]
    fn gap_zero_e_negativo_sao_stable_sem_acumular() {
        let mut s = LacanianSuture::new();
        assert_eq!(s.suture_gap(0.5, 0.5).unwrap(), SutureOutcome::Stable);
        assert_eq!(s.suture_gap(0.8, 0.2).unwrap(), SutureOutcome::Stable);
        assert_eq!(s.suture_strength(), 0.0);
    }

    #[test]
    fn gap_abaixo_de_0_1_e_stable_e_0_1_nao() {
        let mut s = LacanianSuture::new();
        // 0.09 < 0.1 ⇒ stable (Python usa `< 0.1` estrito)
        assert!(s.suture_gap(0.0, 0.09).unwrap().is_stable());
        assert_eq!(s.suture_strength(), 0.0);

        // Fronteira: gap == 0.1 NÃO é < 0.1 ⇒ sutured, capiton = int(0.08*10) = 0
        let out = s.suture_gap(0.0, 0.1).unwrap();
        assert!(out.is_sutured());
        assert_eq!(out.status(), "sutured");
        assert_close(out.original_gap().unwrap(), 0.1);
        assert_close(out.absorbed_energy().unwrap(), 0.08);
        assert_eq!(out.capiton_points(), Some(0));
        assert_close(out.structural_gain().unwrap(), 0.04);
        assert_close(s.suture_strength(), 0.08);
    }

    #[test]
    fn gap_0_48_valores_canonicos() {
        let mut s = LacanianSuture::new();
        let out = s.suture_gap(0.20, 0.68).unwrap();
        assert_close(out.original_gap().unwrap(), 0.48);
        assert_close(out.absorbed_energy().unwrap(), 0.384); // 0.48 * 0.8
        assert_eq!(out.capiton_points(), Some(3)); // int(0.384 * 10) = int(3.84)
        assert_close(out.structural_gain().unwrap(), 0.192); // 0.384 * 0.5
        assert_close(s.suture_strength(), 0.384);
    }

    #[test]
    fn capiton_trunca_em_direcao_a_zero() {
        let mut s = LacanianSuture::new();
        // gap 0.49 ⇒ absorbed 0.392 ⇒ int(3.92) = 3 (não arredonda para 4)
        let out = s.suture_gap(0.0, 0.49).unwrap();
        assert_eq!(out.capiton_points(), Some(3));
        // gap 0.5 ⇒ absorbed 0.4 ⇒ int(4.0) = 4
        let out = s.suture_gap(0.0, 0.5).unwrap();
        assert_eq!(out.capiton_points(), Some(4));
    }

    #[test]
    fn acumula_strength_e_stable_nao_muda() {
        let mut s = LacanianSuture::new();
        s.suture_gap(0.0, 0.48).unwrap();
        assert_close(s.suture_strength(), 0.384);
        s.suture_gap(0.5, 0.5).unwrap(); // stable no meio
        assert_close(s.suture_strength(), 0.384);
        s.suture_gap(0.0, 0.48).unwrap();
        assert_close(s.suture_strength(), 0.768);
        let meta = s.get_phylogenesis_metadata();
        assert_eq!(meta.origin, "OmniMind_Kernel");
        assert_eq!(meta.intent, "structural_suture");
        assert_close(meta.total_strength, 0.768);
    }

    #[test]
    fn apply_suture_e_alias_de_suture_gap() {
        let mut a = LacanianSuture::new();
        let mut b = LacanianSuture::new();
        let out_a = a.apply_suture(0.2, 0.68).unwrap();
        let out_b = b.suture_gap(0.2, 0.68).unwrap();
        assert_eq!(out_a, out_b);
        assert_eq!(a.suture_strength(), b.suture_strength());
        assert_eq!(a.apply_suture(0.9, 0.1).unwrap().status(), "stable");
    }

    #[test]
    fn nan_e_inf_retornam_erro_sem_mutar_strength() {
        let mut s = LacanianSuture::new();
        s.suture_gap(0.0, 0.48).unwrap();
        let before = s.suture_strength();

        for (iit, causal) in [
            (f64::NAN, 1.0),
            (0.0, f64::NAN),
            (f64::INFINITY, 1.0),
            (0.0, f64::INFINITY),
            (0.0, f64::NEG_INFINITY),
            (f64::NEG_INFINITY, 0.0),
        ] {
            let err = s.suture_gap(iit, causal).unwrap_err();
            assert!(matches!(err, SutureError::NonFiniteInput { .. }), "got {err:?}");
            assert_eq!(s.suture_strength(), before);
        }
    }

    #[test]
    fn overflow_no_gap_retorna_erro_sem_mutar() {
        let mut s = LacanianSuture::new();
        let err = s.suture_gap(-1e308, 1e308).unwrap_err();
        assert!(matches!(err, SutureError::NonFiniteGap { .. }));
        assert_eq!(s.suture_strength(), 0.0);
    }
}
