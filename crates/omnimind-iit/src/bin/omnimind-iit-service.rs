// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-iit-service` — serviço contínuo do motor IIT (Φ* gaussiano).
//!
//! Casca de CLI/sinais; a lógica (amostragem da máquina → Φ* → métricas
//! honestas → SQLite + Parquet + `metrics.json`) vive em
//! [`omnimind_iit::service`], testável in-process.
//!
//! Uso:
//!   omnimind-iit-service [--ticks N] [--interval-ms MS] [--state-dir PATH]
//!       [--dim N] [--samples N] [--sample-interval-ms MS] [--tau N]
//!       [--method auto|brute-force|spectral] [--max-exact-dim N] [--reg R]
//!       [--once] [--status]

use std::process::ExitCode;

use omnimind_iit::service::{self, ServiceCommand};
use omnimind_service_cli::{
    env_args, parse_error_exit, print_help, print_serialized_or_failure, report_run,
};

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
                    "exit run={} status={} cycles={} ok={} failed={} stopped_by_signal={} phi*={} ceiling={} parquet_partitions={} parquet_rows={}",
                    summary.run_id,
                    summary.run_status,
                    summary.cycles_total,
                    summary.cycles_ok,
                    summary.cycles_failed,
                    summary.stopped_by_signal,
                    summary
                        .last_phi
                        .map(|v| format!("{v:.6}"))
                        .unwrap_or_else(|| "null".into()),
                    summary
                        .last_ceiling
                        .map(|v| format!("{v:.6}"))
                        .unwrap_or_else(|| "null".into()),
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
