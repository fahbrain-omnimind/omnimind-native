// SPDX-License-Identifier: Apache-2.0
//! `omnimind-consciousness-service` — serviço contínuo da consciência operacional.
//!
//! Casca de CLI/sinais; a lógica (12 canais → janela → Welford → workspace →
//! complexidade → R²/realização → Φ gaussiano → envelope/Kleene → calibração →
//! coerência poliônica → PotencyBoot → SQLite + Parquet + métricas) vive em
//! [`omnimind_consciousness::service`], testável in-process.
//!
//! Uso:
//!   omnimind-consciousness-service [--ticks N] [--interval-ms MS] [--state-dir PATH]
//!       [--window N] [--warmup-samples N] [--warmup-interval-ms MS]
//!       [--potency-alpha A] [--embedding-dim N] [--once] [--status]

omnimind_service_cli::define_service_bin!(omnimind_consciousness::service, |s: &omnimind_consciousness::service::RunSummary| format!("warmup={}", s.warmup_rows));
