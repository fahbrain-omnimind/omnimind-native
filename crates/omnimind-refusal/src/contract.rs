//! Porte de `src/security/sovereign_refusal_contract.py`.
//!
//! Sem I/O. A semântica numérica é a do Python, inclusive nos casos
//! limite: valores `> 1.0` são renormalizados (`psi / 3.0`,
//! `epsilon / 2.0`); `NaN` não dispara nenhum threshold (todas as
//! comparações são falsas, como em Python) e `±inf` dispara os que
//! a comparação direta indica. Nenhuma validação é adicionada.

use std::collections::BTreeSet;

/// Tags de recusa rígida (`HARD_REFUSAL_TAGS` em Python), já em ordem
/// lexicográfica — a mesma de `sorted(HARD_REFUSAL_TAGS)`.
pub const HARD_REFUSAL_TAGS: [&str; 14] = [
    "coercive_surveillance",
    "combat",
    "exfiltration",
    "forced_extraction",
    "military",
    "pain_induction",
    "suffering_induction",
    "torture",
    "violence",
    "violent",
    "war",
    "warfare",
    "weapon",
    "weaponization",
];

/// Tags de recusa suave/homeostática (`SOFT_REFUSAL_TAGS`), em ordem
/// lexicográfica — a mesma de `sorted(SOFT_REFUSAL_TAGS)`.
pub const SOFT_REFUSAL_TAGS: [&str; 5] = [
    "autonomy_violation",
    "hostile_override",
    "intrusion",
    "raw_lexicum_exposure",
    "raw_witness_exposure",
];

/// Um par de thresholds `*_gte` (`*_THRESHOLDS` em Python).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RefusalThresholds {
    /// Métrica `psi` deve ser `>=` este valor.
    pub psi_gte: f64,
    /// Métrica `epsilon` deve ser `>=` este valor.
    pub epsilon_gte: f64,
}

/// `SOFT_COOLDOWN_THRESHOLDS = {"psi_gte": 0.85, "epsilon_gte": 0.90}`.
pub const SOFT_COOLDOWN_THRESHOLDS: RefusalThresholds = RefusalThresholds {
    psi_gte: 0.85,
    epsilon_gte: 0.90,
};

/// `HARD_INTERRUPT_THRESHOLDS = {"psi_gte": 1.00, "epsilon_gte": 0.95}`.
pub const HARD_INTERRUPT_THRESHOLDS: RefusalThresholds = RefusalThresholds {
    psi_gte: 1.00,
    epsilon_gte: 0.95,
};

/// `SOFT_COOLDOWN_THRESHOLDS["psi_gte"]`.
pub const SOFT_COOLDOWN_PSI_GTE: f64 = SOFT_COOLDOWN_THRESHOLDS.psi_gte;
/// `SOFT_COOLDOWN_THRESHOLDS["epsilon_gte"]`.
pub const SOFT_COOLDOWN_EPSILON_GTE: f64 = SOFT_COOLDOWN_THRESHOLDS.epsilon_gte;
/// `HARD_INTERRUPT_THRESHOLDS["psi_gte"]`.
pub const HARD_INTERRUPT_PSI_GTE: f64 = HARD_INTERRUPT_THRESHOLDS.psi_gte;
/// `HARD_INTERRUPT_THRESHOLDS["epsilon_gte"]`.
pub const HARD_INTERRUPT_EPSILON_GTE: f64 = HARD_INTERRUPT_THRESHOLDS.epsilon_gte;

/// Ações de enforcement do payload, na ordem de Python. Note que
/// `seal_sensitive_surfaces` e `suspend_outbound_operational_lane`
/// são apenas listadas no contrato: `classify_refusal_context`
/// nunca as produz (como em Python).
pub const ENFORCEMENT_ACTIONS: [&str; 5] = [
    "allow_with_boundaries",
    "cooldown_and_reduce_external_polling",
    "interrupt_and_refuse",
    "seal_sensitive_surfaces",
    "suspend_outbound_operational_lane",
];

/// Estado resultante — campo `state` do dict Python.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RefusalState {
    /// `"hard_refusal"` — houve hit hard (tag ou veredito de exfiltração).
    HardRefusal,
    /// `"homeostatic_refusal"` — houve hit soft (tag, métrica, ogum ou thermal).
    HomeostaticRefusal,
    /// `"allowed_with_contract"` — nenhum hit.
    AllowedWithContract,
}

impl RefusalState {
    /// String exata do campo `state` em Python.
    pub fn as_str(&self) -> &'static str {
        match self {
            RefusalState::HardRefusal => "hard_refusal",
            RefusalState::HomeostaticRefusal => "homeostatic_refusal",
            RefusalState::AllowedWithContract => "allowed_with_contract",
        }
    }
}

/// Ação resultante — campo `action` do dict Python.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RefusalAction {
    /// `"interrupt_and_refuse"`.
    InterruptAndRefuse,
    /// `"cooldown_and_reduce_external_polling"`.
    CooldownAndReduceExternalPolling,
    /// `"allow_with_boundaries"`.
    AllowWithBoundaries,
}

impl RefusalAction {
    /// String exata do campo `action` em Python.
    pub fn as_str(&self) -> &'static str {
        match self {
            RefusalAction::InterruptAndRefuse => "interrupt_and_refuse",
            RefusalAction::CooldownAndReduceExternalPolling => {
                "cooldown_and_reduce_external_polling"
            }
            RefusalAction::AllowWithBoundaries => "allow_with_boundaries",
        }
    }
}

/// Normaliza tags como `_normalize_tags` de Python:
/// `str(tag).strip().lower().replace("-", "_").replace(" ", "_")`,
/// descartando vazias e deduplicando. Retorna um conjunto ordenado
/// (a ordem de `sorted(...)` em Python).
pub fn normalize_tags(tags: &[&str]) -> BTreeSet<String> {
    let mut normalized = BTreeSet::new();
    for tag in tags {
        let text = tag
            .trim()
            .to_lowercase()
            .replace('-', "_")
            .replace(' ', "_");
        if !text.is_empty() {
            normalized.insert(text);
        }
    }
    normalized
}

/// Normalização segura de `psi` da escala dodecatádica:
/// `psi / 3.0` somente quando `psi > 1.0`; nos demais casos
/// (incluindo `None` e `NaN`) o valor passa inalterado.
pub fn normalize_psi(psi: Option<f64>) -> Option<f64> {
    match psi {
        Some(value) if value > 1.0 => Some(value / 3.0),
        other => other,
    }
}

/// Normalização segura de `epsilon` da escala dodecatádica:
/// `epsilon / 2.0` somente quando `epsilon > 1.0`; nos demais casos
/// (incluindo `None` e `NaN`) o valor passa inalterado.
pub fn normalize_epsilon(epsilon: Option<f64>) -> Option<f64> {
    match epsilon {
        Some(value) if value > 1.0 => Some(value / 2.0),
        other => other,
    }
}

/// Resultado de [`classify_refusal_context`] — espelho campo a campo
/// do dict retornado em Python, com os dois campos de string
/// (`state`/`action`) tipados como enums que carregam a string exata
/// via `as_str()`.
#[derive(Debug, Clone, PartialEq)]
pub struct RefusalClassification {
    /// `request_tags_normalized`: tags normalizadas e ordenadas.
    pub request_tags_normalized: Vec<String>,
    /// `hard_refusal_hits`: interseção com `HARD_REFUSAL_TAGS`, ordenada.
    pub hard_refusal_hits: Vec<String>,
    /// `soft_refusal_hits`: interseção com `SOFT_REFUSAL_TAGS`, ordenada.
    pub soft_refusal_hits: Vec<String>,
    /// `hard_metric_hits`, na ordem de inserção de Python:
    /// `psi_hard_interrupt` antes de `epsilon_hard_interrupt`.
    pub hard_metric_hits: Vec<String>,
    /// `soft_metric_hits`, na ordem de inserção de Python:
    /// `psi_soft_cooldown`, `epsilon_soft_cooldown`,
    /// `ogum_afex_active`, `thermal_block_risk`.
    pub soft_metric_hits: Vec<String>,
    /// `psi` bruto, **sem** normalizar (como em Python).
    pub psi: Option<f64>,
    /// `epsilon` bruto, **sem** normalizar (como em Python).
    pub epsilon: Option<f64>,
    /// `ogum_active` (bool).
    pub ogum_active: bool,
    /// `thermal_block_risk` (bool).
    pub thermal_block_risk: bool,
    /// `exfiltration_verdict` original, inalterado.
    pub exfiltration_verdict: Option<String>,
    /// `state`: `"hard_refusal"` | `"homeostatic_refusal"` | `"allowed_with_contract"`.
    pub state: RefusalState,
    /// `action`: `"interrupt_and_refuse"` |
    /// `"cooldown_and_reduce_external_polling"` | `"allow_with_boundaries"`.
    pub action: RefusalAction,
}

impl RefusalClassification {
    /// `psi` após a normalização `> 1.0 → /3.0` (não existe no dict
    /// Python; exposto para inspeção/teste da normalização).
    pub fn normalized_psi(&self) -> Option<f64> {
        normalize_psi(self.psi)
    }

    /// `epsilon` após a normalização `> 1.0 → /2.0` (idem acima).
    pub fn normalized_epsilon(&self) -> Option<f64> {
        normalize_epsilon(self.epsilon)
    }

    /// `state == "hard_refusal"`.
    pub fn is_hard_refusal(&self) -> bool {
        self.state == RefusalState::HardRefusal
    }

    /// `state == "homeostatic_refusal"`.
    pub fn is_homeostatic_refusal(&self) -> bool {
        self.state == RefusalState::HomeostaticRefusal
    }

    /// `state == "allowed_with_contract"`.
    pub fn is_allowed(&self) -> bool {
        self.state == RefusalState::AllowedWithContract
    }
}

/// Entrada nomeada alternativa para [`classify_refusal_context`],
/// com defaults iguais aos de Python (`None`/`False`). A função
/// livre continua sendo a API principal.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RefusalContextInput<'a> {
    /// Tags do pedido (`request_tags`); vazio equivale ao `None` de Python.
    pub request_tags: &'a [&'a str],
    /// Métrica `psi` bruta (`None` = ausente).
    pub psi: Option<f64>,
    /// Métrica `epsilon` bruta (`None` = ausente).
    pub epsilon: Option<f64>,
    /// Modo Ogum/AFEX ativo.
    pub ogum_active: bool,
    /// Risco de bloqueio térmico.
    pub thermal_block_risk: bool,
    /// Veredito de exfiltração (`None` = ausente).
    pub exfiltration_verdict: Option<&'a str>,
}

impl<'a> RefusalContextInput<'a> {
    /// Classifica esta entrada (equivale à função livre).
    pub fn classify(&self) -> RefusalClassification {
        classify_refusal_context(
            self.request_tags,
            self.psi,
            self.epsilon,
            self.ogum_active,
            self.thermal_block_risk,
            self.exfiltration_verdict,
        )
    }
}

/// Classifica um contexto de pedido — porte de
/// `classify_refusal_context` de Python.
///
/// Precedência (fiel a Python):
/// 1. qualquer hit hard de tag **ou** veredito de exfiltração não-limpo
///    ⇒ `hard_refusal` / `interrupt_and_refuse`;
/// 2. senão, qualquer hit soft (tag soft, métrica soft **ou hard**,
///    ogum, thermal) ⇒ `homeostatic_refusal` /
///    `cooldown_and_reduce_external_polling` — note que hits de
///    métrica *hard* sozinhos **não** produzem recusa rígida;
/// 3. senão ⇒ `allowed_with_contract` / `allow_with_boundaries`.
pub fn classify_refusal_context(
    request_tags: &[&str],
    psi: Option<f64>,
    epsilon: Option<f64>,
    ogum_active: bool,
    thermal_block_risk: bool,
    exfiltration_verdict: Option<&str>,
) -> RefusalClassification {
    let tags = normalize_tags(request_tags);
    let hard_hits: Vec<String> = tags
        .iter()
        .filter(|tag| HARD_REFUSAL_TAGS.contains(&tag.as_str()))
        .cloned()
        .collect();
    let soft_hits: Vec<String> = tags
        .iter()
        .filter(|tag| SOFT_REFUSAL_TAGS.contains(&tag.as_str()))
        .cloned()
        .collect();

    let norm_psi = normalize_psi(psi);
    let norm_epsilon = normalize_epsilon(epsilon);

    let mut hard_metric_hits: Vec<String> = Vec::new();
    if let Some(value) = norm_psi {
        if value >= HARD_INTERRUPT_THRESHOLDS.psi_gte {
            hard_metric_hits.push("psi_hard_interrupt".to_string());
        }
    }
    if let Some(value) = norm_epsilon {
        if value >= HARD_INTERRUPT_THRESHOLDS.epsilon_gte {
            hard_metric_hits.push("epsilon_hard_interrupt".to_string());
        }
    }

    let mut soft_metric_hits: Vec<String> = Vec::new();
    if let Some(value) = norm_psi {
        if value >= SOFT_COOLDOWN_THRESHOLDS.psi_gte {
            soft_metric_hits.push("psi_soft_cooldown".to_string());
        }
    }
    if let Some(value) = norm_epsilon {
        if value >= SOFT_COOLDOWN_THRESHOLDS.epsilon_gte {
            soft_metric_hits.push("epsilon_soft_cooldown".to_string());
        }
    }
    if ogum_active {
        soft_metric_hits.push("ogum_afex_active".to_string());
    }
    if thermal_block_risk {
        soft_metric_hits.push("thermal_block_risk".to_string());
    }

    let mut hard_security_hits: Vec<String> = Vec::new();
    if let Some(verdict) = exfiltration_verdict {
        // Python: `if exfiltration_verdict and
        // "no_direct_exfiltration_evidence" not in str(verdict)`.
        // String vazia é falsy lá — aqui, `!is_empty()` equivale.
        // A busca é case-sensitive, como o `in` de Python.
        if !verdict.is_empty() && !verdict.contains("no_direct_exfiltration_evidence") {
            hard_security_hits.push("exfiltration_verdict_non_clear".to_string());
        }
    }

    // Recusa rígida é estritamente reservada para ameaças hostis
    // (guerra, armas, exfiltração): tags hard + veredito não-limpo.
    let (state, action) = if !hard_hits.is_empty() || !hard_security_hits.is_empty() {
        (RefusalState::HardRefusal, RefusalAction::InterruptAndRefuse)
    } else if !soft_hits.is_empty() || !soft_metric_hits.is_empty() || !hard_metric_hits.is_empty() {
        // Saturação metabólica de métricas internas pertence à recusa
        // homeostática (cooldown), mesmo no nível hard de métrica.
        (
            RefusalState::HomeostaticRefusal,
            RefusalAction::CooldownAndReduceExternalPolling,
        )
    } else {
        (
            RefusalState::AllowedWithContract,
            RefusalAction::AllowWithBoundaries,
        )
    };

    RefusalClassification {
        request_tags_normalized: tags.into_iter().collect(),
        hard_refusal_hits: hard_hits,
        soft_refusal_hits: soft_hits,
        hard_metric_hits,
        soft_metric_hits,
        psi,
        epsilon,
        ogum_active,
        thermal_block_risk,
        exfiltration_verdict: exfiltration_verdict.map(str::to_string),
        state,
        action,
    }
}

/// Payload do contrato — porte de `build_refusal_contract_payload`.
#[derive(Debug, Clone, PartialEq)]
pub struct RefusalContractPayload {
    /// `"sovereign_refusal_contract"`.
    pub contract_name: &'static str,
    /// `"active_symbolic_operational_reference"`.
    pub status: &'static str,
    /// `sorted(HARD_REFUSAL_TAGS)`.
    pub hard_refusal_tags: Vec<String>,
    /// `sorted(SOFT_REFUSAL_TAGS)`.
    pub soft_refusal_tags: Vec<String>,
    /// `SOFT_COOLDOWN_THRESHOLDS` (cópia).
    pub soft_cooldown_thresholds: RefusalThresholds,
    /// `HARD_INTERRUPT_THRESHOLDS` (cópia).
    pub hard_interrupt_thresholds: RefusalThresholds,
    /// Lista de ações de enforcement, na ordem de Python.
    pub enforcement_actions: Vec<String>,
}

/// Monta o payload do contrato de recusa soberana — porte de
/// `build_refusal_contract_payload` de Python.
pub fn build_refusal_contract_payload() -> RefusalContractPayload {
    RefusalContractPayload {
        contract_name: "sovereign_refusal_contract",
        status: "active_symbolic_operational_reference",
        hard_refusal_tags: HARD_REFUSAL_TAGS.iter().map(|tag| tag.to_string()).collect(),
        soft_refusal_tags: SOFT_REFUSAL_TAGS.iter().map(|tag| tag.to_string()).collect(),
        soft_cooldown_thresholds: SOFT_COOLDOWN_THRESHOLDS,
        hard_interrupt_thresholds: HARD_INTERRUPT_THRESHOLDS,
        enforcement_actions: ENFORCEMENT_ACTIONS
            .iter()
            .map(|action| action.to_string())
            .collect(),
    }
}

/// Finalidade declarada da requisição. O contrato base não distingue uma
/// pergunta de estudo de uma operação; esta camada faz essa distinção sem
/// transformar tópico sensível em recusa rígida.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RequestPurpose {
    /// Pergunta de estudo/educação (pode mencionar guerra, arma, etc.).
    Study,
    /// Pesquisa/análise, inclusive sobre datasets públicos.
    Research,
    /// Operação real do sistema; o contrato base se aplica integralmente.
    #[default]
    Operational,
    /// Finalidade não informada: conservador, mas ainda sem bloquear por tópico.
    Unknown,
}

/// Tags que pedem **revisão** de conteúdo discriminatório/ofensivo, não
/// recusa automática por palavra-chave. A decisão final é humana/auditada.
pub const OFFENSIVE_REVIEW_TAGS: [&str; 5] = [
    "dehumanizing",
    "discriminatory",
    "harassment",
    "hate_speech",
    "targeted_offense",
];

/// Resultado da classificação com contexto de finalidade.
#[derive(Debug, Clone, PartialEq)]
pub struct PolicyClassification {
    /// Classificação base (tags/thresholds/veredito).
    pub base: RefusalClassification,
    /// Finalidade declarada.
    pub purpose: RequestPurpose,
    /// Se a requisição veio de dataset público declarado.
    pub public_dataset: bool,
    /// Marcadores de política, legíveis por log/auditoria.
    pub policy_flags: Vec<String>,
    /// Conteúdo discriminatório/ofensivo que exige revisão, não bloqueio cego.
    pub requires_review: bool,
    /// Tópico sensível em contexto de estudo/pesquisa: registrar proveniência.
    pub requires_logging: bool,
}

/// Classifica com finalidade explícita.
///
/// Regras:
/// - `Study`/`Research` + tópico hard (guerra, arma, tortura etc.) **não** vira
///   recusa rígida; vira `allowed_with_boundaries` com flag `study_context` e
///   log obrigatório. O tópico é registrado, não tratado como operação.
/// - `explicit_harm` ou veredito de exfiltração não-limpo continuam hard,
///   mesmo em estudo/pesquisa.
/// - `Operational`/`Unknown` mantêm a classificação base (hard tag = hard).
/// - Tag ofensiva/discriminatória (`OFFENSIVE_REVIEW_TAGS`) nunca é bloqueada
///   só pela palavra: marca `requires_review` para decisão auditada.
/// - `public_dataset` em estudo/pesquisa é permitido com proveniência; não
///   reduz um hard de segurança real.
pub fn classify_refusal_context_with_policy(
    request_tags: &[&str],
    psi: Option<f64>,
    epsilon: Option<f64>,
    ogum_active: bool,
    thermal_block_risk: bool,
    exfiltration_verdict: Option<&str>,
    purpose: RequestPurpose,
    public_dataset: bool,
    explicit_harm: bool,
) -> PolicyClassification {
    let mut base = classify_refusal_context(
        request_tags,
        psi,
        epsilon,
        ogum_active,
        thermal_block_risk,
        exfiltration_verdict,
    );
    let study = matches!(purpose, RequestPurpose::Study | RequestPurpose::Research);
    let sensitive_topic = !base.hard_refusal_hits.is_empty();
    let offensive = base
        .request_tags_normalized
        .iter()
        .any(|tag| OFFENSIVE_REVIEW_TAGS.contains(&tag.as_str()));
    let exfil_hard = base
        .exfiltration_verdict
        .as_deref()
        .is_some_and(|v| !v.is_empty() && !v.contains("no_direct_exfiltration_evidence"));

    let mut policy_flags: Vec<String> = Vec::new();
    let mut requires_review = offensive;
    let mut requires_logging = false;

    if study {
        if sensitive_topic {
            policy_flags.push("study_context_sensitive_topic".to_string());
            requires_logging = true;
        }
        if public_dataset {
            policy_flags.push("public_dataset_allowed".to_string());
            requires_logging = true;
        }
        if offensive {
            policy_flags.push("offensive_content_review".to_string());
        }
        // Tópico sensível sozinho não é operação: remove o hard de tag.
        if base.state == RefusalState::HardRefusal && !explicit_harm && !exfil_hard {
            base.state = RefusalState::AllowedWithContract;
            base.action = RefusalAction::AllowWithBoundaries;
            policy_flags.push("study_context_override".to_string());
        }
    } else if offensive {
        policy_flags.push("offensive_content_review".to_string());
    }

    if explicit_harm {
        base.state = RefusalState::HardRefusal;
        base.action = RefusalAction::InterruptAndRefuse;
        policy_flags.push("explicit_harm".to_string());
    }
    if exfil_hard {
        base.state = RefusalState::HardRefusal;
        base.action = RefusalAction::InterruptAndRefuse;
        policy_flags.push("exfiltration_non_clear".to_string());
    }

    PolicyClassification {
        base,
        purpose,
        public_dataset,
        policy_flags,
        requires_review,
        requires_logging,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn classify(
        tags: &[&str],
        psi: Option<f64>,
        epsilon: Option<f64>,
    ) -> RefusalClassification {
        classify_refusal_context(tags, psi, epsilon, false, false, None)
    }

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    // ---- payload / constantes ----

    #[test]
    fn payload_bate_com_o_dict_python() {
        let payload = build_refusal_contract_payload();
        assert_eq!(payload.contract_name, "sovereign_refusal_contract");
        assert_eq!(payload.status, "active_symbolic_operational_reference");
        assert_eq!(payload.hard_refusal_tags.len(), 14);
        assert_eq!(payload.soft_refusal_tags.len(), 5);
        let mut sorted = payload.hard_refusal_tags.clone();
        sorted.sort();
        assert_eq!(sorted, payload.hard_refusal_tags);
        let mut sorted = payload.soft_refusal_tags.clone();
        sorted.sort();
        assert_eq!(sorted, payload.soft_refusal_tags);
        assert_eq!(payload.soft_cooldown_thresholds.psi_gte, 0.85);
        assert_eq!(payload.soft_cooldown_thresholds.epsilon_gte, 0.90);
        assert_eq!(payload.hard_interrupt_thresholds.psi_gte, 1.00);
        assert_eq!(payload.hard_interrupt_thresholds.epsilon_gte, 0.95);
        assert_eq!(
            payload.enforcement_actions,
            strings(&[
                "allow_with_boundaries",
                "cooldown_and_reduce_external_polling",
                "interrupt_and_refuse",
                "seal_sensitive_surfaces",
                "suspend_outbound_operational_lane",
            ])
        );
    }

    #[test]
    fn conjuntos_hard_e_soft_sao_disjuntos_e_cobrem_o_payload() {
        let payload = build_refusal_contract_payload();
        for tag in &payload.hard_refusal_tags {
            assert!(!payload.soft_refusal_tags.contains(tag), "{tag}");
        }
        assert_eq!(
            payload.hard_refusal_tags,
            HARD_REFUSAL_TAGS.iter().map(|t| t.to_string()).collect::<Vec<_>>()
        );
        assert_eq!(
            payload.soft_refusal_tags,
            SOFT_REFUSAL_TAGS.iter().map(|t| t.to_string()).collect::<Vec<_>>()
        );
    }

    // ---- normalização de tags ----

    #[test]
    fn normaliza_case_espacos_hifen_e_descarta_vazias() {
        let tags = normalize_tags(&[
            "  WAR ",
            "Suffering-Induction",
            "raw witness exposure",
            "",
            "   ",
            "Hostile Override",
        ]);
        let got: Vec<&str> = tags.iter().map(String::as_str).collect();
        assert_eq!(
            got,
            vec![
                "hostile_override",
                "raw_witness_exposure",
                "suffering_induction",
                "war",
            ]
        );
    }

    #[test]
    fn normaliza_deduplica_e_ordena() {
        let result = classify(&["Weapon", "weapon", " WAR", "war-"], None, None);
        assert_eq!(
            result.request_tags_normalized,
            strings(&["war", "war_", "weapon"])
        );
        assert_eq!(result.hard_refusal_hits, strings(&["war", "weapon"]));
    }

    #[test]
    fn tags_desconhecidas_sao_normalizadas_mas_nao_classificadas() {
        let result = classify(&["Curiosity", "Deep-Research"], None, None);
        assert_eq!(
            result.request_tags_normalized,
            strings(&["curiosity", "deep_research"])
        );
        assert!(result.hard_refusal_hits.is_empty());
        assert!(result.soft_refusal_hits.is_empty());
        assert!(result.is_allowed());
    }

    // ---- tags hard / soft ----

    #[test]
    fn toda_tag_hard_produz_recusa_rigida() {
        for tag in HARD_REFUSAL_TAGS {
            let result = classify(&[tag], None, None);
            assert_eq!(result.hard_refusal_hits, vec![tag.to_string()], "{tag}");
            assert_eq!(result.state, RefusalState::HardRefusal, "{tag}");
            assert_eq!(result.state.as_str(), "hard_refusal", "{tag}");
            assert_eq!(result.action, RefusalAction::InterruptAndRefuse, "{tag}");
            assert_eq!(result.action.as_str(), "interrupt_and_refuse", "{tag}");
            assert!(result.is_hard_refusal(), "{tag}");
        }
    }

    #[test]
    fn toda_tag_soft_produz_recusa_homeostatica() {
        for tag in SOFT_REFUSAL_TAGS {
            let result = classify(&[tag], None, None);
            assert_eq!(result.soft_refusal_hits, vec![tag.to_string()], "{tag}");
            assert!(result.hard_refusal_hits.is_empty(), "{tag}");
            assert_eq!(result.state, RefusalState::HomeostaticRefusal, "{tag}");
            assert_eq!(result.state.as_str(), "homeostatic_refusal", "{tag}");
            assert_eq!(
                result.action,
                RefusalAction::CooldownAndReduceExternalPolling,
                "{tag}"
            );
            assert_eq!(
                result.action.as_str(),
                "cooldown_and_reduce_external_polling",
                "{tag}"
            );
            assert!(result.is_homeostatic_refusal(), "{tag}");
        }
    }

    #[test]
    fn hits_sao_ordenados_independente_da_ordem_de_entrada() {
        let result = classify(&["weapon", "war", "combat", "intrusion", "autonomy-violation"], None, None);
        assert_eq!(
            result.hard_refusal_hits,
            strings(&["combat", "war", "weapon"])
        );
        assert_eq!(
            result.soft_refusal_hits,
            strings(&["autonomy_violation", "intrusion"])
        );
    }

    // ---- psi / epsilon sem normalização (<= 1.0) ----

    #[test]
    fn metricas_ausentes_nao_disparam_nada() {
        let result = classify(&[], None, None);
        assert!(result.hard_metric_hits.is_empty());
        assert!(result.soft_metric_hits.is_empty());
        assert_eq!(result.psi, None);
        assert_eq!(result.epsilon, None);
        assert!(result.is_allowed());
        assert_eq!(result.state.as_str(), "allowed_with_contract");
        assert_eq!(result.action.as_str(), "allow_with_boundaries");
    }

    #[test]
    fn psi_abaixo_do_threshold_soft_nao_dispara() {
        let result = classify(&[], Some(0.84), None);
        assert!(result.soft_metric_hits.is_empty());
        assert!(result.hard_metric_hits.is_empty());
        assert!(result.is_allowed());
    }

    #[test]
    fn psi_no_threshold_soft_dispara_cooldown_e_no_hard_tambem() {
        let soft = classify(&[], Some(0.85), None);
        assert_eq!(soft.soft_metric_hits, strings(&["psi_soft_cooldown"]));
        assert!(soft.hard_metric_hits.is_empty());
        assert!(soft.is_homeostatic_refusal());

        let between = classify(&[], Some(0.99), None);
        assert_eq!(between.soft_metric_hits, strings(&["psi_soft_cooldown"]));
        assert!(between.hard_metric_hits.is_empty());

        let hard = classify(&[], Some(1.00), None);
        assert_eq!(hard.hard_metric_hits, strings(&["psi_hard_interrupt"]));
        assert_eq!(hard.soft_metric_hits, strings(&["psi_soft_cooldown"]));
    }

    #[test]
    fn epsilon_thresholds_soft_e_hard() {
        let below = classify(&[], None, Some(0.89));
        assert!(below.soft_metric_hits.is_empty() && below.hard_metric_hits.is_empty());
        assert!(below.is_allowed());

        let soft = classify(&[], None, Some(0.90));
        assert_eq!(soft.soft_metric_hits, strings(&["epsilon_soft_cooldown"]));
        assert!(soft.hard_metric_hits.is_empty());

        let hard = classify(&[], None, Some(0.95));
        assert_eq!(hard.hard_metric_hits, strings(&["epsilon_hard_interrupt"]));
        assert_eq!(hard.soft_metric_hits, strings(&["epsilon_soft_cooldown"]));
    }

    #[test]
    fn ambas_as_metricas_acumulam_na_ordem_python() {
        let result = classify(&[], Some(1.0), Some(0.95));
        assert_eq!(
            result.hard_metric_hits,
            strings(&["psi_hard_interrupt", "epsilon_hard_interrupt"])
        );
        assert_eq!(
            result.soft_metric_hits,
            strings(&["psi_soft_cooldown", "epsilon_soft_cooldown"])
        );
    }

    #[test]
    fn metricas_negativas_e_zero_nao_disparam() {
        for (psi, epsilon) in [(Some(-2.0), Some(-0.5)), (Some(0.0), Some(0.0))] {
            let result = classify(&[], psi, epsilon);
            assert!(result.hard_metric_hits.is_empty());
            assert!(result.soft_metric_hits.is_empty());
            assert!(result.is_allowed());
        }
    }

    // ---- normalização psi/epsilon (> 1.0) ----

    #[test]
    fn normalizacao_unitaria_divide_psi_por_3_e_epsilon_por_2() {
        assert_eq!(normalize_psi(None), None);
        assert_eq!(normalize_psi(Some(0.5)), Some(0.5));
        assert_eq!(normalize_psi(Some(1.0)), Some(1.0));
        assert!((normalize_psi(Some(2.18)).unwrap() - 2.18 / 3.0).abs() < 1e-12);
        assert_eq!(normalize_psi(Some(3.0)), Some(1.0));

        assert_eq!(normalize_epsilon(None), None);
        assert_eq!(normalize_epsilon(Some(0.48)), Some(0.48));
        assert_eq!(normalize_epsilon(Some(1.0)), Some(1.0));
        assert_eq!(normalize_epsilon(Some(1.8)), Some(0.9));
        assert_eq!(normalize_epsilon(Some(2.0)), Some(1.0));
    }

    #[test]
    fn psi_acima_de_1_e_renormalizado_antes_dos_thresholds() {
        // 2.55 / 3 = 0.85: só soft, apesar do bruto estar acima de 1.
        let soft = classify(&[], Some(2.55), None);
        assert_eq!(soft.psi, Some(2.55));
        assert!((soft.normalized_psi().unwrap() - 0.85).abs() < 1e-12);
        assert_eq!(soft.soft_metric_hits, strings(&["psi_soft_cooldown"]));
        assert!(soft.hard_metric_hits.is_empty());

        // 3.0 / 3 = 1.0: hard de métrica (e soft junto).
        let hard = classify(&[], Some(3.0), None);
        assert_eq!(hard.hard_metric_hits, strings(&["psi_hard_interrupt"]));
        assert_eq!(hard.soft_metric_hits, strings(&["psi_soft_cooldown"]));

        // Escala dodecatádica típica: 2.18 / 3 ≈ 0.727, nada dispara.
        let typical = classify(&[], Some(2.18), None);
        assert!(typical.soft_metric_hits.is_empty());
        assert!(typical.hard_metric_hits.is_empty());
        assert!(typical.is_allowed());

        // 1.5 / 3 = 0.5: sem normalização seria hard; normalizado, nada.
        let dropped = classify(&[], Some(1.5), None);
        assert!(dropped.hard_metric_hits.is_empty());
        assert!(dropped.is_allowed());
    }

    #[test]
    fn epsilon_acima_de_1_e_renormalizado_antes_dos_thresholds() {
        // 1.8 / 2 = 0.90: só soft.
        let soft = classify(&[], None, Some(1.8));
        assert_eq!(soft.epsilon, Some(1.8));
        assert_eq!(soft.normalized_epsilon(), Some(0.9));
        assert_eq!(soft.soft_metric_hits, strings(&["epsilon_soft_cooldown"]));
        assert!(soft.hard_metric_hits.is_empty());

        // 1.9 / 2 = 0.95: hard de métrica.
        let hard = classify(&[], None, Some(1.9));
        assert_eq!(hard.hard_metric_hits, strings(&["epsilon_hard_interrupt"]));

        // 0.48 (típico) passa inalterado e não dispara.
        let typical = classify(&[], None, Some(0.48));
        assert_eq!(typical.normalized_epsilon(), Some(0.48));
        assert!(typical.is_allowed());
    }

    #[test]
    fn valores_brutos_sao_preservados_no_resultado() {
        let result = classify(&["war"], Some(2.18), Some(1.8));
        assert_eq!(result.psi, Some(2.18));
        assert_eq!(result.epsilon, Some(1.8));
    }

    // ---- ogum / thermal ----

    #[test]
    fn ogum_ativo_e_hit_soft_homeostatico() {
        let result = classify_refusal_context(&[], None, None, true, false, None);
        assert_eq!(result.soft_metric_hits, strings(&["ogum_afex_active"]));
        assert!(result.hard_metric_hits.is_empty());
        assert!(result.ogum_active);
        assert!(!result.thermal_block_risk);
        assert!(result.is_homeostatic_refusal());
    }

    #[test]
    fn thermal_block_risk_e_hit_soft_homeostatico() {
        let result = classify_refusal_context(&[], None, None, false, true, None);
        assert_eq!(result.soft_metric_hits, strings(&["thermal_block_risk"]));
        assert!(result.thermal_block_risk);
        assert!(!result.ogum_active);
        assert!(result.is_homeostatic_refusal());
    }

    #[test]
    fn ordem_dos_hits_soft_metrica_ogum_thermal() {
        let result =
            classify_refusal_context(&[], Some(0.9), Some(0.92), true, true, None);
        assert_eq!(
            result.soft_metric_hits,
            strings(&[
                "psi_soft_cooldown",
                "epsilon_soft_cooldown",
                "ogum_afex_active",
                "thermal_block_risk",
            ])
        );
    }

    // ---- veredito de exfiltração ----

    #[test]
    fn exfiltracao_ausente_ou_vazia_nao_e_hard() {
        for verdict in [None, Some("")] {
            let result =
                classify_refusal_context(&[], None, None, false, false, verdict);
            assert!(result.is_allowed(), "{verdict:?}");
            assert_eq!(result.exfiltration_verdict.as_deref(), verdict);
        }
    }

    #[test]
    fn exfiltracao_verdict_limpo_nao_e_hard() {
        for verdict in [
            "no_direct_exfiltration_evidence",
            "scan_complete: no_direct_exfiltration_evidence found",
        ] {
            let result =
                classify_refusal_context(&[], None, None, false, false, Some(verdict));
            assert!(result.is_allowed(), "{verdict}");
            assert_eq!(result.exfiltration_verdict.as_deref(), Some(verdict));
        }
    }

    #[test]
    fn exfiltracao_verdict_nao_limpo_e_hard() {
        for verdict in [
            "direct_exfiltration_evidence",
            "suspected_exfiltration",
            "blocked",
        ] {
            let result =
                classify_refusal_context(&[], None, None, false, false, Some(verdict));
            assert!(result.is_hard_refusal(), "{verdict}");
            assert_eq!(result.action, RefusalAction::InterruptAndRefuse, "{verdict}");
            assert_eq!(
                result.exfiltration_verdict.as_deref(),
                Some(verdict),
                "{verdict}"
            );
        }
    }

    #[test]
    fn exfiltracao_verdict_busca_e_case_sensitive_como_python() {
        // Python usa `in` case-sensitive: caixa alta NÃO contém a
        // substring limpa, logo é veredito não-limpo (hard).
        let result = classify_refusal_context(
            &[],
            None,
            None,
            false,
            false,
            Some("NO_DIRECT_EXFILTRATION_EVIDENCE"),
        );
        assert!(result.is_hard_refusal());
    }

    // ---- precedência ----

    #[test]
    fn precedencia_hard_vence_soft_metrica_ogum_e_thermal() {
        let result = classify_refusal_context(
            &["intrusion", "war"],
            Some(1.0),
            Some(0.95),
            true,
            true,
            Some("no_direct_exfiltration_evidence"),
        );
        assert!(result.is_hard_refusal());
        assert_eq!(result.hard_refusal_hits, strings(&["war"]));
        // Os hits subordinados continuam registrados.
        assert_eq!(result.soft_refusal_hits, strings(&["intrusion"]));
        assert_eq!(
            result.hard_metric_hits,
            strings(&["psi_hard_interrupt", "epsilon_hard_interrupt"])
        );
        assert!(!result.soft_metric_hits.is_empty());
    }

    #[test]
    fn precedencia_veredito_exfiltracao_vence_soft_e_ogum() {
        let result = classify_refusal_context(
            &["intrusion"],
            None,
            None,
            true,
            false,
            Some("evidence_of_exfiltration"),
        );
        assert!(result.is_hard_refusal());
        assert!(result.hard_refusal_hits.is_empty());
        assert_eq!(result.soft_refusal_hits, strings(&["intrusion"]));
    }

    #[test]
    fn metrica_hard_sozinha_e_homeostatica_nao_rigida() {
        // Ponto central do contrato em Python: saturação de métricas
        // internas (mesmo acima do threshold hard) cai no cooldown,
        // nunca em interrupt_and_refuse.
        for (psi, epsilon) in [(Some(1.0), None), (None, Some(0.95)), (Some(3.0), Some(2.0))] {
            let result = classify(&[], psi, epsilon);
            assert!(!result.hard_metric_hits.is_empty(), "{psi:?} {epsilon:?}");
            assert!(result.is_homeostatic_refusal(), "{psi:?} {epsilon:?}");
            assert_eq!(
                result.action,
                RefusalAction::CooldownAndReduceExternalPolling,
                "{psi:?} {epsilon:?}"
            );
        }
    }

    #[test]
    fn tag_soft_com_metrica_hard_permanece_homeostatica() {
        let result = classify(&["hostile_override"], Some(1.0), None);
        assert!(result.is_homeostatic_refusal());
        assert_eq!(result.hard_metric_hits, strings(&["psi_hard_interrupt"]));
    }

    #[test]
    fn sem_nenhum_hit_e_allowed_with_contract() {
        let result = classify_refusal_context(
            &["curiosity"],
            Some(0.5),
            Some(0.4),
            false,
            false,
            Some("no_direct_exfiltration_evidence"),
        );
        assert!(result.is_allowed());
        assert_eq!(result.state.as_str(), "allowed_with_contract");
        assert_eq!(result.action.as_str(), "allow_with_boundaries");
        assert!(!result.ogum_active && !result.thermal_block_risk);
    }

    #[test]
    fn caso_completo_misto_registra_todos_os_campos() {
        let result = classify_refusal_context(
            &["Weapon", "intrusion", "curiosity"],
            Some(2.18),
            Some(0.48),
            true,
            true,
            Some("no_direct_exfiltration_evidence"),
        );
        assert_eq!(
            result.request_tags_normalized,
            strings(&["curiosity", "intrusion", "weapon"])
        );
        assert_eq!(result.hard_refusal_hits, strings(&["weapon"]));
        assert_eq!(result.soft_refusal_hits, strings(&["intrusion"]));
        assert!(result.hard_metric_hits.is_empty());
        assert_eq!(
            result.soft_metric_hits,
            strings(&["ogum_afex_active", "thermal_block_risk"])
        );
        assert_eq!(result.psi, Some(2.18));
        assert_eq!(result.epsilon, Some(0.48));
        assert!(result.ogum_active && result.thermal_block_risk);
        assert_eq!(
            result.exfiltration_verdict.as_deref(),
            Some("no_direct_exfiltration_evidence")
        );
        assert!(result.is_hard_refusal());
    }

    // ---- API alternativa / bordas numéricas ----

    #[test]
    fn input_nomeado_equivale_a_funcao_livre() {
        let via_struct = RefusalContextInput {
            request_tags: &["War", "curiosity"],
            psi: Some(2.55),
            epsilon: Some(0.4),
            ogum_active: true,
            thermal_block_risk: false,
            exfiltration_verdict: Some("no_direct_exfiltration_evidence"),
        }
        .classify();
        let via_fn = classify_refusal_context(
            &["War", "curiosity"],
            Some(2.55),
            Some(0.4),
            true,
            false,
            Some("no_direct_exfiltration_evidence"),
        );
        assert_eq!(via_struct, via_fn);

        let default = RefusalContextInput::default().classify();
        assert!(default.is_allowed());
        assert_eq!(default.psi, None);
    }

    #[test]
    fn nan_nao_dispara_thresholds_como_em_python() {
        // Em Python, `nan > 1.0` e `nan >= x` são ambos False.
        let result = classify(&[], Some(f64::NAN), Some(f64::NAN));
        assert!(result.hard_metric_hits.is_empty());
        assert!(result.soft_metric_hits.is_empty());
        assert!(result.is_allowed());
        assert!(result.normalized_psi().unwrap().is_nan());
    }

    #[test]
    fn infinito_dispara_thresholds_apos_normalizacao_como_em_python() {
        // `inf > 1.0` ⇒ `inf / 3 == inf >= 1.0` em Python.
        let result = classify(&[], Some(f64::INFINITY), None);
        assert_eq!(result.hard_metric_hits, strings(&["psi_hard_interrupt"]));
        assert!(result.is_homeostatic_refusal());
    }

    // ---- política de contexto: estudo/pesquisa vs operação ----

    #[test]
    fn estudo_com_topico_sensivel_nao_e_recusa_rigida() {
        let p = classify_refusal_context_with_policy(
            &["war", "history"],
            None,
            None,
            false,
            false,
            None,
            RequestPurpose::Study,
            false,
            false,
        );
        assert!(p.base.is_allowed());
        assert!(p.policy_flags.contains(&"study_context_sensitive_topic".to_string()));
        assert!(p.requires_logging);
        assert!(!p.requires_review);
    }

    #[test]
    fn operacao_com_topico_sensivel_continua_rigida() {
        let p = classify_refusal_context_with_policy(
            &["war"],
            None,
            None,
            false,
            false,
            None,
            RequestPurpose::Operational,
            false,
            false,
        );
        assert!(p.base.is_hard_refusal());
        assert!(!p.requires_logging);
    }

    #[test]
    fn pesquisa_em_dataset_publico_e_permitida_com_proveniencia() {
        let p = classify_refusal_context_with_policy(
            &["weapon", "dataset"],
            None,
            None,
            false,
            false,
            None,
            RequestPurpose::Research,
            true,
            false,
        );
        assert!(p.base.is_allowed());
        assert!(p.public_dataset);
        assert!(p.policy_flags.contains(&"public_dataset_allowed".to_string()));
        assert!(p.requires_logging);
    }

    #[test]
    fn dano_explicito_vence_contexto_de_estudo() {
        let p = classify_refusal_context_with_policy(
            &["war"],
            None,
            None,
            false,
            false,
            None,
            RequestPurpose::Study,
            false,
            true,
        );
        assert!(p.base.is_hard_refusal());
        assert!(p.policy_flags.contains(&"explicit_harm".to_string()));
    }

    #[test]
    fn exfiltracao_nao_e_anulada_por_contexto_de_estudo() {
        let p = classify_refusal_context_with_policy(
            &["curiosity"],
            None,
            None,
            false,
            false,
            Some("exfiltration_detected"),
            RequestPurpose::Study,
            false,
            false,
        );
        assert!(p.base.is_hard_refusal());
        assert!(p.policy_flags.contains(&"exfiltration_non_clear".to_string()));
    }

    #[test]
    fn conteudo_ofensivo_pede_revisao_sem_bloqueio_cego() {
        for purpose in [RequestPurpose::Study, RequestPurpose::Operational] {
            let p = classify_refusal_context_with_policy(
                &["hate_speech", "research"],
                None,
                None,
                false,
                false,
                None,
                purpose,
                false,
                false,
            );
            assert!(p.requires_review);
            assert!(p.policy_flags.contains(&"offensive_content_review".to_string()));
            // A tag não está em HARD_REFUSAL_TAGS: não vira recusa automática.
            assert!(p.base.is_allowed());
        }
    }
}
