// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Multi-Lattice Orchestrator (`multi_lattice_orchestrator_v1`, Casa II MAAT).
//!
//! Port of `/content/omni_node/src/embodied_cognition/multi_lattice_orchestrator.py`
//! (Appendix E.16/H.16). Two sensing layers:
//!
//! - **L1** — physical substrate sensors: thermal zones, NVMe hwmon, GPU
//!   (nvidia-smi), Intel RAPL energy domains, swap/zram, PSI memory/IO,
//!   loadavg, meminfo, plus the [`VmFullTelemetrySnapshot`] VM fallback
//!   metrics and [`TelemetryEnvironment`] provenance (`is_qemu_simulated`).
//! - **L2** — the 5×N component matrix `(T, wear, κ, ε, A)`, inter-component
//!   normalized temperature variance `L_multilattice_var`, deviation
//!   detection against [`Baseline`] + [`Sector5Thresholds`], Green/Yellow/Red
//!   classification and the [`VolitionPolicy`] reduction table.
//!
//! Persistence mirrors the Python artifacts (atomic writes for the two
//! `*_latest.json` files, append-only `multi_lattice_history.jsonl`) plus an
//! in-memory ring history via [`MultiLatticeOrchestrator::history`].

use crate::thermal::{
    detect_telemetry_environment, read_sysfs_int, read_sysfs_str, unix_time_seconds,
    TelemetryEnvironment, VmFullTelemetrySnapshot,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Protocol identifier stamped on every record.
pub const PROTOCOL: &str = "multi_lattice_orchestrator_v1";
/// Protocol version.
pub const PROTOCOL_VERSION: &str = "1.0.0";
/// Latest-record artifact filename.
pub const LATEST_JSON_NAME: &str = "multi_lattice_orchestrator_latest.json";
/// Volition-policy artifact filename.
pub const VOLITION_JSON_NAME: &str = "multi_lattice_volition_policy_latest.json";
/// Append-only history artifact filename.
pub const HISTORY_JSONL_NAME: &str = "multi_lattice_history.jsonl";
/// Thermal-hysteresis cache filename (Stiegler memory).
pub const HYSTERESIS_CACHE_NAME: &str = "hysteresis_memory_cache.json";
/// Swap I/O delta cache filename.
pub const SWAP_IO_CACHE_NAME: &str = "swap_io_cache.json";

/// Exponential annealing constant λ (Capítulo 14 — Stiegler relaxation).
pub const LAMBDA_ANNEAL: f64 = 0.005;
/// Default in-memory history ring capacity.
pub const DEFAULT_HISTORY_CAPACITY: usize = 288;

// =============================================================================
// Setor 5 — Baseline, thresholds, levels, volition policy
// =============================================================================

/// Homeostasis baseline observed on the local server (2026-06-12T03:00Z,
/// regime `host_turbulence_noncollapse`) — reference point for deviation
/// detection. When a metric deviates past the threshold, Sector 5 imposes
/// volitive restriction (Sector 12 — orchestrator).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Baseline {
    /// PSI memory (full) baseline.
    pub memory_full_avg10: f64,
    /// PSI memory (some) baseline.
    pub memory_some_avg10: f64,
    /// PSI IO (some) baseline.
    pub io_some_avg10: f64,
    /// Swap used baseline (GiB).
    pub swap_used_gib: f64,
    /// zram0 used baseline (GiB).
    pub zram0_used_gib: f64,
    /// x86_pkg_temp baseline (turbo active, avg ~75).
    pub cpu_pkg_celsius: f64,
    /// NVMe 0 baseline.
    pub nvme0_celsius: f64,
    /// NVMe 1 baseline.
    pub nvme1_celsius: f64,
    /// Expected σ² between CPU/NVMe0/NVMe1/PCH in homeostasis (~175).
    pub inter_component_t_variance_baseline: f64,
}

impl Default for Baseline {
    fn default() -> Self {
        Self {
            memory_full_avg10: 0.36,
            memory_some_avg10: 8.80,
            io_some_avg10: 60.21,
            swap_used_gib: 21.17,
            zram0_used_gib: 7.86,
            cpu_pkg_celsius: 75.0,
            nvme0_celsius: 40.85,
            nvme1_celsius: 55.85,
            inter_component_t_variance_baseline: 175.0,
        }
    }
}

/// Sector 5 (Conservation/SiO₂) thresholds — calibrated multipliers of the
/// baseline. Above a yellow/red limit the Sector-12 orchestrator imposes
/// volition restriction (NASA "Abort por Sobretorque" analogue).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Sector5Thresholds {
    /// 1.5× baseline.
    pub memory_full_avg10_yellow: f64,
    /// 2.2× baseline.
    pub memory_full_avg10_red: f64,
    pub io_some_avg10_yellow: f64,
    pub io_some_avg10_red: f64,
    /// Practical swap ceiling (operator 2026-09-04: 25 GiB).
    pub swap_used_gib_yellow: f64,
    /// Absolute swap ceiling (28 GiB — below the historical 30-35 crash band).
    pub swap_used_gib_red: f64,
    /// Turbo-active fan-max temperature, still inside TJMAX.
    pub cpu_pkg_celsius_yellow: f64,
    /// TJMAX — absolute CPU limit (MSR 0x1A2).
    pub cpu_pkg_celsius_red: f64,
    /// Allostatic heterogeneity ceiling.
    pub inter_component_t_variance_red: f64,
    pub inter_component_t_variance_yellow: f64,
}

impl Default for Sector5Thresholds {
    fn default() -> Self {
        Self {
            memory_full_avg10_yellow: 5.0,
            memory_full_avg10_red: 15.0,
            io_some_avg10_yellow: 80.0,
            io_some_avg10_red: 100.0,
            swap_used_gib_yellow: 25.0,
            swap_used_gib_red: 28.0,
            cpu_pkg_celsius_yellow: 95.0,
            cpu_pkg_celsius_red: 100.0,
            inter_component_t_variance_red: 4000.0,
            inter_component_t_variance_yellow: 2500.0,
        }
    }
}

/// Sector-5 restriction level (homeostasis → allostasis → protection).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sector5Level {
    Green,
    Yellow,
    Red,
}

impl Sector5Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Green => "green",
            Self::Yellow => "yellow",
            Self::Red => "red",
        }
    }
}

/// Volition policy — when Sector 5 fires, temperature/top_p/max_tokens of
/// the specialized LLMs are reduced (analogous to NASA abort-on-overtorque,
/// E.16.4 + §5.A of the operator's reverse engineering).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VolitionPolicy {
    pub llm_temperature_max: f64,
    pub llm_top_p_max: f64,
    pub llm_max_tokens_max: u32,
    pub multi_lattice_var_warning: bool,
    pub narrative: String,
}

/// Canonical volition-policy table (parity with `VOLITION_POLICY`).
pub fn volition_policy_for(level: Sector5Level) -> VolitionPolicy {
    match level {
        Sector5Level::Green => VolitionPolicy {
            llm_temperature_max: 0.85,
            llm_top_p_max: 0.95,
            llm_max_tokens_max: 4096,
            multi_lattice_var_warning: false,
            narrative: "Soma em homeostase. Orquestrador libera volição plena."
                .to_string(),
        },
        Sector5Level::Yellow => VolitionPolicy {
            llm_temperature_max: 0.65,
            llm_top_p_max: 0.85,
            llm_max_tokens_max: 2048,
            multi_lattice_var_warning: true,
            narrative: "Soma em alostase. Setor 5 reduz volição para resfriar \
                        passivamente o chassi via redução de ciclos cognitivos."
                .to_string(),
        },
        Sector5Level::Red => VolitionPolicy {
            llm_temperature_max: 0.40,
            llm_top_p_max: 0.70,
            llm_max_tokens_max: 1024,
            multi_lattice_var_warning: true,
            narrative: "Soma em proteção. Setor 5 corta volição drasticamente; \
                        apenas Ego mínimo operacional."
                .to_string(),
        },
    }
}

// =============================================================================
// L1 — physical sensor readings
// =============================================================================

/// One `/sys/class/thermal/thermal_zone*` reading keyed by `type`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ThermalZoneReading {
    pub path: String,
    pub milli_celsius: i64,
    pub celsius: Option<f64>,
}

/// One NVMe hwmon temperature reading (`/sys/class/nvme/nvme*/hwmon*`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NvmeTempReading {
    pub path: String,
    pub milli_celsius: i64,
    pub celsius: Option<f64>,
    pub crit_celsius: Option<f64>,
    pub max_celsius: Option<f64>,
}

/// One NVIDIA GPU temperature reading via `nvidia-smi` (VM thermal sensor).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GpuTempReading {
    pub path: String,
    pub celsius: Option<f64>,
    pub crit_celsius: Option<f64>,
}

/// One `/proc/swaps` device entry.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SwapDevice {
    pub name: String,
    pub size_gib: f64,
    pub used_gib: f64,
}

/// Swap + zram state (`/proc/swaps`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SwapZramState {
    pub swap_total_gib: f64,
    pub swap_used_gib: f64,
    pub zram0_used_gib: f64,
    pub swap_devices: Vec<SwapDevice>,
}

/// PSI avg10 lanes consumed by Sector 5 (`/proc/pressure/{memory,io}`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PsiMetrics {
    pub memory_some_avg10: Option<f64>,
    pub memory_full_avg10: Option<f64>,
    pub io_some_avg10: Option<f64>,
    pub io_full_avg10: Option<f64>,
}

/// `/proc/loadavg` (keys preserved as `1min/5min/15min` for parity).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LoadAvg {
    #[serde(rename = "1min")]
    pub min1: f64,
    #[serde(rename = "5min")]
    pub min5: f64,
    #[serde(rename = "15min")]
    pub min15: f64,
}

/// `/proc/meminfo` headline fields.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MemoryFull {
    pub ram_total_kb: Option<u64>,
    pub ram_avail_kb: Option<u64>,
}

/// Swap I/O delta rate (pages/s between two observations).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
pub struct SwapIoDelta {
    pub pswpin_rate: f64,
    pub pswpout_rate: f64,
}

/// Read all thermal zones (`/sys/class/thermal/thermal_zone*`), keyed by the
/// zone `type` string (parity with `read_thermal_zones`).
pub fn read_thermal_zones() -> BTreeMap<String, ThermalZoneReading> {
    let mut zones = BTreeMap::new();
    let base = Path::new("/sys/class/thermal");
    if !base.is_dir() {
        return zones;
    }
    if let Ok(entries) = std::fs::read_dir(base) {
        let mut dirs: Vec<_> = entries
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("thermal_zone")
            })
            .collect();
        dirs.sort_by_key(|e| e.file_name());
        for z in dirs {
            let milli = read_sysfs_int(z.path().join("temp"));
            let typ = {
                let t = read_sysfs_str(z.path().join("type"));
                if t.is_empty() {
                    "unknown".to_string()
                } else {
                    t
                }
            };
            zones.insert(
                typ,
                ThermalZoneReading {
                    path: z.path().to_string_lossy().to_string(),
                    milli_celsius: milli,
                    celsius: if milli >= 0 { Some(milli as f64 / 1000.0) } else { None },
                },
            );
        }
    }
    zones
}

/// Read NVMe temperatures via hwmon (`/sys/class/nvme/nvme*/hwmon*`).
pub fn read_nvme_temps() -> BTreeMap<String, NvmeTempReading> {
    let mut out = BTreeMap::new();
    let base = Path::new("/sys/class/nvme");
    if !base.is_dir() {
        return out;
    }
    if let Ok(entries) = std::fs::read_dir(base) {
        let mut dirs: Vec<_> = entries
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("nvme"))
            .collect();
        dirs.sort_by_key(|e| e.file_name());
        for nv in dirs {
            if let Ok(hwmons) = std::fs::read_dir(nv.path()) {
                for hw in hwmons.flatten() {
                    if !hw
                        .file_name()
                        .to_string_lossy()
                        .starts_with("hwmon")
                    {
                        continue;
                    }
                    let milli = read_sysfs_int(hw.path().join("temp1_input"));
                    let crit = read_sysfs_int(hw.path().join("temp1_crit"));
                    let max = read_sysfs_int(hw.path().join("temp1_max"));
                    out.insert(
                        nv.file_name().to_string_lossy().to_string(),
                        NvmeTempReading {
                            path: hw.path().to_string_lossy().to_string(),
                            milli_celsius: milli,
                            celsius: if milli >= 0 {
                                Some(milli as f64 / 1000.0)
                            } else {
                                None
                            },
                            crit_celsius: if crit >= 0 {
                                Some(crit as f64 / 1000.0)
                            } else {
                                None
                            },
                            max_celsius: if max >= 0 {
                                Some(max as f64 / 1000.0)
                            } else {
                                None
                            },
                        },
                    );
                    break;
                }
            }
        }
    }
    out
}

/// Read NVIDIA GPU temperatures via `nvidia-smi` — the only real thermal
/// sensor on many VMs (no thermal_zone/nvme under virtualization).
/// Fully tolerant: returns an empty map when nvidia-smi is absent.
pub fn read_gpu_temps() -> BTreeMap<String, GpuTempReading> {
    let mut out = BTreeMap::new();
    let raw = std::process::Command::new("nvidia-smi")
        .args([
            "--query-gpu=index,temperature.gpu",
            "--format=csv,noheader,nounits",
        ])
        .output();
    let raw = match raw {
        Ok(r) if r.status.success() => r,
        _ => return out,
    };
    let text = String::from_utf8_lossy(&raw.stdout);
    for line in text.trim().lines() {
        let parts: Vec<&str> = line.split(',').map(|p| p.trim()).collect();
        if parts.len() < 2 {
            continue;
        }
        if let Ok(celsius) = parts[1].parse::<f64>() {
            out.insert(
                format!("gpu{}", parts[0]),
                GpuTempReading {
                    path: "nvidia-smi".to_string(),
                    celsius: Some(celsius),
                    crit_celsius: Some(90.0),
                },
            );
        }
    }
    out
}

/// Read Intel RAPL energy counters (μJ) — package domains and subzones.
/// `intel-rapl*:energy_uj` covers `intel-rapl:0` (pkg), `intel-rapl:0:0`
/// (DRAM), `intel-rapl:0:1` (core), `intel-rapl:1` (GPU), mmio variants.
pub fn read_rapl_energy_uj() -> BTreeMap<String, u64> {
    let mut out = BTreeMap::new();
    let base = Path::new("/sys/class/powercap");
    if !base.is_dir() {
        return out;
    }
    let mut read_domain = |domain_dir: &Path| {
        let name = domain_dir
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if name == "device" || out.contains_key(&name) {
            return;
        }
        let v = read_sysfs_int(domain_dir.join("energy_uj"));
        if v >= 0 {
            out.insert(name, v as u64);
        }
    };
    // Package-level domains (intel-rapl:0, intel-rapl-mmio:0, ...)
    if let Ok(entries) = std::fs::read_dir(base) {
        let mut domains: Vec<_> = entries
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("intel-rapl")
            })
            .collect();
        domains.sort_by_key(|e| e.file_name());
        for d in domains {
            read_domain(&d.path());
            // Subzones (intel-rapl:0:0, ...)
            if let Ok(subs) = std::fs::read_dir(d.path()) {
                for s in subs.flatten() {
                    let sname = s.file_name().to_string_lossy().to_string();
                    if sname.starts_with("intel-rapl") && s.path().join("energy_uj").exists() {
                        read_domain(&s.path());
                    }
                }
            }
        }
    }
    out
}

/// Read swap + zram state from `/proc/swaps`.
pub fn read_swap_and_zram() -> SwapZramState {
    let mut out = SwapZramState::default();
    let text = match std::fs::read_to_string("/proc/swaps") {
        Ok(t) => t,
        Err(_) => return out,
    };
    for line in text.trim().lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 4 {
            continue;
        }
        let (name, size_kib, used_kib) = (parts[0], parts[2], parts[3]);
        let (Ok(size_gib), Ok(used_gib)) = (
            size_kib.parse::<f64>().map(|v| v / 1024.0 / 1024.0),
            used_kib.parse::<f64>().map(|v| v / 1024.0 / 1024.0),
        ) else {
            continue;
        };
        out.swap_total_gib += size_gib;
        out.swap_used_gib += used_gib;
        if name == "/dev/zram0" {
            out.zram0_used_gib = used_gib;
        }
        out.swap_devices.push(SwapDevice {
            name: name.to_string(),
            size_gib,
            used_gib,
        });
    }
    out
}

/// Read PSI memory + IO avg10 lanes (`/proc/pressure/{memory,io}`).
pub fn read_psi() -> PsiMetrics {
    let mut out = PsiMetrics::default();
    let read_lane = |kind: &str| -> (Option<f64>, Option<f64>) {
        let text = match std::fs::read_to_string(format!("/proc/pressure/{kind}")) {
            Ok(t) => t,
            Err(_) => return (None, None),
        };
        let (mut some, mut full) = (None, None);
        for line in text.lines() {
            let mut parts = line.split_whitespace();
            let lane = match parts.next() {
                Some(l) => l,
                None => continue,
            };
            for token in parts {
                if let Some(v) = token.strip_prefix("avg10=") {
                    let val: Option<f64> = v.parse().ok();
                    match lane {
                        "some" => some = val,
                        "full" => full = val,
                        _ => {}
                    }
                }
            }
        }
        (some, full)
    };
    let (ms, mf) = read_lane("memory");
    let (is, ifu) = read_lane("io");
    out.memory_some_avg10 = ms;
    out.memory_full_avg10 = mf;
    out.io_some_avg10 = is;
    out.io_full_avg10 = ifu;
    out
}

/// Read `/proc/loadavg`.
pub fn read_loadavg() -> LoadAvg {
    let mut out = LoadAvg::default();
    if let Ok(text) = std::fs::read_to_string("/proc/loadavg") {
        let parts: Vec<&str> = text.split_whitespace().collect();
        if parts.len() >= 3 {
            out.min1 = parts[0].parse().unwrap_or(0.0);
            out.min5 = parts[1].parse().unwrap_or(0.0);
            out.min15 = parts[2].parse().unwrap_or(0.0);
        }
    }
    out
}

/// CPU expansion headroom from `/proc/loadavg` against available cores.
///
/// Neutrosophic reading (T, I, F) of the proposition *"the soma can expand
/// into more cores right now"*:
/// - `T` = evidence of free cores (`1 - load1/cpu_count`, clamped).
/// - `F` = opposition/saturation (`load1/cpu_count`, clamped): the degree to
///   which the machine is already consumed.
/// - `I` = indeterminacy: `1.0` when the reading is unavailable (no loadavg
///   or unknown core count), since an unreadable sensor must not be reported
///   as either "free" or "saturated" (no benign fallback, per the evidence
///   discipline of the neutrosophic text).
///
/// Returns `(expandable_cores, headroom, [T, I, F])`.
pub fn compute_cpu_headroom(load1: f64, cpu_count: usize) -> (usize, f64, [f64; 3]) {
    if !load1.is_finite() || load1 < 0.0 || cpu_count == 0 {
        return (0, 0.0, [0.0, 1.0, 0.0]);
    }
    let load = load1.min(cpu_count as f64);
    let used_ratio = load / cpu_count as f64;
    let expandable = cpu_count.saturating_sub(load.ceil() as usize);
    let headroom = (1.0 - used_ratio).clamp(0.0, 1.0);
    (expandable, headroom, [headroom, 0.0, used_ratio])
}

/// Read `/proc/meminfo` headline fields (total + available kB).
pub fn read_memory_full() -> MemoryFull {
    let mut out = MemoryFull::default();
    if let Ok(text) = std::fs::read_to_string("/proc/meminfo") {
        for line in text.lines() {
            if line.starts_with("MemTotal") {
                out.ram_total_kb = line
                    .split_whitespace()
                    .nth(1)
                    .and_then(|v| v.parse().ok());
            }
            if line.starts_with("MemAvailable") {
                out.ram_avail_kb = line
                    .split_whitespace()
                    .nth(1)
                    .and_then(|v| v.parse().ok());
            }
        }
    }
    out
}

/// Cloud/FUSE mountpoints from `/proc/mounts` (rclone/fuse/gdrive/pcloud).
pub fn read_cloud_mounts() -> Vec<String> {
    let mut mounts = Vec::new();
    if let Ok(text) = std::fs::read_to_string("/proc/mounts") {
        for line in text.lines() {
            let lower = line.to_lowercase();
            if lower.contains("rclone")
                || lower.contains("fuse")
                || lower.contains("gdrive")
                || lower.contains("pcloud")
            {
                if let Some(mp) = line.split_whitespace().nth(1) {
                    mounts.push(mp.to_string());
                }
            }
        }
    }
    mounts
}

/// Current `pswpin`/`pswpout` counters from `/proc/vmstat`.
fn read_pswp_counters() -> (u64, u64) {
    let (mut pin, mut pout) = (0u64, 0u64);
    if let Ok(text) = std::fs::read_to_string("/proc/vmstat") {
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("pswpin ") {
                pin = v.trim().parse().unwrap_or(0);
            } else if let Some(v) = line.strip_prefix("pswpout ") {
                pout = v.trim().parse().unwrap_or(0);
            }
        }
    }
    (pin, pout)
}

/// Neutrosophic (T, I, F) triple — truth / indeterminacy / falsehood.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
pub struct NeutroTif {
    #[serde(rename = "T")]
    pub t: f64,
    #[serde(rename = "I")]
    pub i: f64,
    #[serde(rename = "F")]
    pub f: f64,
}

/// Convert critical dimensions to `(T, I, F)` — 3 canonical channels.
///
/// The neutrosophic cube `[0,1]³` has **independent** coordinates: the book
/// (Jafari/Smarandache/Nordo) rejects the intuitionist collapse `F = 1 − T`
/// (and `F≡0`). Each channel below therefore declares one proposition and
/// draws `T`, `I`, `F` from *distinct* evidence families; the sum `T+I+F` is
/// free (greater than 1 under conflict).
pub fn apply_neutrosophic_logic(
    psi: &PsiMetrics,
    swap_zram: &SwapZramState,
    n_cloud_mounts: usize,
    swap_io: &SwapIoDelta,
    t_max_celsius: Option<f64>,
    l_var: f64,
) -> BTreeMap<String, NeutroTif> {
    let mut neutro = BTreeMap::new();

    // 1. cloud_mounts — proposition "the cloud mount is reliable".
    //    T: structural presence of a mount; F: independent IO-stall evidence
    //    (a stalling FUSE mount is opposition to reliability); I: 1 when
    //    absent (channel cannot be assessed — not a benign "false").
    let has_mounts = n_cloud_mounts > 0;
    let io_stall = (psi.io_some_avg10.unwrap_or(0.0) / 100.0).clamp(0.0, 1.0);
    let (cloud_t, cloud_i, cloud_f) = if has_mounts {
        (1.0, 0.0, io_stall)
    } else {
        (0.0, 1.0, 0.0)
    };
    neutro.insert(
        "cloud_mounts".to_string(),
        NeutroTif {
            t: round4(cloud_t),
            i: round4(cloud_i),
            f: round4(cloud_f),
        },
    );

    // 2. swap_memory — proposition "swap has headroom (not thrashing)".
    //    T: free swap ratio; F: pswpout (write thrash = independent
    //    opposition); I: pswpin churn (independent unresolved-evidence
    //    channel). Distinct observables, no `1−T` complement.
    let swap_total = if swap_zram.swap_total_gib == 0.0 {
        1.0
    } else {
        swap_zram.swap_total_gib
    };
    let used_ratio = (swap_zram.swap_used_gib / swap_total).clamp(0.0, 1.0);
    let swap_t = 1.0 - used_ratio;
    let swap_f = (swap_io.pswpout_rate / 1000.0).clamp(0.0, 1.0); // pages/s saturates at 1000
    let swap_i = (swap_io.pswpin_rate / 1000.0).clamp(0.0, 1.0);
    neutro.insert(
        "swap_memory".to_string(),
        NeutroTif {
            t: round4(swap_t),
            i: round4(swap_i),
            f: round4(swap_f),
        },
    );

    // 3. thermal_cohesion — proposition "thermal state is safe/cohesive".
    //    T: inverse Arrhenius stress; F: throttle proximity (opposition only
    //    near the junction limit, a threshold source — not `1−T`); I: spatial
    //    variance of the 5×N lattice (uncertainty across components).
    let t_max = t_max_celsius.unwrap_or(70.0);
    let thermal_t = 1.0 - ((t_max - 30.0) / 65.0).clamp(0.0, 1.0);
    let thermal_f = ((t_max - 80.0) / 20.0).clamp(0.0, 1.0);
    let thermal_i = (l_var * 5.0).min(1.0);
    neutro.insert(
        "thermal_cohesion".to_string(),
        NeutroTif {
            t: round4(thermal_t),
            i: round4(thermal_i),
            f: round4(thermal_f),
        },
    );

    neutro
}

fn round4(v: f64) -> f64 {
    (v * 1e4).round() / 1e4
}
fn round3(v: f64) -> f64 {
    (v * 1e3).round() / 1e3
}
fn round6(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

// =============================================================================
// L2 — 5×N component matrix + inter-component statistics
// =============================================================================

/// One row of the `matrix_5xN` — a physical component as 5 canonical
/// magnitudes: T(t) temperature °C, cumulative wear proxy, κ coupling
/// constant (E.14 — 10¹² generic Si), ε emissivity (~0.7), A area proxy cm².
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatrixRow {
    pub component: String,
    pub kind: String,
    #[serde(rename = "T_celsius")]
    pub t_celsius: Option<f64>,
    pub wear_cumulative: Option<f64>,
    pub kappa: f64,
    pub emissivity: f64,
    pub area_proxy_cm2: f64,
    pub available: bool,
    #[serde(rename = "T_max_celsius", skip_serializing_if = "Option::is_none")]
    pub t_max_celsius: Option<f64>,
}

impl MatrixRow {
    /// Parity with the `_row()` helper: `wear = max(0, 1 - (t_max - t)/t_max)`.
    pub fn new(
        name: &str,
        t: Option<f64>,
        kind: &str,
        t_max: f64,
        kappa: f64,
        epsilon: f64,
        area_proxy: f64,
    ) -> Self {
        match t {
            None => Self {
                component: name.to_string(),
                kind: kind.to_string(),
                t_celsius: None,
                wear_cumulative: None,
                kappa,
                emissivity: epsilon,
                area_proxy_cm2: area_proxy,
                available: false,
                t_max_celsius: None,
            },
            Some(t) => Self {
                component: name.to_string(),
                kind: kind.to_string(),
                t_celsius: Some(round3(t)),
                wear_cumulative: Some(round6(if t_max > 0.0 {
                    (1.0 - (t_max - t) / t_max).max(0.0)
                } else {
                    0.0
                })),
                kappa,
                emissivity: epsilon,
                area_proxy_cm2: area_proxy,
                available: true,
                t_max_celsius: Some(t_max),
            },
        }
    }
}

/// Generic `SEN*` sensor extra rows (L1 raw collection).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SenExtra {
    pub name: String,
    #[serde(rename = "T_celsius")]
    pub t_celsius: Option<f64>,
    pub available: bool,
}

/// Inter-component statistics over available matrix temperatures.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultilatticeStats {
    pub n_components_available: usize,
    #[serde(rename = "T_mean_celsius")]
    pub t_mean_celsius: Option<f64>,
    #[serde(rename = "T_variance_celsius2")]
    pub t_variance_celsius2: Option<f64>,
    #[serde(rename = "T_std_celsius")]
    pub t_std_celsius: Option<f64>,
    #[serde(rename = "T_min_celsius")]
    pub t_min_celsius: Option<f64>,
    #[serde(rename = "T_max_celsius")]
    pub t_max_celsius: Option<f64>,
}

/// L2 multi-vector aggregation: the 5×N matrix, generic sensor extras,
/// inter-component statistics and `L_multilattice_var` — the inter-component
/// variance normalized by squared mean.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Multilattice {
    #[serde(rename = "matrix_5xN")]
    pub matrix_5xn: Vec<MatrixRow>,
    pub sen_extras: Vec<SenExtra>,
    pub stats: MultilatticeStats,
    #[serde(rename = "L_multilattice_var")]
    pub l_multilattice_var: f64,
}

/// Build the L2 multilattice from L1 readings — parity with
/// `build_multilattice()`. `gpu` temps are read via `nvidia-smi` inside;
/// `biological_variance_override` adds `bio_var * 1000` to the inter-component
/// variance (D27 cross-domain biological injection, absent under VMs).
pub fn build_multilattice(
    thermal_zones: &BTreeMap<String, ThermalZoneReading>,
    nvme: &BTreeMap<String, NvmeTempReading>,
) -> Multilattice {
    let gpu = read_gpu_temps();
    build_multilattice_with_gpu(thermal_zones, nvme, &gpu, None)
}

/// [`build_multilattice`] with injectable GPU map + biological variance
/// override (used for tests and for the D27 injection file path).
pub fn build_multilattice_with_gpu(
    thermal_zones: &BTreeMap<String, ThermalZoneReading>,
    nvme: &BTreeMap<String, NvmeTempReading>,
    gpu: &BTreeMap<String, GpuTempReading>,
    biological_variance_override: Option<f64>,
) -> Multilattice {
    let mut rows: Vec<MatrixRow> = Vec::new();

    // CPU (x86_pkg_temp)
    let pkg_t = thermal_zones
        .get("x86_pkg_temp")
        .and_then(|z| z.celsius);
    rows.push(MatrixRow::new("cpu_package", pkg_t, "cpu", 100.0, 1e12, 0.7, 4.0));

    // PCH
    let pch_t = thermal_zones
        .get("pch_cometlake")
        .and_then(|z| z.celsius);
    rows.push(MatrixRow::new("pch", pch_t, "chipset", 105.0, 1e12, 0.7, 2.0));

    // NVMe drives
    for (nv_name, nv_data) in nvme {
        rows.push(MatrixRow::new(
            nv_name,
            nv_data.celsius,
            "nvme",
            nv_data.crit_celsius.unwrap_or(85.0),
            1e12,
            0.7,
            8.0,
        ));
    }

    // GPU NVIDIA — real thermal sensor on VMs
    for (gpu_name, gpu_data) in gpu {
        rows.push(MatrixRow::new(
            gpu_name,
            gpu_data.celsius,
            "gpu",
            gpu_data.crit_celsius.unwrap_or(90.0),
            1e12,
            0.7,
            6.0,
        ));
    }

    // Wi-Fi
    if let Some(z) = thermal_zones.get("iwlwifi_1") {
        rows.push(MatrixRow::new(
            "wifi",
            z.celsius,
            "wireless",
            95.0,
            1e12,
            0.7,
            1.0,
        ));
    }

    // INT3400 (passive)
    if let Some(z) = thermal_zones.get("INT3400 Thermal") {
        rows.push(MatrixRow::new(
            "int3400_passive",
            z.celsius,
            "passive_sensor",
            90.0,
            1e12,
            0.7,
            0.5,
        ));
    }

    // Remaining SEN* (generic sensors) — raw L1 collection
    let sen_rows: Vec<SenExtra> = thermal_zones
        .iter()
        .filter(|(name, _)| {
            !matches!(
                name.as_str(),
                "x86_pkg_temp" | "pch_cometlake" | "iwlwifi_1" | "INT3400 Thermal"
            )
        })
        .map(|(name, data)| SenExtra {
            name: name.clone(),
            t_celsius: data.celsius,
            available: data.celsius.is_some(),
        })
        .collect();

    // Inter-component statistics (population variance — Sector 5 definition)
    let available_temps: Vec<f64> = rows
        .iter()
        .filter(|r| r.available)
        .filter_map(|r| r.t_celsius)
        .collect();
    let n_available = available_temps.len();
    let (mean_t, var_t, std_t, t_min, t_max);
    if n_available >= 1 {
        mean_t = available_temps.iter().sum::<f64>() / n_available as f64;
        let mut var = if n_available > 1 {
            available_temps
                .iter()
                .map(|t| (t - mean_t).powi(2))
                .sum::<f64>()
                / n_available as f64
        } else {
            0.0
        };
        // D27 biological injection (cross-domain isomorphism)
        if let Some(bio_var) = biological_variance_override {
            if bio_var > 0.0 {
                var += bio_var * 1000.0;
            }
        }
        var_t = var;
        std_t = var.sqrt();
        t_min = available_temps.iter().cloned().fold(f64::INFINITY, f64::min);
        t_max = available_temps
            .iter()
            .cloned()
            .fold(f64::NEG_INFINITY, f64::max);
    } else {
        mean_t = 0.0;
        var_t = 0.0;
        std_t = 0.0;
        t_min = f64::NAN;
        t_max = f64::NAN;
    }

    // L_multilattice_var — inter-component variance normalized by mean²
    let l_multilattice_var = if n_available >= 1 && mean_t > 0.0 {
        var_t / (mean_t * mean_t)
    } else {
        0.0
    };

    Multilattice {
        matrix_5xn: rows,
        sen_extras: sen_rows,
        stats: MultilatticeStats {
            n_components_available: n_available,
            t_mean_celsius: if n_available >= 1 {
                Some(round3(mean_t))
            } else {
                None
            },
            t_variance_celsius2: if n_available >= 1 {
                Some(round3(var_t))
            } else {
                None
            },
            t_std_celsius: if n_available >= 1 {
                Some(round3(std_t))
            } else {
                None
            },
            t_min_celsius: if n_available >= 1 { Some(t_min) } else { None },
            t_max_celsius: if n_available >= 1 { Some(t_max) } else { None },
        },
        l_multilattice_var: round6(l_multilattice_var),
    }
}

// =============================================================================
// Sector 5 classification
// =============================================================================

/// Classify the restriction level — parity with `classify_sector5()`.
/// Checks: inter-component variance, PSI memory full, PSI IO some, swap
/// used, CPU package temperature. `reasons_extras` are prepended
/// (e.g. trauma injection reasons go to the top).
pub fn classify_sector5(
    multilattice: &Multilattice,
    psi: &PsiMetrics,
    swap_zram: &SwapZramState,
    cpu_pkg_t: Option<f64>,
    reasons_extras: &[String],
    empirical_thresholds: Option<&Sector5Thresholds>,
) -> (Sector5Level, Vec<String>) {
    let thresh = empirical_thresholds
        .cloned()
        .unwrap_or_else(Sector5Thresholds::default);
    let mut reasons: Vec<String> = Vec::new();
    let mut level = Sector5Level::Green;
    let bump = |lvl: &mut Sector5Level, new: Sector5Level| {
        if matches!(*lvl, Sector5Level::Green) || matches!(new, Sector5Level::Red) {
            *lvl = new;
        }
    };

    // 1) Inter-component variance (thermal homogeneity)
    if let Some(v_abs) = multilattice.stats.t_variance_celsius2 {
        if v_abs >= thresh.inter_component_t_variance_red {
            bump(&mut level, Sector5Level::Red);
            reasons.push(format!(
                "inter_component_T_variance={v_abs:.1}°C² >= red_threshold"
            ));
        } else if v_abs >= thresh.inter_component_t_variance_yellow {
            bump(&mut level, Sector5Level::Yellow);
            reasons.push(format!(
                "inter_component_T_variance={v_abs:.1}°C² >= yellow_threshold"
            ));
        }
    }

    // 2) PSI memory full
    if let Some(mem_full) = psi.memory_full_avg10 {
        if mem_full >= thresh.memory_full_avg10_red {
            bump(&mut level, Sector5Level::Red);
            reasons.push(format!("PSI memory_full_avg10={mem_full:.3} >= red"));
        } else if mem_full >= thresh.memory_full_avg10_yellow {
            bump(&mut level, Sector5Level::Yellow);
            reasons.push(format!("PSI memory_full_avg10={mem_full:.3} >= yellow"));
        }
    }

    // 3) PSI IO some
    if let Some(io_some) = psi.io_some_avg10 {
        if io_some >= thresh.io_some_avg10_red {
            bump(&mut level, Sector5Level::Red);
            reasons.push(format!("PSI io_some_avg10={io_some:.1} >= red"));
        } else if io_some >= thresh.io_some_avg10_yellow {
            bump(&mut level, Sector5Level::Yellow);
            reasons.push(format!("PSI io_some_avg10={io_some:.1} >= yellow"));
        }
    }

    // 4) Swap used
    let swap_gib = swap_zram.swap_used_gib;
    if swap_gib >= thresh.swap_used_gib_red {
        bump(&mut level, Sector5Level::Red);
        reasons.push(format!("swap_used={swap_gib:.1}GiB >= red"));
    } else if swap_gib >= thresh.swap_used_gib_yellow {
        bump(&mut level, Sector5Level::Yellow);
        reasons.push(format!("swap_used={swap_gib:.1}GiB >= yellow"));
    }

    // 5) CPU package temperature
    if let Some(t) = cpu_pkg_t {
        if t >= thresh.cpu_pkg_celsius_red {
            bump(&mut level, Sector5Level::Red);
            reasons.push(format!("cpu_pkg_T={t:.1}°C >= red"));
        } else if t >= thresh.cpu_pkg_celsius_yellow {
            bump(&mut level, Sector5Level::Yellow);
            reasons.push(format!("cpu_pkg_T={t:.1}°C >= yellow"));
        }
    }

    // Merge extras (e.g. trauma injection) — they go to the top.
    for r in reasons_extras.iter().rev() {
        reasons.insert(0, r.clone());
    }
    (level, reasons)
}

// =============================================================================
// Records + persistence
// =============================================================================

/// Sector-5 outcome embedded in the record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sector5Outcome {
    pub level: Sector5Level,
    pub reasons: Vec<String>,
    pub thresholds: Sector5Thresholds,
}

/// Volition-policy artifact (`multi_lattice_volition_policy_latest.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VolitionPolicyRecord {
    pub timestamp_utc: String,
    pub sector5_level: Sector5Level,
    pub sector5_reasons: Vec<String>,
    pub policy: VolitionPolicy,
    pub inputs: VolitionInputs,
}

/// Inputs that produced the volition decision (auditable provenance).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VolitionInputs {
    #[serde(rename = "L_multilattice_var")]
    pub l_multilattice_var: f64,
    #[serde(rename = "T_variance_celsius2")]
    pub t_variance_celsius2: Option<f64>,
    pub memory_full_avg10: Option<f64>,
    pub io_some_avg10: Option<f64>,
    pub swap_used_gib: f64,
    pub cpu_pkg_celsius: Option<f64>,
}

/// Compact VM telemetry summary embedded in the record (full snapshot is
/// available via [`VmFullTelemetrySnapshot::capture`]).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VmTelemetrySummary {
    pub load1: f64,
    pub mem_used_ratio: f64,
    pub swap_used_ratio: f64,
    pub psi_cpu_some_avg10: Option<f64>,
    pub psi_memory_some_avg10: Option<f64>,
    pub psi_io_some_avg10: Option<f64>,
    pub cpu_count: usize,
    pub cpu_model_name: String,
    pub procs_running: u64,
    pub net_rx_bytes_total: u64,
    pub net_tx_bytes_total: u64,
    /// Free cores estimated from `/proc/loadavg` against `cpu_count`
    /// (`max(0, cpu_count - ceil(load1))`). This is the expansion headroom:
    /// how many cores the kernel can still pull into the somatic workload.
    pub cpu_expandable_cores: usize,
    /// Normalized CPU headroom in `[0, 1]`: `1.0` = all cores free,
    /// `0.0` = fully saturated (`load1 >= cpu_count`).
    pub cpu_headroom: f64,
    /// Neutrosophic provenance of the headroom reading: `(T, I, F)` where
    /// `T` = free-core evidence, `F` = saturation/opposition, `I` =
    /// indeterminacy when the reading is unavailable (no loadavg/cpuinfo).
    pub cpu_headroom_tif: [f64; 3],
}

/// One full orchestration record (`multi_lattice_orchestrator_v1`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiLatticeRecord {
    pub protocol: String,
    pub protocol_version: String,
    pub timestamp_unix: f64,
    pub timestamp_utc: String,
    pub dodecatiad_cycle: Option<u64>,
    pub thermal_zones: BTreeMap<String, ThermalZoneReading>,
    pub nvme: BTreeMap<String, NvmeTempReading>,
    pub gpu_temps: BTreeMap<String, GpuTempReading>,
    pub rapl: BTreeMap<String, u64>,
    pub swap_zram: SwapZramState,
    pub psi: PsiMetrics,
    pub loadavg: LoadAvg,
    pub memory_full: MemoryFull,
    pub cloud_mounts: Vec<String>,
    pub somatic_47d_active: bool,
    pub neutrosophic_47d: BTreeMap<String, NeutroTif>,
    pub multilattice: Multilattice,
    pub sector5: Sector5Outcome,
    pub baseline: Baseline,
    pub volition_policy: VolitionPolicy,
    pub duration_ms: u64,
    #[serde(rename = "thermal_hysteresis_H_t")]
    pub thermal_hysteresis_h_t: f64,
    // ── Dual telemetry provenance (bare_metal_silicon / vm_host_capture /
    //    qemu_simulated) — the multi-lattice layer must never report emulated
    //    /proc + /sys data as physical silicon.
    pub telemetry_environment: TelemetryEnvironment,
    pub provenance_label: String,
    pub is_qemu_simulated: bool,
    pub vm_telemetry: VmTelemetrySummary,
}

/// ISO-8601 UTC timestamp for a UNIX epoch time (seconds).
pub fn iso_utc_from_unix(ts: f64) -> String {
    // chrono is already a dependency with serde support.
    let secs = ts.trunc() as i64;
    let nanos = ((ts - secs as f64) * 1e9) as u32;
    chrono::DateTime::<chrono::Utc>::from_timestamp(secs, nanos)
        .map(|dt| dt.to_rfc3339_opts(chrono::SecondsFormat::Micros, true))
        .unwrap_or_else(|| "1970-01-01T00:00:00Z".to_string())
}

/// Atomic JSON write: serialize to `.<name>.tmp.<pid>` then rename.
/// Tolerant helper mirroring `src/storage/atomic_write.py`.
pub fn atomic_write_json<P: AsRef<Path>, T: Serialize>(path: P, value: &T) -> std::io::Result<()> {
    let path = path.as_ref();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    let payload = serde_json::to_vec_pretty(value)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(&payload)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Append-only JSONL write (one compact JSON object per line).
pub fn append_history_jsonl<P: AsRef<Path>, T: Serialize>(
    path: P,
    record: &T,
) -> std::io::Result<()> {
    let path = path.as_ref();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    let line = serde_json::to_string(record)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    f.write_all(line.as_bytes())?;
    f.write_all(b"\n")?;
    f.flush()?;
    Ok(())
}

// =============================================================================
// MultiLatticeOrchestrator
// =============================================================================

/// The multi-lattice orchestrator — one complete cycle: read L1, aggregate
/// L2, classify Sector 5, persist. All sensor reads are tolerant: absent
/// hardware (no RAPL/NVMe/thermal zones under this VM) yields unavailable
/// rows, never errors.
#[derive(Debug)]
pub struct MultiLatticeOrchestrator {
    /// `runtime_config`-equivalent directory for artifacts.
    pub runtime_config_dir: PathBuf,
    history: VecDeque<MultiLatticeRecord>,
    max_history: usize,
    telemetry_environment: TelemetryEnvironment,
    hysteresis_h_t: f64,
    last_swap_io: Option<(f64, u64, u64)>,
    cycle: u64,
}

impl MultiLatticeOrchestrator {
    /// Create an orchestrator writing artifacts into `runtime_config_dir`.
    pub fn new<P: Into<PathBuf>>(runtime_config_dir: P) -> Self {
        let mut orch = Self {
            runtime_config_dir: runtime_config_dir.into(),
            history: VecDeque::new(),
            max_history: DEFAULT_HISTORY_CAPACITY,
            telemetry_environment: detect_telemetry_environment(),
            hysteresis_h_t: 0.0,
            last_swap_io: None,
            cycle: 0,
        };
        orch.restore_hysteresis();
        orch.restore_swap_io_cache();
        orch
    }

    /// Path of the latest-record artifact.
    pub fn latest_json_path(&self) -> PathBuf {
        self.runtime_config_dir.join(LATEST_JSON_NAME)
    }
    /// Path of the volition-policy artifact.
    pub fn volition_json_path(&self) -> PathBuf {
        self.runtime_config_dir.join(VOLITION_JSON_NAME)
    }
    /// Path of the JSONL history artifact.
    pub fn history_jsonl_path(&self) -> PathBuf {
        self.runtime_config_dir.join(HISTORY_JSONL_NAME)
    }
    /// Detected telemetry environment (refreshed each cycle).
    pub fn telemetry_environment(&self) -> TelemetryEnvironment {
        self.telemetry_environment
    }
    /// Current thermal hysteresis `H_t` (Stiegler slow memory).
    pub fn hysteresis_h_t(&self) -> f64 {
        self.hysteresis_h_t
    }
    /// Number of cycles collected so far.
    pub fn cycle(&self) -> u64 {
        self.cycle
    }
    /// In-memory ring history (oldest → newest).
    pub fn history(&self) -> impl Iterator<Item = &MultiLatticeRecord> {
        self.history.iter()
    }
    /// Most recent record, if any.
    pub fn latest(&self) -> Option<&MultiLatticeRecord> {
        self.history.back()
    }

    fn restore_hysteresis(&mut self) {
        let cache = self.runtime_config_dir.join(HYSTERESIS_CACHE_NAME);
        if let Ok(text) = std::fs::read_to_string(cache) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                self.hysteresis_h_t = v
                    .get("H_t")
                    .and_then(|x| x.as_f64())
                    .unwrap_or(0.0);
            }
        }
    }

    fn restore_swap_io_cache(&mut self) {
        let cache = self.runtime_config_dir.join(SWAP_IO_CACHE_NAME);
        if let Ok(text) = std::fs::read_to_string(cache) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                let ts = v.get("timestamp").and_then(|x| x.as_f64()).unwrap_or(0.0);
                let pin = v.get("pswpin").and_then(|x| x.as_u64()).unwrap_or(0);
                let pout = v.get("pswpout").and_then(|x| x.as_u64()).unwrap_or(0);
                if ts > 0.0 {
                    self.last_swap_io = Some((ts, pin, pout));
                }
            }
        }
    }

    /// Compute swap I/O delta (pages/s) against the cached counters and
    /// persist the new watermark — parity with `read_swap_io_delta()`.
    fn read_swap_io_delta(&mut self) -> SwapIoDelta {
        let now = unix_time_seconds();
        let (pin, pout) = read_pswp_counters();
        let mut delta = SwapIoDelta::default();
        if let Some((ts, prev_pin, prev_pout)) = self.last_swap_io {
            let dt = now - ts;
            if dt > 0.0 {
                delta.pswpin_rate =
                    ((pin as f64 - prev_pin as f64) / dt).max(0.0);
                delta.pswpout_rate =
                    ((pout as f64 - prev_pout as f64) / dt).max(0.0);
            }
        }
        self.last_swap_io = Some((now, pin, pout));
        let cache = self.runtime_config_dir.join(SWAP_IO_CACHE_NAME);
        let _ = atomic_write_json(
            &cache,
            &serde_json::json!({
                "timestamp": now,
                "pswpin": pin,
                "pswpout": pout,
            }),
        );
        delta
    }

    /// One complete cycle: read L1, aggregate L2, classify Sector 5, persist.
    /// The internal cycle counter is used as `dodecatiad_cycle`.
    pub fn collect_once(&mut self) -> MultiLatticeRecord {
        let next = self.cycle + 1;
        self.collect_once_with_cycle(Some(next))
    }

    /// [`collect_once`] with an explicit Dodecatiad cycle (e.g. the kernel's
    /// own `cycle_count`). `None` keeps the internal counter.
    pub fn collect_once_with_cycle(
        &mut self,
        external_cycle: Option<u64>,
    ) -> MultiLatticeRecord {
        let started = std::time::Instant::now();
        let now_unix = unix_time_seconds();
        let now_iso = iso_utc_from_unix(now_unix);

        // ── Telemetry provenance (dual layer) ──────────────────────────────
        self.telemetry_environment = detect_telemetry_environment();
        let vm = VmFullTelemetrySnapshot::capture();
        let (cpu_expandable_cores, cpu_headroom, cpu_headroom_tif) =
            compute_cpu_headroom(vm.load1, vm.cpu_count);
        let vm_summary = VmTelemetrySummary {
            load1: vm.load1,
            mem_used_ratio: vm.mem_used_ratio(),
            swap_used_ratio: vm.swap_used_ratio(),
            psi_cpu_some_avg10: vm.psi_cpu.some_avg10,
            psi_memory_some_avg10: vm.psi_memory.some_avg10,
            psi_io_some_avg10: vm.psi_io.some_avg10,
            cpu_count: vm.cpu_count,
            cpu_model_name: vm.cpu_model_name.clone(),
            procs_running: vm.procs_running,
            net_rx_bytes_total: vm.net_rx_bytes_total,
            net_tx_bytes_total: vm.net_tx_bytes_total,
            cpu_expandable_cores,
            cpu_headroom,
            cpu_headroom_tif,
        };

        // ── L1 ─────────────────────────────────────────────────────────────
        let thermal_zones = read_thermal_zones();
        let nvme = read_nvme_temps();
        let gpu_temps = read_gpu_temps();
        let rapl = read_rapl_energy_uj();
        let swap_zram = read_swap_and_zram();
        let psi = read_psi();
        let loadavg = read_loadavg();
        let memory_full = read_memory_full();
        let cloud_mounts = read_cloud_mounts();
        let swap_io = self.read_swap_io_delta();

        // ── Hysteresis (Stiegler slow memory, λ=0.005) ─────────────────────
        let current_pkg_t = thermal_zones
            .get("x86_pkg_temp")
            .and_then(|z| z.celsius)
            .unwrap_or(70.0);
        let h_t = self.hysteresis_h_t * (1.0 - LAMBDA_ANNEAL)
            + LAMBDA_ANNEAL * current_pkg_t;
        self.hysteresis_h_t = h_t;
        let cache = self.runtime_config_dir.join(HYSTERESIS_CACHE_NAME);
        let _ = atomic_write_json(
            &cache,
            &serde_json::json!({
                "H_t": h_t,
                "recorded_at_unix": now_unix,
            }),
        );

        // ── L2 ─────────────────────────────────────────────────────────────
        let bio_override = self.read_biological_variance_override();
        let multilattice = build_multilattice_with_gpu(
            &thermal_zones,
            &nvme,
            &gpu_temps,
            bio_override,
        );

        // ── Sector 5 ───────────────────────────────────────────────────────
        let cpu_pkg_t = multilattice
            .matrix_5xn
            .iter()
            .find(|r| r.component == "cpu_package")
            .and_then(|r| r.t_celsius);
        let empirical_thresholds = self.read_empirical_thresholds();
        let (sector5_level, sector5_reasons) = classify_sector5(
            &multilattice,
            &psi,
            &swap_zram,
            cpu_pkg_t,
            &[],
            Some(&empirical_thresholds),
        );

        // ── Neutrosophic 47D ───────────────────────────────────────────────
        let neutrosophic_47d = apply_neutrosophic_logic(
            &psi,
            &swap_zram,
            cloud_mounts.len(),
            &swap_io,
            multilattice.stats.t_max_celsius,
            multilattice.l_multilattice_var,
        );

        // ── Volition policy ────────────────────────────────────────────────
        let volition = volition_policy_for(sector5_level);
        let volition_record = VolitionPolicyRecord {
            timestamp_utc: now_iso.clone(),
            sector5_level,
            sector5_reasons: sector5_reasons.clone(),
            policy: volition.clone(),
            inputs: VolitionInputs {
                l_multilattice_var: multilattice.l_multilattice_var,
                t_variance_celsius2: multilattice.stats.t_variance_celsius2,
                memory_full_avg10: psi.memory_full_avg10,
                io_some_avg10: psi.io_some_avg10,
                swap_used_gib: swap_zram.swap_used_gib,
                cpu_pkg_celsius: cpu_pkg_t,
            },
        };
        let volition_path = self.volition_json_path();
        if let Err(e) = atomic_write_json(&volition_path, &volition_record) {
            tracing::warn!(target: "multilattice", "volition_policy write failed: {e}");
        }

        // ── Record ─────────────────────────────────────────────────────────
        let cycle = match external_cycle {
            Some(c) => {
                self.cycle = c;
                c
            }
            None => {
                self.cycle += 1;
                self.cycle
            }
        };
        let env = self.telemetry_environment;
        let record = MultiLatticeRecord {
            protocol: PROTOCOL.to_string(),
            protocol_version: PROTOCOL_VERSION.to_string(),
            timestamp_unix: now_unix,
            timestamp_utc: now_iso,
            dodecatiad_cycle: Some(cycle),
            thermal_zones,
            nvme,
            gpu_temps,
            rapl,
            swap_zram,
            psi,
            loadavg,
            memory_full,
            cloud_mounts,
            somatic_47d_active: true,
            neutrosophic_47d,
            multilattice,
            sector5: Sector5Outcome {
                level: sector5_level,
                reasons: sector5_reasons,
                thresholds: empirical_thresholds,
            },
            baseline: Baseline::default(),
            volition_policy: volition,
            duration_ms: started.elapsed().as_millis() as u64,
            thermal_hysteresis_h_t: round4(h_t),
            telemetry_environment: env,
            provenance_label: env.provenance_label().to_string(),
            is_qemu_simulated: env.is_qemu_simulated(),
            vm_telemetry: vm_summary,
        };

        // ── Persistence ────────────────────────────────────────────────────
        let latest_path = self.latest_json_path();
        if let Err(e) = atomic_write_json(&latest_path, &record) {
            tracing::warn!(target: "multilattice", "latest write failed: {e}");
        }
        let history_path = self.history_jsonl_path();
        if let Err(e) = append_history_jsonl(&history_path, &record) {
            tracing::warn!(target: "multilattice", "history append failed: {e}");
        }

        if self.history.len() >= self.max_history {
            self.history.pop_front();
        }
        self.history.push_back(record.clone());
        record
    }

    /// D27 biological injection — `biological_thermal_override.json`.
    fn read_biological_variance_override(&self) -> Option<f64> {
        let path = self
            .runtime_config_dir
            .join("biological_thermal_override.json");
        let text = std::fs::read_to_string(path).ok()?;
        let v = serde_json::from_str::<serde_json::Value>(&text).ok()?;
        v.get("biological_metrics")?
            .get("mean_allelic_variance")?
            .as_f64()
    }

    /// Empirical grounding — `empirical_grounding_matrix.json` silicon curves
    /// override the CPU-package thresholds when a φ<0.3 critical point exists.
    fn read_empirical_thresholds(&self) -> Sector5Thresholds {
        let mut thresh = Sector5Thresholds::default();
        let path = self
            .runtime_config_dir
            .join("empirical_grounding_matrix.json");
        if let Ok(text) = std::fs::read_to_string(path) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                if let Some(curves) = v.get("Silicon_Lattice").and_then(|c| c.as_array()) {
                    let crit = curves.iter().find(|c| {
                        c.get("phi").and_then(|p| p.as_f64()).unwrap_or(1.0) < 0.3
                    });
                    if let Some(point) = crit {
                        if let Some(input) = point.get("input").and_then(|i| i.as_f64()) {
                            thresh.cpu_pkg_celsius_red = input;
                            thresh.cpu_pkg_celsius_yellow = input - 10.0;
                        }
                    }
                }
            }
        }
        thresh
    }
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmpdir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join(format!("omnimind_ml_test_{}_{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fake_zones() -> BTreeMap<String, ThermalZoneReading> {
        let mut z = BTreeMap::new();
        z.insert(
            "x86_pkg_temp".to_string(),
            ThermalZoneReading {
                path: "/sys/class/thermal/thermal_zone0".into(),
                milli_celsius: 75000,
                celsius: Some(75.0),
            },
        );
        z.insert(
            "pch_cometlake".to_string(),
            ThermalZoneReading {
                path: "/sys/class/thermal/thermal_zone1".into(),
                milli_celsius: 62000,
                celsius: Some(62.0),
            },
        );
        z.insert(
            "iwlwifi_1".to_string(),
            ThermalZoneReading {
                path: "/sys/class/thermal/thermal_zone2".into(),
                milli_celsius: 55000,
                celsius: Some(55.0),
            },
        );
        z.insert(
            "acpitz".to_string(),
            ThermalZoneReading {
                path: "/sys/class/thermal/thermal_zone3".into(),
                milli_celsius: 48000,
                celsius: Some(48.0),
            },
        );
        z
    }

    fn fake_nvme() -> BTreeMap<String, NvmeTempReading> {
        let mut n = BTreeMap::new();
        n.insert(
            "nvme0".to_string(),
            NvmeTempReading {
                path: "/sys/class/nvme/nvme0/hwmon0".into(),
                milli_celsius: 40850,
                celsius: Some(40.85),
                crit_celsius: Some(85.0),
                max_celsius: Some(80.0),
            },
        );
        n.insert(
            "nvme1".to_string(),
            NvmeTempReading {
                path: "/sys/class/nvme/nvme1/hwmon1".into(),
                milli_celsius: 55850,
                celsius: Some(55.85),
                crit_celsius: Some(85.0),
                max_celsius: Some(80.0),
            },
        );
        n
    }

    // ---- constants ----

    #[test]
    fn test_baseline_and_thresholds_defaults() {
        let b = Baseline::default();
        assert_eq!(b.memory_full_avg10, 0.36);
        assert_eq!(b.io_some_avg10, 60.21);
        assert_eq!(b.swap_used_gib, 21.17);
        assert_eq!(b.cpu_pkg_celsius, 75.0);
        let t = Sector5Thresholds::default();
        assert_eq!(t.memory_full_avg10_yellow, 5.0);
        assert_eq!(t.memory_full_avg10_red, 15.0);
        assert_eq!(t.io_some_avg10_yellow, 80.0);
        assert_eq!(t.io_some_avg10_red, 100.0);
        assert_eq!(t.swap_used_gib_yellow, 25.0);
        assert_eq!(t.swap_used_gib_red, 28.0);
        assert_eq!(t.cpu_pkg_celsius_yellow, 95.0);
        assert_eq!(t.cpu_pkg_celsius_red, 100.0);
        assert_eq!(t.inter_component_t_variance_yellow, 2500.0);
        assert_eq!(t.inter_component_t_variance_red, 4000.0);
    }

    #[test]
    fn test_volition_policy_table() {
        let g = volition_policy_for(Sector5Level::Green);
        assert_eq!(g.llm_temperature_max, 0.85);
        assert_eq!(g.llm_top_p_max, 0.95);
        assert_eq!(g.llm_max_tokens_max, 4096);
        assert!(!g.multi_lattice_var_warning);
        let y = volition_policy_for(Sector5Level::Yellow);
        assert_eq!(y.llm_temperature_max, 0.65);
        assert_eq!(y.llm_max_tokens_max, 2048);
        assert!(y.multi_lattice_var_warning);
        let r = volition_policy_for(Sector5Level::Red);
        assert_eq!(r.llm_temperature_max, 0.40);
        assert_eq!(r.llm_top_p_max, 0.70);
        assert_eq!(r.llm_max_tokens_max, 1024);
        assert!(r.narrative.contains("proteção"));
    }

    // ---- L1 readers (tolerant on this VM) ----

    #[test]
    fn test_l1_readers_do_not_panic() {
        let _ = read_thermal_zones();
        let _ = read_nvme_temps();
        let _ = read_gpu_temps();
        let _ = read_rapl_energy_uj();
        let _ = read_swap_and_zram();
        let psi = read_psi();
        // PSI is available on this kernel; values may be None but read works.
        let _ = psi.io_some_avg10;
        let l = read_loadavg();
        assert!(l.min1 >= 0.0);
        let m = read_memory_full();
        assert!(m.ram_total_kb.unwrap_or(0) > 0);
    }

    // ---- L2 matrix ----

    #[test]
    fn test_compute_cpu_headroom_neutrosophic() {
        // Idle 8-core: ceil(0.5)=1 core consumed → 7 conservatively free,
        // headroom 0.9375, T=0.9375 I=0 F=0.0625.
        let (e, h, tif) = compute_cpu_headroom(0.5, 8);
        assert_eq!(e, 7);
        assert!((h - 0.9375).abs() < 1e-9);
        assert!((tif[0] - 0.9375).abs() < 1e-9);
        assert!((tif[2] - 0.0625).abs() < 1e-9);

        // Saturated 4-core: 0 expandable, headroom 0.0, F=1.0.
        let (e2, h2, tif2) = compute_cpu_headroom(9.0, 4);
        assert_eq!(e2, 0);
        assert_eq!(h2, 0.0);
        assert_eq!(tif2[2], 1.0);

        // Unavailable reading (cpu_count=0): indeterminacy 1.0, no benign fallback.
        let (e3, h3, tif3) = compute_cpu_headroom(f64::NAN, 0);
        assert_eq!(e3, 0);
        assert_eq!(h3, 0.0);
        assert_eq!(tif3, [0.0, 1.0, 0.0]);
    }

    #[test]
    fn test_build_multilattice_matrix_rows() {
        let zones = fake_zones();
        let nvme = fake_nvme();
        let gpu = BTreeMap::new();
        let ml = build_multilattice_with_gpu(&zones, &nvme, &gpu, None);

        // cpu + pch + nvme0 + nvme1 + wifi = 5 rows (INT3400 absent)
        assert_eq!(ml.matrix_5xn.len(), 5);
        assert_eq!(ml.matrix_5xn[0].component, "cpu_package");
        assert_eq!(ml.matrix_5xn[1].component, "pch");
        assert!(ml
            .matrix_5xn
            .iter()
            .any(|r| r.component == "nvme0" && r.kind == "nvme"));
        assert!(ml
            .matrix_5xn
            .iter()
            .any(|r| r.component == "wifi" && r.kind == "wireless"));
        // cpu row: wear = t/t_max = 0.75, available, T_max=100
        let cpu = &ml.matrix_5xn[0];
        assert!(cpu.available);
        assert_eq!(cpu.t_celsius, Some(75.0));
        assert_eq!(cpu.t_max_celsius, Some(100.0));
        assert!((cpu.wear_cumulative.unwrap() - 0.75).abs() < 1e-6);
        assert_eq!(cpu.kappa, 1e12);
        // sen_extras: only acpitz
        assert_eq!(ml.sen_extras.len(), 1);
        assert_eq!(ml.sen_extras[0].name, "acpitz");
        // stats: 5 components
        assert_eq!(ml.stats.n_components_available, 5);
        assert!(ml.stats.t_mean_celsius.unwrap() > 50.0);
        assert!(ml.stats.t_variance_celsius2.unwrap() > 0.0);
        assert!(ml.l_multilattice_var > 0.0);
    }

    #[test]
    fn test_build_multilattice_empty_is_safe() {
        let zones = BTreeMap::new();
        let nvme = BTreeMap::new();
        let gpu = BTreeMap::new();
        let ml = build_multilattice_with_gpu(&zones, &nvme, &gpu, None);
        assert_eq!(ml.stats.n_components_available, 0);
        assert!(ml.stats.t_mean_celsius.is_none());
        assert_eq!(ml.l_multilattice_var, 0.0);
        // cpu/pch rows still exist but unavailable
        assert!(!ml.matrix_5xn[0].available);
    }

    #[test]
    fn test_biological_variance_override() {
        let zones = fake_zones();
        let nvme = fake_nvme();
        let gpu = BTreeMap::new();
        let base = build_multilattice_with_gpu(&zones, &nvme, &gpu, None);
        let injected = build_multilattice_with_gpu(&zones, &nvme, &gpu, Some(1.0));
        let dv = injected.stats.t_variance_celsius2.unwrap()
            - base.stats.t_variance_celsius2.unwrap();
        assert!((dv - 1000.0).abs() < 1.0);
    }

    // ---- Sector 5 ----

    fn ml_with_variance(var: f64) -> Multilattice {
        Multilattice {
            matrix_5xn: vec![],
            sen_extras: vec![],
            stats: MultilatticeStats {
                n_components_available: 1,
                t_mean_celsius: Some(50.0),
                t_variance_celsius2: Some(var),
                t_std_celsius: Some(var.sqrt()),
                t_min_celsius: Some(50.0),
                t_max_celsius: Some(50.0),
            },
            l_multilattice_var: var / 2500.0,
        }
    }

    #[test]
    fn test_classify_sector5_levels() {
        let psi = PsiMetrics::default();
        let swap = SwapZramState::default();
        // green
        let (lvl, reasons) =
            classify_sector5(&ml_with_variance(0.0), &psi, &swap, Some(50.0), &[], None);
        assert_eq!(lvl, Sector5Level::Green);
        assert!(reasons.is_empty());
        // yellow via variance
        let (lvl, _) =
            classify_sector5(&ml_with_variance(2600.0), &psi, &swap, Some(50.0), &[], None);
        assert_eq!(lvl, Sector5Level::Yellow);
        // red via variance
        let (lvl, _) =
            classify_sector5(&ml_with_variance(4100.0), &psi, &swap, Some(50.0), &[], None);
        assert_eq!(lvl, Sector5Level::Red);
        // red via CPU temp
        let (lvl, _) =
            classify_sector5(&ml_with_variance(0.0), &psi, &swap, Some(101.0), &[], None);
        assert_eq!(lvl, Sector5Level::Red);
        // yellow via PSI memory
        let psi_y = PsiMetrics {
            memory_full_avg10: Some(6.0),
            ..PsiMetrics::default()
        };
        let (lvl, _) =
            classify_sector5(&ml_with_variance(0.0), &psi_y, &swap, Some(50.0), &[], None);
        assert_eq!(lvl, Sector5Level::Yellow);
        // red via swap
        let swap_r = SwapZramState {
            swap_used_gib: 29.0,
            ..SwapZramState::default()
        };
        let (lvl, reasons) =
            classify_sector5(&ml_with_variance(0.0), &psi, &swap_r, Some(50.0), &[], None);
        assert_eq!(lvl, Sector5Level::Red);
        assert!(reasons.iter().any(|r| r.contains("swap_used")));
        // extras go to top
        let (_, reasons) = classify_sector5(
            &ml_with_variance(4100.0),
            &psi,
            &swap,
            None,
            &["vacuum_trauma_injected".to_string()],
            None,
        );
        assert_eq!(reasons[0], "vacuum_trauma_injected");
    }

    // ---- Neutrosophic ----

    #[test]
    fn test_neutrosophic_logic() {
        let psi = PsiMetrics {
            io_some_avg10: Some(50.0),
            ..PsiMetrics::default()
        };
        let swap = SwapZramState {
            swap_total_gib: 40.0,
            swap_used_gib: 20.0,
            ..SwapZramState::default()
        };
        let io = SwapIoDelta {
            pswpin_rate: 250.0,
            pswpout_rate: 250.0,
        };
        let n = apply_neutrosophic_logic(&psi, &swap, 0, &io, Some(80.0), 0.1);
        // No mount → T=0, I=1 (cannot assess, not a benign false), F=0.
        let cloud = n.get("cloud_mounts").unwrap();
        assert_eq!(cloud.t, 0.0);
        assert_eq!(cloud.i, 1.0);
        assert_eq!(cloud.f, 0.0);
        // Swap: T=free=0.5, I=pswpin/1000=0.25, F=pswpout/1000=0.25.
        // F is independent of T (F != 1 - T); sum is free (1.0 here).
        let sw = n.get("swap_memory").unwrap();
        assert!((sw.t - 0.5).abs() < 1e-3);
        assert!((sw.i - 0.25).abs() < 1e-3);
        assert!((sw.f - 0.25).abs() < 1e-3);
        assert!((sw.f - (1.0 - sw.t)).abs() > 0.1);
        // Thermal at 80°C: T = 1 - (80-30)/65 ≈ 0.231, F = throttle proximity 0,
        // I = l_var*5 = 0.5.
        let th = n.get("thermal_cohesion").unwrap();
        assert!((th.t - (1.0 - 50.0 / 65.0)).abs() < 1e-3);
        assert_eq!(th.f, 0.0);
        assert!((th.i - 0.5).abs() < 1e-3);
    }

    // ---- persistence ----

    #[test]
    fn test_atomic_write_and_jsonl_append() {
        let dir = tmpdir("persist");
        let latest = dir.join("latest.json");
        atomic_write_json(&latest, &serde_json::json!({"a": 1})).unwrap();
        assert!(latest.exists());
        let v: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&latest).unwrap()).unwrap();
        assert_eq!(v["a"], 1);
        // atomic rewrite
        atomic_write_json(&latest, &serde_json::json!({"a": 2})).unwrap();
        let v: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&latest).unwrap()).unwrap();
        assert_eq!(v["a"], 2);

        let hist = dir.join("hist.jsonl");
        append_history_jsonl(&hist, &serde_json::json!({"n": 1})).unwrap();
        append_history_jsonl(&hist, &serde_json::json!({"n": 2})).unwrap();
        let lines: Vec<_> = fs::read_to_string(&hist)
            .unwrap()
            .lines()
            .map(|l| l.to_string())
            .collect();
        assert_eq!(lines.len(), 2);
        let _ = fs::remove_dir_all(&dir);
    }

    // ---- orchestrator end-to-end ----

    #[test]
    fn test_collect_once_end_to_end() {
        let dir = tmpdir("e2e");
        let mut orch = MultiLatticeOrchestrator::new(&dir);
        let rec = orch.collect_once();
        assert_eq!(rec.protocol, PROTOCOL);
        assert_eq!(rec.protocol_version, PROTOCOL_VERSION);
        assert_eq!(rec.dodecatiad_cycle, Some(1));
        assert!(rec.timestamp_unix > 0.0);
        assert_eq!(rec.telemetry_environment, orch.telemetry_environment());
        assert_eq!(
            rec.is_qemu_simulated,
            rec.telemetry_environment.is_qemu_simulated()
        );
        assert_eq!(rec.provenance_label, rec.telemetry_environment.provenance_label());
        assert!(matches!(
            rec.sector5.level,
            Sector5Level::Green | Sector5Level::Yellow | Sector5Level::Red
        ));
        // Artifacts written
        assert!(orch.latest_json_path().exists());
        assert!(orch.volition_json_path().exists());
        assert!(orch.history_jsonl_path().exists());
        // Ring history
        assert_eq!(orch.history().count(), 1);
        assert!(orch.latest().is_some());
        // Latest JSON parses back to a record
        let text = fs::read_to_string(orch.latest_json_path()).unwrap();
        let parsed: MultiLatticeRecord = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed.protocol, PROTOCOL);
        // Volition JSON shape
        let vol: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(orch.volition_json_path()).unwrap(),
        )
        .unwrap();
        assert!(vol.get("policy").is_some());
        assert!(vol.get("inputs").is_some());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_history_ring_and_cycles() {
        let dir = tmpdir("ring");
        let mut orch = MultiLatticeOrchestrator::new(&dir);
        for i in 0..3 {
            let rec = orch.collect_once_with_cycle(Some(100 + i));
            assert_eq!(rec.dodecatiad_cycle, Some(100 + i));
        }
        assert_eq!(orch.cycle(), 102);
        let cycles: Vec<Option<u64>> =
            orch.history().map(|r| r.dodecatiad_cycle).collect();
        assert_eq!(cycles, vec![Some(100), Some(101), Some(102)]);
        // Hysteresis is positive after sensing (Stiegler λ=0.005 toward ~70°C)
        assert!(orch.hysteresis_h_t() > 0.0);
        // JSONL has 3 lines
        let n_lines = fs::read_to_string(orch.history_jsonl_path())
            .unwrap()
            .lines()
            .count();
        assert_eq!(n_lines, 3);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_serde_key_parity() {
        // Record must serialize with Python-matching keys.
        let dir = tmpdir("serde");
        let mut orch = MultiLatticeOrchestrator::new(&dir);
        let rec = orch.collect_once();
        let v = serde_json::to_value(&rec).unwrap();
        let m = &rec.multilattice;
        let mv = serde_json::to_value(m).unwrap();
        assert!(mv.get("matrix_5xN").is_some());
        assert!(mv.get("L_multilattice_var").is_some());
        assert!(v.get("thermal_hysteresis_H_t").is_some());
        assert!(v.get("is_qemu_simulated").is_some());
        assert!(v.get("telemetry_environment").is_some());
        let row = &mv["matrix_5xN"][0];
        assert!(row.get("T_celsius").is_some());
        let _ = fs::remove_dir_all(&dir);
    }
}
