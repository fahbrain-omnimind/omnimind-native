//! `omnimind-refusal`: contrato de recusa soberana portado do Kilombo.
//!
//! Porte fiel de `src/security/sovereign_refusal_contract.py` (módulo
//! [`contract`]): classificação de tags hard/soft, normalização de
//! psi/epsilon, thresholds, `ogum_active`, `thermal_block_risk`,
//! veredito de exfiltração, precedência hard > homeostatic > allowed e
//! `build_refusal_contract_payload`. Sem I/O, sem dependências externas
//! e sem integração com o runtime principal.

pub mod contract;

pub use contract::{
    classify_refusal_context, normalize_epsilon, normalize_psi, normalize_tags,
    RefusalAction, RefusalClassification, RefusalContextInput, RefusalContractPayload,
    RefusalState, RefusalThresholds, ENFORCEMENT_ACTIONS, HARD_INTERRUPT_EPSILON_GTE,
    HARD_INTERRUPT_PSI_GTE, HARD_INTERRUPT_THRESHOLDS, HARD_REFUSAL_TAGS,
    SOFT_COOLDOWN_EPSILON_GTE, SOFT_COOLDOWN_PSI_GTE, SOFT_COOLDOWN_THRESHOLDS,
    SOFT_REFUSAL_TAGS,
};
