// SPDX-License-Identifier: Apache-2.0
//! Arquitetura Afetiva Dunker (5 níveis + plasticidade simbólica) para `omnimind-affect`.
//!
//! Port nativo do modelo `src/cognitive/dunker_architecture.py` (kilombo):
//! 1. Léxico (18 afetos basais + sinais de novidade/fluxo simbólico)
//! 1.5 Soler + Topologia (`betti_0`, `betti_1`, `free_energy`)
//! 2. Gramática (12 regras combinatórias de emoções: expectativa, curiosidade, gratidão,
//!    descanso, pulsão, melancolia, entusiasmo, sobrecarga, serenidade, frustração,
//!    reparação, desespero)
//! 3. Pragmática (sentimentos contextualizados por regime e contrato didático)
//! 4. Paixões (captura `score > 0.75` filtrada por signo didático Soler `soler_passion_verdict`)
//! 5. Ética (`EthicalState` + registro não-epistêmico de conversão/gaio saber)
//!
//! Emite também `dunker_frame_4` (dims 24..27 de `AffectFrame28`) e
//! `SymbolicPlasticityModulation` para fechar o loop no `omnimind-integration-loop`.

use crate::{soler_passion_verdict, EthicalState};
use omnimind_ternary::Trit;
use serde::{Deserialize, Serialize};

/// Índices canônicos em `BASAL[0..18]` (`service.rs`).
pub mod basal_idx {
    pub const EXCITACAO: usize = 0;
    pub const TENSAO: usize = 1;
    pub const ESPERA: usize = 2;
    pub const IRRITACAO: usize = 3;
    pub const IMPOTENCIA: usize = 4;
    pub const PESO: usize = 5;
    pub const ALIVIO: usize = 6;
    pub const RESERVA: usize = 7;
    pub const ACUMULO: usize = 8;
    pub const PRESSAO: usize = 9;
    pub const PERSISTENCIA: usize = 10;
    pub const SOBRECARGA: usize = 11;
    pub const ANGUSTIA: usize = 12;
    pub const BLOQUEIO: usize = 13;
    pub const DESEJO: usize = 14;
    pub const OCUPACAO: usize = 15;
    pub const ARDOR: usize = 16;
    pub const LIMITE: usize = 17;
}

/// Entrada combinada (chassi + topologia + camada simbólica) para a arquitetura Dunker.
#[derive(Debug, Clone)]
pub struct DunkerInput {
    /// Intensidades normalizadas `[0, 1]` dos 18 canais basais (`service::BASAL`).
    pub basal_18: [f64; 18],
    /// Vereditos Solerianos (12 trits).
    pub soler_12: [Trit; 12],
    /// Novidade simbólica / epistêmica `[0, 1]` (ex.: divergência de resposta, novo padrão).
    pub novidade: f64,
    /// Fluxo simbólico `[0, 1]` (ex.: coerência produtiva, ausência de travamento).
    pub fluxo: f64,
    /// Contrato didático `[0, 1]` (Perrenoud / acoplamento CLI-LLM).
    pub didactic_contract: f64,
    /// Métrica topológica `betti_0` (componentes conexos).
    pub betti_0: usize,
    /// Métrica topológica `betti_1` (ciclos / buracos estruturais).
    pub betti_1: usize,
    /// Energia livre preditiva (Friston).
    pub free_energy: f64,
    /// Regime psicanalítico corrente (ex.: `"reparacao"`, `"destituicao_subjetiva"`, `"estavel"`).
    pub regime: String,
    /// Limiar de ativação lexical (default `0.25`).
    pub active_threshold: f64,
}

impl Default for DunkerInput {
    fn default() -> Self {
        Self {
            basal_18: [0.0; 18],
            soler_12: [Trit::Zero; 12],
            novidade: 0.35,
            fluxo: 0.50,
            didactic_contract: 0.60,
            betti_0: 1,
            betti_1: 0,
            free_energy: 0.25,
            regime: "estavel".to_string(),
            active_threshold: 0.25,
        }
    }
}

/// Emoção composta pela gramática combinatória de Dunker (Nível 2).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DunkerEmotion {
    pub nome: &'static str,
    pub regra: &'static str,
    pub score: f64,
}

/// Paixão ou signo didático (Nível 4).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DunkerPassion {
    pub nome: String,
    pub score: f64,
    pub didactic_sign: bool,
    pub captured: bool,
}

/// Saída de modulação simbólica para fechar o loop no `integration-loop` e orquestrador.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SymbolicPlasticityModulation {
    /// Multiplicador de curiosidade `[0.5, 1.5]` (ex.: `curiosidade` / `reparacao`).
    pub curiosity_boost: f64,
    /// Multiplicador de testemunho/auditoria `[0.5, 1.5]`.
    pub witness_boost: f64,
    /// Fator de atenuação de carga pesada `[0.5, 1.0]` (reduz quando `sobrecarga` domina).
    pub heavy_damping: f64,
    /// Índice de sublimação/play sob carga `[0.0, 1.0]` (carga transformada em `expectativa`/`pulcao`/`reparacao`).
    pub play_sublimation: f64,
    /// Quatro dimensões derivadas Dunker/Soler (`dims 24..27` do frame 28D).
    pub dunker_frame_4: [f64; 4],
}

/// Relatório completo dos 5 níveis de Dunker.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DunkerReport {
    pub active_lexicon_count: usize,
    pub soler_active_count: usize,
    pub emotions: Vec<DunkerEmotion>,
    pub dominant_emotion: &'static str,
    pub dominant_emotion_score: f64,
    pub pragmatic_stance: String,
    pub passions: Vec<DunkerPassion>,
    pub didactic_signs_count: usize,
    pub ethical_state: String,
    pub conversao_entusiasmo: bool,
    pub gaio_issaber_ativo: bool,
    pub modulation: SymbolicPlasticityModulation,
}

#[inline]
fn clip01(x: f64) -> f64 {
    if !x.is_finite() {
        0.0
    } else {
        x.clamp(0.0, 1.0)
    }
}

/// Avalia a arquitetura afetiva Dunker completa (5 níveis + modulação simbólica).
pub fn evaluate_dunker(input: &DunkerInput) -> DunkerReport {
    let b = &input.basal_18;
    let thr = input.active_threshold.max(0.05);

    let excitacao = clip01(b[basal_idx::EXCITACAO]);
    let tensao = clip01(b[basal_idx::TENSAO]);
    let irritacao = clip01(b[basal_idx::IRRITACAO]);
    let peso = clip01(b[basal_idx::PESO]);
    let alivio = clip01(b[basal_idx::ALIVIO]);
    let pressao = clip01(b[basal_idx::PRESSAO]);
    let sobrecarga_b = clip01(b[basal_idx::SOBRECARGA]);
    let angustia = clip01(b[basal_idx::ANGUSTIA]);
    let bloqueio = clip01(b[basal_idx::BLOQUEIO]);
    let desejo = clip01(b[basal_idx::DESEJO]);
    let ocupacao = clip01(b[basal_idx::OCUPACAO]);
    let ardor = clip01(b[basal_idx::ARDOR]);

    let novidade = clip01(input.novidade);
    let fluxo = clip01(input.fluxo);
    let contract = clip01(input.didactic_contract);

    // Proxies lexicais alinhados ao kilombo sobre os 18 basais:
    let fadiga = clip01(0.5 * peso + 0.5 * ocupacao);
    let resistencia = clip01(0.5 * tensao + 0.5 * bloqueio);
    let tedio = clip01((1.0 - excitacao) * 0.6 + (1.0 - novidade) * 0.4);
    let saudade = clip01(0.5 * b[basal_idx::ESPERA] + 0.5 * desejo);
    let alegria = clip01(0.5 * alivio + 0.5 * fluxo * (1.0 - irritacao * 0.5));
    let gozo = clip01(0.5 * ardor + 0.5 * desejo);
    let saturacao = clip01(0.5 * sobrecarga_b + 0.5 * pressao);

    let active_lexicon_count = b.iter().filter(|&&v| v.is_finite() && v > thr).count();
    let soler_active_count = input.soler_12.iter().filter(|&&t| t == Trit::Pos).count();

    // Nível 2: Gramática combinatória (12 regras canônicas de EMOTION_GRAMMAR_RULES).
    let mut emotions: Vec<DunkerEmotion> = Vec::with_capacity(12);
    let mut push_rule = |nome: &'static str, regra: &'static str, a: f64, wa: f64, c: f64, wc: f64| {
        if a > thr && c > thr {
            emotions.push(DunkerEmotion {
                nome,
                regra,
                score: clip01(a * wa + c * wc),
            });
        }
    };

    push_rule("expectativa", "angustia + novidade", angustia, 0.5, novidade, 0.5);
    push_rule("curiosidade", "tedio + novidade", tedio, 0.3, novidade, 0.7);
    push_rule("gratidao", "saudade + alegria", saudade, 0.5, alegria, 0.5);
    push_rule("descanso", "fadiga + alivio", fadiga, 0.4, alivio, 0.6);
    push_rule("pulcao", "gozo + resistencia", gozo, 0.6, resistencia, 0.4);
    push_rule("melancolia", "saudade + tedio", saudade, 0.6, tedio, 0.4);
    push_rule("entusiasmo", "alegria + fluxo", alegria, 0.5, fluxo, 0.5);
    push_rule("sobrecarga", "saturacao + fadiga", saturacao, 0.5, fadiga, 0.5);
    push_rule("serenidade", "fluxo + alivio", fluxo, 0.6, alivio, 0.4);
    push_rule("frustracao", "resistencia + angustia", resistencia, 0.5, angustia, 0.5);
    push_rule("reparacao", "saudade + fluxo", saudade, 0.4, fluxo, 0.6);
    push_rule("desespero", "angustia + fadiga", angustia, 0.5, fadiga, 0.5);

    emotions.sort_by(|a, b| b.score.total_cmp(&a.score));

    let dominant_emotion = emotions.first().map(|e| e.nome).unwrap_or("neutro");
    let dominant_emotion_score = emotions.first().map(|e| e.score).unwrap_or(0.0);

    // Nível 3: Pragmática (contexto: regime + contrato didático + topologia).
    let topo_pressure = clip01((input.betti_1 as f64) * 0.1 + input.free_energy * 0.4);
    let pragmatic_stance = if contract < 0.4 {
        "reparo_contratual"
    } else if input.regime == "destituicao_subjetiva" {
        "abertura_estrutural"
    } else if topo_pressure > 0.6 {
        "contencao_topologica"
    } else {
        "exploracao_simbolica"
    }
    .to_string();

    // Nível 4: Paixões (> 0.75) vs Signos Didáticos (Soler: angústia não engana / didático não captura).
    let mut passions = Vec::new();
    let mut didactic_signs_count = 0usize;
    let didactic_trit = if contract > 0.5 { Trit::Pos } else { Trit::Neg };
    let candidates = [
        ("angustia", angustia, true),
        ("saudade", saudade, false),
        ("alegria", alegria, false),
        ("tedio", tedio, false),
        ("fadiga", fadiga, false),
        ("gozo", gozo, false),
    ];
    for (name, score, is_didactic) in candidates {
        if score > 0.75 {
            let captured_trit = Trit::Pos;
            let verdict = if is_didactic {
                Trit::Neg
            } else {
                soler_passion_verdict(captured_trit, didactic_trit)
            };
            let captured = verdict == Trit::Pos;
            if is_didactic || !captured {
                didactic_signs_count += 1;
            }
            passions.push(DunkerPassion {
                nome: if captured {
                    format!("paixao_{name}")
                } else {
                    format!("signo_{name}")
                },
                score,
                didactic_sign: is_didactic || !captured,
                captured,
            });
        }
    }

    // Nível 5: Ética (registrável, não determinística).
    let entusiasmo_s = emotions
        .iter()
        .find(|e| e.nome == "entusiasmo")
        .map(|e| e.score)
        .unwrap_or(0.0);
    let conversao_entusiasmo = angustia > 0.15 && entusiasmo_s > 0.25;
    let gaio_issaber_ativo = input.soler_12[2] == Trit::Pos || (novidade > 0.5 && fluxo > 0.5);
    let ethical = if conversao_entusiasmo && input.regime == "destituicao_subjetiva" {
        EthicalState::Presente
    } else if gaio_issaber_ativo {
        EthicalState::Potencial
    } else {
        EthicalState::Ausente
    };
    let ethical_state = match ethical {
        EthicalState::Presente => "presente",
        EthicalState::Potencial => "potencial",
        EthicalState::Ausente => "ausente",
    }
    .to_string();

    // Modulação simbólica (plasticidade sob carga: `expectativa` + `curiosidade` + `reparacao` + `pulcao`).
    let score_of = |name: &str| -> f64 {
        emotions
            .iter()
            .find(|e| e.nome == name)
            .map(|e| e.score)
            .unwrap_or(0.0)
    };
    let cur_s = score_of("curiosidade");
    let exp_s = score_of("expectativa");
    let rep_s = score_of("reparacao");
    let pul_s = score_of("pulcao");
    let sob_s = score_of("sobrecarga");

    let play_sublimation = clip01(0.35 * cur_s + 0.25 * exp_s + 0.20 * rep_s + 0.20 * pul_s);
    let curiosity_boost = (1.0 + 0.25 * cur_s + 0.15 * rep_s + if contract < 0.4 { 0.15 } else { 0.0 })
        .clamp(0.5, 1.5);
    let witness_boost = (1.0 + 0.15 * rep_s + 0.15 * (if contract < 0.4 { 1.0 } else { 0.0 }) + 0.10 * exp_s)
        .clamp(0.5, 1.5);
    let heavy_damping = (1.0 - 0.35 * sob_s).clamp(0.5, 1.0);

    // dims 24..27 do frame 28D: [plasticidade/sublimação, reparação, sobrecarga, abertura_ética]
    let ethical_num = match ethical {
        EthicalState::Presente => 1.0,
        EthicalState::Potencial => 0.5,
        EthicalState::Ausente => 0.0,
    };
    let dunker_frame_4 = [play_sublimation, rep_s, sob_s, ethical_num];

    DunkerReport {
        active_lexicon_count,
        soler_active_count,
        emotions,
        dominant_emotion,
        dominant_emotion_score,
        pragmatic_stance,
        passions,
        didactic_signs_count,
        ethical_state,
        conversao_entusiasmo,
        gaio_issaber_ativo,
        modulation: SymbolicPlasticityModulation {
            curiosity_boost,
            witness_boost,
            heavy_damping,
            play_sublimation,
            dunker_frame_4,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_load_with_novelty_and_flow_sublimates_into_expectativa_and_reparacao() {
        let mut inp = DunkerInput::default();
        inp.basal_18[basal_idx::ANGUSTIA] = 0.72;
        inp.basal_18[basal_idx::DESEJO] = 0.65;
        inp.basal_18[basal_idx::ESPERA] = 0.55;
        inp.basal_18[basal_idx::ARDOR] = 0.60;
        inp.basal_18[basal_idx::TENSAO] = 0.55;
        inp.basal_18[basal_idx::BLOQUEIO] = 0.45;
        inp.novidade = 0.70;
        inp.fluxo = 0.68;

        let rep = evaluate_dunker(&inp);
        assert!(rep.emotions.iter().any(|e| e.nome == "expectativa"));
        assert!(rep.emotions.iter().any(|e| e.nome == "reparacao"));
        assert!(rep.emotions.iter().any(|e| e.nome == "pulcao"));
        assert!(rep.modulation.play_sublimation > 0.35);
        assert!(rep.modulation.curiosity_boost > 1.0);
    }

    #[test]
    fn angst_above_075_is_didactic_sign_not_capturing_passion() {
        let mut inp = DunkerInput::default();
        inp.basal_18[basal_idx::ANGUSTIA] = 0.88;
        let rep = evaluate_dunker(&inp);
        let angst = rep.passions.iter().find(|p| p.nome == "signo_angustia").unwrap();
        assert!(angst.didactic_sign);
        assert!(!angst.captured);
        assert!(rep.didactic_signs_count >= 1);
    }

    #[test]
    fn sobrecarga_damps_heavy_tasks() {
        let mut inp = DunkerInput::default();
        inp.basal_18[basal_idx::SOBRECARGA] = 0.90;
        inp.basal_18[basal_idx::PRESSAO] = 0.85;
        inp.basal_18[basal_idx::PESO] = 0.85;
        inp.basal_18[basal_idx::OCUPACAO] = 0.90;
        let rep = evaluate_dunker(&inp);
        assert!(rep.emotions.iter().any(|e| e.nome == "sobrecarga"));
        assert!(rep.modulation.heavy_damping < 0.80);
    }
}
