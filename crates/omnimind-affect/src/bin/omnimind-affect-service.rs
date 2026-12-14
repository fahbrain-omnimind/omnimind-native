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

use std::process::ExitCode;

use omnimind_affect::service::{self, ServiceCommand};
use omnimind_service_cli::{dispatch_exit, env_args, ServiceDispatch};

fn main() -> ExitCode {
    let mapped = service::parse_args(env_args()).map(|cmd| match cmd {
        ServiceCommand::Help => ServiceDispatch::Help,
        ServiceCommand::Status { state_dir } => ServiceDispatch::Status(
            serde_json::to_string_pretty(&service::read_status(&state_dir))
                .map_err(|err| err.to_string()),
        ),
        ServiceCommand::Run(cfg) => ServiceDispatch::Run(service::run(&cfg)),
    });
    dispatch_exit(
        service::SERVICE_NAME,
        service::usage_text(),
        mapped,
        |summary| {
            format!(
                "exit run={} status={} cycles={} ok={} failed={} stopped_by_signal={} parquet_partitions={} parquet_rows={}",
                summary.run_id,
                summary.run_status,
                summary.cycles_total,
                summary.cycles_ok,
                summary.cycles_failed,
                summary.stopped_by_signal,
                summary.parquet.partitions,
                summary.parquet.rows
            )
        },
        |summary| summary.last_error.clone(),
    )
}
