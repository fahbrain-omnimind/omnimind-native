// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-gemelo-daemon` — native Rust CLI for Daemon 54 Gêmeo
//! (`omnimind-sovereign-gemelo.service` parity).
//!
//! Usage:
//!   omnimind-gemelo-daemon [--once] [--ticks N]
//!       [--mode observer|full-twin|auto-failover]
//!       [--project-root PATH] [--shm-path PATH] [--db-path PATH]
//!       [--stale-threshold-s SECS] [--tick-interval-ms MS]

use omnimind_shadow::{
    DaemonTickKind, GemeloConfig, GemeloOperatingMode, SovereignGemelo54Daemon,
};
use std::path::PathBuf;

fn usage() -> ! {
    eprintln!(
        "usage: omnimind-gemelo-daemon [--once] [--ticks N] \
         [--mode observer|full-twin|auto-failover] [--project-root PATH] \
         [--shm-path PATH] [--db-path PATH] [--stale-threshold-s SECS] \
         [--tick-interval-ms MS]"
    );
    std::process::exit(2);
}

fn main() -> std::io::Result<()> {
    let mut mode = GemeloOperatingMode::ObserverOnly;
    let mut project_root: Option<PathBuf> = None;
    let mut shm_path: Option<PathBuf> = None;
    let mut db_path: Option<PathBuf> = None;
    let mut once = false;
    let mut ticks: Option<u64> = None;
    let mut stale_threshold_s = 1800.0f64;
    let mut tick_interval_ms: Option<u64> = None;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--once" => {
                once = true;
                i += 1;
            }
            "--ticks" => {
                i += 1;
                ticks = Some(args.get(i).and_then(|v| v.parse().ok()).unwrap_or_else(|| usage()));
                i += 1;
            }
            "--mode" => {
                i += 1;
                let m = args.get(i).map(|s| s.as_str()).unwrap_or_else(|| usage());
                mode = match m {
                    "observer" => GemeloOperatingMode::ObserverOnly,
                    "full-twin" => GemeloOperatingMode::NativeFullTwin,
                    "auto-failover" => GemeloOperatingMode::AutoFailover {
                        primary_stale_threshold_s: stale_threshold_s,
                    },
                    _ => usage(),
                };
                i += 1;
            }
            "--project-root" => {
                i += 1;
                project_root = Some(PathBuf::from(args.get(i).unwrap_or_else(|| usage())));
                i += 1;
            }
            "--shm-path" => {
                i += 1;
                shm_path = Some(PathBuf::from(args.get(i).unwrap_or_else(|| usage())));
                i += 1;
            }
            "--db-path" => {
                i += 1;
                db_path = Some(PathBuf::from(args.get(i).unwrap_or_else(|| usage())));
                i += 1;
            }
            "--stale-threshold-s" => {
                i += 1;
                stale_threshold_s = args
                    .get(i)
                    .and_then(|v| v.parse().ok())
                    .unwrap_or_else(|| usage());
                i += 1;
            }
            "--tick-interval-ms" => {
                i += 1;
                tick_interval_ms = Some(
                    args.get(i)
                        .and_then(|v| v.parse().ok())
                        .unwrap_or_else(|| usage()),
                );
                i += 1;
            }
            _ => usage(),
        }
    }

    // Re-apply the threshold if it was overridden after --mode.
    if let GemeloOperatingMode::AutoFailover { .. } = mode {
        mode = GemeloOperatingMode::AutoFailover {
            primary_stale_threshold_s: stale_threshold_s,
        };
    }

    let mut config = project_root
        .map(GemeloConfig::for_project_root)
        .unwrap_or_else(GemeloConfig::from_env);
    config.mode = mode;
    if let Some(p) = shm_path {
        config.nsh_shm_path = p;
    }
    if let Some(p) = db_path {
        config.sqlite_path = p;
    }
    if let Some(ms) = tick_interval_ms {
        config.tick_interval_ms = ms;
    }
    if once {
        ticks = Some(1);
    }

    let rt = tokio::runtime::Runtime::new()?;
    rt.block_on(async move {
        let mut daemon = SovereignGemelo54Daemon::new(config);
        if let Some(n) = ticks {
            for _ in 0..n {
                match daemon.tick_once() {
                    Ok(out) => {
                        println!(
                            "[gemelo] tick={} kind={:?} failover={} kleene={} syndrome={} nsh={}",
                            out.cycle,
                            out.kind,
                            out.failover_engaged,
                            out.shadow.kleene_gate,
                            out.shadow.syndrome_7,
                            out.nsh_published
                        );
                        if out.kind == DaemonTickKind::NativeFullTwin {
                            if let Some(lr) = &out.loop_result {
                                println!(
                                    "[gemelo]   loop_cycle={} success={} phi_est={:.4} modules={}",
                                    lr.cycle_number,
                                    lr.success,
                                    lr.phi_estimate,
                                    lr.modules_executed.len()
                                );
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("[gemelo] tick error: {e}");
                        break;
                    }
                }
            }
            let nutrient = daemon.shutdown_and_deglutition()?;
            println!(
                "[gemelo] shutdown complete — nutrient {} preserved",
                nutrient.file_name()
            );
        } else {
            daemon.run(None).await?;
        }
        Ok::<(), std::io::Error>(())
    })
}
