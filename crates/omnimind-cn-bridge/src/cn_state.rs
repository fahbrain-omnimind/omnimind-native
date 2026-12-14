// SPDX-License-Identifier: Apache-2.0
//! Estado e classificador de 5 regimes da ponte CN-Bridge com histerese e guardrails termicos.

use serde::{Deserialize, Serialize};

/// Cinco regimes operacionais do CN-Bridge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CnRegime {
    CnCoherent,
    CnLowEntanglement,
    CnAmbiguous,
    CnT2Degraded,
    CnDecoherent,
}

impl CnRegime {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CnCoherent => "cn_coherent",
            Self::CnLowEntanglement => "cn_low_entanglement",
            Self::CnAmbiguous => "cn_ambiguous",
            Self::CnT2Degraded => "cn_t2_degraded",
            Self::CnDecoherent => "cn_decoherent",
        }
    }
}

/// Estado emitido pelo ciclo CN-Bridge (apenas estado; decisao de stance cabe ao integration-loop).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CnState {
    pub cycle: u64,
    pub regime: CnRegime,
    pub decoherence_factor: f64,
    pub concurrence: f64,
    pub t1_ms: f64,
    pub t2_ms: f64,
    pub impingement: f64,
    pub epsilon: f64,
    pub qbf_bias: f64,
    pub wave_theta: f64,
    pub symbolic_rigidity: f64,
    pub sovereign_threshold: f64,
    pub reduced_load: bool,
    pub safe_mode: bool,
    pub force_local_qsim: bool,
}

/// Classifica o regime com base em decoerencia, concorrência, temperatura e nao-finitos.
pub fn classify_regime(
    decoherence_factor: f64,
    concurrence: f64,
    temp_c: f64,
    impingement: f64,
) -> (CnRegime, bool, bool) {
    let all_finite = decoherence_factor.is_finite()
        && concurrence.is_finite()
        && temp_c.is_finite()
        && impingement.is_finite();
    if !all_finite {
        return (CnRegime::CnDecoherent, true, true);
    }
    let force_local_qsim = temp_c >= 70.0;
    if (74.0..=76.5).contains(&temp_c) || decoherence_factor < 0.35 || impingement >= 0.85 {
        return (CnRegime::CnT2Degraded, false, force_local_qsim);
    }
    if decoherence_factor < 0.20 || concurrence < 0.05 {
        return (CnRegime::CnDecoherent, false, force_local_qsim);
    }
    if concurrence >= 0.70 && decoherence_factor >= 0.70 {
        return (CnRegime::CnCoherent, false, force_local_qsim);
    }
    if concurrence < 0.35 {
        return (CnRegime::CnLowEntanglement, false, force_local_qsim);
    }
    (CnRegime::CnAmbiguous, false, force_local_qsim)
}
