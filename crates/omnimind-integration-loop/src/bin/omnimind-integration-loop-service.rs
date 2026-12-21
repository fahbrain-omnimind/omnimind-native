// SPDX-License-Identifier: Apache-2.0
//! `omnimind-integration-loop-service` — serviço contínuo do IntegrationLoop.
//!
//! Roda o loop nativo em processo próprio, persiste cada ciclo em
//! `state.sqlite` (WAL) e publica `metrics.json` de forma atômica, conforme
//! `docs/RUNTIME_CONTRACT.md`. A lógica vive em
//! [`omnimind_integration_loop::service`] para ser testável in-process; este
//! binário é só a casca de CLI/sinais.
//!
//! Uso:
//!   omnimind-integration-loop-service [--ticks N] [--interval-ms MS]
//!       [--state-dir PATH] [--embedding-dim N] [--once] [--status]

use std::process::ExitCode;

use omnimind_integration_loop::service::{self, ServiceCommand};
use omnimind_service_cli::{
    env_args, parse_error_exit, print_help, print_serialized_or_failure, report_run,
};

fn main() -> ExitCode {
    if std::env::var_os("OMNIMIND_PARQUET_BATCH_SIZE").is_none() {
        std::env::set_var("OMNIMIND_PARQUET_BATCH_SIZE", "500");
    }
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
                    "exit run={} status={} cycles={} ok={} failed={} stopped_by_signal={}",
                    summary.run_id,
                    summary.run_status,
                    summary.cycles_total,
                    summary.cycles_ok,
                    summary.cycles_failed,
                    summary.stopped_by_signal
                )
            },
            |summary| summary.last_error.clone(),
            "último ciclo degradado",
        ),
        Err(err) => parse_error_exit(service::SERVICE_NAME, &err, service::usage_text()),
    }
}
