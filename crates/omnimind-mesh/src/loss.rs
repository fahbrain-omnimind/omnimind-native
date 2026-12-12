// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Contrato de **loss** e **falso self** da malha 464D.
//!
//! Porte do contrato do kilombo
//! (`src/cognitive/psychoanalytic_mesh.py`: `create_module_contract` e
//! `WinnicottHoldingNet.forward`) com as três correções que o mapa do sistema
//! marca como P0 (`docs/PSYCHOANALYTIC_SYSTEM_MAP.md` §7, item 4):
//!
//! 1. **`loss_normalized ∈ [0,1]` sempre** — a normalização é
//!    `min(1, max(0, loss_local / (loss_max + 1e-12)))`, exatamente como no
//!    kilombo, e `loss_local` é construído com pesos que somam `loss_max`;
//!    nunca aparece `loss_val = 99.999,8` por `dominance = 1.000.000`.
//! 2. **`false_self_dominance` limitado** — a razão continua sendo
//!    `beta / (alpha + 1e-6)` (kilombo), mas com **teto explícito**
//!    `DOMINANCE_CAP = 25.0` e piso equivalente `alpha = 1/25 = 0.04`.
//!    `alpha = 0` deixa de produzir `1e6`: produz `25.0` com
//!    `saturated = true` e warning. O limiar de colapso do kilombo
//!    (`> 4.0`) e o de falso self severo (`> 5.0`) são preservados.
//! 3. **Regime inclui o loss** — além de clivagem Ferenczi, tensão somática
//!    e dominância do falso self, `loss_normalized ≥ 0.75` também leva a
//!    `colapso`. O regime é sempre `estavel` ou `colapso` (sem “estável” com
//!    loss no teto).
//!
//! O relatório por ciclo carrega `loss_local`, `loss_max`, `loss_normalized`,
//! `loss_total`, as parcelas (`loss_val`, `loss_inv`), componentes e pesos,
//! `false_self` (alpha/beta/razão bruta/razão clampada), `regime`,
//! `operational_confidence` e `warnings`. Ele é persistido em
//! `mesh_cycles`, na partição Parquet, em `metrics.json → domain.loss` e no
//! metadado do artefato `z_464` (`mesh_z_464.json → loss`).
//!
//! Nada aqui lê baseline, banco ou dado do i5: os componentes vêm do
//! [`StructuredState`] que o ciclo realmente evoluiu a partir da telemetria
//! da máquina.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::structure::{BlockContracts, StructuredState};

/// Epsilon do denominador da dominância do falso self (idêntico ao kilombo).
pub const EPS_ALPHA: f64 = 1e-6;
/// Teto explícito da razão `beta/(alpha+1e-6)` (substitui o `1e6` do `alpha=0`).
pub const DOMINANCE_CAP: f64 = 25.0;
/// Piso de `alpha` equivalente ao teto (`alpha <= 0.04` satura a razão).
pub const DOMINANCE_ALPHA_FLOOR: f64 = 1.0 / DOMINANCE_CAP;
/// Limiar de falso self severo do kilombo (`> 5.0` ⇒ warning).
pub const DOMINANCE_SEVERE: f64 = 5.0;
/// Limiar de colapso do falso self do kilombo (`> 4.0` ⇒ regime colapso).
pub const DOMINANCE_COLLAPSE: f64 = 4.0;
/// Epsilon da normalização do loss (idêntico ao kilombo).
pub const LOSS_EPS: f64 = 1e-12;
/// Teto da perda de validação clínica: `0.5 + (DOMINANCE_CAP − 2)·0.1`.
pub const LOSS_VAL_MAX: f64 = 0.5 + (DOMINANCE_CAP - 2.0) * 0.1;
/// Teto da perda de invariância (desvio de contrato adimensional).
pub const LOSS_INV_MAX: f64 = 1.0;
/// `loss_normalized` a partir do qual o regime vira `colapso`.
pub const LOSS_COLLAPSE_THRESHOLD: f64 = 0.75;
/// Regime estável.
pub const REGIME_STABLE: &str = "estavel";
/// Regime de colapso.
pub const REGIME_COLLAPSE: &str = "colapso";

/// Pesos clínicos do kilombo (`create_module_contract` de cada sub-rede).
///
/// F 0.15, Fe 0.10, K 0.15, W 0.15, D 0.10, L 0.10, G 0.10, N 0.10,
/// R 0.05 e os seis blocos regulatórios 0.05 cada (agregados em 0.30).
/// A soma é [`LOSS_MAX`]: o maior loss local possível com componentes em
/// `[0,1]`.
pub const WEIGHTS: [(&str, f64); 10] = [
    ("freud", 0.15),
    ("ferenczi", 0.10),
    ("klein", 0.15),
    ("winnicott", 0.15),
    ("dolto", 0.10),
    ("lacan", 0.10),
    ("groddeck", 0.10),
    ("nasio_pain", 0.10),
    ("nasio_rev", 0.05),
    ("regulatory", 0.30),
];

/// `loss_max` canônico = soma dos pesos (1.30).
pub const LOSS_MAX: f64 = 1.30;

/// Normaliza um loss local em `[0,1]` com a fórmula do kilombo.
///
/// `min(1, max(0, loss_local / (loss_max + 1e-12)))`. Entradas não finitas
/// ou orçamento inválido (`loss_max <= 0`) retornam `1.0` — *fail-closed*:
/// um loss que não pode ser medido nunca vira “estável”.
pub fn normalize_loss(loss_local: f64, loss_max: f64) -> f64 {
    if !loss_local.is_finite() || !loss_max.is_finite() || loss_max <= 0.0 {
        return 1.0;
    }
    (loss_local / (loss_max + LOSS_EPS)).clamp(0.0, 1.0)
}

/// Métricas do falso self de Winnicott num ciclo.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FalseSelf {
    /// `alpha` efetivo (holding do ciclo, em `[0,1]`).
    pub alpha: f64,
    /// `beta = 1 − alpha` (invariante `alpha + beta = 1` do kilombo).
    pub beta: f64,
    /// Razão bruta `beta/(alpha+1e-6)` antes do clamp (pode chegar a `1e6`).
    pub raw_dominance: f64,
    /// Razão publicada: `min(raw_dominance, DOMINANCE_CAP)`.
    pub dominance: f64,
    /// `true` quando o clamp atuou (`raw_dominance > DOMINANCE_CAP`).
    pub saturated: bool,
}

/// Calcula a dominância do falso self com clamp explícito.
///
/// `alpha` fora de `[0,1]`/não finito é saturado no extremo correspondente
/// (holding é uma fração; não existe “holding 55”).
pub fn false_self_dominance(holding_alpha: f64) -> FalseSelf {
    let alpha = if holding_alpha.is_finite() {
        holding_alpha.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let beta = 1.0 - alpha;
    let raw_dominance = beta / (alpha + EPS_ALPHA);
    let saturated = !raw_dominance.is_finite() || raw_dominance > DOMINANCE_CAP;
    let dominance = if saturated {
        DOMINANCE_CAP
    } else {
        raw_dominance
    };
    FalseSelf {
        alpha,
        beta,
        raw_dominance,
        dominance,
        saturated,
    }
}

/// Relatório de loss/falso self de um ciclo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LossReport {
    /// Loss local ponderado do ciclo (`Σ wᵢ·cᵢ`), em `[0, loss_max]`.
    pub loss_local: f64,
    /// Orçamento do loss local (soma dos pesos, 1.30).
    pub loss_max: f64,
    /// `loss_local / loss_max` em `[0,1]`.
    pub loss_normalized: f64,
    /// Loss consolidado do ciclo em `[0,1]`.
    pub loss_total: f64,
    /// Parcela de validação clínica (clivagem + falso self).
    pub loss_val: f64,
    /// Parcela de invariância (desvio máximo dos contratos de bloco).
    pub loss_inv: f64,
    /// Componentes clínicos crus em `[0,1]`, por bloco.
    pub components: BTreeMap<String, f64>,
    /// Pesos aplicados aos componentes.
    pub weights: BTreeMap<String, f64>,
    /// Métricas do falso self (Winnicott).
    pub false_self: FalseSelf,
    /// `estavel` | `colapso`.
    pub regime: String,
    /// Confiança operacional em `[0,1]`.
    pub operational_confidence: f64,
    /// Warnings do ciclo (dominância, saturação, regime).
    pub warnings: Vec<String>,
}

fn finite_or(v: f64, fallback: f64) -> f64 {
    if v.is_finite() {
        v
    } else {
        fallback
    }
}

fn mean_abs(v: &[f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.iter().map(|x| x.abs()).sum::<f64>() / v.len() as f64
}

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.iter().sum::<f64>() / v.len() as f64
}

/// Relatório neutro (sem ciclo): usado no `metrics.json` inicial e em
/// payloads de teste. Nenhum valor é “inventado” como medição — é o zero
/// documentado do contrato.
pub fn neutral() -> LossReport {
    neutral_with_alpha(0.8)
}

/// Relatório neutro com um `alpha` explícito.
pub fn neutral_with_alpha(alpha: f64) -> LossReport {
    let false_self = false_self_dominance(alpha);
    let mut components = BTreeMap::new();
    let mut weights = BTreeMap::new();
    for (name, w) in WEIGHTS {
        components.insert(name.to_string(), 0.0);
        weights.insert(name.to_string(), w);
    }
    LossReport {
        loss_local: 0.0,
        loss_max: LOSS_MAX,
        loss_normalized: 0.0,
        loss_total: 0.0,
        loss_val: 0.0,
        loss_inv: 0.0,
        components,
        weights,
        false_self,
        regime: REGIME_STABLE.to_string(),
        operational_confidence: 1.0 / (1.0 + (-1.5f64).exp()),
        warnings: Vec::new(),
    }
}

/// Calcula o contrato de loss/falso self de um ciclo.
///
/// - `state`: estado estruturado já evoluído pelo operador INRC.
/// - `holding_alpha`: `alpha` do ciclo (holding, `[0,1]`).
/// - `blocks`: contratos de bloco medidos no estado evoluído.
/// - `cycle`: índice do ciclo, só para diagnóstico dos warnings.
pub fn compute(
    state: &StructuredState,
    holding_alpha: f64,
    blocks: &BlockContracts,
    cycle: u32,
) -> LossReport {
    let mut warnings: Vec<String> = Vec::new();

    // Componentes clínicos em [0,1] (o estado já é limitado por tanh/clamp).
    let freud = finite_or(mean_abs(state.segment(0)), 1.0).clamp(0.0, 1.0);
    let ferenczi_connectivity = finite_or(mean(state.segment(1)), 0.0).clamp(0.0, 1.0);
    let ferenczi_cleavage = (1.0 - ferenczi_connectivity).clamp(0.0, 1.0);
    let klein = finite_or(state.klein_anxiety, 1.0).clamp(0.0, 1.0);
    let winnicott = finite_or(mean_abs(&state.winnicott_false), 1.0).clamp(0.0, 1.0);
    let dolto = finite_or(mean_abs(state.segment(4)), 1.0).clamp(0.0, 1.0);
    let lacan_max = state
        .segment(5)
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
    let lacan = (1.0 - finite_or(lacan_max, 0.0)).clamp(0.0, 1.0);
    let groddeck_tension = finite_or(state.groddeck_tension, 1.5);
    let groddeck = (groddeck_tension / 1.5).clamp(0.0, 1.0);
    let nasio_pain = finite_or(mean_abs(state.segment(7)), 1.0).clamp(0.0, 1.0);
    let nasio_rev = finite_or(mean_abs(state.segment(8)), 1.0).clamp(0.0, 1.0);
    let regulatory = ((9..15)
        .map(|idx| finite_or(mean_abs(state.segment(idx)), 1.0).clamp(0.0, 1.0))
        .sum::<f64>()
        / 6.0)
        .clamp(0.0, 1.0);

    let mut components = BTreeMap::new();
    components.insert("freud".to_string(), freud);
    components.insert("ferenczi".to_string(), ferenczi_cleavage);
    components.insert("klein".to_string(), klein);
    components.insert("winnicott".to_string(), winnicott);
    components.insert("dolto".to_string(), dolto);
    components.insert("lacan".to_string(), lacan);
    components.insert("groddeck".to_string(), groddeck);
    components.insert("nasio_pain".to_string(), nasio_pain);
    components.insert("nasio_rev".to_string(), nasio_rev);
    components.insert("regulatory".to_string(), regulatory);

    let mut weights = BTreeMap::new();
    let mut loss_local = 0.0;
    for (name, w) in WEIGHTS {
        weights.insert(name.to_string(), w);
        loss_local += w * components.get(name).copied().unwrap_or(0.0);
    }
    let loss_max = LOSS_MAX;
    let loss_local = finite_or(loss_local, loss_max).clamp(0.0, loss_max);
    let loss_normalized = normalize_loss(loss_local, loss_max);
    if loss_normalized >= 1.0 {
        warnings.push(format!(
            "loss_normalized no teto 1.0 (loss_local={loss_local:.6}, loss_max={loss_max:.2})"
        ));
    }

    // Falso self: alpha = holding do ciclo; beta = 1 - alpha.
    let false_self = false_self_dominance(holding_alpha);
    if false_self.saturated {
        warnings.push(format!(
            "false_self_dominance saturado: alpha={:.4} <= piso {:.4}; razão bruta={:.3e} limitada a {:.1}",
            false_self.alpha, DOMINANCE_ALPHA_FLOOR, false_self.raw_dominance, DOMINANCE_CAP
        ));
    }
    if false_self.dominance > DOMINANCE_SEVERE {
        // Frase canônica do kilombo (WinnicottHoldingNet.forward).
        warnings.push(format!(
            "Severe False Self dominance - True Self encapsulated! (dominance={:.3})",
            false_self.dominance
        ));
    }

    // Parcela de validação clínica, com a dominância já clampada: no kilombo
    // este termo produzia 99.999,8 quando dominance=1e6.
    let cleaved = ferenczi_cleavage >= 1.0 - 1e-5;
    let loss_val = (if cleaved { 0.5 } else { 0.0 })
        + (false_self.dominance - 2.0).max(0.0) * 0.1;
    let loss_val = finite_or(loss_val, LOSS_VAL_MAX).clamp(0.0, LOSS_VAL_MAX);

    // Parcela de invariância: desvio máximo dos contratos de bloco.
    let loss_inv = [
        blocks.max_n2,
        blocks.max_r2,
        blocks.max_c_fixed_point,
    ]
    .into_iter()
    .map(|v| finite_or(v.abs(), LOSS_INV_MAX))
    .fold(0.0f64, f64::max)
    .clamp(0.0, LOSS_INV_MAX);

    let loss_total = (0.7 * loss_normalized
        + 0.15 * normalize_loss(loss_inv, LOSS_INV_MAX)
        + 0.15 * normalize_loss(loss_val, LOSS_VAL_MAX))
    .clamp(0.0, 1.0);

    // Regime: colapso por clivagem, tensão somática, falso self OU loss.
    let mut reasons: Vec<String> = Vec::new();
    if cleaved {
        reasons.push(format!(
            "clivagem Ferenczi (conectividade média={ferenczi_connectivity:.3e})"
        ));
    }
    if groddeck_tension > 0.8 {
        reasons.push(format!("tensão somática Groddeck={groddeck_tension:.3}"));
    }
    if false_self.dominance > DOMINANCE_COLLAPSE {
        reasons.push(format!(
            "falso self dominante (dominance={:.3} > {:.1})",
            false_self.dominance, DOMINANCE_COLLAPSE
        ));
    }
    if loss_normalized >= LOSS_COLLAPSE_THRESHOLD {
        reasons.push(format!(
            "loss_normalized={loss_normalized:.3} >= {LOSS_COLLAPSE_THRESHOLD:.2}"
        ));
    }
    let regime = if reasons.is_empty() {
        REGIME_STABLE.to_string()
    } else {
        REGIME_COLLAPSE.to_string()
    };
    for reason in &reasons {
        warnings.push(format!("regime colapso (ciclo {cycle}): {reason}"));
    }

    let mut operational_confidence = 1.0 / (1.0 + (-(1.5 - loss_total)).exp());
    if false_self.saturated {
        operational_confidence *= 0.5;
    }
    if regime == REGIME_COLLAPSE {
        operational_confidence *= 0.5;
    }
    if !loss_total.is_finite() {
        operational_confidence = 0.0;
    }
    let operational_confidence = operational_confidence.clamp(0.0, 1.0);

    LossReport {
        loss_local,
        loss_max,
        loss_normalized,
        loss_total,
        loss_val,
        loss_inv,
        components,
        weights,
        false_self,
        regime,
        operational_confidence,
        warnings,
    }
}

impl LossReport {
    /// `true` quando o regime é colapso.
    pub fn collapsed(&self) -> bool {
        self.regime == REGIME_COLLAPSE
    }

    /// JSON publicado em `metrics.json → domain.loss` e no artefato `z_464`.
    pub fn to_json(&self) -> serde_json::Value {
        let mut constants = serde_json::Map::new();
        constants.insert("alpha_epsilon".into(), serde_json::json!(EPS_ALPHA));
        constants.insert("dominance_cap".into(), serde_json::json!(DOMINANCE_CAP));
        constants.insert(
            "dominance_alpha_floor".into(),
            serde_json::json!(DOMINANCE_ALPHA_FLOOR),
        );
        constants.insert(
            "dominance_severe".into(),
            serde_json::json!(DOMINANCE_SEVERE),
        );
        constants.insert(
            "dominance_collapse".into(),
            serde_json::json!(DOMINANCE_COLLAPSE),
        );
        constants.insert("loss_epsilon".into(), serde_json::json!(LOSS_EPS));
        constants.insert("loss_val_max".into(), serde_json::json!(LOSS_VAL_MAX));
        constants.insert("loss_inv_max".into(), serde_json::json!(LOSS_INV_MAX));
        constants.insert(
            "loss_collapse_threshold".into(),
            serde_json::json!(LOSS_COLLAPSE_THRESHOLD),
        );
        serde_json::json!({
            "loss_local": {
                "value": self.loss_local,
                "unit": "weighted_loss",
                "max": self.loss_max,
                "source": "loss::compute (Σ pesos·componentes)",
            },
            "loss_max": {
                "value": self.loss_max,
                "unit": "weighted_loss",
                "source": "soma de loss::WEIGHTS",
            },
            "loss_normalized": {
                "value": self.loss_normalized,
                "unit": "fraction_0_1",
                "source": "min(1, max(0, loss_local/(loss_max+1e-12)))",
            },
            "loss_total": {
                "value": self.loss_total,
                "unit": "fraction_0_1",
                "source": "0.7·loss_normalized + 0.15·loss_inv_norm + 0.15·loss_val_norm",
            },
            "loss_val": {
                "value": self.loss_val,
                "unit": "weighted_loss",
                "max": LOSS_VAL_MAX,
                "source": "0.5·clivagem + 0.1·max(0, dominance−2)",
            },
            "loss_inv": {
                "value": self.loss_inv,
                "unit": "max_abs",
                "max": LOSS_INV_MAX,
                "source": "max(N², R², C_basal) de StructuredMesh::contracts",
            },
            "false_self_dominance": {
                "value": self.false_self.dominance,
                "unit": "ratio",
                "max": DOMINANCE_CAP,
                "raw": self.false_self.raw_dominance,
                "saturated": self.false_self.saturated,
                "source": "beta/(alpha+1e-6) com clamp explícito",
            },
            "false_self": {
                "alpha": self.false_self.alpha,
                "beta": self.false_self.beta,
                "raw_dominance": self.false_self.raw_dominance,
                "dominance": self.false_self.dominance,
                "saturated": self.false_self.saturated,
            },
            "regime": {
                "value": self.regime,
                "values": [REGIME_STABLE, REGIME_COLLAPSE],
                "source": "loss::compute (clivagem, tensão, dominância, loss)",
            },
            "operational_confidence": {
                "value": self.operational_confidence,
                "unit": "fraction_0_1",
                "source": "sigmoid(1.5 − loss_total), ½ se saturado, ½ se colapso",
            },
            "components": self.components,
            "weights": self.weights,
            "warnings": self.warnings,
            "constants": constants,
            "source": "kilombo create_module_contract + WinnicottHoldingNet.forward (porte Rust)",
        })
    }

    /// `loss_warnings_json` (array JSON de strings).
    pub fn warnings_json(&self) -> String {
        serde_json::to_string(&self.warnings).unwrap_or_else(|_| "[]".to_string())
    }

    /// `loss_components_json` (objeto JSON `{bloco: componente}`).
    pub fn components_json(&self) -> String {
        serde_json::to_string(&self.components).unwrap_or_else(|_| "{}".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::structure::StructuredMesh;

    fn healthy_state() -> StructuredState {
        let mut s = StructuredState::basal();
        // Ferenczi conectado (0.8), Winnicott true alto e false baixo.
        s.set_segment(1, vec![0.8; 64]);
        s.winnicott_true = vec![0.9; 32];
        s.winnicott_false = vec![0.05; 32];
        s.klein_anxiety = 0.1;
        s.groddeck_tension = 0.1;
        s
    }

    #[test]
    fn normalization_is_bounded_and_scale_free() {
        // Nunca 99.999,8: mesmo com loss_local gigante, normalizado ∈ [0,1].
        for (local, max) in [
            (0.0, 1.3),
            (1e-9, 1.3),
            (0.65, 1.3),
            (1.3, 1.3),
            (99.9998, 1.3),
            (1e9, 1.3),
            (-5.0, 1.3),
            (f64::INFINITY, 1.3),
            (f64::NAN, 1.3),
            (0.5, 0.0),
            (0.5, f64::NAN),
        ] {
            let v = normalize_loss(local, max);
            assert!(v.is_finite(), "normalize({local}, {max}) não finito");
            assert!((0.0..=1.0).contains(&v), "normalize({local}, {max})={v}");
        }
        assert_eq!(normalize_loss(0.0, 1.3), 0.0);
        assert_eq!(normalize_loss(99.9998, 1.3), 1.0);
        // Independência de escala: só a razão importa.
        let a = normalize_loss(0.4, 2.0);
        let b = normalize_loss(40.0, 200.0);
        let c = normalize_loss(0.004, 0.02);
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
        assert!((a - c).abs() < 1e-9, "{a} != {c}");
        assert!((a - 0.2).abs() < 1e-9);
    }

    #[test]
    fn false_self_dominance_is_clamped_not_a_million() {
        let zero = false_self_dominance(0.0);
        assert_eq!(zero.dominance, DOMINANCE_CAP, "alpha=0 deve saturar no teto");
        assert!(zero.saturated);
        assert_eq!(zero.raw_dominance, 1.0 / EPS_ALPHA);
        assert!(
            (zero.raw_dominance - 1_000_000.0).abs() < 1.0,
            "razão bruta do kilombo preservada: {}",
            zero.raw_dominance
        );
        assert!(zero.dominance < 1_000.0);

        let full = false_self_dominance(1.0);
        assert_eq!(full.dominance, 0.0);
        assert!(!full.saturated);
        assert_eq!(full.beta, 0.0);

        // Monotônica decrescente e sempre no teto.
        let mut prev = f64::INFINITY;
        for i in 0..=1000 {
            let alpha = i as f64 / 1000.0;
            let d = false_self_dominance(alpha);
            assert!(d.dominance.is_finite());
            assert!((0.0..=DOMINANCE_CAP).contains(&d.dominance));
            assert!(d.dominance <= prev + 1e-12, "não monotônica em alpha={alpha}");
            prev = d.dominance;
            assert!((d.alpha + d.beta - 1.0).abs() < 1e-12);
        }
        // alpha fora de [0,1] é clampado, não explode.
        assert_eq!(false_self_dominance(-3.0).alpha, 0.0);
        assert_eq!(false_self_dominance(55.0).dominance, 0.0);
        assert_eq!(false_self_dominance(f64::NAN).dominance, DOMINANCE_CAP);
    }

    #[test]
    fn dominance_is_scale_invariant_in_the_ratio() {
        // Escalar (alpha, beta) pelo mesmo fator preserva a razão.
        let base = false_self_dominance(0.4);
        for k in [0.5, 2.0, 10.0, 1000.0] {
            let scaled = (k * base.alpha) / (k * base.alpha + k * base.beta);
            let ratio = (1.0 - scaled) / (scaled + EPS_ALPHA);
            assert!(
                (ratio - base.dominance).abs() < 1e-3,
                "k={k}: {ratio} != {}",
                base.dominance
            );
        }
    }

    #[test]
    fn loss_report_is_bounded_in_range_and_never_explodes() {
        let mesh = StructuredMesh::new();
        let state = healthy_state();
        let blocks = mesh.contracts(&state);
        let report = compute(&state, 0.9, &blocks, 1);
        assert!((0.0..=report.loss_max).contains(&report.loss_local));
        assert!((0.0..=1.0).contains(&report.loss_normalized));
        assert!((0.0..=1.0).contains(&report.loss_total));
        assert!((0.0..=1.0).contains(&report.operational_confidence));
        assert!(report.loss_val <= LOSS_VAL_MAX);
        assert!(report.loss_val.is_finite());
        assert_eq!(report.regime, REGIME_STABLE);
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);

        // Estados extremos não produzem loss fora de [0,1].
        let mut extreme = StructuredState::zeros();
        extreme.winnicott_false = vec![-1.0; 32];
        extreme.klein_anxiety = 1e9;
        extreme.groddeck_tension = 1e9;
        let report = compute(&extreme, 0.0, &mesh.contracts(&extreme), 2);
        assert!((0.0..=1.0).contains(&report.loss_normalized));
        assert!((0.0..=1.0).contains(&report.loss_total));
        assert_eq!(report.false_self.dominance, DOMINANCE_CAP);
        assert_eq!(report.regime, REGIME_COLLAPSE);
        assert!(report.operational_confidence <= 0.5);
    }

    #[test]
    fn regime_is_coherent_with_its_causes() {
        let mesh = StructuredMesh::new();

        // Saudável ⇒ estável.
        let healthy = healthy_state();
        assert_eq!(
            compute(&healthy, 0.9, &mesh.contracts(&healthy), 1).regime,
            REGIME_STABLE
        );

        // Clivagem Ferenczi ⇒ colapso.
        let mut cleaved = healthy_state();
        cleaved.set_segment(1, vec![0.0; 64]);
        let r = compute(&cleaved, 0.9, &mesh.contracts(&cleaved), 2);
        assert_eq!(r.regime, REGIME_COLLAPSE);
        assert!(r.warnings.iter().any(|w| w.contains("clivagem")));

        // Tensão somática ⇒ colapso.
        let mut somatic = healthy_state();
        somatic.groddeck_tension = 0.95;
        let r = compute(&somatic, 0.9, &mesh.contracts(&somatic), 3);
        assert_eq!(r.regime, REGIME_COLLAPSE);
        assert!(r.warnings.iter().any(|w| w.contains("somática")));

        // Falso self dominante (alpha=0.1 ⇒ dominance≈9) ⇒ colapso.
        let r = compute(&healthy, 0.1, &mesh.contracts(&healthy), 4);
        assert_eq!(r.regime, REGIME_COLLAPSE);
        assert!(r.warnings.iter().any(|w| w.contains("falso self")));

        // Loss alto sem os outros gatilhos ⇒ colapso pelo próprio loss.
        let mut saturated = healthy_state();
        for idx in [0usize, 4, 7, 8] {
            saturated.set_segment(idx, vec![1.0; crate::structure::blocks()[idx].dim]);
        }
        for idx in 9..15 {
            saturated.set_segment(idx, vec![1.0; 16]);
        }
        saturated.klein_anxiety = 1.0;
        saturated.winnicott_false = vec![1.0; 32];
        // Lacan sem concentração (falta máxima) sem tocar na tensão somática.
        saturated.set_segment(5, vec![0.0; 16]);
        let r = compute(&saturated, 0.9, &mesh.contracts(&saturated), 5);
        assert!(r.loss_normalized > 0.75, "loss={}", r.loss_normalized);
        assert_eq!(r.regime, REGIME_COLLAPSE);
        assert!(r.warnings.iter().any(|w| w.contains("loss_normalized")));
    }

    #[test]
    fn json_contract_exposes_clamped_values_and_constants() {
        let state = healthy_state();
        let blocks = StructuredMesh::new().contracts(&state);
        let report = compute(&state, 0.0, &blocks, 9);
        let doc = report.to_json();
        assert_eq!(doc["false_self_dominance"]["value"], DOMINANCE_CAP);
        assert_eq!(doc["false_self_dominance"]["saturated"], true);
        assert_eq!(doc["constants"]["dominance_cap"], DOMINANCE_CAP);
        assert_eq!(doc["loss_normalized"]["value"], report.loss_normalized);
        assert!(doc["loss_normalized"]["value"].as_f64().unwrap() <= 1.0);
        assert_eq!(doc["regime"]["value"], REGIME_COLLAPSE);
        assert!(!report.warnings.is_empty());
        assert!(report.warnings_json().starts_with('['));
        assert!(report.components_json().starts_with('{'));
        assert_eq!(report.components.len(), WEIGHTS.len());
    }

    #[test]
    fn neutral_report_is_a_valid_zero() {
        let r = neutral();
        assert_eq!(r.loss_local, 0.0);
        assert_eq!(r.loss_normalized, 0.0);
        assert_eq!(r.regime, REGIME_STABLE);
        assert!(r.warnings.is_empty());
        assert_eq!(r.components.len(), WEIGHTS.len());
        assert_eq!(r.weights.len(), WEIGHTS.len());
        let sum: f64 = r.weights.values().sum();
        assert!((sum - LOSS_MAX).abs() < 1e-12);
    }
}
