// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-consciousness-service` — serviço contínuo da consciência operacional.
//!
//! Casca de CLI/sinais; a lógica (12 canais → janela → Welford → workspace →
//! complexidade → R²/realização → Φ gaussiano → envelope/Kleene → calibração →
//! coerência poliônica → PotencyBoot → SQLite + Parquet + métricas) vive em
//! [`omnimind_consciousness::service`], testável in-process.
//!
//! Uso:
//!   omnimind-consciousness-service [--ticks N] [--interval-ms MS] [--state-dir PATH]
//!       [--window N] [--warmup-samples N] [--warmup-interval-ms MS]
//!       [--potency-alpha A] [--embedding-dim N] [--once] [--status]

use std::process::ExitCode;

use omnimind_consciousness::service::{self, ServiceCommand};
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
