// SPDX-License-Identifier: Apache-2.0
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

use omnimind_service_cli::{dispatch_exit, env_args, format_run_summary, ServiceDispatch};
use omnimind_shadow::service::{self, ServiceCommand};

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
        |s| {
            let extra = format!(
                "kleene={} nutrient={}",
                s.last_kleene.map(|k| k.to_string()).unwrap_or_else(|| "null".into()),
                s.nutrient.as_deref().unwrap_or("null"),
            );
            format_run_summary(
                &s.run_id,
                &s.run_status,
                s.ticks_total,
                s.ticks_ok,
                s.ticks_failed,
                s.stopped_by_signal,
                &extra,
                s.parquet.partitions,
                s.parquet.rows,
            )
        },
        |s| s.last_error.clone(),
    )
}
