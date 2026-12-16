// SPDX-License-Identifier: Apache-2.0
//! `omnimind-septenary-service` — serviço contínuo do navegador septenário.
//!
//! Casca de CLI/sinais; a lógica (ativação da máquina → sinal → ciclo de 7
//! passos → Born/entropias/sombra/membranas → SQLite + Parquet + métricas)
//! vive em [`omnimind_septenary::service`], testável in-process.
//!
//! Uso:
//!   omnimind-septenary-service [--ticks N] [--interval-ms MS] [--state-dir PATH]
//!       [--seed N] [--batch-size N] [--shadow-deadzone D] [--embedding-dim N]
//!       [--ema-alpha A] [--once] [--status]

omnimind_service_cli::define_service_bin!(omnimind_septenary::service, |_| String::new());
