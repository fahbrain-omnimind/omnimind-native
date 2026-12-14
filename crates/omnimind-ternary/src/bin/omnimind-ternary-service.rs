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

use std::process::ExitCode;

use omnimind_service_cli::{dispatch_exit, env_args, ServiceDispatch};
use omnimind_ternary::service::{self, ServiceCommand};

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
