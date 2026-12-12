// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-integration-loop-service` — serviço contínuo do IntegrationLoop.
//!
//! Roda o loop nativo em processo próprio, persiste cada ciclo em
//! `state.sqlite` (WAL) e publica `metrics.json` de forma atômica, conforme
//! `docs/RUNTIME_CONTRACT.md`. A lógica vive em
//! [`omnimind_integration_loop::service`] para ser testável in-process; este
//! binário é só a casca de CLI/sinais.
//!
//! Uso:
//!   omnimind-integration-loop-service [--ticks N] [--interval-ms MS]
//!       [--state-dir PATH] [--embedding-dim N] [--once] [--status]

use std::process::ExitCode;

use omnimind_integration_loop::service::{self, ServiceCommand};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match service::parse_args(args) {
        Ok(ServiceCommand::Help) => {
            println!("{}", service::usage_text());
            ExitCode::SUCCESS
        }
        Ok(ServiceCommand::Status { state_dir }) => {
            let status = service::read_status(&state_dir);
            match serde_json::to_string_pretty(&status) {
                Ok(body) => println!("{body}"),
                Err(err) => {
                    eprintln!("[{}] erro ao serializar status: {err}", service::SERVICE_NAME);
                    return ExitCode::FAILURE;
                }
            }
            ExitCode::SUCCESS
        }
        Ok(ServiceCommand::Run(cfg)) => match service::run(&cfg) {
            Ok(summary) => {
                println!(
                    "[{}] exit run={} status={} cycles={} ok={} failed={} stopped_by_signal={}",
                    service::SERVICE_NAME,
                    summary.run_id,
                    summary.run_status,
                    summary.cycles_total,
                    summary.cycles_ok,
                    summary.cycles_failed,
                    summary.stopped_by_signal
                );
                if let Some(err) = &summary.last_error {
                    eprintln!("[{}] último ciclo degradado: {err}", service::SERVICE_NAME);
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("[{}] erro fatal: {err}", service::SERVICE_NAME);
                ExitCode::FAILURE
            }
        },
        Err(err) => {
            eprintln!("[{}] {err}\n\n{}", service::SERVICE_NAME, service::usage_text());
            ExitCode::from(2)
        }
    }
}
