use omnimind_dl_core::error::Epistemic;

use crate::effect::EffectSizes;
use crate::interval::Interval;
use crate::multiplicity::Multiplicity;

#[derive(Debug, Clone)]
pub struct DecisionGate {
    pub min_effect: f64,
    pub require_ci_excludes_zero: bool,
    pub multiplicity: Multiplicity,
    pub alpha: f64,
}

#[derive(Debug, Clone)]
pub enum Decision {
    Adopt,
    Reject,
    Inconclusive,
    Blocked(Epistemic),
}

impl PartialEq for Decision {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Decision::Adopt, Decision::Adopt) => true,
            (Decision::Reject, Decision::Reject) => true,
            (Decision::Inconclusive, Decision::Inconclusive) => true,
            (Decision::Blocked(a), Decision::Blocked(b)) => a == b,
            _ => false,
        }
    }
}

impl Eq for Decision {}

pub fn decide(
    gate: &DecisionGate,
    effect: &EffectSizes,
    interval: &Interval,
    p_adjusted: Option<f64>,
) -> Decision {
    let EffectSizes {
        cohen_d,
        hedges_g,
        eta_squared,
        partial_eta_squared: _,
        phi: _,
        odds_ratio: _,
    } = effect;

    let effect_met = *cohen_d >= gate.min_effect || *hedges_g >= gate.min_effect || *eta_squared >= gate.min_effect;

    if gate.require_ci_excludes_zero {
        if interval.lo >= 0.0 || interval.hi <= 0.0 {
            // CI excludes zero (does not cross zero) - continue check
        } else {
            return Decision::Inconclusive;
        }
    }

    let multiplicity_active = matches!(gate.multiplicity, Multiplicity::Bonferroni | Multiplicity::Holm);
    let p_ok = if multiplicity_active {
        match p_adjusted {
            Some(p_adj) => p_adj < gate.alpha,
            None => return Decision::Inconclusive,
        }
    } else {
        true
    };

    if !effect_met {
        return Decision::Reject;
    }

    if p_ok {
        Decision::Adopt
    } else {
        Decision::Inconclusive
    }
}