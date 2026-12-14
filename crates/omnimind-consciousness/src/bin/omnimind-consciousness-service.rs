// SPDX-License-Identifier: Apache-2.0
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
    )
}
