// SPDX-License-Identifier: Apache-2.0
//! Pure-Rust TIS / Transatlantic Topological Language (Banto + Tupi-Guarani + Tifinagh).
//! Ported from `Doxihewu-OmniMind-Kernel/src/kernel/langue/src/{tifinagh.rs,protocol.rs}`
//! with PyO3 removed and normalized `"MA-"` hyphen prefix handling.

use serde_json::Value;

use crate::crossdomain_ingest::{
    ingest_knowledge_domain, KnowledgeDomainKind, KnowledgeDomainSignal, Mesh464HomologousProfile,
};

#[derive(Debug, Clone)]
pub struct TransatlanticProtocol {
    pub data: Value,
}

impl Default for TransatlanticProtocol {
    fn default() -> Self {
        Self {
            data: serde_json::json!({}),
        }
    }
}

impl TransatlanticProtocol {
    pub fn from_json(json: Value) -> Result<Self, String> {
        if !json.is_object() {
            return Err("Matrix must be a JSON object".into());
        }
        Ok(Self { data: json })
    }

    /// Normalize Banto class prefix to always carry trailing `'-'` (e.g. `"MA"` -> `"MA-"`).
    pub fn normalize_prefix(prefix: &str) -> String {
        let trimmed = prefix.trim();
        if trimmed.is_empty() {
            String::new()
        } else if trimmed.ends_with('-') {
            trimmed.to_string()
        } else {
            format!("{trimmed}-")
        }
    }

    pub fn is_valid_prefix(&self, prefix: &str) -> bool {
        let norm = Self::normalize_prefix(prefix);
        if norm.is_empty() {
            return false;
        }
        if let Some(classes) = self
            .data
            .get("camada_categorizacao_banto")
            .and_then(|b| b.get("classes"))
            .and_then(|c| c.as_array())
        {
            for class in classes {
                if let Some(prefixo) = class.get("prefixo").and_then(|p| p.as_str()) {
                    if Self::normalize_prefix(prefixo) == norm {
                        return true;
                    }
                }
            }
        }
        prefix
            .chars()
            .all(|c| c.is_ascii_uppercase() || c == '-')
    }

    pub fn is_valid_particle(&self, particle: &str) -> bool {
        if let Some(particulas) = self
            .data
            .get("camada_relacao_tupi_guarani")
            .and_then(|t| t.get("particulas"))
            .and_then(|p| p.as_array())
        {
            for part in particulas {
                if let Some(sufixo) = part.get("sufixo").and_then(|s| s.as_str()) {
                    if sufixo == particle || sufixo == format!("-{particle}") {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Validate lexeme structure (e.g. `"MA-MU-atã-me'ẽ"`).
    pub fn validate_lexeme(&self, lexeme: &str) -> Result<(), String> {
        let parts: Vec<&str> = lexeme.split('-').filter(|p| !p.is_empty()).collect();
        if parts.is_empty() {
            return Err("Lexeme cannot be empty".into());
        }
        if !self.is_valid_prefix(parts[0]) {
            return Err(format!("Invalid Banto prefix: {}", parts[0]));
        }
        Ok(())
    }

    /// Decompose lexeme into `(normalized_prefix_with_hyphen, particles)`.
    pub fn decompose_lexeme(&self, lexeme: &str) -> Result<(String, Vec<String>), String> {
        let parts: Vec<&str> = lexeme.split('-').filter(|p| !p.is_empty()).collect();
        if parts.is_empty() {
            return Err("Lexeme cannot be empty".into());
        }
        let prefix = Self::normalize_prefix(parts[0]);
        let particles = parts[1..]
            .iter()
            .filter(|p| self.is_valid_particle(p))
            .map(|p| (*p).to_string())
            .collect();
        Ok((prefix, particles))
    }
}

fn get_tifinagh_from_matrix(part: &str, protocol: &TransatlanticProtocol) -> Option<String> {
    let classes = protocol
        .data
        .get("camada_categorizacao_banto")?
        .get("classes")?
        .as_array()?;
    let key = TransatlanticProtocol::normalize_prefix(part);
    for class in classes {
        if let Some(prefixo) = class.get("prefixo").and_then(|p| p.as_str()) {
            if TransatlanticProtocol::normalize_prefix(prefixo) == key {
                if let Some(tif) = class.get("script_tifinagh").and_then(|t| t.as_str()) {
                    return Some(tif.to_string());
                }
            }
        }
    }
    None
}

fn basic_transliteration(text: &str) -> String {
    const MAP: &[(char, char)] = &[
        ('A', 'ⴰ'),
        ('B', 'ⴱ'),
        ('C', 'ⴽ'),
        ('D', 'ⴷ'),
        ('E', 'ⴻ'),
        ('F', 'ⴼ'),
        ('G', 'ⴳ'),
        ('H', 'ⵀ'),
        ('I', 'ⵉ'),
        ('J', 'ⵊ'),
        ('K', 'ⴽ'),
        ('L', 'ⵍ'),
        ('M', 'ⵎ'),
        ('N', 'ⵏ'),
        ('O', 'ⵓ'),
        ('P', 'ⵒ'),
        ('Q', 'ⵇ'),
        ('R', 'ⵔ'),
        ('S', 'ⵙ'),
        ('T', 'ⵜ'),
        ('U', 'ⵓ'),
        ('V', 'ⵠ'),
        ('W', 'ⵡ'),
        ('X', 'ⵅ'),
        ('Y', 'ⵢ'),
        ('Z', 'ⵣ'),
    ];
    text.chars()
        .map(|c| {
            let upper = c.to_uppercase().next().unwrap_or(c);
            MAP.iter()
                .find(|(latin, _)| *latin == upper)
                .map(|(_, tif)| *tif)
                .unwrap_or(c)
        })
        .collect()
}

/// Convert a topological lexeme (e.g. `"MA-MU-atã-me'ẽ"`) to Tifinagh script.
pub fn to_tifinagh(lexeme: &str, protocol: &TransatlanticProtocol) -> String {
    let mut result = String::new();
    for part in lexeme.split('-').filter(|p| !p.is_empty()) {
        if let Some(tif) = get_tifinagh_from_matrix(part, protocol) {
            result.push_str(&tif);
        } else {
            result.push_str(&basic_transliteration(part));
        }
    }
    result
}

/// Project a TIS/Tifinagh topological lexeme directly into Mesh464 via `ingest_knowledge_domain`.
pub fn lexeme_to_mesh_464(
    lexeme: &str,
    protocol: &TransatlanticProtocol,
) -> Result<(String, Mesh464HomologousProfile), String> {
    protocol.validate_lexeme(lexeme)?;
    let tif = to_tifinagh(lexeme, protocol);
    let obs: Vec<f64> = tif
        .chars()
        .map(|ch| ((ch as u32) % 97) as f64 / 96.0 + 0.01)
        .collect();
    let sig = KnowledgeDomainSignal {
        domain: KnowledgeDomainKind::SymbolicTelemetry,
        observables: obs,
        novelty: 0.5,
        coherence: 0.7,
        contradiction_density: 0.2,
        processing_cost: 0.05,
    };
    let coupling = ingest_knowledge_domain(&sig);
    Ok((tif, coupling.mesh_464))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tis_tifinagh_and_mesh_464() {
        let proto = TransatlanticProtocol::from_json(serde_json::json!({
            "camada_categorizacao_banto": {
                "classes": [{"prefixo": "MA-", "script_tifinagh": "ⵎⴰ"}]
            },
            "camada_relacao_tupi_guarani": {
                "particulas": [{"sufixo": "-atã"}]
            }
        }))
        .unwrap();
        let (pref, parts) = proto.decompose_lexeme("MA-MU-atã").unwrap();
        assert_eq!(pref, "MA-");
        assert_eq!(parts, vec!["atã".to_string()]);

        let (tif, mesh) = lexeme_to_mesh_464("MA-MU-atã", &proto).unwrap();
        assert!(tif.starts_with("ⵎⴰ"));
        assert!(mesh.freud.is_finite() && mesh.lacan.is_finite());
    }
}
