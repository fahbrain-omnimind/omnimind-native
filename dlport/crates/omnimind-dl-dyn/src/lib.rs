//! Dinâmica, estabilidade e sensibilidade (Parte 4) do portátil Rust OmniMind.
//!
//! - `ode`: integrador Dormand-Prince 5(4) adaptativo e RK4 passo fixo.
//! - `stability`: autovalores (nalgebra), Routh-Hurwitz e Lyapunov.
//! - `biomass`: modelo de biomassa do artigo 1 com equilíbrio/jacobiano.
//! - `sensitivity`: PRCC baseado em ranks.
//! - `vectorborne`: artigo 4 bloqueado sem Eqs. (1)-(14).
//!
//! # Exemplo
//! ```
//! use omnimind_dl_dyn::{integrate, Method, SolverConfig, Rhs};
//!
//! struct Decay;
//! impl Rhs for Decay {
//!     fn rhs(&self, _t: f64, y: &[f64]) -> Result<Vec<f64>, omnimind_dl_dyn::DlError> {
//!         Ok(vec![-y[0]])
//!     }
//!     fn jacobian(&self, _t: f64, _y: &[f64]) -> Result<Vec<Vec<f64>>, omnimind_dl_dyn::DlError> {
//!         Ok(vec![vec![-1.0]])
//!     }
//! }
//!
//! let cfg = SolverConfig { method: Method::Dopri5, t0: 0.0, t1: 1.0,
//!     rtol: 1e-10, atol: 1e-12, max_steps: 10_000 };
//! let traj = integrate(&Decay, &[1.0], &cfg).unwrap();
//! assert!((traj.y.last().unwrap()[0] - std::f64::consts::E.powi(-1)).abs() < 1e-8);
//! ```

pub mod biomass;
pub mod ode;
pub mod sensitivity;
pub mod stability;
pub mod vectorborne;

// Re-exports de tipos exigidos pela API da Parte 4.
pub use nalgebra::DMatrix;
pub use num_complex::Complex64;
pub use omnimind_dl_core::DlError;

pub use biomass::{biomass_equilibrium, biomass_report, BiomassParams, BiomassReport, BiomassRhs};
pub use ode::{integrate, Method, Rhs, SolverConfig, Trajectory};
pub use sensitivity::{prcc_from_outputs, PrccResult};
pub use stability::{
    eigenvalues, lyapunov_certificate, routh_hurwitz, stability_from_eigenvalues, LyapunovReport,
    StabilityReport,
};
pub use vectorborne::{build_from_source, validate_eigenvalue_stability_claim, VectorborneRhs};
