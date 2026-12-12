// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-workspace-service` — serviço contínuo do `SharedWorkspace` +
//! espelho `OMNIHOT1` em memória compartilhada.
//!
//! Contrato (`docs/RUNTIME_CONTRACT.md`):
//! - processo próprio, `state.sqlite` (WAL, `synchronous=NORMAL`),
//!   `metrics.json` atômico e frame `OMNIHOT1` em `/dev/shm/omnimind_workspace.bin`;
//! - `--ticks N` (0 = infinito), `--interval-ms MS`, `--state-dir PATH`,
//!   `--once`, `--status` (somente leitura);
//! - SIGTERM/SIGINT encerram com código 0 gravando métricas finais.
//!
//! Uso:
//!   omnimind-workspace-service [--ticks N] [--interval-ms MS]
//!       [--state-dir PATH] [--once] [--status]
//!       [--shm-path PATH] [--shm-max-bytes N] [--embedding-dim N]
//!       [--proc-organs-root PATH] [--monitor-dir PATH]
//!       [--runtime-config-dir PATH] [--hf-data-root PATH]

use std::path::PathBuf;
use std::process::ExitCode;

use omnimind_workspace_core::service::{
    install_signal_handlers, sleep_interruptible, status_report, stop_requested, ServiceConfig,
    WorkspaceService, DEFAULT_SHM_MAX_BYTES, DEFAULT_STATE_DIR, SERVICE_NAME,
};

fn usage(code: u8) -> ExitCode {
    eprintln!(
        "uso: {SERVICE_NAME} [--ticks N] [--interval-ms MS] [--state-dir PATH] [--once] [--status]\n\
         \x20    [--shm-path PATH] [--shm-max-bytes N] [--embedding-dim N]\n\
         \x20    [--proc-organs-root PATH] [--monitor-dir PATH]\n\
         \x20    [--runtime-config-dir PATH] [--hf-data-root PATH]\n\
         \n\
         \x20 --ticks 0 (padrão) roda até SIGTERM/SIGINT; --once equivale a --ticks 1.\n\
         \x20 --status imprime JSON e sai sem escrever nada."
    );
    ExitCode::from(code)
}

struct Cli {
    ticks: u64,
    interval_ms: u64,
    status: bool,
    cfg: ServiceConfig,
}

fn parse_args() -> Result<Cli, ExitCode> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut ticks: u64 = 0; // 0 = infinito (contrato §1)
    let mut interval_ms: u64 = 1000;
    let mut status = false;
    let mut once = false;
    let mut cfg = ServiceConfig::default();
    cfg.state_dir = PathBuf::from(DEFAULT_STATE_DIR);
    cfg.shm_max_bytes = DEFAULT_SHM_MAX_BYTES;

    let mut i = 0usize;
    while i < args.len() {
        let needs_value = |i: usize| -> Result<String, ExitCode> {
            args.get(i + 1).cloned().ok_or_else(|| usage(2))
        };
        match args[i].as_str() {
            "--ticks" => {
                i += 1;
                ticks = needs_value(i - 1)?
                    .parse()
                    .map_err(|_| usage(2))?;
            }
            "--interval-ms" => {
                i += 1;
                interval_ms = needs_value(i - 1)?
                    .parse()
                    .map_err(|_| usage(2))?;
            }
            "--state-dir" => {
                i += 1;
                cfg.state_dir = PathBuf::from(needs_value(i - 1)?);
            }
            "--shm-path" => {
                i += 1;
                cfg.shm_path = PathBuf::from(needs_value(i - 1)?);
            }
            "--shm-max-bytes" => {
                i += 1;
                cfg.shm_max_bytes = needs_value(i - 1)?.parse().map_err(|_| usage(2))?;
            }
            "--embedding-dim" => {
                i += 1;
                cfg.embedding_dim = needs_value(i - 1)?.parse().map_err(|_| usage(2))?;
            }
            "--proc-organs-root" => {
                i += 1;
                cfg.proc_organs_root = PathBuf::from(needs_value(i - 1)?);
            }
            "--monitor-dir" => {
                i += 1;
                cfg.monitor_dir = PathBuf::from(needs_value(i - 1)?);
            }
            "--runtime-config-dir" => {
                i += 1;
                cfg.runtime_config_dir = PathBuf::from(needs_value(i - 1)?);
            }
            "--hf-data-root" => {
                i += 1;
                cfg.hf_data_root = PathBuf::from(needs_value(i - 1)?);
            }
            "--once" => once = true,
            "--status" => status = true,
            "-h" | "--help" => return Err(usage(0)),
            other => {
                eprintln!("argumento desconhecido: {other}");
                return Err(usage(2));
            }
        }
        i += 1;
    }

    if once {
        ticks = 1;
    }
    if cfg.embedding_dim == 0 || cfg.shm_max_bytes < 4096 {
        eprintln!("--embedding-dim deve ser > 0 e --shm-max-bytes >= 4096");
        return Err(usage(2));
    }
    Ok(Cli {
        ticks,
        interval_ms,
        status,
        cfg,
    })
}

fn main() -> ExitCode {
    let cli = match parse_args() {
        Ok(c) => c,
        Err(code) => return code,
    };

    // `--status`: strictly read-only, prints JSON, never writes.
    if cli.status {
        let report = status_report(&cli.cfg);
        match serde_json::to_string_pretty(&report) {
            Ok(body) => {
                println!("{body}");
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("[{SERVICE_NAME}] falha ao serializar status: {e}");
                return ExitCode::from(1);
            }
        }
    }

    install_signal_handlers();

    let mut svc = match WorkspaceService::start(cli.cfg) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("[{SERVICE_NAME}] falha ao iniciar: {e}");
            return ExitCode::from(1);
        }
    };

    println!(
        "[{SERVICE_NAME}] start run={} pid={} build={} state_dir={} shm={} region={}B dim={}",
        svc.run_id,
        std::process::id(),
        svc.build,
        svc.cfg.state_dir.display(),
        svc.cfg.shm_path.display(),
        svc.cfg.shm_max_bytes,
        svc.cfg.embedding_dim
    );

    let mut ran: u64 = 0;
    loop {
        let outcome = svc.tick();
        ran += 1;
        println!(
            "[{SERVICE_NAME}] cycle={} ok={} status={} modules={} history={} phi={} psi={:.6} sigma={:.6} frame={}B verify={} dur={:.3}s{}",
            outcome.cycle,
            outcome.ok,
            outcome.status,
            outcome.modules,
            outcome.history_size,
            outcome
                .phi_nats
                .map(|v| format!("{v:.6}"))
                .unwrap_or_else(|| "null".to_string()),
            outcome.psi,
            outcome.sigma,
            outcome.frame_bytes,
            outcome.frame_verified,
            outcome.duration_s,
            outcome
                .error
                .as_ref()
                .map(|e| format!(" error={e}"))
                .unwrap_or_default()
        );

        let limit_reached = cli.ticks != 0 && ran >= cli.ticks;
        if limit_reached {
            break;
        }
        if !sleep_interruptible(cli.interval_ms) {
            println!("[{SERVICE_NAME}] sinal recebido: parando após {ran} ciclo(s)");
            break;
        }
    }

    let interrupted = stop_requested();
    let final_status = if interrupted {
        "terminated"
    } else if svc.ticks_failed > 0 {
        "failed"
    } else {
        "completed"
    };
    if let Err(e) = svc.finish(final_status) {
        eprintln!("[{SERVICE_NAME}] falha ao finalizar: {e}");
        return ExitCode::from(1);
    }

    println!(
        "[{SERVICE_NAME}] done status={} cycles={} ok={} failed={} db={} metrics={} shm={}",
        final_status,
        svc.ticks_total,
        svc.ticks_ok,
        svc.ticks_failed,
        svc.cfg.db_path().display(),
        svc.cfg.metrics_path().display(),
        svc.cfg.shm_path.display()
    );
    ExitCode::SUCCESS
}
