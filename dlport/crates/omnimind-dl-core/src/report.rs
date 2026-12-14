use crate::check::Check;
use crate::error::DlError;
use crate::error::Epistemic;
use crate::provenance::Provenance;

#[derive(Debug, Clone)]
pub struct Report<T> {
    pub value: Option<T>,
    pub epistemic: Epistemic,
    pub provenance: Provenance,
    pub checks: Vec<Check>,
}

impl<T> Report<T> {
    pub fn measured(value: T, provenance: Provenance, n: usize) -> Self {
        Self {
            value: Some(value),
            epistemic: Epistemic::Measured { n },
            provenance,
            checks: Vec::new(),
        }
    }

    pub fn blocked(epistemic: Epistemic, provenance: Provenance) -> Self {
        Self {
            value: None,
            epistemic,
            provenance,
            checks: Vec::new(),
        }
    }

    /// Única porta para uso em alegação. Recusa sintético e qualquer estado != Measured.
    pub fn observed(&self) -> Result<&T, DlError> {
        if self.provenance.synthetic {
            return Err(DlError::SyntheticNotAllowed);
        }
        match &self.epistemic {
            Epistemic::Measured { n } => self.value.as_ref().ok_or(DlError::InsufficientData {
                observed: *n,
                required: *n,
                reason: "value absent despite Measured",
            }),
            other => Err(DlError::from_epistemic(other)),
        }
    }
}
