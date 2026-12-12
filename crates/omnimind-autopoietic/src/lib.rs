//! `omnimind-autopoietic`: núcleo autopoiético portado do Kilombo.
//!
//! Contém apenas o porte de `LacanianSuture` (módulo [`suture`]).
//! Não integra com o runtime principal; sem dependências externas.

pub mod suture;

pub use suture::{
    LacanianSuture, PhylogenesisMetadata, SutureError, SutureOutcome,
};
