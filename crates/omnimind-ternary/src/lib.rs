// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-ternary`: Native balanced-ternary substrate, Kleene TUF/TRMU logic,
//! Hamming `[7,4,3]` / `[15,11,3]` syndrome decoders, and `SharedWorkspace` membrane encoders.
//!
//! Módulos de runtime (onda 2):
//! - [`telemetry`]: leitura real da máquina (`/proc`, `nvidia-smi`).
//! - [`snapshot`]: partições Parquet por ciclo do substrato.
//! - [`service`]: `omnimind-ternary-service` (CLI, SQLite WAL, métricas).

pub mod membrane;
pub mod service;
pub mod snapshot;

/// Implementação do snapshot ternário (par tipo/schema + API delegada para
/// `omnimind_snapshot`), reexportada por `snapshot::shared`.
pub mod snapshot_impl;
pub mod syndrome;
pub use omnimind_telemetry::telemetry;
pub mod trit;
pub mod tryte;

pub use membrane::{decode_f32_to_trits, encode_trits_to_f32};
pub use syndrome::{
    decode_hamming_7_4, diagnose_15_sectors, diagnose_7_channels, encode_hamming_7_4,
    SyndromeDiagnosis,
};
pub use trit::Trit;
pub use tryte::Tryte;
