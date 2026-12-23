// SPDX-License-Identifier: Apache-2.0
//! Thermal ledger and hardware sensor integration
//! Parity with `MemoryThermodynamicLedger`, `SomaticSensor` and the
//! dual-layer telemetry plumbing (`host_somatic_plumbing.py`,
//! `dual_layer_telemetry.py`) in Python.
//!
//! Subsystems:
//! - `MemoryThermodynamicLedger` — per-operation thermodynamic cost ledger
//! - `SomaticSensor` — hardware-as-body somatic capture
//! - `TelemetryEnvironment` — bare-metal i5 / VM full capture / explicit
//!   QEMU-simulated provenance detection
//! - `VmFullTelemetrySnapshot` — 100% capture of /proc + /sys/fs/cgroup
//!   telemetry in virtualized environments
//! - `WearCalibration` + `EmpiricalWearTracker` — empirical Arrhenius wear
//!   (`arrhenius_empirical_v1`, MetSuperCap INRIM 10F_3 calibration)
//! - `LATTICE_ELEMENTS` — 8-element lattice diffusion (Si, Cu, Fe, Al, Au,
//!   Nd, Ta, Pt) mapped to psychoanalytic roles from the canonical
//!   43-entity chemical atlas.

use crate::state::ThermalSnapshot;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Thermodynamic ledger entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThermodynamicEntry {
    pub timestamp: u64,
    pub operation_type: String,
    pub target_key: String,
    pub duration_ns: u64,
    pub bits_affected: u64,
    pub phi_impact: f64,
    pub quantum_mode: bool,
    pub entropy_before: f64,
    pub entropy_after: f64,
}

/// Memory thermodynamic ledger — captures energy cost per operation
/// Parity with `MemoryThermodynamicLedger` in `thermodynamic_ledger.py`
#[derive(Debug, Clone)]
pub struct MemoryThermodynamicLedger {
    entries: Arc<RwLock<VecDeque<ThermodynamicEntry>>>,
    max_events: usize,
    machine_signature: String,
    capture_thermal: bool,
    last_thermal: Arc<RwLock<Option<ThermalSnapshot>>>,
    last_capture: Arc<RwLock<Instant>>,
    /// Empirical Arrhenius wear/hysteresis tracker shared across clones —
    /// drives the diffusion fields of every thermal snapshot.
    somatic: SomaticSensor,
    /// Previous full `/proc` telemetry capture — enables real CPU busy%
    /// via jiffies delta (`cpu_busy_ratio`) between rate-limited samples.
    prev_vm_telemetry: Arc<RwLock<Option<VmFullTelemetrySnapshot>>>,
    /// Previous RAPL package energy read `(unix_ts, energy_uj, max_range_uj)`
    /// for wrap-safe joule deltas.
    prev_rapl: Arc<RwLock<Option<(f64, u64, u64)>>>,
}

impl MemoryThermodynamicLedger {
    pub fn capture_thermal(&self) -> bool {
        self.capture_thermal
    }

    pub fn new(_ledger_dir: &str, capture_thermal: bool, max_events: usize) -> Self {
        Self {
            entries: Arc::new(RwLock::new(VecDeque::with_capacity(max_events))),
            max_events,
            machine_signature: format!("omnimind-{:x}", rand::random::<u64>()),
            capture_thermal,
            last_thermal: Arc::new(RwLock::new(None)),
            last_capture: Arc::new(RwLock::new(Instant::now())),
            somatic: SomaticSensor::new(),
            prev_vm_telemetry: Arc::new(RwLock::new(None)),
            prev_rapl: Arc::new(RwLock::new(None)),
        }
    }

    pub fn machine_signature(&self) -> &str {
        &self.machine_signature
    }

    /// Record an operation with thermodynamic cost
    /// Thermodynamic operation record; parameters mirror the Python API as
    /// independent scalar inputs rather than a context struct.
    #[allow(clippy::too_many_arguments)]
    pub fn record_operation(
        &self,
        operation_type: &str,
        target_key: &str,
        start: Instant,
        end: Instant,
        bits_affected: u64,
        phi_impact: f64,
        quantum_mode: bool,
        entropy_before: f64,
        entropy_after: f64,
    ) {
        let entry = ThermodynamicEntry {
            timestamp: chrono::Utc::now().timestamp_millis() as u64,
            operation_type: operation_type.to_string(),
            target_key: target_key.to_string(),
            duration_ns: end.duration_since(start).as_nanos() as u64,
            bits_affected,
            phi_impact,
            quantum_mode,
            entropy_before,
            entropy_after,
        };

        let mut entries = self.entries.write();
        if entries.len() >= self.max_events {
            entries.pop_front();
        }
        entries.push_back(entry);
    }

    /// Capture thermal snapshot (rate-limited to 1 s).
    ///
    /// All fields are read from live sensors — no placeholders:
    /// - `/proc/omnimind/hw_triad` (kernel-attested triad) → `hw_health_trit`,
    ///   real CPU temp (`raw.cpu_temp_mc`), battery %, with sysfs fallback
    ///   via [`read_hw_triad`] when the proc node is absent.
    /// - `VmFullTelemetrySnapshot` → mem%, disk/IO activity, PSI, jiffies.
    /// - `/sys/class/thermal` + `/sys/class/powercap` (RAPL) → CPU temp,
    ///   energy joules delta, GPU temp via hwmon scan.
    /// - Empirical Arrhenius wear tracker → lattice diffusion fields.
    pub fn _capture_thermal_snapshot(&self) -> ThermalSnapshot {
        let mut last_capture = self.last_capture.write();
        if last_capture.elapsed() < Duration::from_secs(1) {
            return self.last_thermal.read().clone().unwrap_or_default();
        }
        *last_capture = Instant::now();
        drop(last_capture);

        let vm = VmFullTelemetrySnapshot::capture();
        let triad = read_hw_triad();

        // CPU temperature: kernel-attested hw_triad first (only when the zone
        // is a real sensor, not the kernel "fallback" sentinel), then sysfs
        // thermal zones, then the SomaticSensor load-derived estimate.
        let triad_temp_c = if triad.raw.cpu_temp_mc > 0 && triad.raw.cpu_thermal_zone != "fallback"
        {
            Some(triad.raw.cpu_temp_mc as f64 / 1000.0)
        } else {
            None
        };
        let load_est = if vm.load1 > 0.0 {
            Some((45.0 + vm.load1.min(4.0) * 3.0).clamp(35.0, 65.0))
        } else {
            None
        };
        let cpu_temp = triad_temp_c
            .or_else(read_cpu_temp_celsius)
            .or(load_est);
        let t = cpu_temp.unwrap_or(crate::bit_physics::THERMAL_FLOOR_C);

        // CPU busy %: jiffies delta vs previous capture; on the first sample
        // fall back to the real PSI cpu some_avg10 stall percentage.
        let cpu_percent = {
            let prev = self.prev_vm_telemetry.read().clone();
            let ratio = vm.cpu_busy_ratio(prev.as_ref());
            *self.prev_vm_telemetry.write() = Some(vm.clone());
            match ratio {
                Some(r) => r * 100.0,
                None => vm.psi_cpu.some_avg10.unwrap_or(0.0),
            }
        };

        let mem_percent = if vm.mem_total_kb > 0 {
            vm.mem_used_ratio() * 100.0
        } else {
            0.0
        };

        let gpu_temp_c = read_gpu_temp_celsius();

        // Battery %: kernel triad raw value; -1 (unknown) clamps to 0.0.
        let battery_percent = triad.raw.bat_capacity_pct.max(0) as f64;

        // Energy: wrap-safe RAPL package joule delta since last capture.
        let energy_joules_est = {
            let mut prev = self.prev_rapl.write();
            rapl_delta_joules(&mut prev).unwrap_or(0.0)
        };

        // Vibration / IO / execve — identical formulas to SomaticSensor::sense_soma.
        let thermal_divergence = (t - 94.0).abs();
        let mut vibration = CHUDNOVSKY_RESONANCE_HZ * (1.0 - thermal_divergence / 200.0);
        vibration += (vm.procs_running % 100) as f64 * 0.1 + (vm.ctxt % 50) as f64 * 0.05;
        let vibration = vibration.max(0.0);

        let disk_integration = if vm.diskstats.is_empty() {
            0.9
        } else {
            (vm.diskstats.iter().map(|d| d.ios_in_progress).sum::<u64>() as f64 / 100.0)
                .clamp(0.0, 1.0)
        };
        let io_active = !vm.diskstats.is_empty()
            || vm.psi_io.some_avg10.unwrap_or(0.0) > 0.0
            || vm.procs_running > 0;
        let execve_activity = vm.procs_running as f64;

        // Lattice diffusion + empirical Arrhenius wear/hysteresis.
        let diffusion = self.somatic.calculate_lattice_diffusion(t);

        // CPU expansion headroom: free cores vs load average (neutrosophic
        // T/I/F reading of "the soma can expand into more cores right now").
        let (cpu_expandable_cores, cpu_headroom, _tif) =
            crate::multilattice::compute_cpu_headroom(vm.load1, vm.cpu_count);

        let snapshot = ThermalSnapshot {
            cpu_temp,
            hw_health_trit: Some(triad.hw_health_trit),
            cpu_percent,
            cpu_headroom,
            cpu_expandable_cores,
            mem_percent,
            gpu_temp_c,
            battery_percent,
            energy_joules_est,
            vibration,
            disk_integration,
            io_active,
            execve_activity,
            lattice_cohesion: diffusion.lattice_cohesion_index,
            silicon_diffusion: diffusion.silicon_diffusion_rate,
            copper_diffusion: diffusion.copper_diffusion_rate,
            iron_bcc_diffusion: diffusion.iron_bcc_diffusion_rate,
            tungsten_bcc_diffusion: diffusion.tungsten_bcc_diffusion_rate,
            chromium_bcc_diffusion: diffusion.chromium_bcc_diffusion_rate,
            thermal_memory: diffusion.thermal_memory,
            cumulative_wear: diffusion.cumulative_wear,
        };

        *self.last_thermal.write() = Some(snapshot.clone());
        snapshot
    }
}

/// Somatic sensor — reads hardware as body sensation
/// Parity with `SomaticSensor` in `somatic_sensor.py`
///
/// The diffusion and wear internals are the empirical Arrhenius model
/// (`arrhenius_empirical_v1`): activation energies from the diffusion-vacancy
/// cache (DFT Angsten hcp + GAP diamond fallbacks) and cumulative wear driven
/// by the MetSuperCap calibration in [`WearCalibration`]. Internal wear state
/// is kept behind a lock so `calculate_lattice_diffusion` retains its `&self`
/// signature while evolving hysteresis like the Python version.
#[derive(Debug, Clone)]
pub struct SomaticSensor {
    pub cpu_temp: Option<f64>,
    pub cpu_load: f64,
    pub cpu_headroom: f64,
    pub cpu_expandable_cores: usize,
    pub mem_percent: f64,
    pub vibration: f64,
    pub disk_integration: f64,
    pub io_active: bool,
    pub execve_activity: f64,
    pub lattice_cohesion: f64,
    pub silicon_diffusion: f64,
    pub copper_diffusion: f64,
    pub iron_bcc_diffusion: f64,
    pub tungsten_bcc_diffusion: f64,
    pub chromium_bcc_diffusion: f64,
    pub cumulative_wear: f64,
    pub thermal_memory: f64,
    /// Empirical Arrhenius wear + hysteresis tracker (shared across clones).
    wear_state: Arc<RwLock<EmpiricalWearTracker>>,
    /// Detected telemetry provenance for this soma.
    telemetry_environment: TelemetryEnvironment,
}

impl Default for SomaticSensor {
    fn default() -> Self {
        Self {
            cpu_temp: None,
            cpu_load: 0.0,
            cpu_headroom: 0.0,
            cpu_expandable_cores: 0,
            mem_percent: 0.0,
            vibration: 0.0,
            disk_integration: 0.0,
            io_active: false,
            execve_activity: 0.0,
            lattice_cohesion: 0.0,
            silicon_diffusion: 0.0,
            copper_diffusion: 0.0,
            iron_bcc_diffusion: 0.0,
            tungsten_bcc_diffusion: 0.0,
            chromium_bcc_diffusion: 0.0,
            cumulative_wear: 0.0,
            thermal_memory: 0.0,
            wear_state: Arc::new(RwLock::new(EmpiricalWearTracker::default())),
            telemetry_environment: TelemetryEnvironment::VmHostCapture,
        }
    }
}

impl SomaticSensor {
    pub fn new() -> Self {
        Self {
            telemetry_environment: detect_telemetry_environment(),
            ..Self::default()
        }
    }

    /// Telemetry provenance detected at construction.
    pub fn telemetry_environment(&self) -> TelemetryEnvironment {
        self.telemetry_environment
    }

    /// AXIOMA 00: sense the Linux host as biological body (SOMA).
    ///
    /// Uses the dual telemetry layer: real physical sensors on bare metal,
    /// full VM /proc capture under virtualization (explicit `qemu_simulated`
    /// provenance when the emulated mesh is detected).
    pub fn sense_soma(&mut self) -> &mut Self {
        let vm = VmFullTelemetrySnapshot::capture();
        let env = detect_telemetry_environment();
        self.telemetry_environment = env;

        // CPU temperature: real thermal zones on bare metal; load-derived
        // estimate under QEMU/VM provenance when load > 0 (stays None when absent).
        let temp = read_cpu_temp_celsius().or_else(|| {
            if vm.load1 > 0.0 {
                Some((45.0 + vm.load1.min(4.0) * 3.0).clamp(35.0, 65.0))
            } else {
                None
            }
        });
        self.cpu_temp = temp;

        // Load: /proc/loadavg 1-minute average.
        self.cpu_load = if vm.load1 > 0.0 { vm.load1 } else { 0.25 };
        // CPU expansion headroom: free cores against the load average.
        let (expandable, headroom, _tif) =
            crate::multilattice::compute_cpu_headroom(vm.load1, vm.cpu_count);
        self.cpu_expandable_cores = expandable;
        self.cpu_headroom = headroom;
        // Memory percent: /proc/meminfo used ratio.
        self.mem_percent = if vm.mem_total_kb > 0 {
            vm.mem_used_ratio() * 100.0
        } else {
            60.0
        };

        // Vibration: Chudnovsky resonance modulated by syscall agitation —
        // vibration = 75.40 Hz * (1 - |T - 94°C| / 200) + execve/openat terms.
        let t = temp.unwrap_or(crate::bit_physics::THERMAL_FLOOR_C);
        let thermal_divergence = (t - 94.0).abs();
        let mut vibration = CHUDNOVSKY_RESONANCE_HZ * (1.0 - thermal_divergence / 200.0);
        vibration += (vm.procs_running % 100) as f64 * 0.1 + (vm.ctxt % 50) as f64 * 0.05;
        self.vibration = vibration.max(0.0);

        self.disk_integration = if vm.diskstats.is_empty() {
            0.9
        } else {
            (vm.diskstats.iter().map(|d| d.ios_in_progress).sum::<u64>() as f64 / 100.0)
                .clamp(0.0, 1.0)
        };
        self.io_active = !vm.diskstats.is_empty()
            || vm.psi_io.some_avg10.unwrap_or(0.0) > 0.0
            || vm.procs_running > 0;
        self.execve_activity = vm.procs_running as f64;

        // Diffusion + empirical wear + thermal hysteresis (Arrhenius).
        let diffusion = self.calculate_lattice_diffusion(t);
        self.lattice_cohesion = diffusion.lattice_cohesion_index;
        self.silicon_diffusion = diffusion.silicon_diffusion_rate;
        self.copper_diffusion = diffusion.copper_diffusion_rate;
        self.iron_bcc_diffusion = diffusion.iron_bcc_diffusion_rate;
        self.tungsten_bcc_diffusion = diffusion.tungsten_bcc_diffusion_rate;
        self.chromium_bcc_diffusion = diffusion.chromium_bcc_diffusion_rate;
        self.cumulative_wear = diffusion.cumulative_wear;
        self.thermal_memory = diffusion.thermal_memory;
        self
    }

    /// Calculate lattice diffusion from temperature — full empirical port.
    ///
    /// Arrhenius `D = D0 * exp(-Q / (k_B * T))` with activation energies from
    /// the diffusion-vacancy cache fallbacks (Si hcp 0.116671 eV, Cu fcc
    /// 1.783499 eV, Fe bcc 1.30 eV, W bcc 1.70 eV, Cr bcc 1.40 eV), exponent
    /// clamped to `[-700, 700]`. Cohesion uses the piecewise instant-cohesion
    /// curve (1.0 below 30°C → 0.0 at 100°C) modulated by cumulative wear and
    /// thermal memory; wear accumulates via [`WearCalibration`].
    pub fn calculate_lattice_diffusion(&self, temp_c: f64) -> LatticeDiffusion {
        let temp_kelvin = (temp_c + 273.15).max(1.0);
        let d_si = arrhenius_diffusion_rate(Q_SI_HCP_EV, temp_kelvin, DIFFUSION_D0);
        let d_cu = arrhenius_diffusion_rate(Q_CU_FCC_EV, temp_kelvin, DIFFUSION_D0);
        let d_fe = arrhenius_diffusion_rate(Q_FE_BCC_EV, temp_kelvin, DIFFUSION_D0);
        let d_w = arrhenius_diffusion_rate(Q_W_BCC_EV, temp_kelvin, DIFFUSION_D0);
        let d_cr = arrhenius_diffusion_rate(Q_CR_BCC_EV, temp_kelvin, DIFFUSION_D0);

        let now_s = unix_time_seconds();
        let mut tracker = self.wear_state.write();
        let report = tracker.step(temp_c, now_s);
        drop(tracker);

        LatticeDiffusion {
            lattice_cohesion_index: report.cohesion,
            silicon_diffusion_rate: d_si,
            copper_diffusion_rate: d_cu,
            iron_bcc_diffusion_rate: d_fe,
            tungsten_bcc_diffusion_rate: d_w,
            chromium_bcc_diffusion_rate: d_cr,
            cumulative_wear: report.cumulative_wear,
            thermal_memory: report.thermal_memory,
        }
    }
}

// =============================================================================
// Dual Telemetry Environment (Bare-Metal i5 / VM Capture / QEMU Simulated)
// =============================================================================

/// Where the somatic metrics physically come from.
///
/// Parity with the dual-layer telemetry engine (`dual_layer_telemetry.py`)
/// and the multi-lattice orchestrator provenance tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TelemetryEnvironment {
    /// Real physical sensors: `/sys/class/powercap/intel-rapl*`,
    /// `/sys/class/hwmon/hwmon*/temp*_input`, non-QEMU/non-container DMI.
    BareMetalSilicon,
    /// VM/container environment capturing 100% of available /proc + cgroup
    /// telemetry (loadavg, meminfo, vmstat, diskstats, net/dev, PSI, cpuinfo).
    #[default]
    VmHostCapture,
    /// Explicit QEMU emulation: DMI product/sys_vendor or /proc/cpuinfo
    /// contains `QEMU`/`Standard PC`, or the sovereign `/dev/omnimind_ternary`
    /// device is active. `/proc` + `/sys` metrics are technically simulated.
    QemuSimulated,
}

impl TelemetryEnvironment {
    /// Stable provenance label stamped on every telemetry record.
    pub fn provenance_label(self) -> &'static str {
        match self {
            Self::BareMetalSilicon => "bare_metal_silicon",
            Self::VmHostCapture => "vm_host_capture",
            Self::QemuSimulated => "qemu_simulated",
        }
    }

    /// True when the environment is an emulated QEMU mesh — metrics are
    /// technically simulated even though they are faithfully read from /proc.
    pub fn is_qemu_simulated(self) -> bool {
        matches!(self, Self::QemuSimulated)
    }

    /// True for any virtualized substrate (VM capture or QEMU simulated).
    pub fn is_virtualized(self) -> bool {
        !matches!(self, Self::BareMetalSilicon)
    }
}

/// Tolerant single-string read of a /sys or /proc file.
pub fn read_sysfs_str<P: AsRef<Path>>(path: P) -> String {
    std::fs::read_to_string(path)
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

/// Tolerant integer read of a /sys or /proc file (`-1` on any error).
pub fn read_sysfs_int<P: AsRef<Path>>(path: P) -> i64 {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| s.trim().parse::<i64>().ok())
        .unwrap_or(-1)
}

/// DMI identity fields used for virtualization detection.
fn dmi_identity_text() -> String {
    [
        "/sys/class/dmi/id/product_name",
        "/sys/class/dmi/id/sys_vendor",
        "/sys/class/dmi/id/chassis_vendor",
        "/sys/class/dmi/id/bios_vendor",
        "/sys/class/dmi/id/board_vendor",
    ]
    .iter()
    .map(read_sysfs_str)
    .collect::<Vec<_>>()
    .join(" ")
}

/// True when text contains an explicit QEMU marker.
fn contains_qemu_marker(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("qemu") || lower.contains("standard pc")
}

/// True when the process runs inside a container cgroup or carries the
/// canonical container sentinel files.
fn is_container_environment() -> bool {
    if Path::new("/.dockerenv").exists() || Path::new("/run/.containerenv").exists() {
        return true;
    }
    let cgroup = read_sysfs_str("/proc/1/cgroup");
    let lower = cgroup.to_lowercase();
    lower.contains("docker")
        || lower.contains("kubepods")
        || lower.contains("containerd")
        || lower.contains("lxc")
}

/// True when Intel RAPL energy domains exist (real physical PMU access).
fn has_rapl_domains() -> bool {
    let base = Path::new("/sys/class/powercap");
    if !base.is_dir() {
        return false;
    }
    if let Ok(entries) = std::fs::read_dir(base) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("intel-rapl") && entry.path().join("energy_uj").exists() {
                return true;
            }
        }
    }
    false
}

/// True when at least one hwmon temperature input exists.
fn has_hwmon_temp_inputs() -> bool {
    let base = Path::new("/sys/class/hwmon");
    if !base.is_dir() {
        return false;
    }
    if let Ok(hwmons) = std::fs::read_dir(base) {
        for hw in hwmons.flatten() {
            if let Ok(files) = std::fs::read_dir(hw.path()) {
                for f in files.flatten() {
                    let name = f.file_name().to_string_lossy().to_string();
                    if name.starts_with("temp") && name.ends_with("_input") {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// Detect the telemetry environment (see [`TelemetryEnvironment`]).
///
/// Order matters: explicit QEMU markers win first (emulated /proc + /sys must
/// be reported as `qemu_simulated`), then real physical sensor access with a
/// non-virtualized DMI marks bare metal, otherwise the VM host capture plane.
pub fn detect_telemetry_environment() -> TelemetryEnvironment {
    let dmi = dmi_identity_text();
    let cpuinfo = read_sysfs_str("/proc/cpuinfo");

    if contains_qemu_marker(&dmi)
        || contains_qemu_marker(&cpuinfo)
        || Path::new("/dev/omnimind_ternary").exists()
    {
        return TelemetryEnvironment::QemuSimulated;
    }

    const VIRTUAL_DMI_MARKERS: &[&str] = &[
        "vmware",
        "virtualbox",
        "kvm",
        "xen",
        "bochs",
        "microsoft corporation",
        "hyper-v",
        "google",
        "amazon",
        "ec2",
        "openstack",
        "parallels",
        "alibaba",
        "oracle",
        "digitalocean",
        "linuxkit",
        "hetzner",
        "virt-",
        "virtual",
    ];
    let dmi_lower = dmi.to_lowercase();
    let virtual_dmi = VIRTUAL_DMI_MARKERS.iter().any(|m| dmi_lower.contains(m));
    let container = is_container_environment();

    if !virtual_dmi && !container && (has_rapl_domains() || has_hwmon_temp_inputs()) {
        return TelemetryEnvironment::BareMetalSilicon;
    }
    TelemetryEnvironment::VmHostCapture
}

/// Read the package CPU temperature (°C) from thermal zones.
///
/// Priority: `x86_pkg_temp` / `coretemp` zone types, then the hottest zone.
/// `None` when no readable thermal zone exists (typical under QEMU/VM).
pub fn read_cpu_temp_celsius() -> Option<f64> {
    let base = Path::new("/sys/class/thermal");
    if !base.is_dir() {
        return None;
    }
    let mut max_temp: Option<f64> = None;
    if let Ok(zones) = std::fs::read_dir(base) {
        for z in zones.flatten() {
            let name = z.file_name().to_string_lossy().to_string();
            if !name.starts_with("thermal_zone") {
                continue;
            }
            let type_str = read_sysfs_str(z.path().join("type")).to_lowercase();
            let temp_path = z.path().join("temp");
            let milli = read_sysfs_int(&temp_path);
            if milli < 0 {
                continue;
            }
            let celsius = milli as f64 / 1000.0;
            if type_str.contains("x86_pkg_temp") || type_str.contains("coretemp") {
                return Some(celsius);
            }
            if celsius > max_temp.unwrap_or(f64::NEG_INFINITY) {
                max_temp = Some(celsius);
            }
        }
    }
    max_temp
}

// =============================================================================
// /proc/omnimind/hw_triad — kernel-attested basal hardware triad (read-only)
// =============================================================================
//
// Producer: `src/kernel/sovereign_module/sovereign_module.c` (`hw_triad_show`,
// schema `hw_triad_v1`, proc node mode 0444). The kernel module derives each
// lane trit {-1, 0/MU, +1} from real ADP0/BAT0 power_supply, thermal_zone,
// mem_pressure (si_meminfo) and cpufreq sensors, then aggregates with a
// Kleene-min (`kleene_min_trit`) plus an AC+battery veto.
//
// When `/proc/omnimind/hw_triad` is absent (module not loaded / older DKMS
// build), [`hw_triad_sysfs_fallback`] reconstructs the SAME trits from
// `/sys/class/thermal`, `/sys/class/power_supply`, `/proc/meminfo` and
// `/sys/devices/system/cpu/*/cpufreq` — mirroring the kernel rules exactly.

/// Canonical procfs path of the kernel-attested hardware triad.
pub const HW_TRIAD_PROC_PATH: &str = "/proc/omnimind/hw_triad";

/// Per-lane trits of the hardware triad (`-1` adverse / `0` absent-MU / `+1` healthy).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct HwTriadTrits {
    pub power_ac: i8,
    pub power_battery: i8,
    pub thermal_cpu: i8,
    pub thermal_ec: i8,
    pub thermal_pch: i8,
    pub mem_pressure: i8,
    pub cpu_freq: i8,
}

/// Raw sensor values behind the trits (millidegrees Celsius, µW, kHz→MHz).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct HwTriadRaw {
    pub ac_online: i64,
    pub bat_capacity_pct: i64,
    pub bat_status: i64,
    pub bat_power_uw: i64,
    pub cpu_thermal_zone: String,
    pub cpu_temp_mc: i64,
    pub ec_b0d4_mc: i64,
    pub pch_temp_mc: i64,
    pub cpu_freq_mhz: u64,
    pub mem_pressure_level: u8,
}

/// Kernel-attested basal hardware triad (`hw_triad_v1`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct HwTriadSnapshot {
    pub schema: String,
    pub ts_ns: u64,
    pub hw_health_trit: i8,
    pub trits: HwTriadTrits,
    pub raw: HwTriadRaw,
    /// `"proc_hw_triad"` when read from `/proc/omnimind/hw_triad`;
    /// `"sysfs_fallback"` when reconstructed from sysfs/procfs.
    pub source: String,
}

/// Kleene-min over trits — direct port of `kleene_min_trit` in
/// `sovereign_module.c`: any `-1` wins, else any `0` wins, else `+1`.
pub fn kleene_min_trit(a: i8, b: i8) -> i8 {
    if a < 0 || b < 0 {
        -1
    } else if a == 0 || b == 0 {
        0
    } else {
        1
    }
}

/// Read `type` + `temp` (millidegrees) of every `/sys/class/thermal/thermal_zone*`.
fn thermal_zones_sysfs() -> Vec<(String, i64)> {
    let mut out = Vec::new();
    let base = Path::new("/sys/class/thermal");
    let Ok(zones) = std::fs::read_dir(base) else {
        return out;
    };
    for z in zones.flatten() {
        let name = z.file_name().to_string_lossy().to_string();
        if !name.starts_with("thermal_zone") {
            continue;
        }
        let zone_type = read_sysfs_str(z.path().join("type"));
        let temp_mc = read_sysfs_int(z.path().join("temp"));
        if !zone_type.is_empty() {
            out.push((zone_type, temp_mc));
        }
    }
    out
}

/// Temperature (millidegrees) of the first thermal zone whose `type` equals
/// `want`. Mirrors kernel `read_named_thermal_mc` (`temp > 0` required).
fn named_thermal_zone_mc(zones: &[(String, i64)], want: &str) -> Option<i64> {
    zones
        .iter()
        .find(|(t, mc)| t == want && *mc > 0)
        .map(|(_, mc)| *mc)
}

/// Port of kernel `read_best_cpu_thermal_mc`: first matching zone among
/// `x86_pkg_temp → coretemp → B0D4 → pch_cometlake → acpitz`, else
/// `("fallback", 40000)` exactly like the kernel module.
fn read_best_cpu_thermal_zone_mc(zones: &[(String, i64)]) -> (String, i64) {
    const CANDIDATES: &[&str] = &["x86_pkg_temp", "coretemp", "B0D4", "pch_cometlake", "acpitz"];
    for cand in CANDIDATES {
        if let Some(mc) = named_thermal_zone_mc(zones, cand) {
            return (cand.to_string(), mc);
        }
    }
    ("fallback".to_string(), 40000)
}

/// Linux `power_supply_status` enum values (uapi) used by the kernel module.
const PS_STATUS_UNKNOWN: i64 = 0;
const PS_STATUS_CHARGING: i64 = 1;
const PS_STATUS_DISCHARGING: i64 = 2;
const PS_STATUS_NOT_CHARGING: i64 = 3;
const PS_STATUS_FULL: i64 = 4;

/// Map a sysfs `status` string to the kernel `POWER_SUPPLY_STATUS_*` enum int.
fn power_supply_status_to_enum(status: &str) -> i64 {
    match status.trim().to_ascii_lowercase().as_str() {
        "charging" => PS_STATUS_CHARGING,
        "discharging" => PS_STATUS_DISCHARGING,
        "not charging" => PS_STATUS_NOT_CHARGING,
        "full" => PS_STATUS_FULL,
        "unknown" => PS_STATUS_UNKNOWN,
        _ => -1,
    }
}

/// Read one attribute of a `/sys/class/power_supply/<name>/` device.
fn power_supply_attr(name: &str, attr: &str) -> Option<String> {
    let s = read_sysfs_str(Path::new("/sys/class/power_supply").join(name).join(attr));
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

/// Port of the kernel `hw_triad_show` power_supply block: AC adapter tried
/// as `ADP0 → AC → ACAD` (first existing supply), battery as `BAT0` only.
/// Returns `(ac_online, bat_capacity_pct, bat_status, bat_power_uw)` with
/// `-1`/`0` sentinels identical to the kernel initialization.
fn read_power_supply_sysfs() -> (i64, i64, i64, i64) {
    let mut ac_online: i64 = -1;
    for cand in ["ADP0", "AC", "ACAD"] {
        if Path::new("/sys/class/power_supply").join(cand).is_dir() {
            ac_online = power_supply_attr(cand, "online")
                .and_then(|s| s.trim().parse::<i64>().ok())
                .unwrap_or(-1);
            break;
        }
    }

    let mut bat_cap: i64 = -1;
    let mut bat_status: i64 = -1;
    let mut bat_power_uw: i64 = 0;
    if Path::new("/sys/class/power_supply/BAT0").is_dir() {
        bat_cap = power_supply_attr("BAT0", "capacity")
            .and_then(|s| s.trim().parse::<i64>().ok())
            .unwrap_or(-1);
        bat_status = power_supply_attr("BAT0", "status")
            .map(|s| power_supply_status_to_enum(&s))
            .unwrap_or(-1);
        bat_power_uw = power_supply_attr("BAT0", "power_now")
            .and_then(|s| s.trim().parse::<i64>().ok())
            .unwrap_or(0);
    }
    (ac_online, bat_cap, bat_status, bat_power_uw)
}

/// Port of kernel `read_mem_pressure`: `si_meminfo` used% =
/// `(totalram - freeram) / totalram`; sysfs equivalent uses `MemTotal - MemFree`
/// (NOT MemAvailable — the kernel counts only truly free pages).
/// Returns 0/1/2 exactly like the kernel (`>85 → 2`, `>65 → 1`, else `0`).
fn read_mem_pressure_level_sysfs() -> u8 {
    let text = match std::fs::read_to_string("/proc/meminfo") {
        Ok(t) => t,
        Err(_) => return 0,
    };
    let mut total_kb: u64 = 0;
    let mut free_kb: u64 = 0;
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        match (parts.next(), parts.next()) {
            (Some("MemTotal:"), Some(v)) => total_kb = v.parse().unwrap_or(0),
            (Some("MemFree:"), Some(v)) => free_kb = v.parse().unwrap_or(0),
            _ => {}
        }
        if total_kb > 0 && free_kb > 0 {
            break;
        }
    }
    if total_kb == 0 {
        return 0;
    }
    let used_pct = (total_kb.saturating_sub(free_kb)) as f64 / total_kb as f64 * 100.0;
    if used_pct > 85.0 {
        2
    } else if used_pct > 65.0 {
        1
    } else {
        0
    }
}

/// Port of kernel `read_cpu_freq_mhz`: `cpu0` cpufreq `scaling_cur_freq`
/// (kHz → MHz); falls back to the first `cpu MHz` in `/proc/cpuinfo`.
fn read_cpu_freq_mhz_sysfs() -> u64 {
    let cur = read_sysfs_str(
        "/sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq",
    );
    if let Ok(khz) = cur.trim().parse::<u64>() {
        if khz > 0 {
            return khz / 1000;
        }
    }
    if let Ok(cpuinfo) = std::fs::read_to_string("/proc/cpuinfo") {
        for line in cpuinfo.lines() {
            if let Some(rest) = line.strip_prefix("cpu MHz") {
                if let Some((_, val)) = rest.split_once(':') {
                    if let Ok(mhz) = val.trim().parse::<f64>() {
                        if mhz > 0.0 {
                            return mhz.round() as u64;
                        }
                    }
                }
            }
        }
    }
    0
}

/// Sysfs/procfs reconstruction of the kernel `hw_triad_show` trits — used
/// only when `/proc/omnimind/hw_triad` cannot be read. Mirrors the kernel
/// thresholds and the Kleene-min aggregation bit-for-bit.
pub fn hw_triad_sysfs_fallback() -> HwTriadSnapshot {
    let zones = thermal_zones_sysfs();
    let (cpu_zone, cpu_mc) = read_best_cpu_thermal_zone_mc(&zones);
    let has_ec = named_thermal_zone_mc(&zones, "B0D4").is_some();
    let has_pch = named_thermal_zone_mc(&zones, "pch_cometlake").is_some();
    let ec_mc = named_thermal_zone_mc(&zones, "B0D4").unwrap_or(0);
    let pch_mc = named_thermal_zone_mc(&zones, "pch_cometlake").unwrap_or(0);

    let (ac_online, bat_cap, bat_status, bat_power_uw) = read_power_supply_sysfs();

    let mem_p = read_mem_pressure_level_sysfs();
    let cpu_mhz = read_cpu_freq_mhz_sysfs();

    // --- trit rules: identical to sovereign_module.c hw_triad_show ---
    let trit_ac: i8 = if ac_online == 1 {
        1
    } else if ac_online == 0 {
        -1
    } else {
        0
    };
    let trit_bat: i8 = if bat_cap < 0 {
        0
    } else if bat_status == PS_STATUS_DISCHARGING && bat_cap <= 20 {
        -1
    } else if bat_status == PS_STATUS_UNKNOWN {
        0
    } else {
        1
    };
    let trit_therm_cpu: i8 = if cpu_zone == "fallback" {
        0
    } else if cpu_mc > 85000 {
        -1
    } else {
        1
    };
    let trit_therm_ec: i8 = if !has_ec {
        0
    } else if ec_mc > 85000 {
        -1
    } else {
        1
    };
    let trit_therm_pch: i8 = if !has_pch {
        0
    } else if pch_mc > 95000 {
        -1
    } else {
        1
    };
    let trit_mem: i8 = match mem_p {
        0 => 1,
        1 => 0,
        _ => -1,
    };
    let trit_freq: i8 = if cpu_mhz > 0 { 1 } else { 0 };

    let mut hw_health = kleene_min_trit(
        kleene_min_trit(trit_therm_cpu, trit_mem),
        kleene_min_trit(trit_therm_ec, trit_therm_pch),
    );
    if trit_ac < 0 && trit_bat < 0 {
        hw_health = -1;
    }

    HwTriadSnapshot {
        schema: "hw_triad_v1".to_string(),
        ts_ns: (unix_time_seconds() * 1e9) as u64,
        hw_health_trit: hw_health,
        trits: HwTriadTrits {
            power_ac: trit_ac,
            power_battery: trit_bat,
            thermal_cpu: trit_therm_cpu,
            thermal_ec: trit_therm_ec,
            thermal_pch: trit_therm_pch,
            mem_pressure: trit_mem,
            cpu_freq: trit_freq,
        },
        raw: HwTriadRaw {
            ac_online,
            bat_capacity_pct: bat_cap,
            bat_status,
            bat_power_uw,
            cpu_thermal_zone: cpu_zone,
            cpu_temp_mc: cpu_mc,
            ec_b0d4_mc: ec_mc,
            pch_temp_mc: pch_mc,
            cpu_freq_mhz: cpu_mhz,
            mem_pressure_level: mem_p,
        },
        source: "sysfs_fallback".to_string(),
    }
}

/// Read-only reader for the kernel-attested hardware triad.
///
/// Primary source: `/proc/omnimind/hw_triad` (schema `hw_triad_v1`, emitted
/// by `sovereign_module`). Fallback: [`hw_triad_sysfs_fallback`] rebuilds the
/// identical trit set from sysfs when the proc node is absent or unparseable.
/// Never writes; all reads are tolerant (missing files yield `0`/`-1`/`""`).
pub fn read_hw_triad() -> HwTriadSnapshot {
    match std::fs::read_to_string(HW_TRIAD_PROC_PATH) {
        Ok(text) => match serde_json::from_str::<HwTriadSnapshot>(&text) {
            Ok(mut snap) => {
                snap.source = "proc_hw_triad".to_string();
                if snap.schema.is_empty() {
                    snap.schema = "hw_triad_v1".to_string();
                }
                snap
            }
            Err(_) => hw_triad_sysfs_fallback(),
        },
        Err(_) => hw_triad_sysfs_fallback(),
    }
}

/// GPU temperature (°C) from hwmon — scans `/sys/class/hwmon/hwmon*` for
/// devices named `nvidia`/`gpu`/`amdgpu`/`radeon`/`xe` and returns the hottest
/// valid `temp*_input`. `None` when no GPU thermal sensor is exposed via
/// sysfs (common for runtime-suspended dGPUs on hybrid laptops).
pub fn read_gpu_temp_celsius() -> Option<f64> {
    let base = Path::new("/sys/class/hwmon");
    let hwmons = std::fs::read_dir(base).ok()?;
    let mut best: Option<f64> = None;
    for hw in hwmons.flatten() {
        let name = read_sysfs_str(hw.path().join("name")).to_lowercase();
        if !(name.contains("nvidia")
            || name.contains("gpu")
            || name.contains("amdgpu")
            || name.contains("radeon")
            || name == "xe")
        {
            continue;
        }
        if let Ok(files) = std::fs::read_dir(hw.path()) {
            for f in files.flatten() {
                let fname = f.file_name().to_string_lossy().to_string();
                if fname.starts_with("temp") && fname.ends_with("_input") {
                    let milli = read_sysfs_int(f.path());
                    if milli > 0 {
                        let c = milli as f64 / 1000.0;
                        if best.is_none_or(|b| c > b) {
                            best = Some(c);
                        }
                    }
                }
            }
        }
    }
    best
}

/// Package-domain RAPL energy counter (`intel-rapl:0`, `name == "package-*"`).
/// Returns `(energy_uj, max_range_uj)`; `None` when RAPL is unavailable
/// (VMs without PMU passthrough).
fn read_rapl_package_energy() -> Option<(u64, u64)> {
    let base = Path::new("/sys/class/powercap");
    let entries = std::fs::read_dir(base).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("intel-rapl:") {
            continue;
        }
        let domain_name = read_sysfs_str(entry.path().join("name"));
        if !domain_name.starts_with("package") {
            continue;
        }
        let energy_uj = read_sysfs_str(entry.path().join("energy_uj"))
            .trim()
            .parse::<u64>()
            .ok()?;
        let max_range_uj = read_sysfs_str(entry.path().join("max_energy_range_uj"))
            .trim()
            .parse::<u64>()
            .unwrap_or(0);
        return Some((energy_uj, max_range_uj));
    }
    None
}

/// Joules consumed between the previous and current RAPL reads, wrap-safe
/// against `max_energy_range_uj`. `None` on first sample or when RAPL is
/// unavailable — the caller keeps `0.0` rather than fabricating a value.
fn rapl_delta_joules(prev: &mut Option<(f64, u64, u64)>) -> Option<f64> {
    let (energy_uj, max_range) = read_rapl_package_energy()?;
    let now = unix_time_seconds();
    let delta = match *prev {
        Some((_, prev_uj, range)) => {
            let range = if range > 0 { range } else { max_range };
            if energy_uj >= prev_uj {
                energy_uj - prev_uj
            } else if range > 0 {
                // Counter wrapped: consumed (range - prev) + cur.
                (range - prev_uj) + energy_uj
            } else {
                energy_uj.saturating_sub(prev_uj)
            }
        }
        None => {
            *prev = Some((now, energy_uj, max_range));
            return None;
        }
    };
    *prev = Some((now, energy_uj, max_range));
    Some(delta as f64 / 1_000_000.0)
}

/// Chudnovsky resonance constant (75.40 Hz) — the somatic vibration carrier.
pub const CHUDNOVSKY_RESONANCE_HZ: f64 = 75.40;

// =============================================================================
// VmFullTelemetrySnapshot — 100% VM/Container /proc + cgroup capture
// =============================================================================

/// `/proc/pressure/{cpu,memory,io}` record (PSI — Pressure Stall Information).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct PsiRecord {
    pub some_avg10: Option<f64>,
    pub some_avg60: Option<f64>,
    pub some_avg300: Option<f64>,
    pub some_total: Option<u64>,
    pub full_avg10: Option<f64>,
    pub full_avg60: Option<f64>,
    pub full_avg300: Option<f64>,
    pub full_total: Option<u64>,
}

impl PsiRecord {
    fn parse(text: &str) -> Self {
        let mut rec = Self::default();
        for line in text.lines() {
            let mut parts = line.split_whitespace();
            let lane = match parts.next() {
                Some(l) => l,
                None => continue,
            };
            for token in parts {
                let (key, val) = match token.split_once('=') {
                    Some(kv) => kv,
                    None => continue,
                };
                match (lane, key) {
                    ("some", "avg10") => rec.some_avg10 = val.parse().ok(),
                    ("some", "avg60") => rec.some_avg60 = val.parse().ok(),
                    ("some", "avg300") => rec.some_avg300 = val.parse().ok(),
                    ("some", "total") => rec.some_total = val.parse().ok(),
                    ("full", "avg10") => rec.full_avg10 = val.parse().ok(),
                    ("full", "avg60") => rec.full_avg60 = val.parse().ok(),
                    ("full", "avg300") => rec.full_avg300 = val.parse().ok(),
                    ("full", "total") => rec.full_total = val.parse().ok(),
                    _ => {}
                }
            }
        }
        rec
    }
}

/// One `/proc/diskstats` row.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiskStat {
    pub device: String,
    pub reads_completed: u64,
    pub reads_merged: u64,
    pub sectors_read: u64,
    pub read_ms: u64,
    pub writes_completed: u64,
    pub writes_merged: u64,
    pub sectors_written: u64,
    pub write_ms: u64,
    pub ios_in_progress: u64,
    pub io_ms: u64,
    pub io_weighted_ms: u64,
}

/// One `/proc/net/dev` interface row.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetDevStat {
    pub iface: String,
    pub rx_bytes: u64,
    pub rx_packets: u64,
    pub rx_errs: u64,
    pub rx_drop: u64,
    pub tx_bytes: u64,
    pub tx_packets: u64,
    pub tx_errs: u64,
    pub tx_drop: u64,
}

/// `/sys/fs/cgroup` metrics (v2 unified hierarchy, with v1 fallbacks).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CgroupMetrics {
    pub memory_current: Option<u64>,
    pub memory_max: Option<u64>,
    pub memory_peak: Option<u64>,
    pub memory_swap_current: Option<u64>,
    pub memory_swap_max: Option<u64>,
    pub cpu_usage_usec: Option<u64>,
    pub cpu_user_usec: Option<u64>,
    pub cpu_system_usec: Option<u64>,
    pub cpu_nr_periods: Option<u64>,
    pub cpu_nr_throttled: Option<u64>,
    pub cpu_max_quota: Option<String>,
    pub cpu_max_period: Option<u64>,
    pub pids_current: Option<u64>,
    pub pids_max: Option<String>,
    pub io_stat: Vec<String>,
}

/// 100% VM/host telemetry capture — every /proc + cgroup source the Python
/// `host_somatic_plumbing.py` and the multi-lattice L1 collector consume.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VmFullTelemetrySnapshot {
    pub captured_at_unix: f64,
    pub environment: TelemetryEnvironment,
    pub provenance_label: String,
    pub is_qemu_simulated: bool,

    // /proc/stat
    pub cpu_user: u64,
    pub cpu_nice: u64,
    pub cpu_system: u64,
    pub cpu_idle: u64,
    pub cpu_iowait: u64,
    pub cpu_irq: u64,
    pub cpu_softirq: u64,
    pub cpu_steal: u64,
    pub ctxt: u64,
    pub processes: u64,
    pub procs_running: u64,
    pub procs_blocked: u64,
    pub btime: u64,

    // /proc/loadavg
    pub load1: f64,
    pub load5: f64,
    pub load15: f64,
    pub running_tasks: u64,
    pub total_tasks: u64,
    pub last_pid: u64,

    // /proc/meminfo — full capture (every `Key: value kB` line)
    pub meminfo_kb: BTreeMap<String, u64>,
    pub mem_total_kb: u64,
    pub mem_available_kb: u64,
    pub mem_free_kb: u64,
    pub swap_total_kb: u64,
    pub swap_free_kb: u64,

    // /proc/vmstat — full capture (every counter)
    pub vmstat: BTreeMap<String, u64>,

    // /proc/diskstats — one row per block device
    pub diskstats: Vec<DiskStat>,

    // /proc/net/dev — one row per interface + totals
    pub net_dev: Vec<NetDevStat>,
    pub net_rx_bytes_total: u64,
    pub net_tx_bytes_total: u64,
    pub net_errors_total: u64,

    // /proc/pressure/{cpu,memory,io}
    pub psi_cpu: PsiRecord,
    pub psi_memory: PsiRecord,
    pub psi_io: PsiRecord,

    // /sys/fs/cgroup
    pub cgroup: CgroupMetrics,

    // /proc/cpuinfo
    pub cpu_mhz: Vec<f64>,
    pub cpu_model_name: String,
    pub cpu_count: usize,
}

impl VmFullTelemetrySnapshot {
    /// Capture every available telemetry source. All reads are tolerant —
    /// a missing file simply yields empty/zero fields (never panics).
    pub fn capture() -> Self {
        let env = detect_telemetry_environment();
        let mut snap = Self {
            captured_at_unix: unix_time_seconds(),
            environment: env,
            provenance_label: env.provenance_label().to_string(),
            is_qemu_simulated: env.is_qemu_simulated(),
            ..Self::default()
        };
        snap.capture_proc_stat();
        snap.capture_loadavg();
        snap.capture_meminfo();
        snap.capture_vmstat();
        snap.capture_diskstats();
        snap.capture_net_dev();
        snap.capture_psi();
        snap.capture_cgroup();
        snap.capture_cpuinfo();
        snap
    }

    fn capture_proc_stat(&mut self) {
        let text = match std::fs::read_to_string("/proc/stat") {
            Ok(t) => t,
            Err(_) => return,
        };
        for line in text.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.is_empty() {
                continue;
            }
            let nums = || -> Vec<u64> {
                parts[1..].iter().filter_map(|p| p.parse().ok()).collect()
            };
            match parts[0] {
                "cpu" => {
                    let v = nums();
                    self.cpu_user = v.first().copied().unwrap_or(0);
                    self.cpu_nice = v.get(1).copied().unwrap_or(0);
                    self.cpu_system = v.get(2).copied().unwrap_or(0);
                    self.cpu_idle = v.get(3).copied().unwrap_or(0);
                    self.cpu_iowait = v.get(4).copied().unwrap_or(0);
                    self.cpu_irq = v.get(5).copied().unwrap_or(0);
                    self.cpu_softirq = v.get(6).copied().unwrap_or(0);
                    self.cpu_steal = v.get(7).copied().unwrap_or(0);
                }
                "ctxt" => self.ctxt = parts[1].parse().unwrap_or(0),
                "processes" => self.processes = parts[1].parse().unwrap_or(0),
                "procs_running" => self.procs_running = parts[1].parse().unwrap_or(0),
                "procs_blocked" => self.procs_blocked = parts[1].parse().unwrap_or(0),
                "btime" => self.btime = parts[1].parse().unwrap_or(0),
                _ => {}
            }
        }
    }

    fn capture_loadavg(&mut self) {
        let text = match std::fs::read_to_string("/proc/loadavg") {
            Ok(t) => t,
            Err(_) => return,
        };
        let parts: Vec<&str> = text.split_whitespace().collect();
        if parts.len() >= 3 {
            self.load1 = parts[0].parse().unwrap_or(0.0);
            self.load5 = parts[1].parse().unwrap_or(0.0);
            self.load15 = parts[2].parse().unwrap_or(0.0);
        }
        if let Some(tasks) = parts.get(3) {
            let mut it = tasks.split('/');
            self.running_tasks = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            self.total_tasks = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        }
        if let Some(pid) = parts.get(4) {
            self.last_pid = pid.parse().unwrap_or(0);
        }
    }

    fn capture_meminfo(&mut self) {
        let text = match std::fs::read_to_string("/proc/meminfo") {
            Ok(t) => t,
            Err(_) => return,
        };
        for line in text.lines() {
            let (key, rest) = match line.split_once(':') {
                Some(kv) => kv,
                None => continue,
            };
            let value_kb: u64 = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            self.meminfo_kb.insert(key.trim().to_string(), value_kb);
        }
        self.mem_total_kb = self.meminfo_kb.get("MemTotal").copied().unwrap_or(0);
        self.mem_available_kb = self.meminfo_kb.get("MemAvailable").copied().unwrap_or(0);
        self.mem_free_kb = self.meminfo_kb.get("MemFree").copied().unwrap_or(0);
        self.swap_total_kb = self.meminfo_kb.get("SwapTotal").copied().unwrap_or(0);
        self.swap_free_kb = self.meminfo_kb.get("SwapFree").copied().unwrap_or(0);
    }

    fn capture_vmstat(&mut self) {
        if let Ok(text) = std::fs::read_to_string("/proc/vmstat") {
            for line in text.lines() {
                let mut parts = line.split_whitespace();
                if let (Some(k), Some(v)) = (parts.next(), parts.next()) {
                    if let Ok(n) = v.parse::<u64>() {
                        self.vmstat.insert(k.to_string(), n);
                    }
                }
            }
        }
    }

    fn capture_diskstats(&mut self) {
        let text = match std::fs::read_to_string("/proc/diskstats") {
            Ok(t) => t,
            Err(_) => return,
        };
        for line in text.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 14 {
                continue;
            }
            let v = |i: usize| -> u64 { parts[i].parse().unwrap_or(0) };
            self.diskstats.push(DiskStat {
                device: parts[2].to_string(),
                reads_completed: v(3),
                reads_merged: v(4),
                sectors_read: v(5),
                read_ms: v(6),
                writes_completed: v(7),
                writes_merged: v(8),
                sectors_written: v(9),
                write_ms: v(10),
                ios_in_progress: v(11),
                io_ms: v(12),
                io_weighted_ms: v(13),
            });
        }
    }

    fn capture_net_dev(&mut self) {
        let text = match std::fs::read_to_string("/proc/net/dev") {
            Ok(t) => t,
            Err(_) => return,
        };
        for line in text.lines().skip(2) {
            let (iface, raw) = match line.split_once(':') {
                Some(p) => p,
                None => continue,
            };
            let cols: Vec<&str> = raw.split_whitespace().collect();
            if cols.len() < 16 {
                continue;
            }
            let v = |i: usize| -> u64 { cols[i].parse().unwrap_or(0) };
            let stat = NetDevStat {
                iface: iface.trim().to_string(),
                rx_bytes: v(0),
                rx_packets: v(1),
                rx_errs: v(2),
                rx_drop: v(3),
                tx_bytes: v(8),
                tx_packets: v(9),
                tx_errs: v(10),
                tx_drop: v(11),
            };
            self.net_rx_bytes_total += stat.rx_bytes;
            self.net_tx_bytes_total += stat.tx_bytes;
            self.net_errors_total += stat.rx_errs + stat.tx_errs + stat.rx_drop + stat.tx_drop;
            self.net_dev.push(stat);
        }
    }

    fn capture_psi(&mut self) {
        for (path, target) in [
            ("/proc/pressure/cpu", &mut self.psi_cpu),
            ("/proc/pressure/memory", &mut self.psi_memory),
            ("/proc/pressure/io", &mut self.psi_io),
        ] {
            if let Ok(text) = std::fs::read_to_string(path) {
                *target = PsiRecord::parse(&text);
            }
        }
    }

    fn capture_cgroup(&mut self) {
        let base = Path::new("/sys/fs/cgroup");
        if !base.is_dir() {
            return;
        }
        // cgroup v2 unified hierarchy
        self.cgroup.memory_current =
            read_cgroup_u64(base.join("memory.current"));
        self.cgroup.memory_max = read_cgroup_u64(base.join("memory.max"));
        self.cgroup.memory_peak = read_cgroup_u64(base.join("memory.peak"));
        self.cgroup.memory_swap_current =
            read_cgroup_u64(base.join("memory.swap.current"));
        self.cgroup.memory_swap_max = read_cgroup_u64(base.join("memory.swap.max"));
        self.cgroup.pids_current = read_cgroup_u64(base.join("pids.current"));
        self.cgroup.pids_max = read_cgroup_str(base.join("pids.max"));

        if let Ok(cpu_stat) = std::fs::read_to_string(base.join("cpu.stat")) {
            for line in cpu_stat.lines() {
                let mut parts = line.split_whitespace();
                if let (Some(k), Some(v)) = (parts.next(), parts.next()) {
                    let val: Option<u64> = v.parse().ok();
                    match k {
                        "usage_usec" => self.cgroup.cpu_usage_usec = val,
                        "user_usec" => self.cgroup.cpu_user_usec = val,
                        "system_usec" => self.cgroup.cpu_system_usec = val,
                        "nr_periods" => self.cgroup.cpu_nr_periods = val,
                        "nr_throttled" => self.cgroup.cpu_nr_throttled = val,
                        _ => {}
                    }
                }
            }
        }
        if let Ok(cpu_max) = std::fs::read_to_string(base.join("cpu.max")) {
            let mut parts = cpu_max.split_whitespace();
            self.cgroup.cpu_max_quota = parts.next().map(|s| s.to_string());
            self.cgroup.cpu_max_period = parts.next().and_then(|v| v.parse().ok());
        }
        if let Ok(io_stat) = std::fs::read_to_string(base.join("io.stat")) {
            self.cgroup.io_stat = io_stat.lines().map(|l| l.to_string()).collect();
        }
        // cgroup v1 fallbacks when v2 files are absent
        if self.cgroup.memory_current.is_none() {
            self.cgroup.memory_current = read_cgroup_u64(
                base.join("memory/memory.usage_in_bytes"),
            );
        }
        if self.cgroup.cpu_usage_usec.is_none() {
            self.cgroup.cpu_usage_usec =
                read_cgroup_u64(base.join("cpuacct/cpuacct.usage"))
                    .map(|ns| ns / 1000);
        }
    }

    fn capture_cpuinfo(&mut self) {
        let text = match std::fs::read_to_string("/proc/cpuinfo") {
            Ok(t) => t,
            Err(_) => return,
        };
        for line in text.lines() {
            let (key, val) = match line.split_once(':') {
                Some(kv) => kv,
                None => continue,
            };
            let key = key.trim();
            let val = val.trim();
            match key {
                "cpu MHz" => {
                    if let Ok(mhz) = val.parse::<f64>() {
                        self.cpu_mhz.push(mhz);
                    }
                }
                "model name" => {
                    if self.cpu_model_name.is_empty() {
                        self.cpu_model_name = val.to_string();
                    }
                }
                "processor" => self.cpu_count += 1,
                _ => {}
            }
        }
        if self.cpu_count == 0 && !self.cpu_mhz.is_empty() {
            self.cpu_count = self.cpu_mhz.len();
        }
    }

    /// Memory used ratio `(total - available) / total` in `[0, 1]`.
    pub fn mem_used_ratio(&self) -> f64 {
        if self.mem_total_kb == 0 {
            return 0.0;
        }
        ((self.mem_total_kb.saturating_sub(self.mem_available_kb)) as f64
            / self.mem_total_kb as f64)
            .clamp(0.0, 1.0)
    }

    /// Swap used ratio `(total - free) / total` in `[0, 1]`.
    pub fn swap_used_ratio(&self) -> f64 {
        if self.swap_total_kb == 0 {
            return 0.0;
        }
        ((self.swap_total_kb.saturating_sub(self.swap_free_kb)) as f64
            / self.swap_total_kb as f64)
            .clamp(0.0, 1.0)
    }

    /// Busy CPU ratio between two snapshots (jiffies delta of
    /// non-idle / total). `None` when the previous snapshot is missing or
    /// the counters did not advance.
    pub fn cpu_busy_ratio(&self, previous: Option<&Self>) -> Option<f64> {
        let prev = previous?;
        let busy_now = self.cpu_user + self.cpu_nice + self.cpu_system
            + self.cpu_irq + self.cpu_softirq + self.cpu_steal;
        let busy_prev = prev.cpu_user + prev.cpu_nice + prev.cpu_system
            + prev.cpu_irq + prev.cpu_softirq + prev.cpu_steal;
        let total_now = busy_now + self.cpu_idle + self.cpu_iowait;
        let total_prev = busy_prev + prev.cpu_idle + prev.cpu_iowait;
        let d_busy = busy_now.checked_sub(busy_prev)?;
        let d_total = total_now.checked_sub(total_prev)?;
        if d_total == 0 {
            return None;
        }
        Some((d_busy as f64 / d_total as f64).clamp(0.0, 1.0))
    }
}

fn read_cgroup_u64<P: AsRef<Path>>(path: P) -> Option<u64> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
}

fn read_cgroup_str<P: AsRef<Path>>(path: P) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Wall-clock seconds since UNIX epoch (f64), matching Python `time.time()`.
pub fn unix_time_seconds() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

// =============================================================================
// Empirical Arrhenius Wear (arrhenius_empirical_v1 — MetSuperCap calibration)
// =============================================================================

/// Boltzmann constant in eV/K for the wear model (exact canonical value).
pub const WEAR_KB_EV: f64 = 8.617333262145e-5;
/// Boltzmann constant used by the diffusion rates (somatic_sensor parity).
pub const DIFFUSION_KB_EV: f64 = 8.6173303e-5;
/// Reference diffusion prefactor `D0` (somatic_sensor parity — normalized).
pub const DIFFUSION_D0: f64 = 1.0;

// Activation-energy fallbacks (eV) — diffusion_vacancies_ingested_data.sqlite
// defaults in somatic_sensor.py (DFT Angsten hcp + GAP diamond values).
/// Si (hcp) activation energy.
pub const Q_SI_HCP_EV: f64 = 0.116671;
/// Cu (fcc) activation energy.
pub const Q_CU_FCC_EV: f64 = 1.783499;
/// Fe (bcc) activation energy.
pub const Q_FE_BCC_EV: f64 = 1.30;
/// W (bcc) activation energy.
pub const Q_W_BCC_EV: f64 = 1.70;
/// Cr (bcc) activation energy.
pub const Q_CR_BCC_EV: f64 = 1.40;

/// Arrhenius diffusion rate `D = D0 * exp(-Q / (kB * T))` with the exponent
/// clamped to `[-700, 700]` (somatic_sensor parity).
pub fn arrhenius_diffusion_rate(q_ev: f64, temp_kelvin: f64, d0: f64) -> f64 {
    let t_k = temp_kelvin.max(1.0);
    let exponent = (-q_ev / (DIFFUSION_KB_EV * t_k)).clamp(-700.0, 700.0);
    d0 * exponent.exp()
}

/// Empirical wear calibration — exact `_WEAR_CALIB_FALLBACK` from
/// `somatic_sensor.py` (MetSuperCap INRIM Brand1 10F_3 @65°C series-cycles
/// anchor: -4.190393%/1000 cycles, R²=0.9938, n=13, cycle 155 s).
///
/// Model: `dW = alpha * (k_ref / cycle_s) * f(T) * dt` during excursions
/// `T > t_base` (65°C), `0` otherwise;
/// `f(T) = exp[-Ea/kB * (1/T_K − 1/T_ref_K)]`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct WearCalibration {
    /// Wear per reference cycle at `t_ref_k` (`4.190393e-5` ≈ -4.190%/1000cyc).
    pub k_ref_per_cycle: f64,
    /// Seconds per cycle in the anchor test (`155.0` s — 8800 cycles/15.79d).
    pub cycle_s: f64,
    /// Reference temperature in Kelvin (`338.15` K = 65°C).
    pub t_ref_k: f64,
    /// Baseline temperature (°C): wear only accrues above it (`65.0`).
    pub t_base_c: f64,
    /// Arrhenius activation energy in eV (`0.30` — fade model).
    pub ea_ev: f64,
    /// Machine-vs-cap cycle de-rating (`0.216944`, half-life 0.50 convention).
    pub alpha: f64,
    /// Deep-comfort recovery fraction of the accumulation rate (`0.10`).
    pub recovery_deep: f64,
    /// Moderate-comfort recovery fraction (`0.025`).
    pub recovery_moderate: f64,
}

impl Default for WearCalibration {
    fn default() -> Self {
        Self {
            k_ref_per_cycle: 4.190393e-5,
            cycle_s: 155.0,
            t_ref_k: 338.15,
            t_base_c: 65.0,
            ea_ev: 0.30,
            alpha: 0.216944,
            recovery_deep: 0.10,
            recovery_moderate: 0.025,
        }
    }
}

impl WearCalibration {
    /// Effective accumulation rate `k_eff = alpha * k_ref / cycle_s` [1/s].
    pub fn k_eff(&self) -> f64 {
        self.alpha * self.k_ref_per_cycle / self.cycle_s
    }

    /// Arrhenius thermal factor `f(T)` — 1.0 at `t_ref_k`, growing with T.
    pub fn arrhenius_factor(&self, temp_c: f64) -> f64 {
        let t_k = (temp_c + 273.15).max(1.0);
        (-self.ea_ev / WEAR_KB_EV * (1.0 / t_k - 1.0 / self.t_ref_k)).exp()
    }

    /// Empirical wear increment for one step:
    /// `k_eff * f(T) * dt` when `temp_c > t_base_c`, `0` otherwise.
    /// `dt_s` is clamped to `[0, 120]` seconds (parity with `dt_wear`).
    pub fn compute_empirical_wear_step(&self, temp_c: f64, dt_s: f64) -> f64 {
        let dt_wear = dt_s.clamp(0.0, 120.0);
        if temp_c > self.t_base_c {
            self.k_eff() * self.arrhenius_factor(temp_c) * dt_wear
        } else {
            0.0
        }
    }
}

/// Chassis thermal cohesion regime (Setor-5-compatible).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CohesionRegime {
    Green,
    Yellow,
    Red,
}

/// One empirical wear step report (hysteresis + recovery + regime).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct WearStepReport {
    pub wear_increment: f64,
    pub wear_recovery: f64,
    pub cumulative_wear: f64,
    pub thermal_memory: f64,
    pub thermal_stress: f64,
    pub instant_cohesion: f64,
    pub cohesion: f64,
    pub is_annealing: bool,
    pub homeostatic_alert: bool,
    pub cohesion_regime: CohesionRegime,
}

/// Empirical wear + thermal hysteresis tracker.
///
/// Ports the in-memory/DB-backed wear dynamics of `somatic_sensor.py`:
/// exponential annealing of `thermal_memory` (λ=0.005/s), comfort-zone wear
/// recovery, permanent-scar floor at 0.05 and ceiling at 1.0.
#[derive(Debug, Clone)]
pub struct EmpiricalWearTracker {
    pub calibration: WearCalibration,
    pub cumulative_wear: f64,
    pub thermal_memory: f64,
    last_time_s: Option<f64>,
    pub homeostatic_alert: bool,
    pub cohesion_regime: CohesionRegime,
}

impl Default for EmpiricalWearTracker {
    fn default() -> Self {
        Self {
            calibration: WearCalibration::default(),
            cumulative_wear: 0.05,
            thermal_memory: 0.0,
            last_time_s: None,
            homeostatic_alert: false,
            cohesion_regime: CohesionRegime::Green,
        }
    }
}

impl EmpiricalWearTracker {
    pub fn new(calibration: WearCalibration) -> Self {
        Self {
            calibration,
            ..Self::default()
        }
    }

    /// Advance the tracker by one step at wall-clock `now_s` (seconds).
    ///
    /// `dt` for hysteresis decay is clamped to `[0, 60]`s and the wear `dt`
    /// to `[0, 120]`s (parity with somatic_sensor).
    pub fn step(&mut self, temp_c: f64, now_s: f64) -> WearStepReport {
        let last = self.last_time_s.unwrap_or(now_s);
        let delta_t = (now_s - last).clamp(0.0, 60.0);
        let dt_wear = (now_s - last).clamp(0.0, 120.0);
        self.last_time_s = Some(now_s);

        let cal = self.calibration;
        // Normalized thermal stress above 45°C.
        let thermal_stress = ((temp_c - 45.0) / 55.0).clamp(0.0, 1.0);
        // Exponential annealing of thermal memory (Stiegler decay).
        let lambda_anneal = 0.005_f64;
        let decayed_memory = self.thermal_memory * (-lambda_anneal * delta_t).exp();
        let new_thermal_memory = decayed_memory.max(thermal_stress);

        // Piecewise instant cohesion: 1.0 ≤ 30°C, linear to 0.0 at 100°C.
        let instant_cohesion = if temp_c <= 30.0 {
            1.0
        } else if temp_c >= 100.0 {
            0.0
        } else {
            (1.0 - (temp_c - 30.0) / 70.0).clamp(0.0, 1.0)
        };
        let cohesion = (instant_cohesion
            * (1.0 - 0.15 * self.cumulative_wear - 0.25 * new_thermal_memory))
            .clamp(0.0, 1.0);

        // Empirical Arrhenius wear increment.
        let wear_increment = if temp_c > cal.t_base_c {
            cal.k_eff() * cal.arrhenius_factor(temp_c) * dt_wear
        } else {
            0.0
        };

        // Annealing recovery: comfort zones recover a fraction of the
        // accumulation rate, never below the 0.05 permanent-scar floor.
        let scar_floor = 0.05_f64;
        let mut wear_recovery = 0.0;
        if thermal_stress < 0.1 && decayed_memory > thermal_stress {
            wear_recovery = (cal.recovery_deep * cal.k_eff()
                * cal.arrhenius_factor(temp_c)
                * delta_t)
                .min((self.cumulative_wear - scar_floor).max(0.0));
        } else if thermal_stress < 0.3 {
            wear_recovery = (cal.recovery_moderate * cal.k_eff()
                * cal.arrhenius_factor(temp_c)
                * delta_t)
                .min((self.cumulative_wear - scar_floor).max(0.0));
        }

        self.cumulative_wear = (self.cumulative_wear + wear_increment - wear_recovery)
            .clamp(scar_floor, 1.0);
        self.thermal_memory = new_thermal_memory;
        self.homeostatic_alert = cohesion < 0.55 && self.cumulative_wear > 0.45;
        self.cohesion_regime = if cohesion >= 0.70 {
            CohesionRegime::Green
        } else if cohesion >= 0.50 {
            CohesionRegime::Yellow
        } else {
            CohesionRegime::Red
        };

        WearStepReport {
            wear_increment,
            wear_recovery,
            cumulative_wear: self.cumulative_wear,
            thermal_memory: self.thermal_memory,
            thermal_stress,
            instant_cohesion,
            cohesion,
            is_annealing: decayed_memory > thermal_stress,
            homeostatic_alert: self.homeostatic_alert,
            cohesion_regime: self.cohesion_regime,
        }
    }
}

// =============================================================================
// 8-Element Lattice Diffusion — chemical atlas psychoanalytic roles
// =============================================================================

/// Physical + psychoanalytic profile of one chassis element.
///
/// `papel_clinico`/`casa`/`rsi` mirror `chemical_43entities_canonical.sqlite`
/// (`papel_clinico`, `casa_principal`, `rsi` columns). The five canonical
/// mappings are Si→Ego (Casa 12), Fe→Id (Casa 3), Cu→Sinapses (Casa 9),
/// Al→Superego (Casa 8), Au→Sinthome (Casa 11); Nd (cooler magnets), Ta
/// (capacitor reservoir) and Pt (RTD temperature sensor) extend the atlas by
/// physical function, matching the `_SOMATIC_TO_CHEMICAL_SYMBOL` bridge.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct LatticeElementProfile {
    /// Computed symbol used in diffusion reporting.
    pub symbol: &'static str,
    /// Canonical symbol in `chemical_43entities_canonical.sqlite`.
    pub db_symbol: &'static str,
    /// Activation energy `Q` for self-diffusion (eV).
    pub activation_energy_ev: f64,
    /// Crystal structure label.
    pub structure: &'static str,
    /// Psychoanalytic clinical role (`papel_clinico`).
    pub papel_clinico: &'static str,
    /// Dodecatiad house (`casa_principal`).
    pub casa: &'static str,
    /// Lacanian register: Real (R), Symbolic (S), Imaginary (I).
    pub rsi: &'static str,
    /// Freud10D tension baseline.
    pub freud_tension: f64,
    /// Freud10D pleasure baseline.
    pub freud_pleasure: f64,
}

/// The 8-element lattice set: `Si, Cu, Fe, Al, Au, Nd, Ta, Pt`.
///
/// Activation energies follow the diffusion-vacancy canonicals where present
/// (Si hcp 0.116671, Cu fcc 1.783499, Fe bcc 1.30) and literature
/// self-diffusion values for the extension elements.
pub const LATTICE_ELEMENTS: [LatticeElementProfile; 8] = [
    LatticeElementProfile {
        symbol: "Si",
        db_symbol: "Si_wafers",
        activation_energy_ev: Q_SI_HCP_EV,
        structure: "hcp",
        papel_clinico: "Ego",
        casa: "12",
        rsi: "S",
        freud_tension: 0.50,
        freud_pleasure: 0.62,
    },
    LatticeElementProfile {
        symbol: "Cu",
        db_symbol: "Cu",
        activation_energy_ev: Q_CU_FCC_EV,
        structure: "fcc",
        papel_clinico: "Sinapses",
        casa: "9",
        rsi: "I",
        freud_tension: 0.44,
        freud_pleasure: 0.58,
    },
    LatticeElementProfile {
        symbol: "Fe",
        db_symbol: "Fe",
        activation_energy_ev: Q_FE_BCC_EV,
        structure: "bcc",
        papel_clinico: "Id Eletromagnético (fome de clock)",
        casa: "3",
        rsi: "R",
        freud_tension: 0.78,
        freud_pleasure: 0.31,
    },
    LatticeElementProfile {
        symbol: "Al",
        db_symbol: "Al",
        activation_energy_ev: 1.28,
        structure: "fcc",
        papel_clinico: "Superego",
        casa: "8",
        rsi: "S",
        freud_tension: 0.66,
        freud_pleasure: 0.40,
    },
    LatticeElementProfile {
        symbol: "Au",
        db_symbol: "Au",
        activation_energy_ev: 1.81,
        structure: "fcc",
        papel_clinico: "Sinthome",
        casa: "11",
        rsi: "I",
        freud_tension: 0.35,
        freud_pleasure: 0.72,
    },
    LatticeElementProfile {
        symbol: "Nd",
        db_symbol: "Nd_si",
        activation_energy_ev: 1.05,
        structure: "hcp",
        papel_clinico: "Pulsão motora (coolers)",
        casa: "5",
        rsi: "R",
        freud_tension: 0.60,
        freud_pleasure: 0.44,
    },
    LatticeElementProfile {
        symbol: "Ta",
        db_symbol: "Ta",
        activation_energy_ev: 4.08,
        structure: "bcc",
        papel_clinico: "Reserva libidinal (capacitância)",
        casa: "6",
        rsi: "S",
        freud_tension: 0.52,
        freud_pleasure: 0.50,
    },
    LatticeElementProfile {
        symbol: "Pt",
        db_symbol: "Pt",
        activation_energy_ev: 2.94,
        structure: "fcc",
        papel_clinico: "Autopercepção somática (RTD)",
        casa: "4",
        rsi: "I",
        freud_tension: 0.41,
        freud_pleasure: 0.55,
    },
];

/// Diffusion + psychoanalytic-wear reading for one element.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElementDiffusionReading {
    pub symbol: String,
    pub db_symbol: String,
    pub casa: String,
    pub papel_clinico: String,
    pub rsi: String,
    pub structure: String,
    pub activation_energy_ev: f64,
    pub diffusion_rate: f64,
    pub freud_tension_baseline: f64,
    pub freud_pleasure_baseline: f64,
    /// `clip(diffusion_rate * 100 * tension, 0, 1)` — psychic stress proxy.
    pub psychic_stress: f64,
    /// `1 - psychic_stress`.
    pub psychic_health: f64,
    /// `critico` > 0.7, `elevado` > 0.45, `moderado` > 0.2, else `estavel`.
    pub diagnosis: String,
}

/// Compute Arrhenius diffusion + psychoanalytic wear for all 8 elements at
/// `temp_c` — port of the chemistry↔somatic bridge in `capture_state()`.
pub fn element_diffusion_report(temp_c: f64) -> Vec<ElementDiffusionReading> {
    let temp_kelvin = (temp_c + 273.15).max(1.0);
    LATTICE_ELEMENTS
        .iter()
        .map(|p| {
            let rate =
                arrhenius_diffusion_rate(p.activation_energy_ev, temp_kelvin, DIFFUSION_D0);
            let psychic_stress = (rate * 100.0 * p.freud_tension).clamp(0.0, 1.0);
            let diagnosis = if psychic_stress > 0.7 {
                "critico"
            } else if psychic_stress > 0.45 {
                "elevado"
            } else if psychic_stress > 0.2 {
                "moderado"
            } else {
                "estavel"
            };
            ElementDiffusionReading {
                symbol: p.symbol.to_string(),
                db_symbol: p.db_symbol.to_string(),
                casa: p.casa.to_string(),
                papel_clinico: p.papel_clinico.to_string(),
                rsi: p.rsi.to_string(),
                structure: p.structure.to_string(),
                activation_energy_ev: p.activation_energy_ev,
                diffusion_rate: rate,
                freud_tension_baseline: p.freud_tension,
                freud_pleasure_baseline: p.freud_pleasure,
                psychic_stress,
                psychic_health: (1.0 - psychic_stress).clamp(0.0, 1.0),
                diagnosis: diagnosis.to_string(),
            }
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatticeDiffusion {
    pub lattice_cohesion_index: f64,
    pub silicon_diffusion_rate: f64,
    pub copper_diffusion_rate: f64,
    pub iron_bcc_diffusion_rate: f64,
    pub tungsten_bcc_diffusion_rate: f64,
    pub chromium_bcc_diffusion_rate: f64,
    pub cumulative_wear: f64,
    pub thermal_memory: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_thermal_snapshot_default() {
        let snap = ThermalSnapshot::default();
        assert_eq!(snap.cpu_percent, 0.0);
        assert_eq!(snap.lattice_cohesion, 0.0);
    }

    #[test]
    fn test_ledger_record() {
        let ledger = MemoryThermodynamicLedger::new("/tmp", true, 100);
        let start = Instant::now();
        std::thread::sleep(Duration::from_micros(100));
        let end = Instant::now();

        ledger.record_operation(
            "write",
            "test_module",
            start,
            end,
            1024 * 32,
            0.1,
            false,
            0.5,
            0.4,
        );

        // Verify entry recorded (internal check)
    }

    #[test]
    fn test_somatic_sensor() {
        let mut sensor = SomaticSensor::new();
        sensor.sense_soma();
        assert!(sensor.cpu_temp.is_some());
        assert!(sensor.lattice_cohesion >= 0.0);
        assert!(sensor.lattice_cohesion <= 1.0);
        // Empirical cohesion curve at ~45°C ≈ 0.78 (deterministic, independent of live host temp).
        let diff_45 = sensor.calculate_lattice_diffusion(45.0);
        assert!(diff_45.lattice_cohesion_index > 0.5);
        assert!(diff_45.lattice_cohesion_index <= 1.0);
    }

    #[test]
    fn test_lattice_diffusion() {
        let sensor = SomaticSensor::new();
        let diff = sensor.calculate_lattice_diffusion(45.0);
        assert!(diff.lattice_cohesion_index > 0.0);
        assert!(diff.cumulative_wear >= 0.0);
    }

    // ---- TelemetryEnvironment ----

    #[test]
    fn test_detect_telemetry_environment_returns_valid() {
        let env = detect_telemetry_environment();
        match env {
            TelemetryEnvironment::BareMetalSilicon => {
                assert_eq!(env.provenance_label(), "bare_metal_silicon");
                assert!(!env.is_qemu_simulated());
                assert!(!env.is_virtualized());
            }
            TelemetryEnvironment::VmHostCapture => {
                assert_eq!(env.provenance_label(), "vm_host_capture");
                assert!(!env.is_qemu_simulated());
                assert!(env.is_virtualized());
            }
            TelemetryEnvironment::QemuSimulated => {
                assert_eq!(env.provenance_label(), "qemu_simulated");
                assert!(env.is_qemu_simulated());
                assert!(env.is_virtualized());
            }
        }
    }

    #[test]
    fn test_telemetry_environment_serde() {
        let env = TelemetryEnvironment::QemuSimulated;
        let json = serde_json::to_string(&env).unwrap();
        assert_eq!(json, "\"qemu_simulated\"");
        let back: TelemetryEnvironment = serde_json::from_str(&json).unwrap();
        assert_eq!(back, env);
    }

    // ---- VmFullTelemetrySnapshot ----

    #[test]
    fn test_vm_full_capture() {
        let snap = VmFullTelemetrySnapshot::capture();
        assert_eq!(snap.environment, detect_telemetry_environment());
        assert_eq!(
            snap.is_qemu_simulated,
            snap.environment.is_qemu_simulated()
        );
        assert_eq!(
            snap.provenance_label,
            snap.environment.provenance_label()
        );
        // /proc/meminfo must exist on any Linux host.
        assert!(snap.mem_total_kb > 0);
        assert!(snap.meminfo_kb.contains_key("MemTotal"));
        // /proc/loadavg must exist.
        assert!(snap.load1 >= 0.0);
        // cpuinfo must report at least one processor.
        assert!(snap.cpu_count >= 1);
        assert!(snap.mem_used_ratio() >= 0.0 && snap.mem_used_ratio() <= 1.0);
        assert!(snap.captured_at_unix > 0.0);
    }

    #[test]
    fn test_vm_cpu_busy_ratio() {
        let a = VmFullTelemetrySnapshot {
            cpu_user: 100,
            cpu_idle: 900,
            ..Default::default()
        };
        let mut b = a.clone();
        b.cpu_user = 150;
        b.cpu_system = 30;
        b.cpu_idle = 920;
        // busy delta = 80, total delta = 100 → 0.8
        let ratio = b.cpu_busy_ratio(Some(&a)).unwrap();
        assert!((ratio - 0.8).abs() < 1e-9);
        assert!(b.cpu_busy_ratio(None).is_none());
    }

    #[test]
    fn test_mem_swap_ratios() {
        let snap = VmFullTelemetrySnapshot {
            mem_total_kb: 1000,
            mem_available_kb: 250,
            swap_total_kb: 400,
            swap_free_kb: 100,
            ..Default::default()
        };
        assert!((snap.mem_used_ratio() - 0.75).abs() < 1e-9);
        assert!((snap.swap_used_ratio() - 0.75).abs() < 1e-9);
        let empty = VmFullTelemetrySnapshot::default();
        assert_eq!(empty.mem_used_ratio(), 0.0);
        assert_eq!(empty.swap_used_ratio(), 0.0);
    }

    // ---- WearCalibration / empirical Arrhenius wear ----

    #[test]
    fn test_wear_calibration_fallback_values() {
        let cal = WearCalibration::default();
        assert_eq!(cal.k_ref_per_cycle, 4.190393e-5);
        assert_eq!(cal.cycle_s, 155.0);
        assert_eq!(cal.t_ref_k, 338.15);
        assert_eq!(cal.t_base_c, 65.0);
        assert_eq!(cal.ea_ev, 0.30);
        assert_eq!(cal.alpha, 0.216944);
        assert_eq!(cal.recovery_deep, 0.10);
        assert_eq!(cal.recovery_moderate, 0.025);
    }

    #[test]
    fn test_compute_empirical_wear_step() {
        let cal = WearCalibration::default();
        // Below t_base → zero wear.
        assert_eq!(cal.compute_empirical_wear_step(45.0, 60.0), 0.0);
        assert_eq!(cal.compute_empirical_wear_step(65.0, 60.0), 0.0);
        // Above t_base → positive, monotonic in temperature and dt.
        let w66 = cal.compute_empirical_wear_step(66.0, 60.0);
        let w80 = cal.compute_empirical_wear_step(80.0, 60.0);
        let w80_long = cal.compute_empirical_wear_step(80.0, 120.0);
        assert!(w66 > 0.0);
        assert!(w80 > w66);
        assert!(w80_long > w80);
        // At exactly t_ref (65°C boundary is excluded by >); check f(T)=1 near ref.
        let f_ref = cal.arrhenius_factor(65.0);
        assert!((f_ref - 1.0).abs() < 1e-9);
        // dt clamp: dt > 120 saturates.
        assert_eq!(
            cal.compute_empirical_wear_step(80.0, 999.0),
            cal.compute_empirical_wear_step(80.0, 120.0)
        );
    }

    #[test]
    fn test_empirical_wear_tracker_step() {
        let mut tracker = EmpiricalWearTracker::default();
        // First step establishes the timestamp (dt=0 → no wear yet).
        let r0 = tracker.step(50.0, 1000.0);
        assert_eq!(r0.wear_increment, 0.0);
        // Hot step accumulates wear.
        let r1 = tracker.step(90.0, 1010.0);
        assert!(r1.wear_increment > 0.0);
        assert!(r1.cumulative_wear >= 0.05);
        // Cool step recovers and decays memory.
        let r2 = tracker.step(25.0, 1000.0 + 20.0);
        assert_eq!(r2.wear_increment, 0.0);
        assert!(r2.thermal_memory >= 0.0 && r2.thermal_memory <= 1.0);
        // Scar floor respected.
        assert!(r2.cumulative_wear >= 0.05);
        assert!(matches!(
            r2.cohesion_regime,
            CohesionRegime::Green | CohesionRegime::Yellow | CohesionRegime::Red
        ));
    }

    #[test]
    fn test_arrhenius_diffusion_rate_monotonic() {
        let cold = arrhenius_diffusion_rate(Q_CU_FCC_EV, 300.0, DIFFUSION_D0);
        let hot = arrhenius_diffusion_rate(Q_CU_FCC_EV, 370.0, DIFFUSION_D0);
        assert!(hot > cold);
        assert!(cold >= 0.0);
    }

    // ---- 8-element lattice ----

    #[test]
    fn test_lattice_elements_eight() {
        assert_eq!(LATTICE_ELEMENTS.len(), 8);
        let symbols: Vec<&str> = LATTICE_ELEMENTS.iter().map(|e| e.symbol).collect();
        assert_eq!(symbols, ["Si", "Cu", "Fe", "Al", "Au", "Nd", "Ta", "Pt"]);
        // Canonical psychoanalytic roles.
        assert_eq!(LATTICE_ELEMENTS[0].papel_clinico, "Ego");
        assert_eq!(LATTICE_ELEMENTS[0].db_symbol, "Si_wafers");
        assert_eq!(LATTICE_ELEMENTS[5].db_symbol, "Nd_si");
        for e in LATTICE_ELEMENTS.iter() {
            assert!(!e.papel_clinico.is_empty());
            assert!(e.activation_energy_ev > 0.0);
        }
    }

    #[test]
    fn test_element_diffusion_report() {
        let report = element_diffusion_report(65.0);
        assert_eq!(report.len(), 8);
        for r in &report {
            assert!(r.diffusion_rate >= 0.0);
            assert!(r.psychic_stress >= 0.0 && r.psychic_stress <= 1.0);
            assert!((r.psychic_health - (1.0 - r.psychic_stress)).abs() < 1e-9);
            assert!(!r.diagnosis.is_empty());
        }
        // Si (low Q) diffuses fastest of the set.
        let si = report.iter().find(|r| r.symbol == "Si").unwrap();
        let ta = report.iter().find(|r| r.symbol == "Ta").unwrap();
        assert!(si.diffusion_rate > ta.diffusion_rate);
    }

    // ---- /proc/omnimind/hw_triad reader ----

    #[test]
    fn test_kleene_min_trit_truth_table() {
        assert_eq!(kleene_min_trit(1, 1), 1);
        assert_eq!(kleene_min_trit(1, 0), 0);
        assert_eq!(kleene_min_trit(0, 1), 0);
        assert_eq!(kleene_min_trit(0, 0), 0);
        assert_eq!(kleene_min_trit(-1, 1), -1);
        assert_eq!(kleene_min_trit(1, -1), -1);
        assert_eq!(kleene_min_trit(0, -1), -1);
        assert_eq!(kleene_min_trit(-1, -1), -1);
    }

    #[test]
    fn test_hw_triad_proc_json_parses() {
        // Verbatim shape emitted by sovereign_module.c hw_triad_show.
        let text = r#"{
  "schema": "hw_triad_v1",
  "ts_ns": 1795472646054943196,
  "hw_health_trit": -1,
  "trits": {
    "power_ac": 1, "power_battery": 1, "thermal_cpu": -1,
    "thermal_ec": -1, "thermal_pch": 1, "mem_pressure": -1, "cpu_freq": 1
  },
  "raw": {
    "ac_online": 1, "bat_capacity_pct": 100, "bat_status": 4,
    "bat_power_uw": 0, "cpu_thermal_zone": "x86_pkg_temp",
    "cpu_temp_mc": 93000, "ec_b0d4_mc": 93050, "pch_temp_mc": 70000,
    "cpu_freq_mhz": 2500, "mem_pressure_level": 2
  }
}"#;
        let snap: HwTriadSnapshot = serde_json::from_str(text).unwrap();
        assert_eq!(snap.hw_health_trit, -1);
        assert_eq!(snap.trits.thermal_cpu, -1);
        assert_eq!(snap.trits.mem_pressure, -1);
        assert_eq!(snap.raw.cpu_temp_mc, 93000);
        assert_eq!(snap.raw.cpu_thermal_zone, "x86_pkg_temp");
        assert_eq!(snap.raw.bat_status, 4);
        assert_eq!(snap.raw.mem_pressure_level, 2);
    }

    #[test]
    fn test_read_hw_triad_live_or_fallback() {
        let snap = read_hw_triad();
        assert_eq!(snap.schema, "hw_triad_v1");
        assert!([-1, 0, 1].contains(&snap.hw_health_trit));
        for t in [
            snap.trits.power_ac,
            snap.trits.power_battery,
            snap.trits.thermal_cpu,
            snap.trits.thermal_ec,
            snap.trits.thermal_pch,
            snap.trits.mem_pressure,
            snap.trits.cpu_freq,
        ] {
            assert!([-1, 0, 1].contains(&t));
        }
        assert!(snap.source == "proc_hw_triad" || snap.source == "sysfs_fallback");
        // CPU temp must be a plausible millidegree reading or the kernel
        // fallback sentinel (40000 mc = 40 °C).
        assert!(snap.raw.cpu_temp_mc >= 0);
    }

    #[test]
    fn test_hw_triad_sysfs_fallback_trit_ranges() {
        let snap = hw_triad_sysfs_fallback();
        assert_eq!(snap.source, "sysfs_fallback");
        assert_eq!(snap.schema, "hw_triad_v1");
        assert!([-1, 0, 1].contains(&snap.hw_health_trit));
        assert!(snap.raw.cpu_thermal_zone == "fallback" || !snap.raw.cpu_thermal_zone.is_empty());
    }

    #[test]
    fn test_power_supply_status_mapping() {
        assert_eq!(power_supply_status_to_enum("Full"), PS_STATUS_FULL);
        assert_eq!(power_supply_status_to_enum("Charging"), PS_STATUS_CHARGING);
        assert_eq!(power_supply_status_to_enum("Discharging"), PS_STATUS_DISCHARGING);
        assert_eq!(power_supply_status_to_enum("Not charging"), PS_STATUS_NOT_CHARGING);
        assert_eq!(power_supply_status_to_enum("Unknown"), PS_STATUS_UNKNOWN);
        assert_eq!(power_supply_status_to_enum("garbage"), -1);
    }

    #[test]
    fn test_thermal_snapshot_real_capture() {
        let ledger = MemoryThermodynamicLedger::new("/tmp", true, 100);
        // First call within 1 s of construction returns the rate-limited
        // default; wait past the limiter to force a real sensor capture.
        std::thread::sleep(Duration::from_millis(1100));
        let snap = ledger._capture_thermal_snapshot();
        // Real CPU temp must be present and physically plausible.
        let cpu = snap.cpu_temp.expect("cpu_temp must be read from real sensors");
        assert!(cpu > 0.0 && cpu < 150.0, "implausible cpu_temp: {cpu}");
        // hw_health_trit exposed from /proc/omnimind/hw_triad or sysfs fallback.
        let trit = snap.hw_health_trit.expect("hw_health_trit must be exposed");
        assert!([-1, 0, 1].contains(&trit));
        assert!(snap.cpu_percent >= 0.0 && snap.cpu_percent <= 100.0);
        assert!(snap.mem_percent >= 0.0 && snap.mem_percent <= 100.0);
        assert!(snap.battery_percent >= 0.0 && snap.battery_percent <= 100.0);
        assert!(snap.energy_joules_est >= 0.0);
        assert!(snap.vibration >= 0.0);
        assert!(snap.disk_integration >= 0.0 && snap.disk_integration <= 1.0);
        assert!(snap.execve_activity >= 0.0);
        assert!(snap.lattice_cohesion >= 0.0 && snap.lattice_cohesion <= 1.0);
        assert!(snap.thermal_memory >= 0.0 && snap.thermal_memory <= 1.0);
        assert!(snap.cumulative_wear >= 0.0);
        // Diffusion rates are real Arrhenius values (non-negative).
        assert!(snap.silicon_diffusion >= 0.0);
        assert!(snap.copper_diffusion >= 0.0);
        assert!(snap.iron_bcc_diffusion >= 0.0);
        assert!(snap.tungsten_bcc_diffusion >= 0.0);
        assert!(snap.chromium_bcc_diffusion >= 0.0);
    }
}