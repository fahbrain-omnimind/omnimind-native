// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Helpers de diretório e ciclo.
//!
//! Cada snapshot tem um "lake" (ex.: `parquet/ternary_cycles` ou
//! `parquet/shadow_ticks`) com partições de um ciclo (`part-<cycle:06>.parquet`)
//! dentro de uma data (`dt=YYYY-MM-DD`) e de um run (`run=<run-sanitizado>`).
//! Estes helpers são compartilhados por todos os 7 `snapshot.rs`.

use chrono::{DateTime, Utc};
use std::path::{Path, PathBuf};

/// Nome do diretório raiz do lake (`<root>/parquet/<lake>`).
pub const PARQUET_ROOT: &str = "parquet";

/// Sanitiza um identificador livre (`run_id`, `lake`) para caber em componente
/// de caminho: só `[A-Za-z0-9_-]` sobrevive; o resto vira `_`.
#[inline]
pub fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Data `YYYY-MM-DD` (UTC) de um timestamp em segundos (epoch).
pub fn dt_utc(ts: f64) -> String {
    DateTime::<Utc>::from_timestamp(ts as i64, 0)
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "1970-01-01".to_string())
}

/// Caminho da partição de um ciclo:
/// `<root>/parquet/<lake>/dt=<date>/run=<run>/part-<cycle:06>.parquet`.
pub fn partition_path(root: &Path, lake: &str, run_id: &str, ts: f64, cycle: u32) -> PathBuf {
    root.join(PARQUET_ROOT)
        .join(sanitize(lake))
        .join(format!("dt={}", dt_utc(ts)))
        .join(format!("run={}", sanitize(run_id)))
        .join(format!("part-{cycle:06}.parquet"))
}

/// Diretório onde a partição de um ciclo de um run viveria:
/// `<root>/parquet/<lake>/dt=<date>/run=<run>`.
pub fn cycle_dir(root: &Path, lake: &str, run_id: &str, ts: f64) -> PathBuf {
    root.join(PARQUET_ROOT)
        .join(sanitize(lake))
        .join(format!("dt={}", dt_utc(ts)))
        .join(format!("run={}", sanitize(run_id)))
}

/// Diretório do lake: `<root>/parquet/<lake>`.
pub fn lake_dir(root: &Path, lake: &str) -> PathBuf {
    root.join(PARQUET_ROOT).join(sanitize(lake))
}
