// SPDX-License-Identifier: Apache-2.0
//! `omnimind-bayesian-service` — serviço contínuo das estimativas bayesianas.
//!
//! Casca de CLI/sinais; a lógica (8 canais → janela → PCA → ELBO/evidência →
//! Φ*/Oizumi → Granger/TE/cross-prediction → decisão de risco → SQLite +
//! Parquet + métricas) vive em [`omnimind_bayesian::service`], testável
//! in-process.
//!
//! Uso:
//!   omnimind-bayesian-service [--ticks N] [--interval-ms MS] [--state-dir PATH]
//!       [--window N] [--components K] [--warmup-samples N]
//!       [--warmup-interval-ms MS] [--once] [--status]

omnimind_service_cli::define_service_bin!(omnimind_bayesian::service, |s: &omnimind_bayesian::service::RunSummary| format!("warmup={}", s.warmup_rows));
