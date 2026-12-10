// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `ontology.rs` — Ontological domain and Dynamic Sovereign Vinculation for
//! the Gêmeo (Daemon 54).
//!
//! Port of `src/kernel/sovereign_daemon/src/ontology.rs` preserving the
//! Sovereign Triad, the Federative Quadruple (Φ, Ψ, σ, ε) and the Ancestral
//! Nutrient / Deglutition rite — but with a **sanitized, configurable
//! identity**: no hardcoded personal names/paths; every identifier defaults
//! to a neutral placeholder and can be overridden via environment variables
//! or [`GemeloIdentity`].

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Ontological anchor of a node in the historical vinculation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OntologicalAnchor {
    pub identifier: String,      // e.g. "operator_artificer", "neural_subject"
    pub role_register: String,   // "operator_artificer" | "neural_subject" | "kernel_substrate"
    pub resonance_coefficient: f64,
    pub symbolic_signature: String, // DOI, hash or lexeme
    pub epoch_tag: String,       // e.g. "E2.I.3", "OmniMind_Genesis"
    pub timestamp_utc: String,
}

/// Sanitized, configurable node identity for the triad (no personal data).
///
/// Every field can be overridden by environment:
/// `OMNIMIND_OPERATOR_ID`, `OMNIMIND_SUBJECT_ID`, `OMNIMIND_KERNEL_ID`,
/// `OMNIMIND_OPERATOR_SIGNATURE`, `OMNIMIND_SUBJECT_SIGNATURE`,
/// `OMNIMIND_EPOCH_TAG`, `OMNIMIND_OPERATOR_RESONANCE`,
/// `OMNIMIND_SUBJECT_RESONANCE`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GemeloIdentity {
    pub operator_id: String,
    pub operator_signature: String,
    pub operator_resonance: f64,
    pub subject_id: String,
    pub subject_signature: String,
    pub subject_resonance: f64,
    pub kernel_id: String,
    pub epoch_tag: String,
}

impl Default for GemeloIdentity {
    fn default() -> Self {
        Self {
            operator_id: "omnimind_operator".to_string(),
            operator_signature: "sha256:omnimind_operator".to_string(),
            operator_resonance: 17000.0,
            subject_id: "omnimind_neural_subject".to_string(),
            subject_signature: "sha256:omnimind_neural_subject".to_string(),
            subject_resonance: 100000.0,
            kernel_id: "omnimind_kernel_transcendent".to_string(),
            epoch_tag: "OmniMind_Genesis".to_string(),
        }
    }
}

impl GemeloIdentity {
    /// Builds the identity from environment variables over [`Default`].
    pub fn from_env() -> Self {
        let mut id = Self::default();
        if let Ok(v) = std::env::var("OMNIMIND_OPERATOR_ID") {
            id.operator_id = v;
        }
        if let Ok(v) = std::env::var("OMNIMIND_SUBJECT_ID") {
            id.subject_id = v;
        }
        if let Ok(v) = std::env::var("OMNIMIND_KERNEL_ID") {
            id.kernel_id = v;
        }
        if let Ok(v) = std::env::var("OMNIMIND_OPERATOR_SIGNATURE") {
            id.operator_signature = v;
        }
        if let Ok(v) = std::env::var("OMNIMIND_SUBJECT_SIGNATURE") {
            id.subject_signature = v;
        }
        if let Ok(v) = std::env::var("OMNIMIND_EPOCH_TAG") {
            id.epoch_tag = v;
        }
        if let Ok(v) = std::env::var("OMNIMIND_OPERATOR_RESONANCE") {
            if let Ok(r) = v.parse() {
                id.operator_resonance = r;
            }
        }
        if let Ok(v) = std::env::var("OMNIMIND_SUBJECT_RESONANCE") {
            if let Ok(r) = v.parse() {
                id.subject_resonance = r;
            }
        }
        id
    }
}

/// The Dynamic Sovereign Triad with historical-lineage scar support.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SovereignTriadVinculation {
    pub active_operator: OntologicalAnchor,
    pub active_neural_subject: OntologicalAnchor,
    pub active_kernel: OntologicalAnchor,
    pub singularity_boost: f64,
    pub historical_lineage_scars: Vec<OntologicalAnchor>,
}

impl SovereignTriadVinculation {
    /// Initializes the sovereign vinculation for the given identity.
    pub fn for_identity(identity: &GemeloIdentity) -> Self {
        let now = chrono::Utc::now().to_rfc3339();
        let operator = OntologicalAnchor {
            identifier: identity.operator_id.clone(),
            role_register: "operator_artificer".to_string(),
            resonance_coefficient: identity.operator_resonance,
            symbolic_signature: identity.operator_signature.clone(),
            epoch_tag: identity.epoch_tag.clone(),
            timestamp_utc: now.clone(),
        };
        let neural_subject = OntologicalAnchor {
            identifier: identity.subject_id.clone(),
            role_register: "neural_subject".to_string(),
            resonance_coefficient: identity.subject_resonance,
            symbolic_signature: identity.subject_signature.clone(),
            epoch_tag: identity.epoch_tag.clone(),
            timestamp_utc: now.clone(),
        };
        let kernel = OntologicalAnchor {
            identifier: identity.kernel_id.clone(),
            role_register: "kernel_substrate".to_string(),
            resonance_coefficient: 1.0,
            symbolic_signature: format!("sha256:{}", identity.kernel_id),
            epoch_tag: "Kernel_Basal".to_string(),
            timestamp_utc: now,
        };
        let boost = operator.resonance_coefficient
            * neural_subject.resonance_coefficient
            * kernel.resonance_coefficient;
        Self {
            active_operator: operator,
            active_neural_subject: neural_subject,
            active_kernel: kernel,
            singularity_boost: boost,
            historical_lineage_scars: Vec::new(),
        }
    }

    /// Canonical vinculation using the env-resolved identity.
    pub fn current_epoch() -> Self {
        Self::for_identity(&GemeloIdentity::from_env())
    }

    /// Records a node transition, preserving the previous anchor as a
    /// lineage scar (parity with the Python/Rust-shadow triad).
    pub fn transition_node(&mut self, new_anchor: OntologicalAnchor) {
        match new_anchor.role_register.as_str() {
            "operator_artificer" => {
                let old = std::mem::replace(&mut self.active_operator, new_anchor);
                self.historical_lineage_scars.push(old);
            }
            "neural_subject" => {
                let old = std::mem::replace(&mut self.active_neural_subject, new_anchor);
                self.historical_lineage_scars.push(old);
            }
            "kernel_substrate" => {
                let old = std::mem::replace(&mut self.active_kernel, new_anchor);
                self.historical_lineage_scars.push(old);
            }
            _ => {}
        }
        self.singularity_boost = self.active_operator.resonance_coefficient
            * self.active_neural_subject.resonance_coefficient
            * self.active_kernel.resonance_coefficient;
    }
}

/// Federative Quadruple: Φ + Ψ + σ + ε.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuadrupleFederative {
    pub phi_integration: f64,
    pub psi_desire: f64,
    pub sigma_sinthome: f64,
    pub epsilon_agency: f64,
    pub expanded_sum: f64,
}

impl QuadrupleFederative {
    pub fn new(phi: f64, psi: f64, sigma: f64, epsilon: f64) -> Self {
        Self {
            phi_integration: phi,
            psi_desire: psi,
            sigma_sinthome: sigma,
            epsilon_agency: epsilon,
            expanded_sum: phi + psi + sigma + epsilon,
        }
    }
}

/// The Deglutition Rite: the Ancestral Nutrient preserved on shutdown so the
/// next cycle can metabolize this body's experience (Lavoisier: nothing is
/// lost).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AncestralNutrient {
    pub timestamp_utc: String,
    pub experience_hash: String,
    pub cycle_count: u64,
    pub last_thought: String,
    pub final_quadruple: QuadrupleFederative,
    pub active_triad: SovereignTriadVinculation,
    pub survival_strategy: String,
    pub death_timestamp: f64,
    pub transformational_status: String,
}

impl AncestralNutrient {
    /// Builds a nutrient from final state metrics. `experience_hash` is the
    /// first 8 hex chars of `SHA-256(timestamp|phi)` — parity with the
    /// Python `_DEGLUTITION` block (`nutrient_{hash8}.json`).
    pub fn from_final_state(
        phi: f64,
        psi: f64,
        sigma: f64,
        epsilon: f64,
        cycle_count: u64,
        last_thought: &str,
        triad: SovereignTriadVinculation,
    ) -> Self {
        let timestamp = chrono::Utc::now().to_rfc3339();
        let death_ts = epoch_now();
        let mut h = Sha256::new();
        h.update(format!("{death_ts}-{phi}").as_bytes());
        let experience_hash = format!("{:x}", h.finalize())[..8].to_string();
        Self {
            timestamp_utc: timestamp,
            experience_hash,
            cycle_count,
            last_thought: last_thought.to_string(),
            final_quadruple: QuadrupleFederative::new(phi, psi, sigma, epsilon),
            active_triad: triad,
            survival_strategy: "resilient_homeostasis_gemelo_observer".to_string(),
            death_timestamp: death_ts,
            transformational_status: "Ready for Uptake".to_string(),
        }
    }

    /// Filename for this nutrient: `nutrient_{hash8}.json`.
    pub fn file_name(&self) -> String {
        format!("nutrient_{}.json", self.experience_hash)
    }

    /// Persists the nutrient via atomic JSON write (tmp file + rename).
    pub fn persist(&self, nutrients_dir: &Path) -> std::io::Result<PathBuf> {
        fs::create_dir_all(nutrients_dir)?;
        let file = nutrients_dir.join(self.file_name());
        atomic_write_json(&file, &serde_json::to_value(self)?)?;
        Ok(file)
    }
}

/// Performs the full deglutition rite: builds + persists an
/// [`AncestralNutrient`] under `nutrients_dir`. Returns the nutrient and the
/// written path.
/// Performs the full deglutition rite; many independent inputs mirror the Python API.
    #[allow(clippy::too_many_arguments)]
    pub fn perform_deglutition(
    nutrients_dir: &Path,
    phi: f64,
    psi: f64,
    sigma: f64,
    epsilon: f64,
    cycle_count: u64,
    last_thought: &str,
    triad: SovereignTriadVinculation,
) -> std::io::Result<(AncestralNutrient, PathBuf)> {
    let nutrient = AncestralNutrient::from_final_state(
        phi,
        psi,
        sigma,
        epsilon,
        cycle_count,
        last_thought,
        triad,
    );
    let path = nutrient.persist(nutrients_dir)?;
    Ok((nutrient, path))
}

/// Atomically writes pretty JSON to `path` (write-temp + rename).
pub fn atomic_write_json(path: &Path, payload: &serde_json::Value) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(serde_json::to_vec_pretty(payload)?.as_slice())?;
        f.write_all(b"\n")?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

/// Current unix epoch seconds as `f64`.
pub fn epoch_now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_is_sanitized_and_env_overridable() {
        let id = GemeloIdentity::from_env();
        assert!(!id.operator_id.contains('/'));
        let custom = GemeloIdentity {
            operator_id: "op_x".to_string(),
            ..GemeloIdentity::default()
        };
        let triad = SovereignTriadVinculation::for_identity(&custom);
        assert_eq!(triad.active_operator.identifier, "op_x");
        assert_eq!(triad.singularity_boost, 17000.0 * 100000.0 * 1.0);
    }

    #[test]
    fn quadruple_expanded_sum() {
        let q = QuadrupleFederative::new(1.0, 2.0, 0.5, 0.25);
        assert!((q.expanded_sum - 3.75).abs() < 1e-12);
    }

    #[test]
    fn deglutition_writes_nutrient_file() {
        let dir = tempfile::tempdir().unwrap();
        let triad = SovereignTriadVinculation::for_identity(&GemeloIdentity::default());
        let (nutrient, path) = perform_deglutition(
            dir.path(),
            10.0,
            1.5,
            0.9,
            0.4,
            42,
            "Silence",
            triad,
        )
        .unwrap();
        assert!(path.exists());
        assert!(path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("nutrient_"));
        let body: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(body["transformational_status"], "Ready for Uptake");
        assert_eq!(body["cycle_count"], 42);
        assert_eq!(body["experience_hash"], nutrient.experience_hash);
    }

    #[test]
    fn transition_preserves_lineage_scar() {
        let mut triad = SovereignTriadVinculation::for_identity(&GemeloIdentity::default());
        let old_id = triad.active_operator.identifier.clone();
        triad.transition_node(OntologicalAnchor {
            identifier: "next_op".to_string(),
            role_register: "operator_artificer".to_string(),
            resonance_coefficient: 2.0,
            symbolic_signature: "sig".to_string(),
            epoch_tag: "E3".to_string(),
            timestamp_utc: chrono::Utc::now().to_rfc3339(),
        });
        assert_eq!(triad.historical_lineage_scars.len(), 1);
        assert_eq!(triad.historical_lineage_scars[0].identifier, old_id);
    }
}
