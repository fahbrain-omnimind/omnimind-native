// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-septenary-service` — serviço contínuo do navegador septenário.
//!
//! Casca de CLI/sinais; a lógica (ativação da máquina → sinal → ciclo de 7
//! passos → Born/entropias/sombra/membranas → SQLite + Parquet + métricas)
//! vive em [`omnimind_septenary::service`], testável in-process.
//!
//! Uso:
//!   omnimind-septenary-service [--ticks N] [--interval-ms MS] [--state-dir PATH]
//!       [--seed N] [--batch-size N] [--shadow-deadzone D] [--embedding-dim N]
//!       [--ema-alpha A] [--once] [--status]

use std::process::ExitCode;

use omnimind_septenary::service::{self, ServiceCommand};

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
                    eprintln!(
                        "[{}] erro ao serializar status: {err}",
                        service::SERVICE_NAME
                    );
                    return ExitCode::FAILURE;
                }
            }
            ExitCode::SUCCESS
        }
        Ok(ServiceCommand::Run(cfg)) => match service::run(&cfg) {
            Ok(summary) => {
                println!(
                    "[{}] exit run={} status={} cycles={} ok={} failed={} stopped_by_signal={} parquet_partitions={} parquet_rows={}",
                    service::SERVICE_NAME,
                    summary.run_id,
                    summary.run_status,
                    summary.cycles_total,
                    summary.cycles_ok,
                    summary.cycles_failed,
                    summary.stopped_by_signal,
                    summary.parquet.partitions,
                    summary.parquet.rows
                );
                if let Some(err) = &summary.last_error {
                    eprintln!(
                        "[{}] último ciclo degradado: {err}",
                        service::SERVICE_NAME
                    );
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("[{}] erro fatal: {err}", service::SERVICE_NAME);
                ExitCode::FAILURE
            }
        },
        Err(err) => {
            eprintln!(
                "[{}] {err}\n\n{}",
                service::SERVICE_NAME,
                service::usage_text()
            );
            ExitCode::from(2)
        }
    }
}
