#[derive(Debug, Clone, PartialEq)]
pub enum DegenerateReason {
    SingleClass,
    ZeroVariance,
    EmptyAfterFilter,
    NonFiniteInput,
    SingularSystem,
}

#[derive(Debug, Clone, PartialEq)]
pub enum NotIdentifiableReason {
    WeibullNegativeDomain,
    NoScaleMetadata,
    SourceNotReconstructed(&'static str),
    RankDeficientDesign,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Epistemic {
    Measured {
        n: usize,
    },
    Insufficient {
        observed: usize,
        required: usize,
        reason: &'static str,
    },
    Degenerate(DegenerateReason),
    NotIdentifiable(NotIdentifiableReason),
    NonConvergent {
        iterations: usize,
        residual: f64,
    },
    ContradictsSource {
        field: &'static str,
        source: &'static str,
    },
    NotReconstructed {
        artifact: &'static str,
    },
}

#[derive(Debug)]
pub enum DlError {
    InvalidInput {
        field: &'static str,
        reason: &'static str,
    },
    InsufficientData {
        observed: usize,
        required: usize,
        reason: &'static str,
    },
    Degenerate(DegenerateReason),
    NotIdentifiable(NotIdentifiableReason),
    NonConvergence {
        iterations: usize,
        residual: f64,
    },
    NotReconstructed { artifact: &'static str },
    ContradictsSource {
        field: &'static str,
        source: &'static str,
    },
    Artifact(String),
    SyntheticNotAllowed,
    Unsupported(&'static str),
    Io(std::io::Error),
    Json(serde_json::Error),
}

impl std::fmt::Display for DlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DlError::InvalidInput { field, reason } => {
                write!(f, "entrada inválida em {}: {}", field, reason)
            }
            DlError::InsufficientData {
                observed,
                required,
                reason,
            } => write!(
                f,
                "dados insuficientes: {} observados, {} requeridos ({})",
                observed, required, reason
            ),
            DlError::Degenerate(reason) => write!(f, "degenerescência: {:?}", reason),
            DlError::NotIdentifiable(reason) => write!(f, "não identificável: {:?}", reason),
            DlError::NonConvergence {
                iterations,
                residual,
            } => write!(
                f,
                "sem convergência após {} iterações (resíduo {:.3e})",
                iterations, residual
            ),
            DlError::NotReconstructed { artifact } => {
                write!(f, "artefato não reconstruído: {}", artifact)
            }
            DlError::ContradictsSource { field, source } => {
                write!(f, "contradição com a fonte: {} ({})", field, source)
            }
            DlError::Artifact(artifact) => write!(f, "artefato ausente/ilegível: {}", artifact),
            DlError::SyntheticNotAllowed => {
                write!(f, "dados sintéticos não permitidos para alegação observada")
            }
            DlError::Unsupported(field) => write!(f, "recurso não implementado: {}", field),
            DlError::Io(err) => write!(f, "erro de E/S: {}", err),
            DlError::Json(err) => write!(f, "erro JSON: {}", err),
        }
    }
}

impl std::error::Error for DlError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            DlError::Io(err) => Some(err),
            DlError::Json(err) => Some(err),
            _ => None,
        }
    }
}

impl DlError {
    pub fn from_epistemic(e: &Epistemic) -> DlError {
        match e {
            Epistemic::Measured { .. } => DlError::InvalidInput {
                field: "epistemic",
                reason: "measured epistemic does not produce error",
            },
            Epistemic::Insufficient {
                observed,
                required,
                reason,
            } => DlError::InsufficientData {
                observed: *observed,
                required: *required,
                reason,
            },
            Epistemic::Degenerate(r) => DlError::Degenerate(r.clone()),
            Epistemic::NotIdentifiable(r) => DlError::NotIdentifiable(r.clone()),
            Epistemic::NonConvergent {
                iterations,
                residual,
            } => DlError::NonConvergence {
                iterations: *iterations,
                residual: *residual,
            },
            Epistemic::ContradictsSource { field, source } => {
                DlError::ContradictsSource { field, source }
            }
            Epistemic::NotReconstructed { artifact } => DlError::NotReconstructed { artifact },
        }
    }
}
