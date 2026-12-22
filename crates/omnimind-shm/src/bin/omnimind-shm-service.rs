// SPDX-License-Identifier: Apache-2.0
//! `omnimind-shm-service` — binário do serviço do canal `OMNIHOT1` próprio.

use std::process::ExitCode;

use omnimind_service_cli::{dispatch_exit, env_args, ServiceDispatch};
use omnimind_shm::service::{
    parse_args, run, status_report, usage_text, ServiceCommand, SERVICE_NAME,
};

fn main() -> ExitCode {
    let mapped = parse_args(env_args()).map(|cmd| match cmd {
        ServiceCommand::Help => ServiceDispatch::Help,
        ServiceCommand::Status(cfg) => ServiceDispatch::Status(
            serde_json::to_string_pretty(&status_report(&cfg)).map_err(|e| e.to_string()),
        ),
        ServiceCommand::Run(cfg) => ServiceDispatch::Run(run(&cfg)),
    });
    dispatch_exit(
        SERVICE_NAME,
        usage_text(),
        mapped,
        |s| {
            format!(
                "done status={} cycles={} ok={} failed={} db={} metrics={}",
                s.run_status,
                s.cycles_total,
                s.cycles_ok,
                s.cycles_failed,
                s.db_path.display(),
                s.metrics_path.display(),
            )
        },
        |s| s.last_error.clone(),
    )
}
