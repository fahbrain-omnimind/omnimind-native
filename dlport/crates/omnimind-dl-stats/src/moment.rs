use omnimind_dl_core::error::DlError;

#[derive(Debug, Clone)]
pub struct MomentEstimate {
    pub shape: f64,
    pub rate: f64,
}

/// Paper 12: method-of-moments estimator (not MLE).
/// Returns `DlError::Unsupported` until Eqs. (6)-(8) from the source are transcribed with hash verification.
pub fn gamma_poisson_moments(
    _counts: &[u64],
    _grouping: Option<&[u64]>,
) -> Result<MomentEstimate, DlError> {
    Err(DlError::Unsupported(
        "gamma_poisson_moments requires verified Eq.(6)-(8) transcription",
    ))
}
