//! Parte 6 (P6) — reação-difusão e Turing para o plâncton do artigo 10.
//!
//! Módulos:
//! - [`model`] — Eq. (5)/(29), equilíbrios E0–E5, Jacobiano, `PlanktonRhs`.
//! - [`stability`] — `char_poly_3`, `routh_hurwitz_3`, estabilidade de E5.
//! - [`turing`] — `P(k²)`, raízes de `P(k²)=0`, metadados de figura e o óculo
//!   da Fig. 1.
//! - [`simulate`] — simulação 2D explícita com guarda `max_nodes`.
//!
//! # Epistemologia
//!
//! Não há defaults numéricos "de memória": `PlanktonParams` exige provenance
//! com hash para a construção verificada. Resultados de Fig. 1 (`d3` 0.5–0.7)
//! não podem ser rotulados como Fig. 2 (`d3` 0.1). Quando a fonte e a
//! implementação divergem, as funções retornam/contêm `ContradictsSource`
//! (ver [`turing::source_oracle_check`] e
//! [`stability::check_stability_claim`]) em vez de forçar um resultado.

pub mod model;
pub mod simulate;
pub mod stability;
pub mod turing;

pub use nalgebra::DMatrix;
pub use omnimind_dl_core::{Check, CheckVerdict, DlError, Epistemic, Provenance, Report};
pub use omnimind_dl_dyn::{eigenvalues, routh_hurwitz, Rhs, StabilityReport};

pub use model::{
    eq29_figure1, eq29_figure2, plankton_equilibria, plankton_jacobian, plankton_rhs, Eq29Numeric,
    PlanktonParams, PlanktonRhs, EQ29_SOURCE_SHA256, FIGURE1, FIGURE2,
};
pub use simulate::{
    pattern_formation_check, simulate_reaction_diffusion, simulation_checks, SimConfig,
    Trajectory3D,
};
pub use stability::{
    char_poly_3, check_stability_claim, e5_char_poly, e5_stability, routh_hurwitz_3,
};
pub use turing::{
    critical_wavenumbers, p_k_squared, plankton_p_coefficients, source_oracle_check,
    source_oracle_fig1, validate_figure_metadata, PCoeffs, SourceOracleFig1,
};
