// SPDX-License-Identifier: Apache-2.0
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
        |s| {
            let extra = format!(
                "phi*={} ceiling={}",
                s.last_phi.map(|v| format!("{v:.6}")).unwrap_or_else(|| "null".into()),
                s.last_ceiling.map(|v| format!("{v:.6}")).unwrap_or_else(|| "null".into())
            );
            format_run_summary(&s.run_id, &s.run_status, s.cycles_total, s.cycles_ok, s.cycles_failed, s.stopped_by_signal, &extra, s.parquet.partitions, s.parquet.rows)
        },
        |s| s.last_error.clone(),
    )
}
