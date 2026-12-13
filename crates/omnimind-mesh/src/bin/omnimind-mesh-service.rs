// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-mesh-service` — serviço contínuo da malha psicanalítica 464D.
//!
//! Roda a malha nativa em processo próprio, lê telemetria real da máquina,
//! persiste cada ciclo em `state.sqlite` (WAL) + partição Parquet e publica
//! `metrics.json` de forma atômica, conforme `docs/RUNTIME_CONTRACT.md`.
//! A lógica vive em [`omnimind_mesh::service`] (testável in-process); este
//! binário é só a casca de CLI/sinais.
//!
//! Uso:
//!   omnimind-mesh-service [--ticks N] [--interval-ms MS] [--state-dir PATH]
//!       [--seed N] [--anchor-db PATH] [--once] [--status]

use std::process::ExitCode;

use omnimind_mesh::service::{self, ServiceCommand};
use omnimind_service_cli::{
    env_args, error_exit, parse_error_exit, print_help, print_serialized_or_failure, report_run,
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
        Ok(ServiceCommand::VectorHash { path }) => match service::read_vector_hash(&path) {
            Ok(doc) => print_serialized_or_failure(
                service::SERVICE_NAME,
                "hash",
                serde_json::to_string_pretty(&doc).map_err(|err| err.to_string()),
            ),
            Err(err) => error_exit(service::SERVICE_NAME, &err),
        },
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
