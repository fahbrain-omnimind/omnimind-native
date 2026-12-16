// SPDX-License-Identifier: Apache-2.0
//! `omnimind-affect-service` — serviço contínuo do substrato psicoafetivo.
//!
//! Casca de CLI/sinais; a lógica (20 canais da máquina → 18 afecções basais →
//! 12 solerianas → 6 flags → 6 Tryte → Panksepp/Hamming → AffectFrame28 →
//! membrana → SQLite + Parquet + métricas) vive em [`omnimind_affect::service`],
//! testável in-process.
//!
//! Uso:
//!   omnimind-affect-service [--ticks N] [--interval-ms MS] [--state-dir PATH]
//!       [--threshold SIGMA] [--fault-sigma S] [--membrane-dim N] [--ema-alpha A]
//!       [--once] [--status]

omnimind_service_cli::define_service_bin!(omnimind_affect::service, |_| String::new());
