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
use omnimind_service_cli::{dispatch_exit, env_args, format_run_summary, ServiceDispatch};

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
        |s| format_run_summary(&s.run_id, &s.run_status, s.cycles_total, s.cycles_ok, s.cycles_failed, s.stopped_by_signal, &format!("warmup={}", s.warmup_rows), s.parquet.partitions, s.parquet.rows),
        |s| s.last_error.clone(),
    )
}
