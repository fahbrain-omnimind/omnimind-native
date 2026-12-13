// SPDX-License-Identifier: CC-BY-NC-ND-4.0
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

use omnimind_service_cli::{
    env_args, parse_error_exit, print_help, print_serialized_or_failure, report_run,
};
use omnimind_ternary::service::{self, ServiceCommand};

fn main() -> ExitCode {
    match service::parse_args(env_args()) {
        Ok(ServiceCommand::Help) => print_help(service::usage_text()),
        Ok(ServiceCommand::Status { state_dir }) => print_serialized_or_failure(
            service::SERVICE_NAME,
            "status",
            serde_json::to_string_pretty(&service::read_status(&state_dir))
                .map_err(|err| err.to_string()),
        ),
        Ok(ServiceCommand::Run(cfg)) => report_run(
            service::SERVICE_NAME,
            service::run(&cfg),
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
            "último ciclo degradado",
        ),
        Err(err) => parse_error_exit(service::SERVICE_NAME, &err, service::usage_text()),
    }
}
