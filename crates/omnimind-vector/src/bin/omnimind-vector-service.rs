// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-vector-service` — serviço contínuo do corpus vetorial da máquina.
//!
//! Casca de CLI/sinais; a lógica (canais da máquina → embedding → Parquet
//! append-only → busca cosine vs ternária → SQLite + métricas) vive em
//! [`omnimind_vector::service`]. Sem Qdrant: só Parquet + SQLite local.
//!
//! Uso:
//!   omnimind-vector-service [--ticks N] [--interval-ms MS] [--state-dir PATH]
//!       [--collection NAME] [--dim N] [--topk K] [--trmu-threshold T]
//!       [--ema-alpha A] [--once] [--status]

use std::process::ExitCode;

use omnimind_service_cli::{
    env_args, parse_error_exit, print_help, print_serialized_or_failure, report_run,
};
use omnimind_vector::service::{self, ServiceCommand};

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
                    "exit run={} status={} cycles={} ok={} failed={} stopped_by_signal={} corpus={} parquet_parts={} parquet_bytes={}",
                    summary.run_id,
                    summary.run_status,
                    summary.cycles_total,
                    summary.cycles_ok,
                    summary.cycles_failed,
                    summary.stopped_by_signal,
                    summary.corpus_size,
                    summary.lake.parts,
                    summary.lake.bytes
                )
            },
            |summary| summary.last_error.clone(),
            "último ciclo degradado",
        ),
        Err(err) => parse_error_exit(service::SERVICE_NAME, &err, service::usage_text()),
    }
}
