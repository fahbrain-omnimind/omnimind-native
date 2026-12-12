// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-vector-service` — serviço contínuo do corpus vetorial da máquina.
//!
//! Casca de CLI/sinais; a lógica (canais da máquina → embedding → Parquet
//! append-only → busca cosine vs ternária → SQLite + métricas) vive em
//! [`omnimind_vector::service`]. Sem Qdrant: só Parquet + SQLite local.
//!
//! Uso:
//!   omnimind-vector-service [--ticks N] [--interval-ms MS] [--state-dir PATH]
//!       [--collection NAME] [--dim N] [--topk K] [--trmu-threshold T]
//!       [--ema-alpha A] [--once] [--status]

use std::process::ExitCode;

use omnimind_vector::service::{self, ServiceCommand};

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
                    "[{}] exit run={} status={} cycles={} ok={} failed={} stopped_by_signal={} corpus={} parquet_parts={} parquet_bytes={}",
                    service::SERVICE_NAME,
                    summary.run_id,
                    summary.run_status,
                    summary.cycles_total,
                    summary.cycles_ok,
                    summary.cycles_failed,
                    summary.stopped_by_signal,
                    summary.corpus_size,
                    summary.lake.parts,
                    summary.lake.bytes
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
