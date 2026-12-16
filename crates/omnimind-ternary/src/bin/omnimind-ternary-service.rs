// SPDX-License-Identifier: Apache-2.0
//! `omnimind-ternary-service` — serviço contínuo do substrato ternário.
//!
//! Casca de CLI/sinais; a lógica (15 canais da máquina → baseline EMA local →
//! trits → Tryte/Kleene/Hamming/membrana → SQLite + Parquet + métricas) vive em
//! [`omnimind_ternary::service`], testável in-process.
//!
//! Uso:
//!   omnimind-ternary-service [--ticks N] [--interval-ms MS] [--state-dir PATH]
//!       [--deadzone SIGMA] [--fault-sigma S] [--membrane-dim N] [--ema-alpha A]
//!       [--once] [--status]

omnimind_service_cli::define_service_bin!(omnimind_ternary::service, |_| String::new());
