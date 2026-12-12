// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-shm-service` — binário do serviço do canal `OMNIHOT1` próprio.
//!
//! ```bash
//! omnimind-shm-service --ticks 3 --interval-ms 50 --state-dir /tmp/omnimind/run/shm
//! omnimind-shm-service --status --state-dir /tmp/omnimind/run/shm
//! ```
//!
//! `--ticks 0` (padrão) roda até SIGTERM/SIGINT; `--once` equivale a
//! `--ticks 1`; `--status` imprime JSON e sai sem escrever nada.

use std::path::PathBuf;
use std::process::ExitCode;

use omnimind_shm::service::{
    install_signal_handlers, sleep_interruptible, status_report, stop_requested, usage_text,
    Service, ServiceConfig, DEFAULT_SHM_MAX_BYTES, DEFAULT_SHM_PATH, DEFAULT_STATE_DIR,
    DEFAULT_WORKSPACE_MAX_BYTES, DEFAULT_WORKSPACE_SHM_PATH, SERVICE_NAME,
};

fn usage(code: u8) -> ExitCode {
    eprintln!("{}", usage_text());
    ExitCode::from(code)
}

fn parse_args() -> Result<(Option<u64>, Option<u64>, bool, bool, ServiceConfig), ExitCode> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut cfg = ServiceConfig::default();
    cfg.state_dir = PathBuf::from(DEFAULT_STATE_DIR);
    cfg.shm_path = PathBuf::from(DEFAULT_SHM_PATH);
    cfg.shm_max_bytes = DEFAULT_SHM_MAX_BYTES;
    cfg.workspace_shm_path = PathBuf::from(DEFAULT_WORKSPACE_SHM_PATH);
    cfg.workspace_max_bytes = DEFAULT_WORKSPACE_MAX_BYTES;

    let mut ticks: Option<u64> = None;
    let mut interval_ms: Option<u64> = None;
    let mut once = false;
    let mut status = false;

    let mut i = 0usize;
    while i < args.len() {
        let value = |i: usize| -> Result<String, ExitCode> {
            args.get(i + 1).cloned().ok_or_else(|| usage(2))
        };
        match args[i].as_str() {
            "--ticks" => {
                i += 1;
                ticks = Some(value(i - 1)?.parse().map_err(|_| usage(2))?);
            }
            "--interval-ms" => {
                i += 1;
                interval_ms = Some(value(i - 1)?.parse().map_err(|_| usage(2))?);
            }
            "--state-dir" => {
                i += 1;
                cfg.state_dir = PathBuf::from(value(i - 1)?);
            }
            "--shm-path" => {
                i += 1;
                cfg.shm_path = PathBuf::from(value(i - 1)?);
            }
            "--shm-offset" => {
                i += 1;
                cfg.shm_offset = value(i - 1)?.parse().map_err(|_| usage(2))?;
            }
            "--shm-max-bytes" => {
                i += 1;
                cfg.shm_max_bytes = value(i - 1)?.parse().map_err(|_| usage(2))?;
            }
            "--workspace-shm-path" => {
                i += 1;
                cfg.workspace_shm_path = PathBuf::from(value(i - 1)?);
            }
            "--workspace-max-bytes" => {
                i += 1;
                cfg.workspace_max_bytes = value(i - 1)?.parse().map_err(|_| usage(2))?;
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

    if status {
        if once || ticks.is_some() || interval_ms.is_some() {
            eprintln!("--status é somente leitura e não aceita --ticks/--interval-ms/--once");
            return Err(usage(2));
        }
        return Ok((None, None, false, true, cfg));
    }
    if once && ticks.is_some() {
        eprintln!("--once e --ticks são mutuamente exclusivos");
        return Err(usage(2));
    }
    if cfg.shm_max_bytes < 1024 {
        eprintln!("--shm-max-bytes deve ser >= 1024");
        return Err(usage(2));
    }
    Ok((ticks, interval_ms, once, false, cfg))
}

fn main() -> ExitCode {
    let (ticks_arg, interval_arg, once, status, cfg) = match parse_args() {
        Ok(v) => v,
        Err(code) => return code,
    };

    if status {
        let report = status_report(&cfg);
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
    let ticks = if once { 1 } else { ticks_arg.unwrap_or(0) };
    let interval_ms = interval_arg.unwrap_or(1000);

    let mut svc = match Service::start(cfg) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("[{SERVICE_NAME}] falha ao iniciar: {e}");
            return ExitCode::from(1);
        }
    };

    println!(
        "[{SERVICE_NAME}] pid={} run={} build={} state_dir={} own_channel={} workspace_channel={} ticks={} interval_ms={}",
        std::process::id(),
        svc.run_id,
        svc.build,
        svc.cfg.state_dir.display(),
        svc.cfg.shm_path.display(),
        svc.cfg.workspace_shm_path.display(),
        if ticks == 0 { "inf".to_string() } else { ticks.to_string() },
        interval_ms
    );

    let mut ran: u64 = 0;
    loop {
        let rec = svc.tick();
        ran += 1;
        println!(
            "[{SERVICE_NAME}] cycle={} status={} frame_cycle={} modules={} bytes={} sha256={} verified={} workspace={} dur_ms={:.3}",
            rec.cycle,
            rec.status,
            rec.frame_cycle,
            rec.module_count,
            rec.frame_bytes,
            rec.sha256,
            rec.verified,
            rec.workspace_cycle.map(|c| c.to_string()).unwrap_or_else(|| "null".into()),
            rec.duration_ms
        );

        if ticks != 0 && ran >= ticks {
            break;
        }
        if !sleep_interruptible(interval_ms) {
            println!("[{SERVICE_NAME}] sinal recebido: parando após {ran} ciclo(s)");
            break;
        }
    }

    let interrupted = stop_requested();
    let final_status = if interrupted {
        "terminated"
    } else if svc.cycles_failed > 0 {
        "failed"
    } else {
        "completed"
    };
    if let Err(e) = svc.finish(final_status) {
        eprintln!("[{SERVICE_NAME}] falha ao finalizar: {e}");
        return ExitCode::from(1);
    }
    println!(
        "[{SERVICE_NAME}] done status={} cycles={} ok={} failed={} db={} metrics={} channel={}",
        final_status,
        svc.cycles_total,
        svc.cycles_ok,
        svc.cycles_failed,
        svc.cfg.db_path().display(),
        svc.cfg.metrics_path().display(),
        svc.cfg.shm_path.display()
    );
    ExitCode::SUCCESS
}
