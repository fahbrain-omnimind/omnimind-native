// SPDX-License-Identifier: CC-BY-NC-ND-4.0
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
                    "[{}] exit run={} status={} cycles={} ok={} failed={} stopped_by_signal={} warmup={} parquet_partitions={} parquet_rows={}",
                    service::SERVICE_NAME,
                    summary.run_id,
                    summary.run_status,
                    summary.cycles_total,
                    summary.cycles_ok,
                    summary.cycles_failed,
                    summary.stopped_by_signal,
                    summary.warmup_rows,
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
