// SPDX-License-Identifier: Apache-2.0
//! Configurable runtime paths without hardcoded Colab (`/content/...`) defaults.
//!
//! Precedence: explicit `OMNIMIND_*` environment variables first, then XDG /
//! `HOME` / relative CWD defaults. Never falls back to `/content/...`.

use std::path::{Path, PathBuf};

fn env_or(key: &str, default: impl FnOnce() -> PathBuf) -> PathBuf {
    match std::env::var_os(key) {
        Some(v) if !v.is_empty() => PathBuf::from(v),
        _ => default(),
    }
}

/// User home directory (`OMNIMIND_HOME` -> `HOME` / `USERPROFILE` -> `.`).
pub fn home_dir() -> PathBuf {
    env_or("OMNIMIND_HOME", || {
        env_or("HOME", || env_or("USERPROFILE", || PathBuf::from(".")))
    })
}

/// General data directory (`OMNIMIND_DATA_DIR` -> `$OMNIMIND_HOME/data`).
pub fn data_dir() -> PathBuf {
    env_or("OMNIMIND_DATA_DIR", || home_dir().join("data"))
}

/// Daemon run root (`OMNIMIND_RUN_ROOT` -> `$XDG_RUNTIME_DIR/omnimind` -> `<tmp>/omnimind/run`).
pub fn run_root() -> PathBuf {
    env_or("OMNIMIND_RUN_ROOT", || {
        std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_dir())
            .map(|p| p.join("omnimind"))
            .unwrap_or_else(|| std::env::temp_dir().join("omnimind").join("run"))
    })
}

/// Project root (`OMNIMIND_PROJECT_ROOT` -> `PROJECT_ROOT` -> `.`).
pub fn project_root() -> PathBuf {
    env_or("OMNIMIND_PROJECT_ROOT", || {
        env_or("PROJECT_ROOT", || PathBuf::from("."))
    })
}

/// Hugging Face parquet lake root (`OMNIMIND_HF_DATA_ROOT` -> `data/parquet_lake`).
pub fn hf_data_root() -> PathBuf {
    env_or("OMNIMIND_HF_DATA_ROOT", || PathBuf::from("data/parquet_lake"))
}

/// Biological dataset root (`OMNIMIND_BIO_DATA_ROOT` -> `data/bio`).
pub fn bio_data_root() -> PathBuf {
    env_or("OMNIMIND_BIO_DATA_ROOT", || PathBuf::from("data/bio"))
}

/// Checks that a required directory exists, returning an actionable error instead of a Colab fallback.
pub fn require_dir<'a>(path: &'a Path, env_hint: &str) -> Result<&'a Path, String> {
    if path.is_dir() {
        Ok(path)
    } else {
        Err(format!(
            "required directory does not exist: {} (set {})",
            path.display(),
            env_hint
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_never_point_to_colab_content() {
        for p in [hf_data_root(), bio_data_root(), project_root()] {
            let s = p.to_string_lossy();
            assert!(!s.starts_with("/content/"), "unexpected Colab path: {s}");
        }
    }
}
