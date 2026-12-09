// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `kernel_ternary.rs` — readback bridge between the Gêmeo shadow verdict and
//! the kernel-side ternary proc shim (`/proc/omnimind/ternary*`).
//!
//! The gêmeo computes a 6-trit [`Tryte`] (`ShadowVerdict::packed_tryte`) every
//! tick. This module writes its balanced-ternary integer to the kernel shim and
//! reads the shim's state back, so the daemon can audit that the kernel saw the
//! same value (`seq`/`writes` prove the write reached the kernel register).
//!
//! **Disabled by default.** No proc file, kernel module, SSH tunnel or remote
//! host is touched unless the operator opts in via `OMNIMIND_KERNEL_TERNARY`
//! or the CLI flags of `omnimind-gemelo-daemon`. A failed bridge is advisory:
//! it never fails the gêmeo tick, and is persisted with `ok = 0` in the
//! `kernel_ternary_sync` SQLite table.
//!
//! Dual-mode contract (see `docs/KERNEL_TERNARY_BRIDGE.md`):
//! - `local`/`vm`/`native` → enabled, with that label as `environment`.
//! - `off`/`0`/`false`/`no` → disabled.
//! - `OMNIMIND_KERNEL_TERNARY_TRITS=1` writes six space-separated trits
//!   (least significant first) instead of the decimal integer.

use omnimind_ternary::Tryte;
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// Default proc write endpoint exposed by the `omnimind` kernel module.
pub const DEFAULT_WRITE_PATH: &str = "/proc/omnimind/ternary";
/// Default proc read endpoint (`tryte_6_value` + `seq` + `writes` JSON).
pub const DEFAULT_READ_PATH: &str = "/proc/omnimind/ternary_state";

/// Resolved configuration of the kernel ternary bridge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KernelTernaryConfig {
    /// Opt-in switch. `false` means the daemon never touches the proc files.
    pub enabled: bool,
    /// Free-form label recorded in the audit table (`vm`, `native`, `local`).
    pub environment: String,
    /// Proc-style file that accepts the tryte value (decimal or six trits).
    pub write_path: PathBuf,
    /// JSON state file written by the kernel shim for readback validation.
    pub read_path: PathBuf,
    /// Write `-1/0/1` trits instead of the signed decimal integer.
    pub write_as_trits: bool,
    /// Simulated mode (no kernel): after a successful write, echo the sent
    /// value as readback. Real `/proc` mode keeps the independent readback.
    pub echo: bool,
}

impl Default for KernelTernaryConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            environment: "native".to_string(),
            write_path: PathBuf::from(DEFAULT_WRITE_PATH),
            read_path: PathBuf::from(DEFAULT_READ_PATH),
            write_as_trits: false,
            echo: false,
        }
    }
}

/// Parses the `OMNIMIND_KERNEL_TERNARY` mode word. Returns `(enabled, label)`.
fn parse_mode(raw: &str, label: Option<String>) -> (bool, String) {
    let mode = raw.trim().to_ascii_lowercase();
    let enabled = match mode.as_str() {
        "off" | "0" | "false" | "no" => false,
        "local" | "vm" | "native" => true,
        _ => {
            eprintln!(
                "[gemelo] invalid OMNIMIND_KERNEL_TERNARY={raw:?}; expected off|local|vm|native — bridge disabled"
            );
            false
        }
    };
    let environment = label.unwrap_or_else(|| if enabled { mode } else { "native".to_string() });
    (enabled, environment)
}

/// Reads a `PathBuf` env var with a default, ignoring non-UTF8 values.
fn env_path(name: &str, default: &str) -> PathBuf {
    std::env::var_os(name)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(default))
}

/// True when an env flag is set to `1`, `true`, `yes` or `on`.
fn env_flag(name: &str) -> bool {
    std::env::var(name)
        .ok()
        .map(|v| {
            matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
        .unwrap_or(false)
}

impl KernelTernaryConfig {
    /// Resolves the bridge from the environment. Unknown mode words disable
    /// the bridge with a warning (fail-safe, never fail-fast).
    pub fn from_env() -> Self {
        let mode = std::env::var("OMNIMIND_KERNEL_TERNARY").unwrap_or_else(|_| "off".to_string());
        let label = std::env::var("OMNIMIND_KERNEL_TERNARY_ENV").ok();
        let (enabled, environment) = parse_mode(&mode, label);
        Self {
            enabled,
            environment,
            write_path: env_path("OMNIMIND_KERNEL_TERNARY_WRITE", DEFAULT_WRITE_PATH),
            read_path: env_path("OMNIMIND_KERNEL_TERNARY_READ", DEFAULT_READ_PATH),
            write_as_trits: env_flag("OMNIMIND_KERNEL_TERNARY_TRITS"),
            echo: env_flag("OMNIMIND_KERNEL_TERNARY_ECHO"),
        }
    }
}

/// State reported by the kernel shim's read endpoint.
#[derive(Debug, Deserialize)]
pub struct TernaryState {
    pub tryte_6_value: i16,
    #[serde(default)]
    pub seq: Option<i64>,
    #[serde(default)]
    pub writes: Option<i64>,
}

/// Audit record for one write + readback round trip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KernelTernarySync {
    pub cycle: u64,
    pub environment: String,
    /// Value written by the gêmeo (`ShadowVerdict::packed_tryte.to_i16()`).
    pub sent_value: i16,
    /// Value the kernel shim reports having stored.
    pub read_value: Option<i16>,
    /// Monotonic kernel write sequence, when reported by the shim.
    pub read_seq: Option<i64>,
    /// Number of writes the kernel counted, when reported by the shim.
    pub read_writes: Option<i64>,
    /// `true` only when the readback equals the sent value.
    pub ok: bool,
    /// `true` when the bridge was disabled and no I/O was attempted.
    pub skipped: bool,
    /// Human-readable reason for a failed readback (`None` on success).
    pub error: Option<String>,
}

/// Writes the shadow tryte to the proc shim and validates the readback.
pub struct KernelTernaryBridge {
    config: KernelTernaryConfig,
}

impl KernelTernaryBridge {
    pub fn new(config: KernelTernaryConfig) -> Self {
        Self { config }
    }

    pub fn config(&self) -> &KernelTernaryConfig {
        &self.config
    }

    /// Encodes a signed value for the kernel write endpoint: either the
    /// decimal integer or six space-separated balanced trits (LSB first).
    pub fn encode_value(&self, value: i16) -> String {
        if self.config.write_as_trits {
            let trits = Tryte::from_i16(value)
                .expect("shadow tryte value must be in [-364, 364]")
                .to_trits();
            let digits: Vec<i8> = trits.iter().map(|t| t.as_i8()).collect();
            format!(
                "{} {} {} {} {} {}\n",
                digits[0], digits[1], digits[2], digits[3], digits[4], digits[5]
            )
        } else {
            format!("{value}\n")
        }
    }

    /// Performs one write/readback round trip. Never returns an `Err`: every
    /// failure is captured in [`KernelTernarySync::error`] so the daemon keeps
    /// ticking even when the kernel module is absent (VM/Colab, QEMU guest).
    pub fn sync(&self, cycle: u64, value: i16) -> KernelTernarySync {
        let mut sync = KernelTernarySync {
            cycle,
            environment: self.config.environment.clone(),
            sent_value: value,
            read_value: None,
            read_seq: None,
            read_writes: None,
            ok: false,
            skipped: false,
            error: None,
        };
        if !self.config.enabled {
            sync.skipped = true;
            sync.error = Some("kernel ternary bridge disabled".to_string());
            return sync;
        }

        let payload = self.encode_value(value);
        if let Err(e) = std::fs::write(&self.config.write_path, payload.as_bytes()) {
            sync.error = Some(format!(
                "write {} failed: {e}",
                self.config.write_path.display()
            ));
            return sync;
        }

        if self.config.echo {
            // Simulated test double: no independent kernel register exists.
            sync.read_value = Some(value);
            sync.read_seq = None;
            sync.read_writes = None;
            sync.ok = true;
            return sync;
        }

        let raw = match std::fs::read_to_string(&self.config.read_path) {
            Ok(raw) => raw,
            Err(e) => {
                sync.error = Some(format!(
                    "read {} failed: {e}",
                    self.config.read_path.display()
                ));
                return sync;
            }
        };
        let state: TernaryState = match serde_json::from_str(&raw) {
            Ok(state) => state,
            Err(e) => {
                sync.error = Some(format!(
                    "invalid JSON in {}: {e}",
                    self.config.read_path.display()
                ));
                return sync;
            }
        };
        sync.read_value = Some(state.tryte_6_value);
        sync.read_seq = state.seq;
        sync.read_writes = state.writes;
        if state.tryte_6_value == value {
            sync.ok = true;
        } else {
            sync.error = Some(format!(
                "readback mismatch: sent {value}, kernel reported {}",
                state.tryte_6_value
            ));
        }
        sync
    }
}

/// Reads a JSON state file directly (useful for diagnostics/tests).
pub fn read_state(path: &Path) -> Result<TernaryState, Box<dyn std::error::Error>> {
    let raw = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&raw)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enabled_config(dir: &Path) -> KernelTernaryConfig {
        KernelTernaryConfig {
            enabled: true,
            environment: "vm".to_string(),
            write_path: dir.join("ternary"),
            read_path: dir.join("ternary_state"),
            write_as_trits: false,
            echo: false,
        }
    }

    fn write_state(config: &KernelTernaryConfig, value: i16, seq: i64, writes: i64) {
        std::fs::write(
            &config.read_path,
            format!("{{\"tryte_6_value\":{value},\"seq\":{seq},\"writes\":{writes}}}"),
        )
        .unwrap();
    }

    #[test]
    fn default_bridge_is_disabled() {
        let cfg = KernelTernaryConfig::default();
        assert!(!cfg.enabled);
        assert_eq!(cfg.environment, "native");
        assert_eq!(cfg.write_path, PathBuf::from(DEFAULT_WRITE_PATH));
        assert_eq!(cfg.read_path, PathBuf::from(DEFAULT_READ_PATH));
        assert!(!cfg.write_as_trits);
        assert!(!cfg.echo);
    }

    #[test]
    fn parse_mode_maps_env_words_to_switch_and_label() {
        for word in ["local", "vm", "native", "VM"] {
            let (enabled, label) = parse_mode(word, None);
            assert!(enabled, "{word} must enable the bridge");
            assert_eq!(label, word.to_ascii_lowercase());
        }
        for word in ["off", "0", "false", "no", "invalid"] {
            let (enabled, label) = parse_mode(word, None);
            assert!(!enabled, "{word} must disable the bridge");
            assert_eq!(label, "native");
        }
        let (enabled, label) = parse_mode("vm", Some("i5-bare-metal".to_string()));
        assert!(enabled);
        assert_eq!(label, "i5-bare-metal");
    }

    #[test]
    fn sync_writes_decimal_and_validates_readback() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = enabled_config(dir.path());
        write_state(&cfg, 123, 1, 1);
        let bridge = KernelTernaryBridge::new(cfg.clone());

        let sync = bridge.sync(21, 123);
        assert_eq!(
            std::fs::read_to_string(dir.path().join("ternary")).unwrap(),
            "123\n"
        );
        assert!(sync.ok);
        assert!(!sync.skipped);
        assert_eq!(sync.cycle, 21);
        assert_eq!(sync.environment, "vm");
        assert_eq!(sync.sent_value, 123);
        assert_eq!(sync.read_value, Some(123));
        assert_eq!(sync.read_seq, Some(1));
        assert_eq!(sync.read_writes, Some(1));
        assert_eq!(sync.error, None);
    }

    #[test]
    fn sync_writes_six_trits_in_trits_mode() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = enabled_config(dir.path());
        cfg.write_as_trits = true;
        write_state(&cfg, 280, 2, 2);
        let bridge = KernelTernaryBridge::new(cfg);

        let sync = bridge.sync(1, 280);
        assert_eq!(
            std::fs::read_to_string(dir.path().join("ternary")).unwrap(),
            "1 0 1 1 0 1\n"
        );
        assert!(sync.ok);
        assert_eq!(sync.read_seq, Some(2));
    }

    #[test]
    fn sync_mismatch_is_nonfatal_and_carries_readback() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = enabled_config(dir.path());
        write_state(&cfg, 122, 3, 3);
        let bridge = KernelTernaryBridge::new(cfg);

        let sync = bridge.sync(2, 123);
        assert!(!sync.ok);
        assert!(!sync.skipped);
        assert_eq!(sync.read_value, Some(122));
        assert_eq!(sync.read_seq, Some(3));
        assert!(sync.error.as_deref().unwrap().contains("mismatch"));
    }

    #[test]
    fn echo_mode_reports_sent_without_read() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = KernelTernaryConfig {
            enabled: true,
            environment: "simulated".to_string(),
            write_path: dir.path().join("ternary"),
            read_path: dir.path().join("missing_state"),
            write_as_trits: false,
            echo: true,
        };
        let sync = KernelTernaryBridge::new(cfg).sync(1, 42);
        assert!(sync.ok);
        assert_eq!(sync.read_value, Some(42));
        assert!(sync.read_seq.is_none());
        assert!(sync.error.is_none());
    }

    #[test]
    fn missing_proc_state_is_reported_without_io_error() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = enabled_config(dir.path());
        let bridge = KernelTernaryBridge::new(cfg);

        let sync = bridge.sync(3, 42);
        assert!(!sync.ok);
        assert!(sync.error.as_deref().unwrap().contains("read"));
        assert_eq!(sync.read_value, None);
    }

    #[test]
    fn disabled_bridge_is_skipped_and_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = enabled_config(dir.path());
        cfg.enabled = false;
        let bridge = KernelTernaryBridge::new(cfg);

        let sync = bridge.sync(4, 9);
        assert!(sync.skipped);
        assert!(!sync.ok);
        assert!(!dir.path().join("ternary").exists());
    }
}
