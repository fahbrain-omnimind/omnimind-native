//! `omnimind-dl-core`: Foundation epistemic layer for OmniMind DL-port.
//!
//! Provede tipos de erro, razão epistêmica, procedência, verificações (checks),
//! relatórios e oracle para o portátil Rust da OmniMind.
//!
//! # Módulos
//! - `error`: `DegenerateReason`, `NotIdentifiableReason`, `Epistemic`, `DlError`
//! - `provenance`: `SourceId`, `Provenance`
//! - `report`: `Report<T>`
//! - `oracle`: `Tol`, `OracleSpec`, `OracleVecSpec`, `check_scalar`, `check_vec`
//! - `check`: `CheckVerdict`, `Check` (core types)

pub mod check;
pub mod error;
pub mod oracle;
pub mod provenance;
pub mod report;
#[cfg(test)]
pub mod tests;

pub use self::check::{Check, CheckVerdict};
pub use self::error::{DegenerateReason, DlError, Epistemic, NotIdentifiableReason};
pub use self::oracle::{check_scalar, check_vec, OracleSpec, OracleVecSpec, Tol};
pub use self::provenance::{Provenance, SourceId};
pub use self::report::Report;
