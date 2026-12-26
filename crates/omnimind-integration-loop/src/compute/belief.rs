// SPDX-License-Identifier: Apache-2.0
// See LICENSE for additional ethical restrictions (non-military, non-governmental, no derivatives).
//! Belief Functions (Cuzzolin / Denœux–Dempster) & Camada Neutrosófica Passiva (Smarandache).
//!
//! Separação ontológica explícita:
//!   1. `BinaryBpa` (p, q, r) — decomposição de massa de evidência sobre Ω = {0, 1},
//!      com p = Bel({1}), q = Bel({0}), r = m({0,1}) = 1 - p - q.
//!      Suporta combinação de Dempster (⊕), Yager e Dubois–Prade, intervalo credal
//!      de Wilson (com suporte a n_eff para séries autocorrelacionadas), contorno de
//!      verossimilhança Bernoulli (BF consonante, Cuzzolin §4.1) e teste de hipótese
//!      nula intervalar ("dull null", Denœux–Dempster §7.2).
//!   2. `NeutrosophicTripletPassive` (T, I, F) ∈ [0, 1]^3 — tripla neutrosófica pura
//!      de Smarandache com 3 graus de liberdade independentes (0 ≤ T + I + F ≤ 3),
//!      estritamente passiva/ortogonal à dinâmica física (sem acoplamento por φ) e
//!      dotada de operadores explícitos associativos e comutativos ⊙ em [0, 1]^3.
//!
//! Nota: preserva intactas as funções legadas em `compute/neutrosophic.rs` para manter
//! paridade f64 (≤ 1e-15) com `omnimind_transcendent_kernel.py`.

use serde::{Deserialize, Serialize};

#[inline(always)]
fn clip01(x: f64) -> f64 {
    if x.is_nan() {
        0.0
    } else {
        x.clamp(0.0, 1.0)
    }
}

/// Erro retornado quando a massa de conflito atinge K = 1 na regra de Dempster.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TotalConflictError {
    pub conflict_mass: f64,
}

/// Decisão epistêmica ternária para integração com o gate de admissibilidade / Bus HF.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EpistemicVerdict {
    Accept,
    Reject,
    Abstain,
}

/// Basic Probability Assignment (BPA) binária sobre Ω = {0, 1}:
///   - `p` = m({1}) = Bel(A)      ("a favor")
///   - `q` = m({0}) = Bel(A^c)    ("contra")
///   - `r` = m({0,1}) = 1 - p - q ("ignorância / não sei")
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BinaryBpa {
    pub p: f64,
    pub q: f64,
    pub r: f64,
}

impl BinaryBpa {
    /// Constrói uma BPA binária válida, normalizando caso haja desvio numérico mínimo.
    pub fn new(p: f64, q: f64, r: f64) -> Result<Self, &'static str> {
        if p < -1e-12 || q < -1e-12 || r < -1e-12 || p.is_nan() || q.is_nan() || r.is_nan() {
            return Err("BPA masses must be finite and non-negative");
        }
        let p = p.max(0.0);
        let q = q.max(0.0);
        let r = r.max(0.0);
        let sum = p + q + r;
        if sum <= 1e-15 {
            return Err("BPA mass sum must be positive");
        }
        Ok(Self {
            p: p / sum,
            q: q / sum,
            r: r / sum,
        })
    }

    /// BPA vacua (ignorância total): m({0,1}) = 1. Elemento neutro da regra de Dempster.
    pub fn vacuous() -> Self {
        Self { p: 0.0, q: 0.0, r: 1.0 }
    }

    /// Constrói BPA diretamente de um intervalo credal [bel, pl] com 0 ≤ bel ≤ pl ≤ 1.
    pub fn from_credal_interval(bel: f64, pl: f64) -> Self {
        let b = clip01(bel);
        let u = clip01(pl).max(b);
        Self {
            p: b,
            q: clip01(1.0 - u),
            r: clip01(u - b),
        }
    }

    /// Envoltória inferior Bel({1}) = p.
    #[inline]
    pub fn bel(&self) -> f64 {
        self.p
    }

    /// Envoltória superior Pl({1}) = p + r = 1 - q.
    #[inline]
    pub fn pl(&self) -> f64 {
        clip01(1.0 - self.q)
    }

    /// Intervalo credal consistente [Bel({1}), Pl({1})].
    #[inline]
    pub fn credal_interval(&self) -> (f64, f64) {
        (self.bel(), self.pl())
    }

    /// Massa de conflito bruta m_∩(∅) = p1*q2 + q1*p2.
    #[inline]
    pub fn conflict_with(&self, other: &Self) -> f64 {
        self.p * other.q + self.q * other.p
    }

    /// Regra de combinação de Dempster (Cuzzolin §3):
    ///   m⊕(A) = m_∩(A) / (1 - K), onde K = m_∩(∅).
    /// Retorna `(bpa_combinada, K)`. Falha se K ≥ 1 - 1e-12 (conflito total).
    pub fn dempster_combine(&self, other: &Self) -> Result<(Self, f64), TotalConflictError> {
        let k = self.conflict_with(other);
        let norm = 1.0 - k;
        if norm <= 1e-12 {
            return Err(TotalConflictError { conflict_mass: k });
        }
        let m1 = (self.p * other.p + self.p * other.r + self.r * other.p) / norm;
        let m0 = (self.q * other.q + self.q * other.r + self.r * other.q) / norm;
        let m01 = (self.r * other.r) / norm;
        Ok((Self { p: m1, q: m0, r: m01 }, k))
    }

    /// Regra de Yager (robusta ao paradoxo de Zadeh sob alto conflito):
    /// não renormaliza por (1 - K); transfere integralmente o conflito K para a ignorância m({0,1}).
    pub fn yager_combine(&self, other: &Self) -> (Self, f64) {
        let k = self.conflict_with(other);
        let m1 = self.p * other.p + self.p * other.r + self.r * other.p;
        let m0 = self.q * other.q + self.q * other.r + self.r * other.q;
        let m01 = self.r * other.r + k;
        (Self { p: m1, q: m0, r: m01 }, k)
    }

    /// Regra disjuntiva-conjuntiva de Dubois–Prade (no caso binário sobre {0,1},
    /// a união dos focos em conflito {1} ∪ {0} = {0,1}, coincidindo com Yager).
    #[inline]
    pub fn dubois_prade_combine(&self, other: &Self) -> (Self, f64) {
        self.yager_combine(other)
    }

    /// Intervalo credal de Wilson com suporte a tamanho amostral efetivo `n_eff`
    /// (resolve a subcobertura em séries positivamente autocorrelacionadas).
    /// Para 95% nominal, passe `z = 1.959963984540054`.
    pub fn from_wilson_neff(p_hat: f64, n_eff: f64, z: f64) -> Self {
        let ph = clip01(p_hat);
        let n = n_eff.max(1e-9);
        let z2 = z * z;
        let denom = 1.0 + z2 / n;
        let center = (ph + z2 / (2.0 * n)) / denom;
        let half = (z / denom) * ((ph * (1.0 - ph) / n) + (z2 / (4.0 * n * n))).sqrt();
        Self::from_credal_interval(center - half, center + half)
    }

    /// Contorno de verossimilhança Bernoulli (Cuzzolin §4.1):
    ///   pl(θ | x) = L(θ; x) / sup_θ L(θ; x)
    /// Retorna o intervalo credal correspondente ao α-corte (ex.: exp(-1.96^2/2) ≈ 0.1465).
    /// Suporta `n_eff` contínuo (k_eff = p_hat * n_eff).
    pub fn from_bernoulli_likelihood_contour(
        p_hat: f64,
        n_eff: f64,
        alpha_cut: f64,
    ) -> Self {
        let ph = clip01(p_hat);
        let n = n_eff.max(1e-9);
        let k = ph * n;
        let log_cut = alpha_cut.clamp(1e-12, 1.0 - 1e-12).ln();

        let log_lr = |theta: f64| -> f64 {
            let t = theta.clamp(1e-15, 1.0 - 1e-15);
            let mut ll = 0.0;
            if k > 0.0 {
                ll += k * (t / ph.max(1e-15)).ln();
            }
            if n - k > 0.0 {
                ll += (n - k) * ((1.0 - t) / (1.0 - ph).max(1e-15)).ln();
            }
            ll
        };

        // Bisseção à esquerda de p_hat
        let lower = if ph <= 1e-12 {
            0.0
        } else {
            let mut lo = 0.0;
            let mut hi = ph;
            for _ in 0..64 {
                let mid = 0.5 * (lo + hi);
                if log_lr(mid) >= log_cut {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            hi
        };

        // Bisseção à direita de p_hat
        let upper = if ph >= 1.0 - 1e-12 {
            1.0
        } else {
            let mut lo = ph;
            let mut hi = 1.0;
            for _ in 0..64 {
                let mid = 0.5 * (lo + hi);
                if log_lr(mid) >= log_cut {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            lo
        };

        Self::from_credal_interval(lower, upper)
    }

    /// Teste de hipótese nula intervalar ("dull null", Denœux–Dempster §7.2):
    /// verifica se o intervalo credal [Bel, Pl] da evidência está contido na faixa nula
    /// `[null_lo, null_hi]` (Accept), disjunto dela (Reject), ou parcialmente sobreposto (Abstain).
    pub fn dull_null_verdict(&self, null_lo: f64, null_hi: f64) -> EpistemicVerdict {
        let (bel, pl) = self.credal_interval();
        if pl < null_lo || bel > null_hi {
            EpistemicVerdict::Reject
        } else if bel >= null_lo && pl <= null_hi {
            EpistemicVerdict::Accept
        } else {
            EpistemicVerdict::Abstain
        }
    }
}

/// Estima `n_eff` via variância de longo prazo de Newey–West / kernel de Bartlett
/// para uma série binária (0/1) ou real de comprimento N.
pub fn effective_sample_size_bartlett(series: &[f64], max_lag: Option<usize>) -> (f64, f64) {
    let n = series.len();
    if n < 3 {
        return (n as f64, 1.0);
    }
    let nf = n as f64;
    let mean = series.iter().sum::<f64>() / nf;
    let gamma0 = series.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / nf;
    if gamma0 <= 1e-15 {
        return (nf, 1.0);
    }
    let l = max_lag
        .unwrap_or_else(|| (nf.cbrt().floor() as usize).max(1))
        .min(n - 1);
    let mut deff = 1.0;
    for lag in 1..=l {
        let weight = 1.0 - (lag as f64) / ((l + 1) as f64);
        let mut cov = 0.0;
        for i in lag..n {
            cov += (series[i] - mean) * (series[i - lag] - mean);
        }
        let rho_k = (cov / nf) / gamma0;
        deff += 2.0 * weight * rho_k;
    }
    let deff_clamped = deff.max(1.0);
    let n_eff = (nf / deff_clamped).max(1.0);
    (n_eff, deff_clamped)
}

/// Tripla Neutrosófica Pura de Smarandache — estritamente PASSIVA e ORTOGONAL à dinâmica física.
///
/// Diferenças explícitas em relação ao legado (`compute/neutrosophic.rs`):
///   - `t`, `i`, `f` ∈ [0, 1] são independentes (0 ≤ T + I + F ≤ 3; nunca força F = 1 - T).
///   - Nenhum operador recebe `mediator_phi` ou `epsilon_real` (passividade epistêmica).
///   - Composição entre triplas usa operadores explícitos associativos e comutativos ⊙.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NeutrosophicTripletPassive {
    pub t: f64,
    pub i: f64,
    pub f: f64,
}

impl NeutrosophicTripletPassive {
    /// Constrói a tripla a partir de 3 canais independentes (ex.: suporte, indeterminação, falsificação).
    pub fn from_independent_channels(t: f64, i: f64, f: f64) -> Self {
        Self {
            t: clip01(t),
            i: clip01(i),
            f: clip01(f),
        }
    }

    /// Elemento neutro do operador produto de Smarandache: (1, 0, 0).
    pub fn identity_product() -> Self {
        Self { t: 1.0, i: 0.0, f: 0.0 }
    }

    /// Soma livre S = T + I + F ∈ [0, 3].
    #[inline]
    pub fn free_sum(&self) -> f64 {
        self.t + self.i + self.f
    }

    /// Operador produto algébrico de Smarandache ⊙_prod em [0, 1]^3:
    ///   T = T1 * T2
    ///   I = I1 + I2 - I1 * I2
    ///   F = F1 + F2 - F1 * F2
    /// Propriedades: associativo, comutativo, monotônico, elemento neutro (1, 0, 0).
    pub fn compose_product(&self, other: &Self) -> Self {
        Self {
            t: clip01(self.t * other.t),
            i: clip01(self.i + other.i - self.i * other.i),
            f: clip01(self.f + other.f - self.f * other.f),
        }
    }

    /// Operador conjuntivo de Zadeh/Smarandache (min/max) ⊙_minmax em [0, 1]^3:
    ///   T = min(T1, T2), I = max(I1, I2), F = max(F1, F2).
    /// Propriedades: associativo, comutativo, idempotente, elemento neutro (1, 0, 0).
    pub fn compose_minmax(&self, other: &Self) -> Self {
        Self {
            t: self.t.min(other.t),
            i: self.i.max(other.i),
            f: self.f.max(other.f),
        }
    }

    /// Projeção explícita para o simplex normalizado N3 (t + i + f = 1).
    /// Documenta explicitamente a perda de 1 grau de liberdade — NÃO é equivalente a `BinaryBpa`.
    pub fn project_to_n3(&self) -> (f64, f64, f64) {
        let s = self.free_sum();
        if s <= 1e-15 {
            (0.0, 1.0, 0.0)
        } else {
            (self.t / s, self.i / s, self.f / s)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dempster_audit_cases_exact() {
        // Caso 1: agree_integrated — m1=(0.80, 0.05, 0.15), m2=(0.75, 0.05, 0.20)
        let m1 = BinaryBpa::new(0.80, 0.05, 0.15).unwrap();
        let m2 = BinaryBpa::new(0.75, 0.05, 0.20).unwrap();
        let (comb, k) = m1.dempster_combine(&m2).unwrap();
        assert!((k - 0.0775).abs() < 1e-12);
        assert!((comb.p - (0.8725 / 0.9225)).abs() < 1e-12);
        assert!((comb.q - (0.0200 / 0.9225)).abs() < 1e-12);
        assert!((comb.r - (0.0300 / 0.9225)).abs() < 1e-12);

        // Caso 2: missing_io_sensor_vacuous — m1 ⊕ vacuous == m1, K = 0
        let (vac_comb, k_vac) = m1.dempster_combine(&BinaryBpa::vacuous()).unwrap();
        assert!(k_vac.abs() < 1e-15);
        assert!((vac_comb.p - 0.80).abs() < 1e-12);
        assert!((vac_comb.q - 0.05).abs() < 1e-12);
        assert!((vac_comb.r - 0.15).abs() < 1e-12);

        // Caso 3: conflict_kernel_vs_io — m_k=(0.85, 0.05, 0.10), m_io=(0.05, 0.80, 0.15)
        let mk = BinaryBpa::new(0.85, 0.05, 0.10).unwrap();
        let mio = BinaryBpa::new(0.05, 0.80, 0.15).unwrap();
        let (c_demp, k_conf) = mk.dempster_combine(&mio).unwrap();
        assert!((k_conf - 0.6825).abs() < 1e-12);
        assert!((c_demp.p - (0.175 / 0.3175)).abs() < 1e-12);
        assert!((c_demp.q - (0.1275 / 0.3175)).abs() < 1e-12);
        assert!((c_demp.r - (0.015 / 0.3175)).abs() < 1e-12);

        // Yager sob alto conflito redireciona K para ignorância r (evita sobreconfiança)
        let (c_yag, k_yag) = mk.yager_combine(&mio);
        assert!((k_yag - 0.6825).abs() < 1e-12);
        assert!(c_yag.r > 0.69);
        assert!((c_yag.p + c_yag.q + c_yag.r - 1.0).abs() < 1e-12);
    }

    #[test]
    fn test_wilson_neff_widens_interval_under_autocorrelation() {
        let z = 1.959963984540054;
        let bpa_iid = BinaryBpa::from_wilson_neff(0.35, 100.0, z);
        let bpa_neff = BinaryBpa::from_wilson_neff(0.35, 5.5, z);
        assert!(bpa_neff.r > bpa_iid.r * 3.0);
    }

    #[test]
    fn test_smarandache_passive_algebraic_properties() {
        let a = NeutrosophicTripletPassive::from_independent_channels(0.8, 0.4, 0.7);
        let b = NeutrosophicTripletPassive::from_independent_channels(0.6, 0.2, 0.3);
        let c = NeutrosophicTripletPassive::from_independent_channels(0.9, 0.5, 0.1);
        let id = NeutrosophicTripletPassive::identity_product();

        // Independência: T + F = 1.5 != 1.0
        assert!((a.t + a.f - 1.5).abs() < 1e-12);
        // Comutatividade
        let ab = a.compose_product(&b);
        let ba = b.compose_product(&a);
        assert!((ab.t - ba.t).abs() < 1e-15 && (ab.i - ba.i).abs() < 1e-15 && (ab.f - ba.f).abs() < 1e-15);
        // Associatividade
        let ab_c = ab.compose_product(&c);
        let a_bc = a.compose_product(&b.compose_product(&c));
        assert!((ab_c.t - a_bc.t).abs() < 1e-15 && (ab_c.i - a_bc.i).abs() < 1e-15 && (ab_c.f - a_bc.f).abs() < 1e-15);
        // Elemento neutro
        assert_eq!(a.compose_product(&id), a);
    }
}