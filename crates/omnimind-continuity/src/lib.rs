//! `omnimind-continuity`: núcleo de continuidade portado do Kilombo.
//!
//! Contém apenas o porte de `HysteresisOperator::compute_ht` (módulo
//! [`hysteresis`]). Sem CSV/SQLite/parquet, sem dependências externas,
//! e sem integração com o runtime principal.

pub mod hysteresis;

pub use hysteresis::{
    compute_ht, compute_ht_strict, HysteresisError, HysteresisOperator, HysteresisState,
    DEFAULT_CHANCE, REFERENCE_HT,
};
