// SPDX-License-Identifier: Apache-2.0
//! Physical bit layer — Landauer energy / RAPL power / thermal envelope.
//!
//! Faithful technical port of the i5 `landauer_dodecatiad_bridge.py` formulas:
//!
//! ```text
//! E_bit(T)            = k_B · T_K · ln 2          [J/bit]  (Landauer limit)
//! bit_flow            = P_real / E_bit(T)         [bits/s]
//! bit_flow_max        = P_TDP  / E_bit(T)         [bits/s]
//! gamma_energy_surplus = 1 − P_real / P_TDP
//! epsilon_somatic_heat = clip01((T − 45) / (Tjmax − 45))
//! phi_capacity_factor  = P_real / P_TDP  (= bit_flow / bit_flow_max)
//! ```
//!
//! `bit_flow` here is the *erasure-equivalent upper bound* implied by measured
//! power at the Landauer limit — it is not a measurement of logical erasures.
//! Missing sensors stay `None` (never fabricated zeros), consistent with the
//! project's Epistemic Negative contract.

use serde::{Deserialize, Serialize};
use std::time::Instant;

/// Boltzmann constant (J/K).
pub const BOLTZMANN_KB: f64 = 1.380_649e-23;
/// Long-term package power limit (PL1) of the reference host (i5-10300H).
pub const DEFAULT_TDP_W: f64 = 45.0;
/// Short-term power limit (PL2) of the reference host.
pub const DEFAULT_PL2_W: f64 = 90.0;
/// Junction limit used when the MSR/spec value is unavailable.
pub const DEFAULT_TJMAX_C: f64 = 100.0;
/// Lower bound of the useful thermal band (bridge constant).
pub const THERMAL_FLOOR_C: f64 = 45.0;
/// Reference temperature for `E_bit_300k` (standard reference, 26.85 °C).
pub const REFERENCE_T_K: f64 = 300.0;

/// Landauer energy per bit at temperature `t_k` (Kelvin).
pub fn landauer_bit_energy_j(t_k: f64) -> f64 {
    BOLTZMANN_KB * t_k * std::f64::consts::LN_2
}

/// `bit_flow = P / E_bit`; `None` when either input is unavailable or non-positive.
pub fn bit_flow_rate(power_w: Option<f64>, e_bit_j: Option<f64>) -> Option<f64> {
    match (power_w, e_bit_j) {
        (Some(p), Some(e)) if p >= 0.0 && e > 0.0 && e.is_finite() => Some(p / e),
        _ => None,
    }
}

/// `1 − P/TDP` (may be negative above PL1/turbo — an investment, not an error).
pub fn gamma_energy_surplus(power_w: Option<f64>, tdp_w: f64) -> Option<f64> {
    power_w.filter(|_| tdp_w > 0.0).map(|p| 1.0 - p / tdp_w)
}

/// Somatic heat in `[0,1]`: `(T − 45)/(Tjmax − 45)`.
pub fn epsilon_somatic_heat(temp_c: Option<f64>, tjmax_c: f64, floor_c: f64) -> Option<f64> {
    temp_c.map(|t| ((t - floor_c) / (tjmax_c - floor_c).max(1.0)).clamp(0.0, 1.0))
}

/// Capacity factor `P/TDP` in `[0,1]` (clipped; above PL1 saturates).
pub fn phi_capacity_factor(power_w: Option<f64>, tdp_w: f64) -> Option<f64> {
    power_w
        .filter(|_| tdp_w > 0.0)
        .map(|p| (p / tdp_w).clamp(0.0, 1.0))
}

/// One physical-bit snapshot.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LandauerState {
    pub timestamp: String,
    pub cpu_temp_c: Option<f64>,
    pub cpu_temp_k: Option<f64>,
    pub temp_source: String,
    pub tjmax_c: f64,
    pub e_bit_j: Option<f64>,
    pub e_bit_300k_j: f64,
    pub rapl_energy_j: Option<f64>,
    pub rapl_power_w: Option<f64>,
    pub bit_flow_rate: Option<f64>,
    pub bit_flow_max: Option<f64>,
    pub gamma_energy_surplus: Option<f64>,
    pub epsilon_somatic_heat: Option<f64>,
    pub phi_capacity_factor: Option<f64>,
    pub governor: String,
    pub scaling_driver: String,
    pub tdp_w: f64,
}

/// Tracker holding the previous RAPL reading for power deltas.
#[derive(Debug, Clone)]
pub struct LandauerTracker {
    pub tdp_w: f64,
    pub pl2_w: f64,
    pub tjmax_c: f64,
    prev: Option<(f64, Instant)>,
    pub history: std::collections::VecDeque<LandauerState>,
    pub history_cap: usize,
}

/// Reads a single sysfs integer (in microwatts or millidegrees) if available.
fn read_sysfs_i64(path: &str) -> Option<i64> {
    std::fs::read_to_string(path).ok()?.trim().parse::<i64>().ok()
}

/// Detects host package TDP (PL1) and PL2 in Watts from sysfs powercap or env overrides.
/// Returns `(pl1_w, pl2_w, source)` without silently assuming i5-10300H constants on VMs.
pub fn detect_machine_power_caps() -> (Option<f64>, Option<f64>, &'static str) {
    let env_pl1 = std::env::var("OMNIMIND_TDP_W")
        .ok()
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v > 0.0);
    let env_pl2 = std::env::var("OMNIMIND_PL2_W")
        .ok()
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v > 0.0);
    if env_pl1.is_some() || env_pl2.is_some() {
        return (env_pl1, env_pl2, "env");
    }

    let pl1_uw = read_sysfs_i64("/sys/class/powercap/intel-rapl:0/constraint_0_power_limit_uw")
        .filter(|&v| v > 0)
        .map(|v| v as f64 / 1_000_000.0);
    let pl2_uw = read_sysfs_i64("/sys/class/powercap/intel-rapl:0/constraint_1_power_limit_uw")
        .filter(|&v| v > 0)
        .map(|v| v as f64 / 1_000_000.0);
    if pl1_uw.is_some() || pl2_uw.is_some() {
        return (pl1_uw, pl2_uw, "powercap_sysfs");
    }

    (None, None, "unavailable")
}

/// Detects host Tjmax (°C) from sysfs thermal trip points (`critical`/`max`) or env override.
pub fn detect_machine_tjmax_c() -> (Option<f64>, &'static str) {
    if let Some(env_tj) = std::env::var("OMNIMIND_TJMAX_C")
        .ok()
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite() && (60.0..=130.0).contains(v))
    {
        return (Some(env_tj), "env");
    }

    let mut best: Option<f64> = None;
    if let Ok(entries) = std::fs::read_dir("/sys/class/thermal") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name_s = name.to_string_lossy();
            if !name_s.starts_with("thermal_zone") {
                continue;
            }
            let zdir = entry.path();
            for idx in 0..8 {
                let tpath = zdir.join(format!("trip_point_{idx}_type"));
                let vpath = zdir.join(format!("trip_point_{idx}_temp"));
                let Ok(tp_type) = std::fs::read_to_string(&tpath) else {
                    continue;
                };
                let tp_type = tp_type.trim();
                if tp_type != "critical" && tp_type != "max" {
                    continue;
                }
                if let Some(mc) = vpath.to_str().and_then(read_sysfs_i64) {
                    let c = mc as f64 / 1000.0;
                    if (60.0..=130.0).contains(&c) {
                        best = Some(best.map_or(c, |prev| prev.max(c)));
                    }
                }
            }
        }
    }
    if best.is_some() {
        return (best, "thermal_sysfs");
    }

    (None, "unavailable")
}

/// Host-neutral vCPU-scaled TDP estimate when physical powercap is absent (e.g. VM/container).
pub fn host_neutral_tdp_estimate_w() -> f64 {
    std::thread::available_parallelism()
        .map(|n| (n.get() as f64 * 5.0).clamp(15.0, 250.0))
        .unwrap_or(DEFAULT_TDP_W)
}

impl Default for LandauerTracker {
    fn default() -> Self {
        let (pl1, pl2, _) = detect_machine_power_caps();
        let (tjmax, _) = detect_machine_tjmax_c();
        let tdp_w = pl1.unwrap_or_else(host_neutral_tdp_estimate_w);
        let pl2_w = pl2.unwrap_or(tdp_w * 2.0);
        Self {
            tdp_w,
            pl2_w,
            tjmax_c: tjmax.unwrap_or(DEFAULT_TJMAX_C),
            prev: None,
            history: std::collections::VecDeque::new(),
            history_cap: 256,
        }
    }
}

fn read_sysfs_string(path: &str) -> String {
    std::fs::read_to_string(path)
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

/// Reads the package RAPL energy counter in Joules (`intel-rapl:0`).
/// Returns `None` when the platform does not expose RAPL (common in VMs).
fn read_package_energy_j() -> Option<f64> {
    let counters = crate::multilattice::read_rapl_energy_uj();
    counters
        .get("intel-rapl:0")
        .map(|uj| *uj as f64 / 1_000_000.0)
}

impl LandauerTracker {
    /// Samples temperature, RAPL power delta and derives the bit layer.
    pub fn sample(&mut self) -> LandauerState {
        let (temp_c, temp_source) = match crate::thermal::read_cpu_temp_celsius() {
            Some(t) => (Some(t), "hwmon".to_string()),
            None => (None, "unavailable".to_string()),
        };
        let temp_k = temp_c.map(|c| c + 273.15);
        let e_bit = temp_k.map(landauer_bit_energy_j);
        let e_bit_300k = landauer_bit_energy_j(REFERENCE_T_K);

        let energy_j = read_package_energy_j();
        let now = Instant::now();
        let power_w = match (energy_j, self.prev) {
            (Some(current), Some((last, last_t))) => {
                let dt = now.duration_since(last_t).as_secs_f64();
                if dt <= 1e-6 {
                    None
                } else if current >= last {
                    Some((current - last) / dt)
                } else {
                    // Counter wrap or reset: report zero power for this window.
                    Some(0.0)
                }
            }
            _ => None,
        };
        if let Some(current) = energy_j {
            self.prev = Some((current, now));
        }

        let bit_flow = bit_flow_rate(power_w, e_bit);
        let bit_flow_max = bit_flow_rate(Some(self.tdp_w), e_bit);
        let state = LandauerState {
            timestamp: chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
            cpu_temp_c: temp_c,
            cpu_temp_k: temp_k,
            temp_source,
            tjmax_c: self.tjmax_c,
            e_bit_j: e_bit,
            e_bit_300k_j: e_bit_300k,
            rapl_energy_j: energy_j,
            rapl_power_w: power_w,
            bit_flow_rate: bit_flow,
            bit_flow_max,
            gamma_energy_surplus: gamma_energy_surplus(power_w, self.tdp_w),
            epsilon_somatic_heat: epsilon_somatic_heat(
                temp_c,
                self.tjmax_c,
                THERMAL_FLOOR_C,
            ),
            phi_capacity_factor: phi_capacity_factor(power_w, self.tdp_w),
            governor: read_sysfs_string(
                "/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor",
            ),
            scaling_driver: read_sysfs_string(
                "/sys/devices/system/cpu/cpu0/cpufreq/scaling_driver",
            ),
            tdp_w: self.tdp_w,
        };
        if self.history.len() >= self.history_cap {
            self.history.pop_front();
        }
        self.history.push_back(state.clone());
        state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_landauer_energy_reference_values() {
        let e300 = landauer_bit_energy_j(300.0);
        // kT ln2 at 300 K ≈ 2.871e-21 J.
        assert!((e300 - 2.871e-21).abs() / e300 < 1e-3, "e300={e300:e}");
        // Linear in T: doubling temperature doubles the quantum.
        let e600 = landauer_bit_energy_j(600.0);
        assert!((e600 / e300 - 2.0).abs() < 1e-12);
    }

    #[test]
    fn test_bit_flow_and_capacity() {
        let e = landauer_bit_energy_j(300.0);
        let flow = bit_flow_rate(Some(10.0), Some(e)).unwrap();
        // 10 W / 2.871e-21 J ≈ 3.48e21 bits/s.
        assert!((flow / 3.483e21 - 1.0).abs() < 0.01, "flow={flow:e}");
        assert_eq!(bit_flow_rate(Some(10.0), None), None);
        assert_eq!(bit_flow_rate(None, Some(e)), None);

        let gamma = gamma_energy_surplus(Some(22.5), 45.0).unwrap();
        assert!((gamma - 0.5).abs() < 1e-12);
        let cap = phi_capacity_factor(Some(22.5), 45.0).unwrap();
        assert!((cap - 0.5).abs() < 1e-12);
        // Turbo above PL1: gamma negative, capacity clipped at 1.
        assert!(gamma_energy_surplus(Some(60.0), 45.0).unwrap() < 0.0);
        assert_eq!(phi_capacity_factor(Some(60.0), 45.0), Some(1.0));
    }

    #[test]
    fn test_epsilon_somatic_heat_band() {
        assert_eq!(epsilon_somatic_heat(Some(40.0), 100.0, 45.0), Some(0.0));
        let mid = epsilon_somatic_heat(Some(72.5), 100.0, 45.0).unwrap();
        assert!((mid - 0.5).abs() < 1e-12);
        assert_eq!(epsilon_somatic_heat(Some(120.0), 100.0, 45.0), Some(1.0));
        assert_eq!(epsilon_somatic_heat(None, 100.0, 45.0), None);
    }

    #[test]
    fn test_missing_sensors_stay_none() {
        // No temperature and no RAPL → no fabricated bit flow.
        assert_eq!(bit_flow_rate(None, None), None);
        assert_eq!(gamma_energy_surplus(None, 45.0), None);
        assert_eq!(phi_capacity_factor(None, 45.0), None);
    }

    #[test]
    fn test_tracker_sample_is_consistent() {
        let mut tracker = LandauerTracker::default();
        let first = tracker.sample();
        // First sample cannot have a power delta (no previous RAPL reading).
        assert_eq!(first.rapl_power_w, None);
        assert_eq!(first.bit_flow_rate, None);
        // E_bit at 300 K is always available as a reference value.
        assert!((first.e_bit_300k_j - 2.871e-21).abs() / first.e_bit_300k_j < 1e-3);
        assert_eq!(tracker.history.len(), 1);
        let _ = tracker.sample();
        assert_eq!(tracker.history.len(), 2);
    }
}
