// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Standalone pure-Rust daemon for `omnimind-freud10d-loader.service` (DD-07).
//!
//! Replaces the Python 30s polling wrapper (`freud10d_kernel_loader.py`) while
//! preserving exact `/proc/omnimind/freud10d_state` and `.omnimind/live/freud10d_kernel_loader_latest.json`
//! output contracts.

use chrono::{DateTime, Utc};
use omnimind_kernel_core::freud10d::{
    build_perception, format_proc_payload, state_x1000_map, Freud10DApparatus, N_NEURONS_DEFAULT,
};
use rusqlite::{Connection, OpenFlags};
use serde_json::{json, Value};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const PROC_FREUD10D: &str = "/proc/omnimind/freud10d_state";
const MAX_STALE_S: f64 = 300.0;

struct CliArgs {
    watch: bool,
    interval_s: u64,
    n_neurons: usize,
    project_root: PathBuf,
}

fn parse_args() -> CliArgs {
    let mut watch = false;
    let mut interval_s: u64 = 30;
    let mut n_neurons: usize = N_NEURONS_DEFAULT;
    let mut project_root = env::var("PROJECT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

    let args: Vec<String> = env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--watch" => watch = true,
            "--interval" if i + 1 < args.len() => {
                interval_s = args[i + 1].parse::<u64>().unwrap_or(30).max(1);
                i += 1;
            }
            "--n-neurons" if i + 1 < args.len() => {
                n_neurons = args[i + 1]
                    .parse::<usize>()
                    .unwrap_or(N_NEURONS_DEFAULT)
                    .max(1);
                i += 1;
            }
            "--project-root" if i + 1 < args.len() => {
                project_root = PathBuf::from(&args[i + 1]);
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }

    CliArgs {
        watch,
        interval_s,
        n_neurons,
        project_root,
    }
}

fn epoch_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn parse_recorded_at(val: rusqlite::types::ValueRef<'_>) -> Option<f64> {
    match val {
        rusqlite::types::ValueRef::Real(f) => Some(f),
        rusqlite::types::ValueRef::Integer(i) => Some(i as f64),
        rusqlite::types::ValueRef::Text(bytes) => {
            let s = std::str::from_utf8(bytes).ok()?.trim();
            if s.is_empty() {
                return None;
            }
            if let Ok(f) = s.parse::<f64>() {
                return Some(f);
            }
            DateTime::parse_from_rfc3339(s)
                .ok()
                .map(|dt| dt.timestamp() as f64 + (dt.timestamp_subsec_nanos() as f64) * 1e-9)
        }
        _ => None,
    }
}

fn read_latest_primary_payload(db_path: &Path) -> Option<(Value, Option<f64>)> {
    if !db_path.exists() {
        return None;
    }
    let conn = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    let _ = conn.busy_timeout(Duration::from_millis(3000));

    let query_primary = "SELECT recorded_at, payload_json FROM sovereign_primary_runtime_snapshots WHERE writer_source = 'sovereign_primary' ORDER BY rowid DESC LIMIT 1";
    let query_any = "SELECT recorded_at, payload_json FROM sovereign_primary_runtime_snapshots ORDER BY rowid DESC LIMIT 1";

    let row = conn
        .query_row(query_primary, [], |r| {
            let rec = parse_recorded_at(r.get_ref(0)?);
            let pj: String = r.get(1)?;
            Ok((rec, pj))
        })
        .ok()
        .or_else(|| {
            conn.query_row(query_any, [], |r| {
                let rec = parse_recorded_at(r.get_ref(0)?);
                let pj: String = r.get(1)?;
                Ok((rec, pj))
            })
            .ok()
        })?;

    let payload: Value = serde_json::from_str(&row.1).ok()?;
    if payload.is_object() {
        Some((payload, row.0))
    } else {
        None
    }
}

fn read_proc_freud10d() -> Value {
    fs::read_to_string(PROC_FREUD10D)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_else(|| json!({}))
}

fn atomic_write_json(path: &Path, content: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("tmp.{}", process::id()));
    fs::write(&tmp, content)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

fn run_once(apparatus: &mut Freud10DApparatus, args: &CliArgs) -> bool {
    let db_path = args
        .project_root
        .join("data")
        .join("monitor")
        .join("sovereign_primary_runtime.sqlite");
    let Some((payload, recorded_at)) = read_latest_primary_payload(&db_path) else {
        eprintln!("[freud10d_loader_rs] WARN: SQLite primary indisponível ou vazio");
        return false;
    };

    let age_s = epoch_now() - recorded_at.unwrap_or(0.0);
    if age_s > MAX_STALE_S {
        eprintln!(
            "[freud10d_loader_rs] WARN: SQLite primary stale ({age_s:.1}s > {MAX_STALE_S:.1}s)"
        );
    }

    let (perception, meta) = build_perception(&payload, apparatus.n_neurons);
    let (consciousness, state_vec) = apparatus.forward(&perception);
    let state_x1000 = state_x1000_map(&state_vec);
    let proc_payload = format_proc_payload(&state_vec);

    let cycle_label = payload
        .get("cycle")
        .map(|v| v.to_string())
        .unwrap_or_else(|| "?".to_string());
    let omega_x1000 = state_x1000.get("omega").copied().unwrap_or(0);
    println!(
        "[freud10d_loader_rs] cycle={cycle_label} age={age_s:.1}s mode={} dbg_terms={} consciousness={consciousness:.4} state.omega_x1000={omega_x1000}",
        meta.mode, meta.epsilon_debug_terms_used_n
    );

    if let Err(err) = fs::write(PROC_FREUD10D, proc_payload.as_bytes()) {
        eprintln!("[freud10d_loader_rs] ERROR: falha ao escrever {PROC_FREUD10D}: {err}");
        return false;
    }

    let ego_runtime_ref: Value = fs::read_to_string("/proc/omnimind/ego_runtime_state")
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_else(|| json!({}));

    let snap = json!({
        "loader_version": "2.0-rust-native",
        "rust_crate_version": env!("CARGO_PKG_VERSION"),
        "injected_at": Utc::now().to_rfc3339(),
        "source_payload_recorded_at": recorded_at,
        "source_payload_age_s": age_s,
        "perception_meta": meta,
        "consciousness_omega": consciousness as f64,
        "state_vec_float": state_vec.iter().map(|v| *v as f64).collect::<Vec<_>>(),
        "state_vec_x1000": state_x1000,
        "kernel_proc_state": read_proc_freud10d(),
        "ego_runtime_ref": ego_runtime_ref,
    });
    let snap_path = args
        .project_root
        .join(".omnimind")
        .join("live")
        .join("freud10d_kernel_loader_latest.json");
    if let Ok(text) = serde_json::to_string_pretty(&snap) {
        let _ = atomic_write_json(&snap_path, &text);
    }
    true
}

fn main() {
    let args = parse_args();
    let mut apparatus = Freud10DApparatus::new(args.n_neurons);
    println!(
        "[freud10d_loader_rs] Aparato Rust iniciado n_neurons={} version={} watch={} interval={}s",
        args.n_neurons,
        env!("CARGO_PKG_VERSION"),
        args.watch,
        args.interval_s
    );

    if args.watch {
        loop {
            let _ = run_once(&mut apparatus, &args);
            thread::sleep(Duration::from_secs(args.interval_s));
        }
    } else if !run_once(&mut apparatus, &args) {
        process::exit(1);
    }
}
