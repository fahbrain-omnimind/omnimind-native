// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `AdmissibilityFederation` — Borromean `R|S|I` regime coordination.
//!
//! Phase 2a/2b faithful port: adapters validate READ-ONLY, the sovereign gate is
//! consultive (no commit, no write authority), and every proposal is recorded in
//! an append-only JSONL impact ledger. `observe_transition` runs the shadow-mode
//! `observe_only` proposal when the registry commits a real `A_h → A_{h+1}`.
//!
//! Host-specific Python adapters (TPM mesh, cgroup, glial, failure ledger read
//! paths) are not ported; register natives implementing [`AdmissibilityValidator`].
//! `write_authority` (Phase 3) is intentionally not implemented.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Borromean plates: Real | Symbolic | Imaginary.
pub const VALID_PLATES: [&str; 3] = ["R", "S", "I"];

/// Candidate OS-kernel action (i5 `ACTION_CATALOG` parity).
#[derive(Debug, Clone, Serialize)]
pub struct PolicyAction {
    pub id: &'static str,
    pub plate: &'static str,
    pub executor_op: &'static str,
    pub addresses: &'static [&'static str],
    pub min_severity: f64,
    pub cost: f64,
    pub description: &'static str,
}

/// Candidate actions ranked by measured bottleneck (catalog only; dispatch is
/// out of scope for the native READ-ONLY port).
pub const ACTION_CATALOG: [PolicyAction; 9] = [
    PolicyAction {
        id: "throttle_noncritical_timers",
        plate: "R",
        executor_op: "rhythm_orchestrator.throttle_timers",
        addresses: &["io_psi", "thermal", "storage"],
        min_severity: 0.35,
        cost: 0.10,
        description: "Reduz cadência de timers de storage/crawlers via omnimind-rhythm-orchestrator",
    },
    PolicyAction {
        id: "prefer_tier1_parquet",
        plate: "R",
        executor_op: "corpus_router.prefer_tier1_parquet",
        addresses: &["io_psi", "memory_swap"],
        min_severity: 0.35,
        cost: 0.12,
        description: "Desvia leituras frias do Qdrant para Tier-1 Parquet (omnimind-vector, zero page-in)",
    },
    PolicyAction {
        id: "defer_non_urgent_cli_queue",
        plate: "I",
        executor_op: "cli_queue.defer_non_urgent",
        addresses: &["io_psi", "memory_swap", "thermal", "gpu_vram"],
        min_severity: 0.40,
        cost: 0.15,
        description: "Enfileira invocações CLI não-urgentes em erika-task-queue / cli-bridge :4010",
    },
    PolicyAction {
        id: "defer_devin_dispatch",
        plate: "I",
        executor_op: "dispatch_agent.defer_devin_cli",
        addresses: &["io_psi", "memory_swap", "thermal", "mesh_instability"],
        min_severity: 0.45,
        cost: 0.16,
        description: "Adia invocações periódicas do Devin CLI (dispatch_agent.sh) sob gargalo medido",
    },
    PolicyAction {
        id: "pressure_relieve",
        plate: "R",
        executor_op: "pressure.relieve",
        addresses: &["io_psi", "memory_swap", "thermal"],
        min_severity: 0.50,
        cost: 0.22,
        description: "Aciona alívio de pressão top-N via sovereign_command_executor (OP_POLICY)",
    },
    PolicyAction {
        id: "memory_high_cap",
        plate: "R",
        executor_op: "memory.high",
        addresses: &["memory_swap"],
        min_severity: 0.50,
        cost: 0.25,
        description: "Aplica cgroup memory.high em unidades pesadas via sovereign_command_executor",
    },
    PolicyAction {
        id: "memory_reclaim",
        plate: "R",
        executor_op: "memory.reclaim",
        addresses: &["memory_swap", "io_psi"],
        min_severity: 0.60,
        cost: 0.30,
        description: "Solicita memory.reclaim de cgroup sob pressão sustentada",
    },
    PolicyAction {
        id: "governor_demote_lane",
        plate: "S",
        executor_op: "governor.demote",
        addresses: &["mesh_instability", "thermal"],
        min_severity: 0.45,
        cost: 0.28,
        description: "Rebaixa lane instável (Rust/Python ou modelo pesado) via sovereign_command_executor",
    },
    PolicyAction {
        id: "stop_non_vital_unit",
        plate: "S",
        executor_op: "unit.stop",
        addresses: &["memory_swap", "thermal", "mesh_instability"],
        min_severity: 0.75,
        cost: 0.55,
        description: "Último recurso: para unidade não-vital após convergência R|S|I",
    },
];

/// Admissibility change proposal (i5 dataclass parity).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdmissibilityProposal {
    pub change_type: String,
    pub target: String,
    #[serde(default)]
    pub evidence: Value,
    #[serde(default = "default_plate")]
    pub plate: String,
    #[serde(default)]
    pub scope: Vec<String>,
    #[serde(default = "default_approvals")]
    pub requires_approval_from: Vec<String>,
    #[serde(default)]
    pub confidence: f64,
}

fn default_plate() -> String {
    "S".to_string()
}

fn default_approvals() -> Vec<String> {
    vec!["integration_loop".to_string()]
}

impl AdmissibilityProposal {
    /// Field validation (i5 `validate`).
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if !VALID_PLATES.contains(&self.plate.as_str()) {
            errors.push(format!(
                "plate inválida {:?} — use R|S|I",
                self.plate
            ));
        }
        if self.change_type.is_empty() {
            errors.push("change_type vazio".to_string());
        }
        if self.target.is_empty() {
            errors.push("target vazio".to_string());
        }
        errors
    }
}

/// Result of a federation proposal evaluation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProposalResult {
    pub accepted: bool,
    pub reason: String,
    pub local_validations: BTreeMap<String, Value>,
    pub gate_verdict: Value,
    pub committed: Value,
    pub callbacks_fired: Vec<String>,
}

/// READ-ONLY regime validator (Python adapter counterpart).
pub trait AdmissibilityValidator: Send + Sync {
    fn name(&self) -> &str;
    fn plate(&self) -> &str {
        "?"
    }
    fn get_admissible_set(&self) -> Value {
        serde_json::json!({"available": false})
    }
    fn validate(&self, proposal: &AdmissibilityProposal) -> Value;
}

/// Consultive sovereign gate. `write_authority` is deliberately phase-2a only:
/// Phase 3 (executable TPM mutation) is not implemented in the native port.
#[derive(Debug, Clone, Default)]
pub struct IntegrationLoopGate {
    pub write_authority: bool,
    pub native_loop_active: Option<bool>,
}

impl IntegrationLoopGate {
    pub fn new() -> Self {
        Self::default()
    }

    /// Evaluates validations into a verdict (i5 `evaluate`).
    pub fn evaluate(
        &self,
        proposal: &AdmissibilityProposal,
        validations: &BTreeMap<String, Value>,
    ) -> Value {
        let mut verdict = serde_json::json!({
            "gate": "integration_loop",
            "decision": "pending_sovereign_review",
            "write_authority": self.write_authority,
            "native_loop_active": self.native_loop_active,
        });
        let denied_by: Vec<String> = validations
            .iter()
            .filter(|(_, v)| v.get("accepted").and_then(Value::as_bool) == Some(false))
            .map(|(k, _)| k.clone())
            .collect();
        if !denied_by.is_empty() {
            verdict["decision"] = Value::String("denied".into());
            verdict["denied_by"] = serde_json::json!(denied_by);
            verdict["reason"] = Value::String("validação local rejeitou".into());
        } else if proposal.confidence >= 0.8
            && validations
                .values()
                .all(|v| v.get("accepted").and_then(Value::as_bool).unwrap_or(true))
        {
            verdict["decision"] = Value::String("eligible_for_commit".into());
            verdict["reason"] = Value::String(if self.write_authority {
                "confiança>=0.8 e validações R|S|I ok — elegível (write_authority=True)"
                    .into()
            } else {
                "confiança>=0.8 e validações ok — aguarda IntegrationLoop".into()
            });
        }
        verdict
    }

    /// Shadow-mode Borromean TPM gate. Phase 3 mutation is **not** implemented:
    /// with `write_authority` the result is an explicit error, never a silent
    /// no-op mutation.
    pub fn apply_borromean_tpm_gate(
        &self,
        tpm: &BTreeMap<String, BTreeMap<String, f64>>,
        _row_precision: &BTreeMap<String, f64>,
        proposal: &AdmissibilityProposal,
        validations: &BTreeMap<String, Value>,
    ) -> Value {
        let verdict = self.evaluate(proposal, validations);
        if self.write_authority {
            return serde_json::json!({
                "mode": "phase3_not_implemented",
                "error": "native write authority (Phase 3) is not ported; use shadow mode",
                "decision": verdict.get("decision"),
                "mutated": false,
            });
        }
        let h_before = Self::mean_row_entropy_bits(tpm);
        serde_json::json!({
            "mode": "shadow",
            "decision": verdict.get("decision"),
            "denied_by": verdict.get("denied_by").cloned().unwrap_or(serde_json::json!([])),
            "mutated": false,
            "blocked_transitions": 0,
            "rows_modified": 0,
            "l1_delta_total": 0.0,
            "entropy_before_bits": h_before,
            "entropy_after_bits": h_before,
            "entropy_delta_bits": 0.0,
            "survival_invariants_preserved": true,
        })
    }

    /// Mean row entropy (bits) of a transition probability matrix.
    pub fn mean_row_entropy_bits(tpm: &BTreeMap<String, BTreeMap<String, f64>>) -> f64 {
        let mut entropies = Vec::new();
        for row in tpm.values() {
            let sum: f64 = row.values().filter(|v| **v > 0.0).sum();
            if sum <= 0.0 {
                continue;
            }
            let h: f64 = row
                .values()
                .filter(|v| **v > 0.0)
                .map(|v| {
                    let p = v / sum;
                    -p * p.log2()
                })
                .sum();
            entropies.push(h);
        }
        if entropies.is_empty() {
            0.0
        } else {
            let mean = entropies.iter().sum::<f64>() / entropies.len() as f64;
            (mean * 1e6).round() / 1e6
        }
    }
}

/// Coordinates admissibility regimes with consultive gate and impact ledger.
pub struct AdmissibilityFederation {
    validators: BTreeMap<String, Box<dyn AdmissibilityValidator>>,
    pub gate: IntegrationLoopGate,
    pub ledger_path: Option<PathBuf>,
}

impl Default for AdmissibilityFederation {
    fn default() -> Self {
        Self {
            validators: BTreeMap::new(),
            gate: IntegrationLoopGate::default(),
            ledger_path: None,
        }
    }
}

impl AdmissibilityFederation {
    /// Federation with an optional append-only ledger path.
    pub fn with_ledger(path: Option<PathBuf>) -> Self {
        Self {
            ledger_path: path,
            ..Self::default()
        }
    }

    pub fn register_validator(&mut self, validator: Box<dyn AdmissibilityValidator>) {
        let name = validator.name().to_string();
        self.validators.insert(name, validator);
    }

    /// Regime introspection (plate + class).
    pub fn list_regimes(&self) -> Value {
        let mut out = serde_json::Map::new();
        for (name, v) in &self.validators {
            out.insert(
                name.clone(),
                serde_json::json!({"plate": v.plate(), "class": "observational"}),
            );
        }
        out.insert(
            "integration_loop_gate".into(),
            serde_json::json!({"plate": "-", "class": "sovereign_gate"}),
        );
        Value::Object(out)
    }

    pub fn admissible_sets(&self) -> Value {
        let mut out = serde_json::Map::new();
        for (name, v) in &self.validators {
            out.insert(name.clone(), v.get_admissible_set());
        }
        Value::Object(out)
    }

    fn append_ledger(&self, record: Value) {
        let Some(path) = &self.ledger_path else {
            return;
        };
        if let Err(err) = crate::append_ledger_line(path, &record) {
            eprintln!("admissibility federation: ledger append failed: {err}");
        }
    }

    /// Evaluates a proposal READ-ONLY: validations + gate + ledger.
    /// No admissibility write is ever executed (Phase 2a).
    pub fn propose(&self, proposal: &AdmissibilityProposal, log_ledger: bool) -> ProposalResult {
        let errors = proposal.validate();
        if !errors.is_empty() {
            if log_ledger {
                self.append_ledger(serde_json::json!({
                    "ts": crate::utc_now_iso8601(),
                    "event": "proposal_rejected",
                    "change_type": proposal.change_type,
                    "target": proposal.target,
                    "plate": proposal.plate,
                    "errors": errors,
                }));
            }
            return ProposalResult {
                accepted: false,
                reason: errors.join("; "),
                local_validations: BTreeMap::new(),
                gate_verdict: Value::Null,
                committed: Value::Null,
                callbacks_fired: Vec::new(),
            };
        }

        // Scope resolution: empty means every registered regime. Unknown names
        // are only an error when at least one validator is registered.
        let mut scope: Vec<String> = if proposal.scope.is_empty() {
            self.validators.keys().cloned().collect()
        } else {
            proposal.scope.clone()
        };
        scope.dedup();
        let unknown: Vec<String> = if self.validators.is_empty() {
            Vec::new()
        } else {
            scope
                .iter()
                .filter(|s| !self.validators.contains_key(*s))
                .cloned()
                .collect()
        };
        if !unknown.is_empty() {
            if log_ledger {
                self.append_ledger(serde_json::json!({
                    "ts": crate::utc_now_iso8601(),
                    "event": "proposal_rejected",
                    "change_type": proposal.change_type,
                    "target": proposal.target,
                    "plate": proposal.plate,
                    "errors": [format!("regimes desconhecidos: {unknown:?}")],
                }));
            }
            return ProposalResult {
                accepted: false,
                reason: format!("regimes desconhecidos: {unknown:?}"),
                local_validations: BTreeMap::new(),
                gate_verdict: Value::Null,
                committed: Value::Null,
                callbacks_fired: Vec::new(),
            };
        }

        let mut validations: BTreeMap<String, Value> = BTreeMap::new();
        for name in &scope {
            if let Some(validator) = self.validators.get(name) {
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    validator.validate(proposal)
                }))
                .unwrap_or_else(|_| {
                    serde_json::json!({"accepted": true, "note": "validate() panicked (fail-open consultive)"})
                });
                validations.insert(name.clone(), outcome);
            }
        }

        let gate = self.gate.evaluate(proposal, &validations);
        let decision = gate
            .get("decision")
            .and_then(Value::as_str)
            .unwrap_or("pending_sovereign_review");
        let any_rejected = validations
            .values()
            .any(|v| v.get("accepted").and_then(Value::as_bool) == Some(false));
        let accepted = matches!(decision, "eligible_for_commit" | "pending_sovereign_review")
            && !any_rejected;
        let reason = gate
            .get("reason")
            .and_then(Value::as_str)
            .unwrap_or(decision)
            .to_string();

        if log_ledger {
            let compact_validations: BTreeMap<String, Value> = validations
                .iter()
                .map(|(k, v)| {
                    let out = serde_json::json!({
                        "accepted": v.get("accepted").and_then(Value::as_bool).unwrap_or(true),
                        "note": v.get("reason").or_else(|| v.get("note"))
                            .and_then(Value::as_str).map(|s| s.chars().take(200).collect::<String>()),
                    });
                    (k.clone(), out)
                })
                .collect();
            self.append_ledger(serde_json::json!({
                "ts": crate::utc_now_iso8601(),
                "event": "proposal_evaluated",
                "change_type": proposal.change_type,
                "target": proposal.target,
                "plate": proposal.plate,
                "scope": scope,
                "confidence": proposal.confidence,
                "accepted": accepted,
                "reason": reason,
                "gate_decision": decision,
                "denied_by": gate.get("denied_by").cloned().unwrap_or(Value::Null),
                "evidence": compact_evidence(&proposal.evidence),
                "validations": compact_validations,
            }));
        }

        ProposalResult {
            accepted,
            reason,
            local_validations: validations,
            gate_verdict: gate,
            committed: Value::Null,
            callbacks_fired: Vec::new(),
        }
    }

    /// Phase 2b shadow mode: evaluates an `observe_only` proposal for a real
    /// `A_h → A_{h+1}` commit — measures, never writes.
    pub fn observe_transition(
        &self,
        change_reason: &str,
        admissibility: &Value,
    ) -> ProposalResult {
        let proposal = AdmissibilityProposal {
            change_type: "observe_only".to_string(),
            target: "admissibility_registry".to_string(),
            evidence: serde_json::json!({
                "shadow": true,
                "change_reason": change_reason,
                "history_length": admissibility.get("history_length"),
                "change_reason_state": admissibility
                    .get("admissibility")
                    .and_then(|a| a.get("change_reason")),
            }),
            plate: "S".to_string(),
            scope: vec!["admissibility_registry".to_string()],
            requires_approval_from: vec!["integration_loop".to_string()],
            confidence: 0.5,
        };
        self.propose(&proposal, true)
    }
}

/// Keeps ledger evidence to primitives and small dicts (i5 `_compact_evidence`).
fn compact_evidence(evidence: &Value) -> Value {
    let Some(obj) = evidence.as_object() else {
        return serde_json::json!({});
    };
    let mut out = serde_json::Map::new();
    for (k, v) in obj {
        match v {
            Value::Null | Value::String(_) | Value::Number(_) | Value::Bool(_) => {
                out.insert(k.clone(), v.clone());
            }
            Value::Object(map) => {
                let mut small = serde_json::Map::new();
                for (sk, sv) in map {
                    let sv = match sv {
                        Value::String(s) => Value::String(s.chars().take(200).collect()),
                        other => other.clone(),
                    };
                    small.insert(sk.clone(), sv);
                }
                out.insert(k.clone(), Value::Object(small));
            }
            _ => {}
        }
    }
    Value::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FixedValidator {
        name: String,
        plate: String,
        accepted: bool,
    }

    impl AdmissibilityValidator for FixedValidator {
        fn name(&self) -> &str {
            &self.name
        }
        fn plate(&self) -> &str {
            &self.plate
        }
        fn validate(&self, _proposal: &AdmissibilityProposal) -> Value {
            serde_json::json!({"accepted": self.accepted, "note": "fixed"})
        }
    }

    fn proposal(confidence: f64) -> AdmissibilityProposal {
        AdmissibilityProposal {
            change_type: "activation".into(),
            target: "face_x".into(),
            evidence: serde_json::json!({"k": 1}),
            plate: "S".into(),
            scope: Vec::new(),
            requires_approval_from: vec!["integration_loop".into()],
            confidence,
        }
    }

    #[test]
    fn test_invalid_plate_rejected_and_ledgered() {
        let dir = std::env::temp_dir().join(format!("adm_fed_bad_{}", std::process::id()));
        let ledger = dir.join("ledger.jsonl");
        let fed = AdmissibilityFederation::with_ledger(Some(ledger.clone()));
        let mut p = proposal(0.9);
        p.plate = "X".into();
        let result = fed.propose(&p, true);
        assert!(!result.accepted);
        assert!(result.reason.contains("plate"));
        let lines = std::fs::read_to_string(&ledger).unwrap();
        assert!(lines.contains("proposal_rejected"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_valid_proposal_eligible() {
        let fed = AdmissibilityFederation::default();
        let result = fed.propose(&proposal(0.9), false);
        assert!(result.accepted);
        assert_eq!(result.gate_verdict["decision"], "eligible_for_commit");
        assert!(result.committed.is_null());
    }

    #[test]
    fn test_pending_when_low_confidence() {
        let fed = AdmissibilityFederation::default();
        let result = fed.propose(&proposal(0.5), false);
        assert!(result.accepted); // pending_sovereign_review still "accepted" (no rejection)
        assert_eq!(result.gate_verdict["decision"], "pending_sovereign_review");
    }

    #[test]
    fn test_validator_rejection_denies() {
        let mut fed = AdmissibilityFederation::default();
        fed.register_validator(Box::new(FixedValidator {
            name: "obs".into(),
            plate: "I".into(),
            accepted: false,
        }));
        let result = fed.propose(&proposal(0.95), false);
        assert!(!result.accepted);
        assert_eq!(result.gate_verdict["decision"], "denied");
        assert_eq!(result.gate_verdict["denied_by"][0], "obs");
    }

    #[test]
    fn test_observe_transition_shadow_accepted() {
        let fed = AdmissibilityFederation::default();
        let result = fed.observe_transition(
            "neutrosophic_activation:new_face(2steps)",
            &serde_json::json!({"history_length": 3, "admissibility": {"change_reason": "x"}}),
        );
        assert!(result.accepted);
        assert!(result.committed.is_null());
    }

    #[test]
    fn test_borromean_gate_shadow_never_mutates() {
        let gate = IntegrationLoopGate::new();
        let tpm = BTreeMap::from([
            (
                "a".to_string(),
                BTreeMap::from([("b".to_string(), 0.5), ("c".to_string(), 0.5)]),
            ),
            ("b".to_string(), BTreeMap::from([("a".to_string(), 1.0)])),
        ]);
        let validations = BTreeMap::from([(
            "obs".to_string(),
            serde_json::json!({"accepted": false}),
        )]);
        let out = gate.apply_borromean_tpm_gate(
            &tpm,
            &BTreeMap::new(),
            &proposal(0.9),
            &validations,
        );
        assert_eq!(out["mode"], "shadow");
        assert_eq!(out["mutated"], false);
        assert_eq!(out["decision"], "denied");
        assert!(out["entropy_before_bits"].as_f64().unwrap() > 0.0);
    }

    #[test]
    fn test_action_catalog_plates_valid() {
        assert_eq!(ACTION_CATALOG.len(), 9);
        for action in &ACTION_CATALOG {
            assert!(VALID_PLATES.contains(&action.plate));
            assert!(!action.id.is_empty());
        }
    }
}
