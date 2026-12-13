// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-shadow-service` — serviço de contrato do gêmeo (Daemon 54).
//!
//! Casca de CLI/sinais; a lógica (tick do daemon **real** → veredito ternário →
//! contrato → leitura da máquina → SQLite + Parquet + `metrics.json`) vive em
//! [`omnimind_shadow::service`], testável in-process. O daemon não é
//! reimplementado aqui: `SovereignGemelo54Daemon::tick_once` é chamado.
//!
//! Uso:
//!   omnimind-shadow-service [--ticks N] [--interval-ms MS] [--state-dir PATH]
//!       [--mode observer|full-twin|auto-failover] [--project-root PATH]
//!       [--shm-path PATH] [--stale-threshold-s S] [--kernel-ternary]
//!       [--once] [--status]

use std::process::ExitCode;

use omnimind_service_cli::{
    env_args, parse_error_exit, print_help, print_serialized_or_failure, report_run,
};
use omnimind_shadow::service::{self, ServiceCommand};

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
                    "exit run={} status={} ticks={} ok={} failed={} stopped_by_signal={} kleene={} nutrient={} parquet_partitions={} parquet_rows={}",
                    summary.run_id,
                    summary.run_status,
                    summary.ticks_total,
                    summary.ticks_ok,
                    summary.ticks_failed,
                    summary.stopped_by_signal,
                    summary
                        .last_kleene
                        .map(|k| k.to_string())
                        .unwrap_or_else(|| "null".into()),
                    summary.nutrient.clone().unwrap_or_else(|| "null".into()),
                    summary.parquet.partitions,
                    summary.parquet.rows
                )
            },
            |summary| summary.last_error.clone(),
            "último tick degradado",
        ),
        Err(err) => parse_error_exit(service::SERVICE_NAME, &err, service::usage_text()),
    }
}
