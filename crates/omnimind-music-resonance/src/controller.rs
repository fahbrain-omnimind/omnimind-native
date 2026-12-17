use crate::types::*;
use serde::{Deserialize, Serialize};

const ALPHA_FLOOR: f64 = 0.003;
const ALPHA_CEILING: f64 = 0.025;
const BASE_ALPHA_MAX: f64 = 0.25;

const THRESHOLD_AJUDA: f64 = 0.08;
const THRESHOLD_ATRAPALHA: f64 = -0.18;

const CHI_EFF_WEIGHT: f64 = 0.3;
const PR_TRAJ_WEIGHT: f64 = 0.2;
const SVD_ENTROPY_WEIGHT: f64 = 0.15;
const IPR_WEIGHT: f64 = 0.1;
const UNIQUE_RATIO_WEIGHT: f64 = 0.15;
const CONTRACT_DRIFT_WEIGHT: f64 = 0.1;

fn coerce_or(value: f64, default: f64) -> f64 {
    if value == 0.0 { default } else { value }
}

pub fn art_vigilance(uniq: f64, b_uniq: Option<f64>, config: &ArtVigilanceConfig) -> bool {
    if config.degenerate_flag {
        return true;
    }
    
    match b_uniq {
        None => uniq < config.rho,
        Some(b) => {
            let threshold = b * (1.0 - (1.0 - config.rho) * 0.45);
            uniq < threshold
        }
    }
}

pub fn evaluate_endogenous_feedback(current: &Telemetry, baseline: Option<&Telemetry>) -> Feedback {
    let baseline = match baseline {
        Some(b) => b,
        None => {
            return Feedback {
                verdict: Verdict::Neutro,
                resonance_score: 0.0,
                reason: "baseline_missing".to_string(),
                ..Default::default()
            };
        }
    };
    
    let chi_eff_base = coerce_or(baseline.chi_eff_mean, 1.0);
    let pr_traj_base = coerce_or(baseline.pr_traj, 1.0);
    let svd_entropy_base = coerce_or(baseline.svd_entropy_mean, 1.0);
    let ipr_base = coerce_or(baseline.ipr_mean, 1.0);
    let unique_base = coerce_or(baseline.unique_ratio, 1.0);
    let contract_drift_base = baseline.contract_drift;
    
    let delta_chi_eff = (current.chi_eff_mean - chi_eff_base) / chi_eff_base.max(1e-9);
    let delta_pr_traj = (current.pr_traj - pr_traj_base) / pr_traj_base.max(1e-9);
    let delta_svd_entropy = (current.svd_entropy_mean - svd_entropy_base) / svd_entropy_base.max(1e-9);
    let delta_ipr = (current.ipr_mean - ipr_base) / ipr_base.max(1e-9);
    let delta_unique_ratio = (current.unique_ratio - unique_base) / unique_base.max(1e-9);
    let delta_contract_drift = current.contract_drift - contract_drift_base;
    
    let resonance_score = CHI_EFF_WEIGHT * delta_chi_eff
        + PR_TRAJ_WEIGHT * delta_pr_traj
        + SVD_ENTROPY_WEIGHT * delta_svd_entropy
        + IPR_WEIGHT * delta_ipr
        + UNIQUE_RATIO_WEIGHT * delta_unique_ratio
        + CONTRACT_DRIFT_WEIGHT * (-delta_contract_drift);
    
    let verdict = if resonance_score > THRESHOLD_AJUDA {
        Verdict::Ajuda
    } else if resonance_score < THRESHOLD_ATRAPALHA {
        Verdict::Atrapalha
    } else {
        Verdict::Neutro
    };
    
    let reason = match verdict {
        Verdict::Ajuda => "relative_richness",
        Verdict::Atrapalha => "relative_poverty",
        Verdict::Neutro => "within_bounds",
    }.to_string();
    
    let art_flag = art_vigilance(current.unique_ratio, None, &ArtVigilanceConfig::default());
    
    Feedback {
        verdict,
        resonance_score,
        reason,
        delta_attn_entropy: delta_svd_entropy,
        delta_chi_eff,
        delta_pr_traj,
        delta_contract_drift,
        delta_unique_ratio,
        art_vigilance_flag: art_flag,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct F3Controller {
    alpha: f64,
    base_alpha: f64,
}

impl F3Controller {
    pub fn new(config: F3ControllerConfig) -> Self {
        let base_alpha = config.base_alpha.clamp(0.0, BASE_ALPHA_MAX);
        let alpha = config.alpha.clamp(ALPHA_FLOOR, ALPHA_CEILING);
        Self { alpha, base_alpha }
    }
    
    pub fn alpha(&self) -> f64 {
        self.alpha
    }
    
    pub fn base_alpha(&self) -> f64 {
        self.base_alpha
    }
    
    pub fn step(&mut self, feedback: &Feedback) {
        match feedback.verdict {
            Verdict::Ajuda => {
                self.alpha = (self.alpha * 1.1).min(ALPHA_CEILING).max(self.base_alpha);
            }
            Verdict::Atrapalha => {
                self.alpha = (self.alpha * 0.65).max(ALPHA_FLOOR);
            }
            Verdict::Neutro => {
                self.alpha = (self.alpha * 1.1).max(self.base_alpha).min(ALPHA_CEILING);
            }
        }
    }
    
    pub fn serialize(&self) -> F3ControllerState {
        F3ControllerState {
            alpha: self.alpha,
            base_alpha: self.base_alpha,
        }
    }
    
    pub fn deserialize(state: &F3ControllerState) -> Result<Self, &'static str> {
        let base_alpha = state.base_alpha.clamp(0.0, BASE_ALPHA_MAX);
        let alpha = state.alpha.clamp(ALPHA_FLOOR, ALPHA_CEILING);
        Ok(Self { alpha, base_alpha })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_coerce_or() {
        assert_eq!(coerce_or(0.0, 1.0), 1.0);
        assert_eq!(coerce_or(0.5, 1.0), 0.5);
        assert_eq!(coerce_or(-0.1, 1.0), -0.1);
    }
    
    #[test]
    fn test_art_vigilance() {
        let config = ArtVigilanceConfig::default();
        assert!(art_vigilance(0.4, None, &config));
        assert!(!art_vigilance(0.5, None, &config));
        
        assert!(art_vigilance(0.3, Some(0.6), &config));
        assert!(art_vigilance(0.4, Some(0.6), &config));
    }
}