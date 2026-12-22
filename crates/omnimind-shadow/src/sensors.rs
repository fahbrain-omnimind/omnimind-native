// SPDX-License-Identifier: Apache-2.0
//! `sensors.rs` — Real hardware sensor collection for the Gêmeo (Daemon 54).
//!
//! Direct reads of `/proc` and `/sys` without fork/subprocess overhead —
//! a native port of the lightweight readers in `sovereign_daemon_54.py`
//! (`_read_meminfo_kib`, `_read_cpu_temp_c_lightweight`,
//! `_runtime_pressure_level`) fused with the Rust-shadow calibrated levels.
//!
//! Pressure levels are the calibrated ternary set used by the observer:
//! `nominal` | `moderate` | `critical`, mapped onto Kleene [`Trit`]s
//! (`Pos`/`Zero`/`Neg`) so `evaluate_shadow_verdict` can gate on real soma.

use omnimind_ternary::Trit;
use serde::{Deserialize, Serialize};
use std::fs;

/// Serde adapter: serializes [`Trit`] as its `i8` (`-1|0|+1`), decodes with
/// `from_i8` and maps invalid values to `Zero` (TRMU — never fabricate).
mod serde_trit {
    use omnimind_ternary::Trit;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(t: &Trit, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_i8(t.as_i8())
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Trit, D::Error> {
        Ok(Trit::from_i8(i8::deserialize(d)?).unwrap_or(Trit::Zero))
    }
}

/// Physical sensor snapshot of the soma (the Real of the Borromean knot).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemSensorsSnapshot {
    pub mem_total_kib: u64,
    pub mem_available_kib: u64,
    pub mem_used_pct: f64,
    pub swap_total_kib: u64,
    pub swap_used_kib: u64,
    pub swap_used_gb: f64,
    pub swap_used_ratio: f64,
    pub max_cpu_temp_c: f64,
    pub psi_cpu_some_avg10: f64,
    pub load1: f64,
    pub load5: f64,
    pub load15: f64,
    pub cpu_count: usize,
    pub load_ratio: f64,
    /// Calibrated level: `"nominal"` | `"moderate"` | `"critical"`.
    pub pressure_level: String,
    /// Kleene trit for aggregate pressure (`Pos`/`Zero`/`Neg`).
    #[serde(with = "serde_trit")]
    pub pressure_trit: Trit,
    /// Kleene trit for the thermal axis.
    #[serde(with = "serde_trit")]
    pub thermal_trit: Trit,
    pub timestamp_utc: String,
}

impl SystemSensorsSnapshot {
    /// Collects a real snapshot from `/proc` + `/sys` (zero stubs).
    pub fn collect() -> Self {
        let (mem_total, mem_avail, mem_pct, swap_total, swap_used, swap_gb) =
            Self::read_meminfo();
        let swap_used_ratio = if swap_total > 0 {
            (swap_used as f64) / (swap_total as f64)
        } else {
            0.0
        };
        let mem_avail_ratio = if mem_total > 0 {
            (mem_avail as f64) / (mem_total as f64)
        } else {
            1.0
        };
        let cpu_temp = Self::read_max_cpu_temp();
        let psi_avg10 = Self::read_psi_cpu_avg10();
        let (load1, load5, load15) = Self::read_loadavg();
        let cpu_count = Self::read_cpu_count();
        let load_ratio = load1 / (cpu_count.max(1) as f64);

        // Calibrated thresholds (parity with `_runtime_pressure_level` +
        // Rust-shadow thermal/PSI calibration):
        //   critical → psi>50 | load_ratio≥2.0 | mem_avail≤0.12 | swap≥0.75 | temp>85
        //   moderate → psi>20 | load_ratio≥1.2 | mem_avail≤0.20 | swap≥0.50 | temp>70
        let pressure_level = if psi_avg10 > 50.0
            || load_ratio >= 2.0
            || mem_avail_ratio <= 0.12
            || swap_used_ratio >= 0.75
            || cpu_temp > 85.0
        {
            "critical"
        } else if psi_avg10 > 20.0
            || load_ratio >= 1.2
            || mem_avail_ratio <= 0.20
            || swap_used_ratio >= 0.50
            || cpu_temp > 70.0
        {
            "moderate"
        } else {
            "nominal"
        };

        let pressure_trit = match pressure_level {
            "critical" => Trit::Neg,
            "moderate" => Trit::Zero,
            _ => Trit::Pos,
        };
        // Thermal axis: >85°C degraded (Neg), 70–85°C TRMU (Zero), unreadable
        // temp (0.0 sentinel) stays TRMU — never fabricate healthy.
        let thermal_trit = if cpu_temp <= 0.0 {
            Trit::Zero
        } else if cpu_temp > 85.0 {
            Trit::Neg
        } else if cpu_temp > 70.0 {
            Trit::Zero
        } else {
            Trit::Pos
        };

        Self {
            mem_total_kib: mem_total,
            mem_available_kib: mem_avail,
            mem_used_pct: mem_pct,
            swap_total_kib: swap_total,
            swap_used_kib: swap_used,
            swap_used_gb: swap_gb,
            swap_used_ratio,
            max_cpu_temp_c: cpu_temp,
            psi_cpu_some_avg10: psi_avg10,
            load1,
            load5,
            load15,
            cpu_count,
            load_ratio,
            pressure_level: pressure_level.to_string(),
            pressure_trit,
            thermal_trit,
            timestamp_utc: chrono::Utc::now().to_rfc3339(),
        }
    }

    /// `/proc/meminfo` → (total, available, used_pct, swap_total, swap_used, swap_gb).
    fn read_meminfo() -> (u64, u64, f64, u64, u64, f64) {
        let content = fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let (mut total, mut avail, mut swap_tot, mut swap_free, mut swap_cached) =
            (0u64, 0u64, 0u64, 0u64, 0u64);
        for line in content.lines() {
            let mut parts = line.split_whitespace();
            let key = parts.next().unwrap_or("");
            let val: u64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            match key {
                "MemTotal:" => total = val,
                "MemAvailable:" => avail = val,
                "SwapTotal:" => swap_tot = val,
                "SwapFree:" => swap_free = val,
                "SwapCached:" => swap_cached = val,
                _ => {}
            }
        }
        let used = total.saturating_sub(avail);
        let mem_pct = if total > 0 {
            (used as f64 / total as f64) * 100.0
        } else {
            0.0
        };
        let swap_used = swap_tot.saturating_sub(swap_free).saturating_sub(swap_cached);
        let swap_gb = (swap_used as f64) / (1024.0 * 1024.0);
        (total, avail, mem_pct, swap_tot, swap_used, swap_gb)
    }

    /// `/sys/class/hwmon` (CPU sensors) with fallback to `/sys/class/thermal/thermal_zone*/temp` → max °C.
    fn read_max_cpu_temp() -> f64 {
        let mut max_temp = 0.0f64;
        if let Ok(entries) = fs::read_dir("/sys/class/hwmon") {
            for entry in entries.flatten() {
                let name = fs::read_to_string(entry.path().join("name"))
                    .unwrap_or_default()
                    .trim()
                    .to_ascii_lowercase();
                if matches!(name.as_str(), "coretemp" | "k10temp" | "zenpower" | "cpu_thermal") {
                    if let Ok(hw_entries) = fs::read_dir(entry.path()) {
                        for hw in hw_entries.flatten() {
                            let fname = hw.file_name().to_string_lossy().into_owned();
                            if fname.starts_with("temp") && fname.ends_with("_input") {
                                if let Ok(raw) = fs::read_to_string(hw.path()) {
                                    if let Ok(milli_c) = raw.trim().parse::<f64>() {
                                        let temp_c = milli_c / 1000.0;
                                        if temp_c.is_finite() && temp_c > max_temp && temp_c < 150.0 {
                                            max_temp = temp_c;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if max_temp > 0.0 {
            return max_temp;
        }
        if let Ok(entries) = fs::read_dir("/sys/class/thermal") {
            for entry in entries.flatten() {
                if !entry.file_name().to_string_lossy().starts_with("thermal_zone") {
                    continue;
                }
                if let Ok(raw) = fs::read_to_string(entry.path().join("temp")) {
                    if let Ok(milli_c) = raw.trim().parse::<f64>() {
                        let temp_c = milli_c / 1000.0;
                        if temp_c.is_finite() && temp_c > max_temp && temp_c < 150.0 {
                            max_temp = temp_c;
                        }
                    }
                }
            }
        }
        max_temp
    }

    /// `/proc/pressure/cpu` → `some avg10` (PSI stall percentage).
    fn read_psi_cpu_avg10() -> f64 {
        let content = fs::read_to_string("/proc/pressure/cpu").unwrap_or_default();
        for line in content.lines() {
            if line.starts_with("some") {
                for token in line.split_whitespace() {
                    if let Some(v) = token.strip_prefix("avg10=") {
                        return v.parse::<f64>().ok().filter(|x| x.is_finite()).unwrap_or(0.0);
                    }
                }
            }
        }
        0.0
    }

    /// `/proc/loadavg` → (load1, load5, load15).
    fn read_loadavg() -> (f64, f64, f64) {
        let content = fs::read_to_string("/proc/loadavg").unwrap_or_default();
        let mut it = content.split_whitespace();
        let l1 = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
        let l5 = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
        let l15 = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
        (l1, l5, l15)
    }

    /// Logical CPU count from `/proc/cpuinfo` (fallback 1).
    fn read_cpu_count() -> usize {
        let content = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
        let n = content
            .lines()
            .filter(|l| l.starts_with("processor"))
            .count();
        n.max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collect_reads_real_proc_and_sys() {
        let snap = SystemSensorsSnapshot::collect();
        assert!(snap.mem_total_kib > 0);
        assert!(snap.mem_available_kib <= snap.mem_total_kib);
        assert!((0.0..=100.0).contains(&snap.mem_used_pct));
        assert!(snap.psi_cpu_some_avg10 >= 0.0);
        assert!(snap.load1 >= 0.0 && snap.load15 >= 0.0);
        assert!(snap.cpu_count >= 1);
        assert!(matches!(
            snap.pressure_level.as_str(),
            "nominal" | "moderate" | "critical"
        ));
    }

    #[test]
    fn trit_mapping_is_kleene_consistent() {
        let snap = SystemSensorsSnapshot::collect();
        let expected = match snap.pressure_level.as_str() {
            "critical" => Trit::Neg,
            "moderate" => Trit::Zero,
            _ => Trit::Pos,
        };
        assert_eq!(snap.pressure_trit, expected);
        // Thermal trit never fabricates Pos from an unreadable sensor.
        if snap.max_cpu_temp_c <= 0.0 {
            assert_eq!(snap.thermal_trit, Trit::Zero);
        }
    }
}
