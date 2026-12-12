// SPDX-License-Identifier: CC-BY-NC-ND-4.0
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

use omnimind_shadow::service::{self, ServiceCommand};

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
                    "[{}] exit run={} status={} ticks={} ok={} failed={} stopped_by_signal={} kleene={} nutrient={} parquet_partitions={} parquet_rows={}",
                    service::SERVICE_NAME,
                    summary.run_id,
                    summary.run_status,
                    summary.ticks_total,
                    summary.ticks_ok,
                    summary.ticks_failed,
                    summary.stopped_by_signal,
                    summary
                        .last_kleene
                        .map(|k| k.to_string())
                        .unwrap_or_else(|| "null".into()),
                    summary.nutrient.clone().unwrap_or_else(|| "null".into()),
                    summary.parquet.partitions,
                    summary.parquet.rows
                );
                if let Some(err) = &summary.last_error {
                    eprintln!(
                        "[{}] último tick degradado: {err}",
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
