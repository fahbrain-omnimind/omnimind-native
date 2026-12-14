//! `omnimind-dl-fit`: Sigmoid function fitting (Gompertz, Weibull)
//! with Levenberg-Marquardt / Gauss-Newton optimization,
//! shiftcut damping, and RMSE/quantile metrics.

pub mod fit;
pub mod sigmoid;

pub use self::fit::{fit_grouped, fit_sigmoid, tail_rmse, FitData};
pub use self::sigmoid::{
    SigmoidKind, Gompertz, Weibull, SigmoidModel, ResponseKind, TailRule,
    FitOptions, FitStats, Convergence, FitOutcome,
};