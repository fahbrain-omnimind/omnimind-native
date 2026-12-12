//! Porte de `HysteresisOperator.compute_ht` (`src/continuity/hysteresis_operator.py`).
//!
//! Fórmula canônica:
//! `H_t = ((A - A_0) / (1 - A_0)) * (1 - sigma_res / sigma_init)`, clamp `[0, 1]`.
//!
//! Implementação fiel ao núcleo Python (passos exatos de `compute_ht`):
//! - `a = clip(assimilation, 0, 1)`
//! - `delta_total = max(1e-9, 1 - chance)`, `delta_assim = max(0, a - chance)`
//! - `absorption_ratio = delta_assim / delta_total`
//! - `retention_ratio = min(1, residual / initial)`, `decay = max(0, 1 - retention)`
//! - `h_t = clip(absorption_ratio * decay, 0, 1)`, campos arredondados a 6 casas
//!
//! Validações de Python: `initial_sigma > 0`, `residual_sigma >= 0` (erro).
//! Guardas Rust adicionadas: qualquer entrada NaN/±∞ é erro (em Python,
//! NaN propagava silenciosamente e `np.clip(inf, 0, 1) == 1`).
//!
//! Fora de escopo (não portado): CSV/parquet, SQLite, multilattice,
//! propriocepção integrada, agent coupling, Phi_H e curva de relaxação.

use std::error::Error;
use std::fmt;

/// `DEFAULT_CHANCE` em Python: 1/8 zonas radiais.
pub const DEFAULT_CHANCE: f64 = 0.125;
/// `REFERENCE_HT` em Python: benchmark empírico celular (UPenn).
pub const REFERENCE_HT: f64 = 0.0634;

/// Estado escalar de uma medição, espelhando `HysteresisState` (sem `provenance`).
#[derive(Debug, Clone, PartialEq)]
pub struct HysteresisState {
    pub h_t: f64,
    pub assimilation_rate: f64,
    pub chance_level: f64,
    pub initial_perturbation_sigma: f64,
    pub residual_perturbation_sigma: f64,
    pub absorption_ratio: f64,
    pub retention_ratio: f64,
    pub decay_fraction: f64,
    pub domain: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HysteresisError {
    NonFiniteInput { field: &'static str, value: f64 },
    /// Python: `initial_sigma deve ser estritamente positivo`.
    InvalidInitialSigma(f64),
    /// Python: `residual_sigma não pode ser negativo`.
    InvalidResidualSigma(f64),
    /// Apenas nas variantes `*_strict`: `assimilation` fora de `[0, 1]`
    /// (o caminho fiel ao Python faz clip em vez de rejeitar).
    AssimilationOutOfRange(f64),
}

impl fmt::Display for HysteresisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HysteresisError::NonFiniteInput { field, value } => {
                write!(f, "{field} deve ser finito, recebido: {value}")
            }
            HysteresisError::InvalidInitialSigma(v) => {
                write!(f, "initial_sigma deve ser estritamente positivo, recebido: {v}")
            }
            HysteresisError::InvalidResidualSigma(v) => {
                write!(f, "residual_sigma não pode ser negativo, recebido: {v}")
            }
            HysteresisError::AssimilationOutOfRange(v) => {
                write!(f, "assimilation deve estar em [0, 1], recebido: {v}")
            }
        }
    }
}

impl Error for HysteresisError {}

fn round6(x: f64) -> f64 {
    // Python: round(x, 6) (half-even). Rust `round` é half-away-from-zero;
    // a diferença só aparece em empates exatos na 7ª casa — documentado.
    (x * 1_000_000.0).round() / 1_000_000.0
}

fn compute_core(
    assimilation: f64,
    initial_sigma: f64,
    residual_sigma: f64,
    chance_level: f64,
    domain: &str,
    strict: bool,
) -> Result<HysteresisState, HysteresisError> {
    for (field, value) in [
        ("assimilation", assimilation),
        ("initial_sigma", initial_sigma),
        ("residual_sigma", residual_sigma),
        ("chance_level", chance_level),
    ] {
        if !value.is_finite() {
            return Err(HysteresisError::NonFiniteInput { field, value });
        }
    }
    if strict && !(0.0..=1.0).contains(&assimilation) {
        return Err(HysteresisError::AssimilationOutOfRange(assimilation));
    }
    if initial_sigma <= 0.0 {
        return Err(HysteresisError::InvalidInitialSigma(initial_sigma));
    }
    if residual_sigma < 0.0 {
        return Err(HysteresisError::InvalidResidualSigma(residual_sigma));
    }

    let c_lvl = chance_level;
    let a_val = assimilation.clamp(0.0, 1.0);

    let delta_total = (1.0 - c_lvl).max(1e-9);
    let delta_assim = (a_val - c_lvl).max(0.0);
    let absorption_ratio = delta_assim / delta_total;

    let retention_ratio = (residual_sigma / initial_sigma).min(1.0);
    let decay_fraction = (1.0 - retention_ratio).max(0.0);

    let h_t = (absorption_ratio * decay_fraction).clamp(0.0, 1.0);

    Ok(HysteresisState {
        h_t: round6(h_t),
        assimilation_rate: round6(a_val),
        chance_level: round6(c_lvl),
        initial_perturbation_sigma: round6(initial_sigma),
        residual_perturbation_sigma: round6(residual_sigma),
        absorption_ratio: round6(absorption_ratio),
        retention_ratio: round6(retention_ratio),
        decay_fraction: round6(decay_fraction),
        domain: domain.to_string(),
    })
}

/// Função livre equivalente a `HysteresisOperator(chance_level).compute_ht(...)`
/// com chance explícita. Fiel a Python: `assimilation` é clipada, não rejeitada.
pub fn compute_ht(
    assimilation: f64,
    initial_sigma: f64,
    residual_sigma: f64,
    chance_level: f64,
) -> Result<HysteresisState, HysteresisError> {
    compute_core(assimilation, initial_sigma, residual_sigma, chance_level, "general", false)
}

/// Como [`compute_ht`], mas rejeita `assimilation` fora de `[0, 1]`
/// (contrato de validação do `PORT_CANDIDATES.md`).
pub fn compute_ht_strict(
    assimilation: f64,
    initial_sigma: f64,
    residual_sigma: f64,
    chance_level: f64,
) -> Result<HysteresisState, HysteresisError> {
    compute_core(assimilation, initial_sigma, residual_sigma, chance_level, "general", true)
}

/// Operador com chance/tau configuráveis, espelhando o `__init__` Python.
/// O construtor não valida (como em Python); `compute_ht*` valida tudo.
#[derive(Debug, Clone, PartialEq)]
pub struct HysteresisOperator {
    chance_level: f64,
    tau_hours: f64,
}

impl Default for HysteresisOperator {
    fn default() -> Self {
        Self::new()
    }
}

impl HysteresisOperator {
    pub const DEFAULT_CHANCE: f64 = DEFAULT_CHANCE;
    pub const REFERENCE_HT: f64 = REFERENCE_HT;

    pub fn new() -> Self {
        HysteresisOperator { chance_level: DEFAULT_CHANCE, tau_hours: 48.0 }
    }

    pub fn with_chance_level(chance_level: f64) -> Self {
        HysteresisOperator { chance_level, tau_hours: 48.0 }
    }

    pub fn with_params(chance_level: f64, tau_relaxation_hours: f64) -> Self {
        HysteresisOperator { chance_level, tau_hours: tau_relaxation_hours }
    }

    pub fn chance_level(&self) -> f64 {
        self.chance_level
    }

    /// `tau_hours` é apenas armazenado, como em Python; a curva de
    /// relaxação que o usa não foi portada nesta rodada.
    pub fn tau_hours(&self) -> f64 {
        self.tau_hours
    }

    /// Porte de `compute_ht` com a chance do operador e domain `"general"`.
    pub fn compute_ht(
        &self,
        assimilation: f64,
        initial_sigma: f64,
        residual_sigma: f64,
    ) -> Result<HysteresisState, HysteresisError> {
        compute_core(assimilation, initial_sigma, residual_sigma, self.chance_level, "general", false)
    }

    /// Como [`Self::compute_ht`], com override opcional de chance e domain
    /// (equivalente a `chance_level=None` / `domain` em Python).
    pub fn compute_ht_with(
        &self,
        assimilation: f64,
        initial_sigma: f64,
        residual_sigma: f64,
        chance_level: Option<f64>,
        domain: &str,
    ) -> Result<HysteresisState, HysteresisError> {
        let c = chance_level.unwrap_or(self.chance_level);
        compute_core(assimilation, initial_sigma, residual_sigma, c, domain, false)
    }

    /// Como [`Self::compute_ht_with`], mas rejeita `assimilation` fora de `[0, 1]`.
    pub fn compute_ht_strict_with(
        &self,
        assimilation: f64,
        initial_sigma: f64,
        residual_sigma: f64,
        chance_level: Option<f64>,
        domain: &str,
    ) -> Result<HysteresisState, HysteresisError> {
        let c = chance_level.unwrap_or(self.chance_level);
        compute_core(assimilation, initial_sigma, residual_sigma, c, domain, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: f64, expected: f64, tol: f64) {
        assert!(
            (actual - expected).abs() < tol,
            "esperado {expected} ± {tol}, obtido {actual}"
        );
    }

    #[test]
    fn benchmark_celular_ht_aproximado_0_0634() {
        let op = HysteresisOperator::new();
        let s = op.compute_ht(0.620, 1.160, 1.030).unwrap();
        assert_close(s.h_t, 0.0634, 1e-4);
        assert_eq!(s.h_t, 0.063399); // round6 fiel: 0.0633990148…
        assert_close(s.absorption_ratio, 0.565714, 1e-6);
        assert_close(s.retention_ratio, 0.887931, 1e-6);
        assert_close(s.decay_fraction, 0.112069, 1e-6);
        assert_eq!(s.assimilation_rate, 0.62);
        assert_eq!(s.chance_level, 0.125);
        assert_eq!(s.initial_perturbation_sigma, 1.16);
        assert_eq!(s.residual_perturbation_sigma, 1.03);
        assert_eq!(s.domain, "general");
    }

    #[test]
    fn constantes_e_defaults() {
        assert_eq!(DEFAULT_CHANCE, 0.125);
        assert_eq!(REFERENCE_HT, 0.0634);
        assert_eq!(HysteresisOperator::DEFAULT_CHANCE, 0.125);
        assert_eq!(HysteresisOperator::REFERENCE_HT, 0.0634);
        let op = HysteresisOperator::new();
        assert_eq!(op.chance_level(), 0.125);
        assert_eq!(op.tau_hours(), 48.0);
    }

    #[test]
    fn invalidos_sigma_retornam_erro() {
        let op = HysteresisOperator::new();
        assert_eq!(
            op.compute_ht(0.62, 0.0, 1.03).unwrap_err(),
            HysteresisError::InvalidInitialSigma(0.0)
        );
        assert_eq!(
            op.compute_ht(0.62, -1.0, 1.03).unwrap_err(),
            HysteresisError::InvalidInitialSigma(-1.0)
        );
        assert_eq!(
            op.compute_ht(0.62, 1.16, -0.01).unwrap_err(),
            HysteresisError::InvalidResidualSigma(-0.01)
        );
    }

    #[test]
    fn assimilation_e_clipada_como_np_clip() {
        // Fiel a Python: np.clip(assimilation, 0, 1), sem rejeitar.
        let op = HysteresisOperator::new();
        let hi = op.compute_ht(1.5, 1.0, 0.0).unwrap();
        assert_eq!(hi.assimilation_rate, 1.0);
        assert_eq!(hi.h_t, 1.0);

        let lo = op.compute_ht(-0.5, 1.0, 0.0).unwrap();
        assert_eq!(lo.assimilation_rate, 0.0);
        assert_eq!(lo.h_t, 0.0);
    }

    #[test]
    fn strict_rejeita_assimilation_fora_do_intervalo() {
        assert_eq!(
            compute_ht_strict(1.5, 1.0, 0.0, 0.125).unwrap_err(),
            HysteresisError::AssimilationOutOfRange(1.5)
        );
        assert_eq!(
            compute_ht_strict(-0.1, 1.0, 0.0, 0.125).unwrap_err(),
            HysteresisError::AssimilationOutOfRange(-0.1)
        );
        // Dentro de [0,1] strict == fiel
        assert_eq!(
            compute_ht_strict(0.62, 1.16, 1.03, 0.125).unwrap(),
            compute_ht(0.62, 1.16, 1.03, 0.125).unwrap()
        );
    }

    #[test]
    fn casos_extremos_da_formula() {
        let op = HysteresisOperator::new();
        // Assimilação abaixo da chance ⇒ absorção 0 ⇒ H_t = 0
        let s = op.compute_ht(0.05, 1.16, 1.03).unwrap();
        assert_eq!(s.absorption_ratio, 0.0);
        assert_eq!(s.h_t, 0.0);

        // Residual == initial ⇒ retenção 1, decay 0 ⇒ H_t = 0
        let s = op.compute_ht(0.62, 1.0, 1.0).unwrap();
        assert_eq!(s.retention_ratio, 1.0);
        assert_eq!(s.decay_fraction, 0.0);
        assert_eq!(s.h_t, 0.0);

        // Residual > initial ⇒ retenção clipada em 1 ⇒ H_t = 0
        let s = op.compute_ht(0.62, 1.0, 2.0).unwrap();
        assert_eq!(s.retention_ratio, 1.0);
        assert_eq!(s.h_t, 0.0);

        // Residual 0 e assimilação 1 ⇒ H_t = 1
        let s = op.compute_ht(1.0, 1.0, 0.0).unwrap();
        assert_eq!(s.h_t, 1.0);
    }

    #[test]
    fn chance_override_e_domain() {
        let op = HysteresisOperator::new();
        let s = op
            .compute_ht_with(0.5, 2.0, 1.0, Some(0.0), "biological_zonation")
            .unwrap();
        // absorção = 0.5/1 = 0.5; retenção = 0.5; decay = 0.5; H_t = 0.25
        assert_eq!(s.absorption_ratio, 0.5);
        assert_eq!(s.retention_ratio, 0.5);
        assert_eq!(s.decay_fraction, 0.5);
        assert_eq!(s.h_t, 0.25);
        assert_eq!(s.chance_level, 0.0);
        assert_eq!(s.domain, "biological_zonation");

        // None mantém a chance do operador
        let s2 = op.compute_ht_with(0.62, 1.16, 1.03, None, "general").unwrap();
        assert_eq!(s2.chance_level, 0.125);
        assert_eq!(s2.h_t, 0.063399);
    }

    #[test]
    fn chance_um_ou_maior_nao_divide_por_zero() {
        // Python: delta_total = max(1e-9, 1-c); delta_assim = max(0, a-c) = 0
        let s = compute_ht(1.0, 1.0, 0.0, 1.0).unwrap();
        assert_eq!(s.h_t, 0.0);
        let s = compute_ht(1.0, 1.0, 0.0, 1.5).unwrap();
        assert_eq!(s.h_t, 0.0);
    }

    #[test]
    fn nan_e_inf_retornam_erro() {
        let op = HysteresisOperator::new();
        for args in [
            (f64::NAN, 1.0, 0.0),
            (f64::INFINITY, 1.0, 0.0),
            (0.5, f64::NAN, 0.0),
            (0.5, f64::INFINITY, 0.0),
            (0.5, 1.0, f64::NAN),
            (0.5, 1.0, f64::INFINITY),
        ] {
            let err = op.compute_ht(args.0, args.1, args.2).unwrap_err();
            assert!(matches!(err, HysteresisError::NonFiniteInput { .. }), "got {err:?}");
        }
        let err = compute_ht(0.5, 1.0, 0.0, f64::NAN).unwrap_err();
        assert!(matches!(err, HysteresisError::NonFiniteInput { field: "chance_level", .. }));
        let err = compute_ht(0.5, 1.0, 0.0, f64::INFINITY).unwrap_err();
        assert!(matches!(err, HysteresisError::NonFiniteInput { field: "chance_level", .. }));
    }

    #[test]
    fn funcao_livre_bate_com_operador() {
        let op = HysteresisOperator::with_chance_level(0.05);
        assert_eq!(
            compute_ht(0.32, 0.85, 0.68, 0.05).unwrap(),
            op.compute_ht(0.32, 0.85, 0.68).unwrap()
        );
    }
}
