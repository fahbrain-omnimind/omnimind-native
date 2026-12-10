// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Vector-space registry and declared bridges between heterogeneous spaces.
//!
//! Motivation (see `estudos/sinteses/VAGUS_GLIA_VECTOR_COUPLING_GAP_20261209.md`
//! and `HOMOLOGY_DATASET_CONTRACT_20261209.md`): equal dimensionality does not
//! imply commensurability. The same 384D width can host orthogonal spaces
//! (cross-space cosine ≈ 0), so comparing or concatenating them silently
//! produces meaningless neighbours.
//!
//! This module makes the contract explicit:
//! - every vector belongs to a [`VectorSpace`] with modality, provenance and
//!   calibration status;
//! - cosine is only computed inside one space (`cosine_same_space`);
//! - cross-space mapping requires a [`DeclaredBridge`] that is either validated
//!   (and natively implemented) or stays in **shadow** mode — it never silently
//!   fabricates a mapping.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What the vector dimension represents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Modality {
    /// Geometry/anatomy/sequence coordinates (MRI, genomic bins, connectome).
    Structural,
    /// Time series/signals (EEG bands, fMRI poles, functional connectivity).
    Functional,
    /// Learned text/image embeddings (MiniLM 384D, etc.).
    Embedding,
    /// Explicitly mixed.
    Mixed,
}

/// How the values were obtained.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProvenanceClass {
    /// Directly measured.
    Measured,
    /// Derived by a declared symbolic rule.
    SymbolicRule,
    /// Produced by a simulation.
    Simulated,
    /// Derived from a public dataset (bridge embedding, e.g. MiniLM).
    DerivedFromPublicDataset,
}

/// Calibration state of a space or bridge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CalibrationStatus {
    /// No calibration; usable only inside its own space.
    Uncalibrated,
    /// Documented/measured but not independently validated; bridges stay in shadow.
    Declared,
    /// Independently validated; bridges may be applied.
    Validated,
}

/// One vector space with provenance and join keys.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VectorSpace {
    pub id: String,
    pub dim: usize,
    pub modality: Modality,
    pub provenance: ProvenanceClass,
    pub calibration: CalibrationStatus,
    /// Join keys required by this space (e.g. `subject_id`, `modality`,
    /// `atlas_space`, `chr+bin`).
    pub join_keys: Vec<String>,
    pub license: Option<String>,
}

/// Registry errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    Duplicate(String),
    NotFound(String),
    DimensionMismatch {
        space: String,
        expected: usize,
        got: usize,
    },
    NotComparable(String),
}

impl std::fmt::Display for RegistryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Duplicate(id) => write!(f, "space already registered: {id}"),
            Self::NotFound(id) => write!(f, "space not found: {id}"),
            Self::DimensionMismatch {
                space,
                expected,
                got,
            } => {
                write!(f, "space {space}: expected dim {expected}, got {got}")
            }
            Self::NotComparable(reason) => write!(f, "not comparable: {reason}"),
        }
    }
}

impl std::error::Error for RegistryError {}

/// Registry of known vector spaces.
#[derive(Debug, Clone, Default)]
pub struct SpaceRegistry {
    spaces: BTreeMap<String, VectorSpace>,
}

impl SpaceRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, space: VectorSpace) -> Result<(), RegistryError> {
        if self.spaces.contains_key(&space.id) {
            return Err(RegistryError::Duplicate(space.id));
        }
        self.spaces.insert(space.id.clone(), space);
        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<&VectorSpace, RegistryError> {
        self.spaces
            .get(id)
            .ok_or_else(|| RegistryError::NotFound(id.into()))
    }

    pub fn len(&self) -> usize {
        self.spaces.len()
    }

    pub fn is_empty(&self) -> bool {
        self.spaces.is_empty()
    }

    /// Cosine similarity **inside one space only**.
    ///
    /// Rejects missing spaces, dimension mismatches and zero-norm inputs.
    /// Cross-space comparison is deliberately impossible here: use a
    /// [`DeclaredBridge`] instead.
    pub fn cosine_same_space(
        &self,
        space_id: &str,
        a: &[f64],
        b: &[f64],
    ) -> Result<f64, RegistryError> {
        let space = self.get(space_id)?;
        if a.len() != space.dim {
            return Err(RegistryError::DimensionMismatch {
                space: space_id.into(),
                expected: space.dim,
                got: a.len(),
            });
        }
        if b.len() != space.dim {
            return Err(RegistryError::DimensionMismatch {
                space: space_id.into(),
                expected: space.dim,
                got: b.len(),
            });
        }
        let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
        let na = a.iter().map(|x| x * x).sum::<f64>().sqrt();
        let nb = b.iter().map(|x| x * x).sum::<f64>().sqrt();
        if na <= 1e-12 || nb <= 1e-12 {
            return Err(RegistryError::NotComparable("zero-norm vector".into()));
        }
        Ok(dot / (na * nb))
    }
}

/// Registers the real, currently known spaces with their modalities, join keys
/// and provenance. All are `Declared` (documented, not validated for
/// cross-space mapping): bridges between them stay in shadow until calibrated.
///
/// Dimensions/rows come from the HF parquet audit
/// (`estudos/sinteses/HOMOLOGY_DATASET_CONTRACT_20261209.md`); the acervo space
/// is private and carries no license grant.
pub fn default_registry() -> SpaceRegistry {
    let mut registry = SpaceRegistry::new();
    let spaces = [
        VectorSpace {
            id: "fmri_percimag_poles10".into(),
            dim: 10,
            modality: Modality::Functional,
            provenance: ProvenanceClass::DerivedFromPublicDataset,
            calibration: CalibrationStatus::Declared,
            join_keys: vec![
                "subject".into(),
                "condition".into(),
                "run_id".into(),
                "tr".into(),
            ],
            license: Some("fabricioslv/omnimind-fmri-percimag-parquets (HF, public)".into()),
        },
        VectorSpace {
            id: "rem_eeg_bands14".into(),
            dim: 14,
            modality: Modality::Functional,
            provenance: ProvenanceClass::DerivedFromPublicDataset,
            calibration: CalibrationStatus::Declared,
            join_keys: vec!["subject".into(), "t_sec".into(), "state_code".into()],
            license: Some("fabricioslv/omnimind-rem-eeg-parquets (HF, public)".into()),
        },
        VectorSpace {
            id: "brain_mri_slice18".into(),
            dim: 18,
            modality: Modality::Structural,
            provenance: ProvenanceClass::DerivedFromPublicDataset,
            calibration: CalibrationStatus::Declared,
            join_keys: vec!["rel_path".into(), "axis".into(), "slice_idx".into()],
            license: Some("fabricioslv/omnimind-brain-mri-250um-parquets (HF, public)".into()),
        },
        VectorSpace {
            id: "minilm_embed384".into(),
            dim: 384,
            modality: Modality::Embedding,
            provenance: ProvenanceClass::DerivedFromPublicDataset,
            calibration: CalibrationStatus::Declared,
            join_keys: vec!["doc_id".into(), "chunk_seq".into()],
            license: Some("MiniLM-L6-v2 embeddings (public model)".into()),
        },
        VectorSpace {
            id: "nanocarrier_features212".into(),
            dim: 212,
            modality: Modality::Mixed,
            provenance: ProvenanceClass::DerivedFromPublicDataset,
            calibration: CalibrationStatus::Declared,
            join_keys: vec!["source_table".into(), "compound_id".into()],
            license: Some("fabricioslv/omnimind-nanocarrier-parquets (HF, public)".into()),
        },
        VectorSpace {
            id: "acervo_text384".into(),
            dim: 384,
            modality: Modality::Embedding,
            provenance: ProvenanceClass::DerivedFromPublicDataset,
            calibration: CalibrationStatus::Declared,
            join_keys: vec!["doc_id".into(), "pagina".into(), "chunk_seq".into()],
            // Private corpus: metadata only; no redistribution grant.
            license: Some("private acervo — metadata only".into()),
        },
    ];
    for space in spaces {
        registry
            .register(space)
            .expect("default registry ids must be unique");
    }
    registry
}

/// How a bridge maps `from` space coordinates to `to` space coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BridgeMethod {
    /// Identity: only valid between the same space id (or an exact alias).
    SameEncoder,
    /// Lookup in a canonical table (not implemented natively yet).
    CanonicalTable,
    /// Linear map with weights `[from.dim][to.dim]`.
    SupervisedLinear,
    /// Canonical correlation alignment (not implemented natively yet).
    Cca,
    /// Graph/topology alignment (not implemented natively yet).
    GraphAlignment,
}

/// Declared bridge between two spaces.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeclaredBridge {
    pub from: String,
    pub to: String,
    pub method: BridgeMethod,
    pub calibration: CalibrationStatus,
    /// Row-major `[from.dim][to.dim]` weights for [`BridgeMethod::SupervisedLinear`].
    pub weights: Option<Vec<Vec<f64>>>,
    pub note: String,
}

/// Result of attempting a bridge projection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum BridgeOutcome {
    /// Bridge is validated and implemented; mapped vector.
    Applied(Vec<f64>),
    /// Bridge is not validated (or method not natively implemented): no vector
    /// is fabricated, only the reason is reported.
    Shadow { reason: String },
    /// Contract violation (unknown space, bad dimensions, bad weights).
    Rejected { reason: String },
}

impl SpaceRegistry {
    /// Applies a declared bridge to `input` (from `bridge.from` space).
    ///
    /// - Unknown spaces, dimension mismatches and malformed weights are rejected.
    /// - Non-validated bridges and not-yet-implemented methods return
    ///   [`BridgeOutcome::Shadow`] — never an invented vector.
    /// - `SupervisedLinear` with validated calibration and proper weights is the
    ///   only method that produces [`BridgeOutcome::Applied`] today.
    pub fn project(&self, bridge: &DeclaredBridge, input: &[f64]) -> BridgeOutcome {
        let from = match self.get(&bridge.from) {
            Ok(s) => s,
            Err(e) => {
                return BridgeOutcome::Rejected {
                    reason: e.to_string(),
                }
            }
        };
        let to = match self.get(&bridge.to) {
            Ok(s) => s,
            Err(e) => {
                return BridgeOutcome::Rejected {
                    reason: e.to_string(),
                }
            }
        };
        if input.len() != from.dim {
            return BridgeOutcome::Rejected {
                reason: format!(
                    "input dim {} does not match space {} dim {}",
                    input.len(),
                    from.id,
                    from.dim
                ),
            };
        }
        if bridge.calibration != CalibrationStatus::Validated {
            return BridgeOutcome::Shadow {
                reason: format!(
                    "bridge {}→{} is {:?}, not validated",
                    bridge.from, bridge.to, bridge.calibration
                ),
            };
        }
        match bridge.method {
            BridgeMethod::SameEncoder => {
                if bridge.from != bridge.to {
                    return BridgeOutcome::Rejected {
                        reason: "SameEncoder bridge requires from == to".into(),
                    };
                }
                if from.dim != to.dim {
                    return BridgeOutcome::Rejected {
                        reason: "SameEncoder spaces disagree on dim".into(),
                    };
                }
                BridgeOutcome::Applied(input.to_vec())
            }
            BridgeMethod::SupervisedLinear => {
                let Some(weights) = &bridge.weights else {
                    return BridgeOutcome::Rejected {
                        reason: "SupervisedLinear bridge without weights".into(),
                    };
                };
                if weights.len() != from.dim || weights.iter().any(|r| r.len() != to.dim) {
                    return BridgeOutcome::Rejected {
                        reason: format!(
                            "weights must be [{}][{}], got [{}][{}]",
                            from.dim,
                            to.dim,
                            weights.len(),
                            weights.first().map(|r| r.len()).unwrap_or(0)
                        ),
                    };
                }
                let mut out = vec![0.0f64; to.dim];
                for (i, x) in input.iter().enumerate() {
                    for (j, w) in weights[i].iter().enumerate() {
                        out[j] += x * w;
                    }
                }
                BridgeOutcome::Applied(out)
            }
            BridgeMethod::CanonicalTable | BridgeMethod::Cca | BridgeMethod::GraphAlignment => {
                BridgeOutcome::Shadow {
                    reason: format!(
                        "method {:?} validated but not implemented natively yet",
                        bridge.method
                    ),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn space(id: &str, dim: usize, modality: Modality) -> VectorSpace {
        VectorSpace {
            id: id.into(),
            dim,
            modality,
            provenance: ProvenanceClass::Measured,
            calibration: CalibrationStatus::Validated,
            join_keys: vec!["subject_id".into()],
            license: None,
        }
    }

    #[test]
    fn test_default_registry_spaces() {
        let reg = default_registry();
        assert_eq!(reg.len(), 6);
        let fmri = reg.get("fmri_percimag_poles10").unwrap();
        assert_eq!(fmri.dim, 10);
        assert_eq!(fmri.modality, Modality::Functional);
        assert_eq!(fmri.calibration, CalibrationStatus::Declared);
        assert_eq!(reg.get("minilm_embed384").unwrap().dim, 384);
        assert_eq!(
            reg.get("brain_mri_slice18").unwrap().modality,
            Modality::Structural
        );
        // Same width does not imply same space: two 384D spaces coexist.
        assert_eq!(reg.get("acervo_text384").unwrap().dim, 384);
    }

    #[test]
    fn test_register_and_lookup() {
        let mut reg = SpaceRegistry::new();
        reg.register(space("fmri_poles", 10, Modality::Functional))
            .unwrap();
        assert_eq!(reg.len(), 1);
        assert!(reg
            .register(space("fmri_poles", 10, Modality::Functional))
            .is_err());
        assert!(reg.get("missing").is_err());
        assert_eq!(reg.get("fmri_poles").unwrap().dim, 10);
    }

    #[test]
    fn test_cosine_same_space_and_rejections() {
        let mut reg = SpaceRegistry::new();
        reg.register(space("a", 3, Modality::Embedding)).unwrap();
        reg.register(space("b", 3, Modality::Embedding)).unwrap();
        let cos = reg
            .cosine_same_space("a", &[1.0, 0.0, 0.0], &[1.0, 0.0, 0.0])
            .unwrap();
        assert!((cos - 1.0).abs() < 1e-12);
        // Same width, different space: cosine must be requested per space.
        assert!(reg
            .cosine_same_space("a", &[1.0, 0.0], &[1.0, 0.0])
            .is_err());
        assert!(matches!(
            reg.cosine_same_space("a", &[0.0, 0.0, 0.0], &[1.0, 0.0, 0.0]),
            Err(RegistryError::NotComparable(_))
        ));
    }

    #[test]
    fn test_uncalibrated_bridge_is_shadow() {
        let mut reg = SpaceRegistry::new();
        reg.register(space("embed384", 384, Modality::Embedding))
            .unwrap();
        reg.register(space("poles10", 10, Modality::Functional))
            .unwrap();
        let bridge = DeclaredBridge {
            from: "embed384".into(),
            to: "poles10".into(),
            method: BridgeMethod::SupervisedLinear,
            calibration: CalibrationStatus::Declared,
            weights: None,
            note: "declared but not validated".into(),
        };
        match reg.project(&bridge, &vec![0.1; 384]) {
            BridgeOutcome::Shadow { reason } => assert!(reason.contains("not validated")),
            other => panic!("expected shadow, got {other:?}"),
        }
    }

    #[test]
    fn test_validated_supervised_linear_applied() {
        let mut reg = SpaceRegistry::new();
        reg.register(space("src2", 2, Modality::Structural))
            .unwrap();
        reg.register(space("dst3", 3, Modality::Functional))
            .unwrap();
        let bridge = DeclaredBridge {
            from: "src2".into(),
            to: "dst3".into(),
            method: BridgeMethod::SupervisedLinear,
            calibration: CalibrationStatus::Validated,
            weights: Some(vec![vec![1.0, 0.0, 0.0], vec![0.0, 2.0, 0.5]]),
            note: "unit weights".into(),
        };
        match reg.project(&bridge, &[3.0, 4.0]) {
            BridgeOutcome::Applied(v) => {
                assert_eq!(v, vec![3.0, 8.0, 2.0]);
            }
            other => panic!("expected applied, got {other:?}"),
        }
    }

    #[test]
    fn test_validated_unimplemented_method_is_shadow() {
        let mut reg = SpaceRegistry::new();
        reg.register(space("s", 2, Modality::Structural)).unwrap();
        reg.register(space("f", 2, Modality::Functional)).unwrap();
        let bridge = DeclaredBridge {
            from: "s".into(),
            to: "f".into(),
            method: BridgeMethod::Cca,
            calibration: CalibrationStatus::Validated,
            weights: None,
            note: "cca validated elsewhere".into(),
        };
        assert!(matches!(
            reg.project(&bridge, &[1.0, 2.0]),
            BridgeOutcome::Shadow { .. }
        ));
    }

    #[test]
    fn test_bridge_rejections() {
        let mut reg = SpaceRegistry::new();
        reg.register(space("a", 2, Modality::Structural)).unwrap();
        reg.register(space("b", 3, Modality::Functional)).unwrap();
        // Unknown target space.
        let unknown = DeclaredBridge {
            from: "a".into(),
            to: "zzz".into(),
            method: BridgeMethod::SameEncoder,
            calibration: CalibrationStatus::Validated,
            weights: None,
            note: String::new(),
        };
        assert!(matches!(
            reg.project(&unknown, &[1.0, 2.0]),
            BridgeOutcome::Rejected { .. }
        ));
        // Wrong input dim.
        let bad_dim = DeclaredBridge {
            from: "a".into(),
            to: "b".into(),
            method: BridgeMethod::SupervisedLinear,
            calibration: CalibrationStatus::Validated,
            weights: Some(vec![vec![1.0, 0.0, 0.0], vec![0.0, 1.0, 0.0]]),
            note: String::new(),
        };
        assert!(matches!(
            reg.project(&bad_dim, &[1.0]),
            BridgeOutcome::Rejected { .. }
        ));
        // SameEncoder across different spaces.
        let cross = DeclaredBridge {
            from: "a".into(),
            to: "b".into(),
            method: BridgeMethod::SameEncoder,
            calibration: CalibrationStatus::Validated,
            weights: None,
            note: String::new(),
        };
        assert!(matches!(
            reg.project(&cross, &[1.0, 2.0]),
            BridgeOutcome::Rejected { .. }
        ));
        // Malformed weights.
        let bad_w = DeclaredBridge {
            from: "a".into(),
            to: "b".into(),
            method: BridgeMethod::SupervisedLinear,
            calibration: CalibrationStatus::Validated,
            weights: Some(vec![vec![1.0]]),
            note: String::new(),
        };
        assert!(matches!(
            reg.project(&bad_w, &[1.0, 2.0]),
            BridgeOutcome::Rejected { .. }
        ));
    }
}
