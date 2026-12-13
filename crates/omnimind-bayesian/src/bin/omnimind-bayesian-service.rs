// SPDX-License-Identifier: CC-BY-NC-ND-4.0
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

use std::process::ExitCode;

use omnimind_bayesian::service::{self, ServiceCommand};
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
                    "exit run={} status={} cycles={} ok={} failed={} stopped_by_signal={} warmup={} parquet_partitions={} parquet_rows={}",
                    summary.run_id,
                    summary.run_status,
                    summary.cycles_total,
                    summary.cycles_ok,
                    summary.cycles_failed,
                    summary.stopped_by_signal,
                    summary.warmup_rows,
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
