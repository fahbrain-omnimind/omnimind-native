//! `omnimind-dl-stats`: Inferential statistics for OmniMind DL-port.
//!
//! # Módulos
//! - `effect`: effect sizes (Cohen's d, Hedges' g, eta-squared)
//! - `interval`: confidence intervals (T, Bootstrap)
//! - `multiplicity`: p-value adjustment (Bonferroni, Holm)
//! - `decision`: decision gate (Adopt, Reject, Inconclusive, Blocked)
//! - `bootstrap`: bootstrap with replacement, deterministic seed
//! - `ols`: simple ordinary least squares regression

pub mod effect;
pub mod interval;
pub mod multiplicity;
pub mod decision;
pub mod bootstrap;
pub mod ols;
pub mod moment;

pub use self::effect::{EffectSizes, OneWayEffect, two_sample_effect, one_way_effect};
pub use self::interval::{Interval, IntervalMethod, mean_interval, ci_halfwidth_frequentist};
pub use self::multiplicity::{Multiplicity, adjust_pvalues};
pub use self::decision::{Decision, DecisionGate, decide};
pub use self::bootstrap::{bootstrap_mean_with_replacement, bootstrap_std_with_replacement};
pub use self::ols::{OLSResult, ols_simple};
pub use self::moment::{MomentEstimate, gamma_poisson_moments};

#[cfg(test)]
mod tests;