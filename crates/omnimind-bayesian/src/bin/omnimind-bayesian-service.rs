// SPDX-License-Identifier: Apache-2.0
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
