// SPDX-License-Identifier: Apache-2.0
//! `omnimind-admissibility-service` — binário do serviço (contrato de runtime).
//!
//! ```bash
//! omnimind-admissibility-service --ticks 3 --interval-ms 50 \
//!     --state-dir "$OMNIMIND_RUN_ROOT/admissibility"

//! omnimind-admissibility-service --status --state-dir "$OMNIMIND_RUN_ROOT/admissibility"
//!
//! Sem `OMNIMIND_RUN_ROOT`, o default é `~/.local/share/omnimind/run/admissibility`.
//! ```
//!
//! `--ticks 0` (padrão) roda até SIGTERM/SIGINT; `--once` equivale a
//! `--ticks 1`; `--status` imprime JSON e sai sem escrever nada.

use std::path::PathBuf;
use std::process::ExitCode;

use omnimind_admissibility::service::{
    install_signal_handlers, sleep_interruptible, status_report, stop_requested, usage_text,
    Service, ServiceConfig, DEFAULT_SHM_MAX_BYTES,
    DEFAULT_SHM_PATH, DEFAULT_STATE_DIR, OMNI_DODECATIAD_LIVE_ENV, SERVICE_NAME,
};

fn usage(code: u8) -> ExitCode {
    eprintln!("{}", usage_text());
    ExitCode::from(code)
}

#[derive(Default)]
struct Flags {
    ticks: Option<u64>,
    interval_ms: Option<u64>,
    once: bool,
    status: bool,
}

fn parse_args() -> Result<(Flags, ServiceConfig), ExitCode> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut flags = Flags::default();
    let mut cfg = ServiceConfig::default();
    cfg.state_dir = default_state_dir();
    cfg.state_dir = PathBuf::from(DEFAULT_STATE_DIR);
    cfg.shm_path = PathBuf::from(DEFAULT_SHM_PATH);
    cfg.shm_max_bytes = DEFAULT_SHM_MAX_BYTES;
    cfg.dodecatiad_live_path = match std::env::var(OMNI_DODECATIAD_LIVE_ENV) {
        Ok(v) if !v.trim().is_empty() => PathBuf::from(v),
        _ => PathBuf::from(DEFAULT_DODECATIAD_LIVE_PATH),
    };

    let mut i = 0usize;
    while i < args.len() {
        let value = |i: usize| -> Result<String, ExitCode> {
            args.get(i + 1).cloned().ok_or_else(|| usage(2))
        };
        match args[i].as_str() {
            "--ticks" => {
                i += 1;
                flags.ticks = Some(value(i - 1)?.parse().map_err(|_| usage(2))?);
            }
            "--interval-ms" => {
                i += 1;
                flags.interval_ms = Some(value(i - 1)?.parse().map_err(|_| usage(2))?);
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
            "--dodecatiad-live" => {
                i += 1;
                cfg.dodecatiad_live_path = PathBuf::from(value(i - 1)?);
            }
            "--activation-threshold" => {
                i += 1;
                cfg.registry.activation_threshold = value(i - 1)?.parse().map_err(|_| usage(2))?;
            }
            "--deactivation-threshold" => {
                i += 1;
                cfg.registry.deactivation_threshold = value(i - 1)?.parse().map_err(|_| usage(2))?;
            }
            "--granger-persistence" => {
                i += 1;
                cfg.registry.granger_persistence = value(i - 1)?.parse().map_err(|_| usage(2))?;
            }
            "--rizomatic-z-threshold" => {
                i += 1;
                cfg.registry.rizo_z_threshold = value(i - 1)?.parse().map_err(|_| usage(2))?;
            }
            "--once" => flags.once = true,
            "--status" => flags.status = true,
            "-h" | "--help" => return Err(usage(0)),
            other => {
                eprintln!("argumento desconhecido: {other}");
                return Err(usage(2));
            }
        }
        i += 1;
    }

    if flags.status {
        if flags.once || flags.ticks.is_some() || flags.interval_ms.is_some() {
            eprintln!("--status é somente leitura e não aceita --ticks/--interval-ms/--once");
            return Err(usage(2));
        }
        return Ok((flags, cfg));
    }
    if flags.once && flags.ticks.is_some() {
        eprintln!("--once e --ticks são mutuamente exclusivos");
        return Err(usage(2));
    }
    if cfg.shm_max_bytes < 1024 {
        eprintln!("--shm-max-bytes deve ser >= 1024");
        return Err(usage(2));
    }
    Ok((flags, cfg))
}

fn main() -> ExitCode {
    let (flags, cfg) = match parse_args() {
        Ok(v) => v,
        Err(code) => return code,
    };

    if flags.status {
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
    let ticks = if flags.once {
        1
    } else {
        flags.ticks.unwrap_or(0)
    };
    let interval_ms = flags.interval_ms.unwrap_or(1000);

    let mut svc = match Service::start(cfg) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("[{SERVICE_NAME}] falha ao iniciar: {e}");
            return ExitCode::from(1);
        }
    };

    println!(
        "[{SERVICE_NAME}] pid={} run={} build={} state_dir={} frame={} dodecatiad={} ticks={} interval_ms={}",
        std::process::id(),
        svc.run_id,
        svc.build,
        svc.cfg.state_dir.display(),
        svc.cfg.shm_path.display(),
        svc.cfg.dodecatiad_live_path.display(),
        if ticks == 0 { "inf".to_string() } else { ticks.to_string() },
        interval_ms
    );

    let mut ran: u64 = 0;
    loop {
        let rec = svc.tick();
        ran += 1;
        println!(
            "[{SERVICE_NAME}] cycle={} status={} changed={} reason={} history={} active={{c:{},f:{},p:{}}} frame={} dodec={} parquet={} dur_ms={:.3}",
            rec.cycle,
            rec.status,
            rec.changed,
            rec.change_reason,
            rec.history_length,
            rec.active_components,
            rec.active_faces,
            rec.active_pathways,
            rec.frame_verified,
            rec.dodecatiad_cycle.map(|c| c.to_string()).unwrap_or_else(|| "null".into()),
            rec.parquet_verified,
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
        "[{SERVICE_NAME}] done status={} cycles={} ok={} failed={} db={} metrics={} parquet={}",
        final_status,
        svc.cycles_total,
        svc.cycles_ok,
        svc.cycles_failed,
        svc.cfg.db_path().display(),
        svc.cfg.metrics_path().display(),
        svc.cfg.state_dir.join("parquet").display()
    );
    ExitCode::SUCCESS
}
