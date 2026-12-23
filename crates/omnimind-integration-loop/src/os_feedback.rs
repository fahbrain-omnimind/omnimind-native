// SPDX-License-Identifier: Apache-2.0
//! `os_feedback`: native Rust port of the OmniMind operational **OS-Layer
//! Feedback Loop** — the non-LLM host somatic plumbing, vagus-nerve
//! parasympathetic modulation, joule/Landauer energetic unification, somatic
//! cellular homeostasis and rhizomatic immune observation, aggregated by a
//! single [`OsLayerFeedbackHub`] that injects two live feedback modules
//! (`os_somatic_feedback`, `nonbinary_membrane_feedback`) into the
//! [`LoopWorkspace`] every `execute_cycle_sync`.
//!
//! Python parity sources:
//! - `src/senses/host_somatic_plumbing.py` — `/proc` + `/sys` telemetry,
//!   `inputs/sedative.txt` vagus sedative (600 s TTL), affect host map.
//! - `scripts/sovereign/vagus_nerve.py` — parasympathetic reflex on
//!   crisis/OOM/kill-switch, sedative injection semantics.
//! - `scripts/sovereign/joule_unifier.py` +
//!   `src/consciousness/landauer_dodecatiad_bridge.py` — RAPL/TDP unification
//!   and the Landauer bit-erasure cost `k_B·T·ln2`.
//! - `src/embodied_cognition/somatic_daemon.py` + `somatic_cell.py` — somatic
//!   body loop, energy/homeostasis, chassis vibration proxy.
//! - `scripts/sovereign/immune_system.py` + `src/monitor/rhizome_observer.py` —
//!   immune integrity and rhizomatic latency feedback.
//!
//! Non-binary processing is native: feature vectors quantize into balanced
//! [`Trit`]/[`Tryte`] words (membrane encoder
//! `omnimind_ternary::encode_trits_to_f32`), Hamming `[7,4]`/`[15,11]`
//! syndrome diagnosis localizes faulty channels/sectors
//! (`omnimind_ternary::{diagnose_7_channels, diagnose_15_sectors}`), and the
//! septenary `3+4=7` engine (`omnimind_septenary::SeptenaryNavigator`) couples
//! the somatic stress signal into RSI/Thermo state each cycle.
//!
//! Provenance is honest and dual: [`OsTelemetryProvenance`] distinguishes
//! `BareMetalSilicon` (physical sysfs/hwmon/RAPL/thermal), `VmHostCapture`
//! (full VM `/proc` & `/sys/fs/cgroup` capture) and `QemuSimulated` (QEMU
//! detected via DMI/cpuinfo/device — `is_qemu_simulated` explicitly flags
//! simulated `/proc`/`/sys` metrics downstream).

use crate::compute;
use crate::loop_engine::LoopWorkspace;
use omnimind_septenary::SeptenaryNavigator;
use omnimind_ternary::{
    diagnose_15_sectors, diagnose_7_channels, encode_trits_to_f32, SyndromeDiagnosis, Trit, Tryte,
};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Vagus sedative TTL — parity with `SEDATIVE_STALE_SEC` (10 min).
pub const SEDATIVE_TTL_S: f64 = 600.0;
/// Boltzmann constant (J/K) — parity with `machine_bit_standard.BOLTZMANN_KB`.
pub const BOLTZMANN_KB: f64 = 1.380_649e-23;
/// Default package TDP when hardware TDP is unknown (i5-10300H baseline, 45 W).
pub const DEFAULT_TDP_W: f64 = 45.0;
/// Default junction-max temperature (i5-10300H, 100 °C).
pub const DEFAULT_TJMAX_C: f64 = 100.0;
/// Deterministic OS-Layer feature vector width.
pub const SOMATIC_FEATURE_DIM: usize = 32;
/// The 7 OS-layer channels diagnosed by the Hamming `[7,4]` syndrome.
pub const RHIZOME_CHANNELS: [&str; 7] = [
    "host_somatic_plumbing",
    "vagus_nerve",
    "joule_unifier",
    "somatic_cell",
    "septenary_coupling",
    "membrane_projection",
    "rhizome_observer",
];
/// The 15 telemetry sectors diagnosed by the Hamming `[15,11]` syndrome.
pub const SOMATIC_SECTORS: [&str; 15] = [
    "cpu_stat",
    "loadavg",
    "meminfo",
    "swap",
    "vmstat",
    "diskstats",
    "net_dev",
    "psi_cpu",
    "psi_memory",
    "psi_io",
    "thermal",
    "rapl",
    "sedative",
    "uptime",
    "cgroup",
];
/// Module name for the analog somatic feedback embedding.
pub const OS_SOMATIC_MODULE: &str = "os_somatic_feedback";
/// Module name for the non-binary (Trit/Tryte/Septenary) membrane embedding.
pub const NONBINARY_MEMBRANE_MODULE: &str = "nonbinary_membrane_feedback";

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

#[inline(always)]
fn clip01(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

fn read_text(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

fn parse_f64(s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

fn parse_u64(s: &str) -> Option<u64> {
    s.trim().parse::<u64>().ok()
}

/// Log-normalize a counter to `[0,1]`: `log10(1+x)/decades`.
fn log_norm(x: f64, decades: f64) -> f64 {
    clip01((1.0 + x.max(0.0)).log10() / decades.max(1e-9))
}

/// Quantizes a `[0,1]` channel into a balanced trit (deadzone 0.35–0.65).
fn trit_of(v: f64) -> Trit {
    if v > 0.65 {
        Trit::Pos
    } else if v < 0.35 {
        Trit::Neg
    } else {
        Trit::Zero
    }
}

/// Packs trits into 6-trit [`Tryte`]s (zero-padded tail).
pub fn trits_to_trytes(trits: &[Trit]) -> Vec<Tryte> {
    trits
        .chunks(Tryte::LEN)
        .map(|chunk| {
            let mut arr = [Trit::Zero; Tryte::LEN];
            arr[..chunk.len()].copy_from_slice(chunk);
            Tryte::from_trits(arr)
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Dual provenance: bare-metal silicon vs VM capture vs QEMU simulation
// ---------------------------------------------------------------------------

/// Telemetry provenance — honest accounting of *where* the `/proc`/`/sys`
/// numbers come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OsTelemetryProvenance {
    /// Physical host silicon: sysfs/hwmon/RAPL/thermal zones are real
    /// registers of the machine the loop runs on (the i5 baseline).
    BareMetalSilicon = 0,
    /// Full virtual machine: `/proc` + `/sys/fs/cgroup` telemetry is
    /// captured from the guest OS (hypervisor flag / VM DMI vendor /
    /// container cgroup bounds).
    #[default]
    VmHostCapture = 1,
    /// QEMU-emulated substrate: DMI/cpuinfo/PCI device indicates QEMU —
    /// `/proc`/`/sys` metrics are *simulated* and `is_qemu_simulated`
    /// is reported transparently to every downstream consumer.
    QemuSimulated = 2,
}

impl OsTelemetryProvenance {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BareMetalSilicon => "bare_metal_silicon",
            Self::VmHostCapture => "vm_host_capture",
            Self::QemuSimulated => "qemu_simulated",
        }
    }

    /// `true` when the substrate is QEMU — metrics are simulated.
    pub const fn is_qemu_simulated(self) -> bool {
        matches!(self, Self::QemuSimulated)
    }

    /// `true` when any virtualization/container layer sits between the
    /// loop and physical silicon.
    pub const fn is_virtualized(self) -> bool {
        !matches!(self, Self::BareMetalSilicon)
    }
}

/// Raw signals used for provenance detection (injectable for tests).
#[derive(Debug, Clone, Default)]
pub struct ProvenanceSignals {
    pub dmi_sys_vendor: String,
    pub dmi_product_name: String,
    pub dmi_bios_vendor: String,
    pub dmi_board_vendor: String,
    pub cpuinfo_has_hypervisor: bool,
    pub cpuinfo_model_name: String,
    /// A QEMU-specific PCI device (0x1234 bochs/std VGA) was observed.
    pub qemu_pci_device: bool,
    /// Container cgroup bounds detected (/.dockerenv, .containerenv,
    /// docker/kubepods/containerd in /proc/1/cgroup).
    pub in_container: bool,
    /// `/sys/class/powercap/intel-rapl*` exists (physical energy regs).
    pub has_rapl: bool,
    /// `/sys/class/thermal/thermal_zone*` with a readable temp exists.
    pub has_thermal_zones: bool,
}

const QEMU_KEYWORDS: [&str; 4] = ["qemu", "bochs", "seabios", "kvmguest"];
const VM_KEYWORDS: [&str; 14] = [
    "kvm",
    "virtual machine",
    "vmware",
    "virtualbox",
    "xen",
    "hyper-v",
    "parallels",
    "bhyve",
    "google",
    "amazon ec2",
    "openstack",
    "oraclecloud",
    "digitalocean",
    "hetzner",
];

impl ProvenanceSignals {
    fn haystack(&self) -> String {
        format!(
            "{} {} {} {} {}",
            self.dmi_sys_vendor,
            self.dmi_product_name,
            self.dmi_bios_vendor,
            self.dmi_board_vendor,
            self.cpuinfo_model_name
        )
        .to_lowercase()
    }

    /// QEMU substrate: DMI vendor/product/bios or cpuinfo model or a
    /// QEMU-specific PCI device says QEMU/Bochs/SeaBIOS.
    pub fn qemu_detected(&self) -> bool {
        let hay = self.haystack();
        self.qemu_pci_device || QEMU_KEYWORDS.iter().any(|k| hay.contains(k))
    }

    /// Any virtualization: QEMU, hypervisor cpuid flag, VM DMI vendor,
    /// or container cgroup bounds.
    pub fn virtualization_detected(&self) -> bool {
        let hay = self.haystack();
        self.qemu_detected()
            || self.cpuinfo_has_hypervisor
            || self.in_container
            || VM_KEYWORDS.iter().any(|k| hay.contains(k))
    }

    /// Classifies the telemetry provenance.
    pub fn detect(&self) -> OsTelemetryProvenance {
        if self.qemu_detected() {
            OsTelemetryProvenance::QemuSimulated
        } else if self.virtualization_detected() {
            OsTelemetryProvenance::VmHostCapture
        } else {
            OsTelemetryProvenance::BareMetalSilicon
        }
    }
}

/// Filesystem roots for OS telemetry (default `/proc`, `/sys`, and the
/// vagus sedative channel `inputs/sedative.txt`). Tests inject fake trees.
#[derive(Debug, Clone)]
pub struct SomaticPlumbingPaths {
    pub proc_root: PathBuf,
    pub sys_root: PathBuf,
    pub sedative_path: PathBuf,
}

impl Default for SomaticPlumbingPaths {
    fn default() -> Self {
        Self {
            proc_root: PathBuf::from("/proc"),
            sys_root: PathBuf::from("/sys"),
            sedative_path: PathBuf::from("inputs/sedative.txt"),
        }
    }
}

impl SomaticPlumbingPaths {
    pub fn proc(&self, rel: &str) -> PathBuf {
        self.proc_root.join(rel)
    }
    pub fn sys(&self, rel: &str) -> PathBuf {
        self.sys_root.join(rel)
    }
    pub fn powercap_root(&self) -> PathBuf {
        self.sys("class/powercap")
    }
    pub fn thermal_root(&self) -> PathBuf {
        self.sys("class/thermal")
    }
    pub fn dmi_root(&self) -> PathBuf {
        self.sys("class/dmi/id")
    }
    pub fn cgroup_root(&self) -> PathBuf {
        self.sys("fs/cgroup")
    }
}

/// Reads live provenance signals from `paths` (never fabricates —
/// absent files leave defaults).
pub fn read_provenance_signals(paths: &SomaticPlumbingPaths) -> ProvenanceSignals {
    let mut sig = ProvenanceSignals::default();
    let dmi = paths.dmi_root();
    let read_dmi = |name: &str| read_text(&dmi.join(name)).unwrap_or_default();
    sig.dmi_sys_vendor = read_dmi("sys_vendor").trim().to_string();
    sig.dmi_product_name = read_dmi("product_name").trim().to_string();
    sig.dmi_bios_vendor = read_dmi("bios_vendor").trim().to_string();
    sig.dmi_board_vendor = read_dmi("board_vendor").trim().to_string();

    if let Some(cpuinfo) = read_text(&paths.proc("cpuinfo")) {
        for line in cpuinfo.lines() {
            if let Some(rest) = line.split(':').nth(1) {
                let rest = rest.trim();
                let key = line.split(':').next().unwrap_or("").trim();
                if key == "model name" && sig.cpuinfo_model_name.is_empty() {
                    sig.cpuinfo_model_name = rest.to_string();
                } else if key == "flags" && rest.split_whitespace().any(|f| f == "hypervisor") {
                    sig.cpuinfo_has_hypervisor = true;
                }
            }
        }
    }

    // QEMU-specific PCI device scan (0x1234 bochs/std VGA is QEMU-only).
    let pci = paths.sys("bus/pci/devices");
    if let Ok(entries) = std::fs::read_dir(&pci) {
        for e in entries.flatten().take(256) {
            if let Some(v) = read_text(&e.path().join("vendor")) {
                if v.trim().eq_ignore_ascii_case("0x1234") {
                    sig.qemu_pci_device = true;
                    break;
                }
            }
        }
    }

    sig.in_container = Path::new("/.dockerenv").exists()
        || Path::new("/run/.containerenv").exists()
        || read_text(&paths.proc("1/cgroup"))
            .map(|c| {
                let c = c.to_lowercase();
                c.contains("docker") || c.contains("kubepods") || c.contains("containerd")
            })
            .unwrap_or(false);

    sig.has_rapl = paths.powercap_root().join("intel-rapl:0/energy_uj").exists()
        || list_prefixed_dirs(&paths.powercap_root(), "intel-rapl:")
            .iter()
            .any(|d| d.join("energy_uj").exists());
    sig.has_thermal_zones = list_prefixed_dirs(&paths.thermal_root(), "thermal_zone")
        .iter()
        .any(|d| d.join("temp").exists());
    sig
}

fn list_prefixed_dirs(root: &Path, prefix: &str) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(root)
        .map(|rd| {
            rd.flatten()
                .filter(|e| {
                    e.file_name()
                        .to_string_lossy()
                        .starts_with(prefix)
                        && e.path().is_dir()
                })
                .map(|e| e.path())
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

// ---------------------------------------------------------------------------
// Vagus sedative channel (inputs/sedative.txt, 600 s TTL)
// ---------------------------------------------------------------------------

/// Parsed vagus sedative state — the parasympathetic branch injected by the
/// vagus daemon on collapse (kill switch, traceback, OOM).
#[derive(Debug, Clone, Default)]
pub struct SedativeState {
    pub active: bool,
    pub reason: String,
    pub age_s: Option<f64>,
    /// Linear decay `1 - age/TTL` (1.0 freshly injected → 0.0 stale).
    pub modulator: f64,
    pub timestamp: String,
    pub present: bool,
}

/// Parses an ISO-8601 (naive or zoned) or plain-epoch timestamp into epoch
/// seconds. Returns `None` when unparseable.
pub fn parse_timestamp_epoch(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(&t.replace('Z', "+00:00")) {
        return Some(dt.timestamp_millis() as f64 / 1000.0);
    }
    for fmt in [
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%d %H:%M:%S",
    ] {
        if let Ok(nd) = chrono::NaiveDateTime::parse_from_str(t, fmt) {
            return Some(nd.and_utc().timestamp_millis() as f64 / 1000.0);
        }
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.0)
}

/// Reads `sedative.txt` and computes the modulator window.
/// Parity with `_vagus_sedative_snapshot`: `TIMESTAMP:`/`REASON:` lines,
/// age ≤ TTL → active, modulator = `1 - age/TTL`.
pub fn read_sedative_file(path: &Path, ttl_s: f64, now: f64) -> SedativeState {
    let mut st = SedativeState::default();
    let Some(content) = read_text(path) else {
        return st;
    };
    st.present = true;
    let mut ts_str = String::new();
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("TIMESTAMP:") {
            ts_str = rest.trim().to_string();
        } else if let Some(rest) = line.strip_prefix("REASON:") {
            st.reason = rest.trim().to_string();
        }
    }
    if ts_str.is_empty() {
        return st;
    }
    st.timestamp = ts_str.clone();
    let Some(epoch) = parse_timestamp_epoch(&ts_str) else {
        return st;
    };
    let age = now - epoch;
    st.age_s = Some(age);
    if (0.0..=ttl_s).contains(&age) {
        st.active = true;
        st.modulator = clip01(1.0 - age / ttl_s.max(1e-9));
    }
    st
}

// ---------------------------------------------------------------------------
// HostSomaticPlumbing — full OS telemetry collection + normalization
// ---------------------------------------------------------------------------

/// One full OS telemetry snapshot. `Option` fields are `None` when the
/// underlying file/sensor is absent — never fabricated.
#[derive(Debug, Clone)]
pub struct HostSomaticSnapshot {
    pub timestamp_epoch: f64,
    pub provenance: OsTelemetryProvenance,
    pub is_qemu_simulated: bool,
    pub in_container: bool,

    // CPU (/proc/stat, delta + cumulative)
    pub cpu_busy_ratio: Option<f64>,
    pub cpu_busy_ratio_cumulative: Option<f64>,
    pub cpu_count: usize,

    // Load (/proc/loadavg)
    pub load_avg_1: Option<f64>,
    pub load_avg_5: Option<f64>,
    pub load_avg_15: Option<f64>,
    pub procs_running: Option<u64>,
    pub procs_total: Option<u64>,

    // Memory (/proc/meminfo)
    pub mem_total_kb: Option<u64>,
    pub mem_free_kb: Option<u64>,
    pub mem_available_kb: Option<u64>,
    pub buffers_kb: Option<u64>,
    pub cached_kb: Option<u64>,
    pub ram_pressure: Option<f64>,
    pub swap_total_kb: Option<u64>,
    pub swap_free_kb: Option<u64>,
    pub swap_usage_pct: Option<f64>,

    // /proc/vmstat
    pub pgmajfault_total: Option<u64>,
    pub oom_kill_total: Option<u64>,

    // /proc/diskstats + /proc/net/dev
    pub disk_ios_in_progress: Option<u64>,
    pub disk_sectors_read: Option<u64>,
    pub disk_sectors_written: Option<u64>,
    pub net_rx_bytes: Option<u64>,
    pub net_tx_bytes: Option<u64>,

    // PSI (/proc/pressure/*)
    pub psi_cpu_some_avg10: Option<f64>,
    pub psi_cpu_full_avg10: Option<f64>,
    pub psi_memory_some_avg10: Option<f64>,
    pub psi_memory_full_avg10: Option<f64>,
    pub psi_io_some_avg10: Option<f64>,
    pub psi_io_full_avg10: Option<f64>,

    // Thermal + RAPL (/sys/class)
    pub thermal_max_c: Option<f64>,
    pub thermal_zone_count: usize,
    pub rapl_joules: Option<f64>,
    pub rapl_domain_count: usize,

    // cgroup v2 (VM capture provenance)
    pub cgroup_mem_current_bytes: Option<u64>,
    pub cgroup_mem_max_bytes: Option<u64>,

    pub uptime_seconds: Option<f64>,
    pub sedative: SedativeState,
}

impl Default for HostSomaticSnapshot {
    fn default() -> Self {
        Self {
            timestamp_epoch: 0.0,
            provenance: OsTelemetryProvenance::VmHostCapture,
            is_qemu_simulated: false,
            in_container: false,
            cpu_busy_ratio: None,
            cpu_busy_ratio_cumulative: None,
            cpu_count: 1,
            load_avg_1: None,
            load_avg_5: None,
            load_avg_15: None,
            procs_running: None,
            procs_total: None,
            mem_total_kb: None,
            mem_free_kb: None,
            mem_available_kb: None,
            buffers_kb: None,
            cached_kb: None,
            ram_pressure: None,
            swap_total_kb: None,
            swap_free_kb: None,
            swap_usage_pct: None,
            pgmajfault_total: None,
            oom_kill_total: None,
            disk_ios_in_progress: None,
            disk_sectors_read: None,
            disk_sectors_written: None,
            net_rx_bytes: None,
            net_tx_bytes: None,
            psi_cpu_some_avg10: None,
            psi_cpu_full_avg10: None,
            psi_memory_some_avg10: None,
            psi_memory_full_avg10: None,
            psi_io_some_avg10: None,
            psi_io_full_avg10: None,
            thermal_max_c: None,
            thermal_zone_count: 0,
            rapl_joules: None,
            rapl_domain_count: 0,
            cgroup_mem_current_bytes: None,
            cgroup_mem_max_bytes: None,
            uptime_seconds: None,
            sedative: SedativeState::default(),
        }
    }
}

impl HostSomaticSnapshot {
    /// `load_avg_1 / cpu_count` clipped to `[0,1]` (neutral 0.5 absent).
    pub fn load_pressure(&self) -> f64 {
        self.load_avg_1
            .map(|l| clip01(l / self.cpu_count.max(1) as f64))
            .unwrap_or(0.5)
    }

    /// Python `(max_temp − 34) / 48` clipped (neutral 0.5 absent).
    pub fn thermal_pressure(&self) -> f64 {
        self.thermal_max_c
            .map(|t| clip01((t - 34.0) / 48.0))
            .unwrap_or(0.5)
    }

    /// Situational crisis pressure: RAM saturation, PSI memory stall,
    /// OOM kills and thermal pressure fused conservatively.
    pub fn crisis_pressure(&self) -> f64 {
        let ram = self.ram_pressure.unwrap_or(0.0);
        let ram_situational = if ram > 0.95 { (ram - 0.95) / 0.05 } else { 0.0 };
        let psi_mem = clip01(self.psi_memory_some_avg10.unwrap_or(0.0) / 100.0);
        let oom = clip01(self.oom_kill_total.unwrap_or(0) as f64 / 3.0);
        let thermal = self.thermal_pressure();
        clip01(
            0.30 * ram_situational
                + 0.25 * psi_mem
                + 0.25 * oom
                + 0.20 * thermal,
        )
    }

    /// `true` when every core telemetry family is absent (degenerate host).
    pub fn all_core_absent(&self) -> bool {
        self.cpu_busy_ratio.is_none()
            && self.load_avg_1.is_none()
            && self.mem_total_kb.is_none()
            && self.procs_total.is_none()
    }

    /// Deterministic `[0,1]` feature vector (`SOMATIC_FEATURE_DIM` wide).
    pub fn feature_vector(&self) -> [f64; SOMATIC_FEATURE_DIM] {
        let cpu = self
            .cpu_busy_ratio
            .or(self.cpu_busy_ratio_cumulative)
            .unwrap_or(0.5);
        let ncpu = self.cpu_count.max(1) as f64;
        let psi = |v: Option<f64>| clip01(v.unwrap_or(0.0) / 100.0);
        let prov = match self.provenance {
            OsTelemetryProvenance::BareMetalSilicon => 1.0,
            OsTelemetryProvenance::VmHostCapture => 0.5,
            OsTelemetryProvenance::QemuSimulated => 0.25,
        };
        let mut v = [0.0f64; SOMATIC_FEATURE_DIM];
        v[0] = clip01(cpu);
        v[1] = clip01(self.load_avg_1.unwrap_or(0.0) / ncpu);
        v[2] = clip01(self.load_avg_5.unwrap_or(0.0) / ncpu);
        v[3] = clip01(self.load_avg_15.unwrap_or(0.0) / ncpu);
        v[4] = clip01(self.ram_pressure.unwrap_or(0.5));
        v[5] = clip01(
            self.mem_available_kb
                .zip(self.mem_total_kb)
                .map(|(a, t)| a as f64 / t.max(1) as f64)
                .unwrap_or(0.5),
        );
        v[6] = clip01(self.swap_usage_pct.unwrap_or(0.0));
        v[7] = psi(self.psi_cpu_some_avg10);
        v[8] = psi(self.psi_memory_some_avg10);
        v[9] = psi(self.psi_io_some_avg10);
        v[10] = self.thermal_pressure();
        v[11] = clip01(
            self.thermal_max_c
                .map(|t| (t - 45.0) / (DEFAULT_TJMAX_C - 45.0))
                .unwrap_or(0.3),
        );
        v[12] = if self.rapl_joules.is_some() { 1.0 } else { 0.0 };
        v[13] = log_norm(self.disk_sectors_read.unwrap_or(0) as f64, 15.0);
        v[14] = log_norm(self.disk_sectors_written.unwrap_or(0) as f64, 15.0);
        v[15] = log_norm(self.net_rx_bytes.unwrap_or(0) as f64, 15.0);
        v[16] = log_norm(self.net_tx_bytes.unwrap_or(0) as f64, 15.0);
        v[17] = log_norm(self.pgmajfault_total.unwrap_or(0) as f64, 6.0);
        v[18] = clip01(self.oom_kill_total.unwrap_or(0) as f64 / 3.0);
        v[19] = clip01(self.disk_ios_in_progress.unwrap_or(0) as f64 / 64.0);
        v[20] = clip01(
            self.procs_running
                .zip(self.procs_total)
                .map(|(r, t)| r as f64 / t.max(1) as f64)
                .unwrap_or(0.0),
        );
        v[21] = clip01(ncpu / 64.0);
        v[22] = clip01(self.uptime_seconds.unwrap_or(0.0) / 86_400.0);
        v[23] = clip01(self.sedative.modulator);
        v[24] = if self.sedative.active { 1.0 } else { 0.0 };
        v[25] = prov;
        v[26] = if self.in_container { 1.0 } else { 0.0 };
        v[27] = clip01(self.thermal_zone_count as f64 / 8.0);
        v[28] = psi(self.psi_cpu_full_avg10);
        v[29] = psi(self.psi_memory_full_avg10);
        v[30] = psi(self.psi_io_full_avg10);
        // Deterministic fingerprint: weighted-sum fractional part.
        let fingerprint: f64 = v[..31]
            .iter()
            .enumerate()
            .map(|(i, x)| x * (i as f64 + 1.0))
            .sum::<f64>()
            .fract();
        v[31] = fingerprint.abs();
        v
    }

    /// Balanced-ternary quantization of the feature vector (deadzone
    /// 0.35–0.65 → `{Neg, Zero, Pos}`).
    pub fn feature_trits(&self) -> Vec<Trit> {
        self.feature_vector().iter().map(|&v| trit_of(v)).collect()
    }

    /// Host-state map feeding `compute::compute_affect_vector_28d`
    /// (the 28D affect host map — keys are what the affect engine reads).
    pub fn affect_host_map(&self) -> Map<String, Value> {
        let mut m = Map::new();
        let insert = |m: &mut Map<String, Value>, k: &str, v: f64| {
            m.insert(k.to_string(), json!(v));
        };
        insert(&mut m, "thermal_pressure", self.thermal_pressure());
        insert(&mut m, "load_pressure", self.load_pressure());
        insert(&mut m, "ram_pressure", self.ram_pressure.unwrap_or(0.5));
        insert(&mut m, "swap_usage_pct", self.swap_usage_pct.unwrap_or(0.0));
        insert(
            &mut m,
            "vagus_sedative_modulator",
            self.sedative.modulator,
        );
        insert(&mut m, "uptime_seconds", self.uptime_seconds.unwrap_or(0.0));
        insert(&mut m, "oom_kills_n", self.oom_kill_total.unwrap_or(0) as f64);
        insert(&mut m, "segfaults_n", 0.0);
        insert(
            &mut m,
            "psi_cpu_some_avg10",
            clip01(self.psi_cpu_some_avg10.unwrap_or(0.0) / 100.0),
        );
        insert(
            &mut m,
            "psi_memory_some_avg10",
            clip01(self.psi_memory_some_avg10.unwrap_or(0.0) / 100.0),
        );
        insert(
            &mut m,
            "psi_io_some_avg10",
            clip01(self.psi_io_some_avg10.unwrap_or(0.0) / 100.0),
        );
        insert(
            &mut m,
            "cpu_busy_ratio",
            self.cpu_busy_ratio
                .or(self.cpu_busy_ratio_cumulative)
                .unwrap_or(0.5),
        );
        insert(
            &mut m,
            "provenance",
            match self.provenance {
                OsTelemetryProvenance::BareMetalSilicon => 1.0,
                OsTelemetryProvenance::VmHostCapture => 0.5,
                OsTelemetryProvenance::QemuSimulated => 0.25,
            },
        );
        insert(&mut m, "is_qemu_simulated", self.is_qemu_simulated as i64 as f64);
        m
    }
}

fn parse_meminfo_field(text: &str, key: &str) -> Option<u64> {
    text.lines().find_map(|l| {
        l.strip_prefix(key)
            .and_then(|rest| rest.trim().trim_end_matches(" kB").trim().parse::<u64>().ok())
    })
}

fn parse_psi(text: &str, class: &str) -> Option<f64> {
    text.lines().find_map(|l| {
        let mut it = l.split_whitespace();
        if it.next()? != class {
            return None;
        }
        it.find_map(|kv| kv.strip_prefix("avg10=").and_then(parse_f64))
    })
}

/// The host somatic plumbing collector: real `/proc` + `/sys` reads,
/// vagus sedative channel, and dual provenance detection.
pub struct HostSomaticPlumbing {
    pub paths: SomaticPlumbingPaths,
    pub sedative_ttl_s: f64,
    pub provenance: OsTelemetryProvenance,
    pub is_qemu_simulated: bool,
    pub in_container: bool,
    prev_cpu_total: Option<u64>,
    prev_cpu_idle: Option<u64>,
}

impl HostSomaticPlumbing {
    /// Builds a collector and detects the telemetry provenance once.
    pub fn new(paths: SomaticPlumbingPaths) -> Self {
        let sig = read_provenance_signals(&paths);
        Self::with_signals(paths, sig)
    }

    /// Builds a collector with externally-supplied provenance signals
    /// (test injection / cached detection).
    pub fn with_signals(paths: SomaticPlumbingPaths, sig: ProvenanceSignals) -> Self {
        Self {
            provenance: sig.detect(),
            is_qemu_simulated: sig.qemu_detected(),
            in_container: sig.in_container,
            paths,
            sedative_ttl_s: SEDATIVE_TTL_S,
            prev_cpu_total: None,
            prev_cpu_idle: None,
        }
    }

    /// Re-runs provenance detection (e.g. after substrate migration).
    pub fn redetect_provenance(&mut self) {
        let sig = read_provenance_signals(&self.paths);
        self.provenance = sig.detect();
        self.is_qemu_simulated = sig.qemu_detected();
        self.in_container = sig.in_container;
    }

    /// Collects one full OS telemetry snapshot (fail-open per sensor).
    pub fn collect(&mut self) -> HostSomaticSnapshot {
        let mut s = HostSomaticSnapshot {
            timestamp_epoch: now_epoch(),
            provenance: self.provenance,
            is_qemu_simulated: self.is_qemu_simulated,
            in_container: self.in_container,
            ..Default::default()
        };
        self.collect_proc_stat(&mut s);
        self.collect_loadavg(&mut s);
        self.collect_meminfo(&mut s);
        self.collect_vmstat(&mut s);
        self.collect_diskstats(&mut s);
        self.collect_net_dev(&mut s);
        self.collect_pressure(&mut s);
        self.collect_thermal(&mut s);
        self.collect_rapl(&mut s);
        self.collect_cgroup(&mut s);
        self.collect_uptime(&mut s);
        s.sedative = read_sedative_file(
            &self.paths.sedative_path,
            self.sedative_ttl_s,
            s.timestamp_epoch,
        );
        s
    }

    fn collect_proc_stat(&mut self, s: &mut HostSomaticSnapshot) {
        let Some(text) = read_text(&self.paths.proc("stat")) else {
            return;
        };
        let mut cpu_count = 0usize;
        for line in text.lines() {
            if line.starts_with("cpu ") {
                let parts: Vec<u64> = line
                    .split_whitespace()
                    .skip(1)
                    .filter_map(parse_u64)
                    .collect();
                if parts.len() >= 5 {
                    let total: u64 = parts.iter().sum();
                    let idle = parts[3] + parts[4]; // idle + iowait
                    if total > 0 {
                        s.cpu_busy_ratio_cumulative =
                            Some(clip01((total - idle) as f64 / total as f64));
                        if let (Some(pt), Some(pi)) = (self.prev_cpu_total, self.prev_cpu_idle) {
                            let dt = total.saturating_sub(pt);
                            let di = idle.saturating_sub(pi);
                            if dt > 0 {
                                s.cpu_busy_ratio = Some(clip01(1.0 - di as f64 / dt as f64));
                            }
                        }
                        self.prev_cpu_total = Some(total);
                        self.prev_cpu_idle = Some(idle);
                    }
                }
            } else if line.starts_with("cpu") && line.as_bytes().get(3).is_some_and(|c| c.is_ascii_digit()) {
                cpu_count += 1;
            }
        }
        if cpu_count > 0 {
            s.cpu_count = cpu_count;
        } else if let Some(ci) = read_text(&self.paths.proc("cpuinfo")) {
            let n = ci
                .lines()
                .filter(|l| l.starts_with("processor"))
                .count();
            s.cpu_count = n.max(1);
        }
    }

    fn collect_loadavg(&self, s: &mut HostSomaticSnapshot) {
        let Some(text) = read_text(&self.paths.proc("loadavg")) else {
            return;
        };
        let mut it = text.split_whitespace();
        s.load_avg_1 = it.next().and_then(parse_f64);
        s.load_avg_5 = it.next().and_then(parse_f64);
        s.load_avg_15 = it.next().and_then(parse_f64);
        if let Some(procs) = it.next() {
            let mut p = procs.split('/');
            s.procs_running = p.next().and_then(parse_u64);
            s.procs_total = p.next().and_then(parse_u64);
        }
    }

    fn collect_meminfo(&self, s: &mut HostSomaticSnapshot) {
        let Some(text) = read_text(&self.paths.proc("meminfo")) else {
            return;
        };
        s.mem_total_kb = parse_meminfo_field(&text, "MemTotal:");
        s.mem_free_kb = parse_meminfo_field(&text, "MemFree:");
        s.mem_available_kb = parse_meminfo_field(&text, "MemAvailable:");
        s.buffers_kb = parse_meminfo_field(&text, "Buffers:");
        s.cached_kb = parse_meminfo_field(&text, "Cached:");
        s.swap_total_kb = parse_meminfo_field(&text, "SwapTotal:");
        s.swap_free_kb = parse_meminfo_field(&text, "SwapFree:");
        if let (Some(total), Some(avail)) = (s.mem_total_kb, s.mem_available_kb.or(s.mem_free_kb)) {
            if total > 0 {
                s.ram_pressure = Some(clip01(1.0 - avail as f64 / total as f64));
            }
        }
        if let (Some(total), Some(free)) = (s.swap_total_kb, s.swap_free_kb) {
            if total > 0 {
                s.swap_usage_pct = Some(clip01((total - free) as f64 / total as f64));
            }
        }
    }

    fn collect_vmstat(&self, s: &mut HostSomaticSnapshot) {
        let Some(text) = read_text(&self.paths.proc("vmstat")) else {
            return;
        };
        for line in text.lines() {
            let mut it = line.split_whitespace();
            match (it.next(), it.next().and_then(parse_u64)) {
                (Some("pgmajfault"), v) => s.pgmajfault_total = v,
                (Some("oom_kill"), v) => s.oom_kill_total = v,
                _ => {}
            }
        }
    }

    fn collect_diskstats(&self, s: &mut HostSomaticSnapshot) {
        let Some(text) = read_text(&self.paths.proc("diskstats")) else {
            return;
        };
        let (mut ios, mut sr, mut sw) = (0u64, 0u64, 0u64);
        for line in text.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() < 14 {
                continue;
            }
            let name = p[2];
            if name.starts_with("loop") || name.starts_with("ram") {
                continue;
            }
            sr += parse_u64(p[5]).unwrap_or(0);
            sw += parse_u64(p[9]).unwrap_or(0);
            ios += parse_u64(p[11]).unwrap_or(0);
        }
        s.disk_sectors_read = Some(sr);
        s.disk_sectors_written = Some(sw);
        s.disk_ios_in_progress = Some(ios);
    }

    fn collect_net_dev(&self, s: &mut HostSomaticSnapshot) {
        let Some(text) = read_text(&self.paths.proc("net/dev")) else {
            return;
        };
        let (mut rx, mut tx) = (0u64, 0u64);
        for line in text.lines().skip(2) {
            let Some((iface, rest)) = line.split_once(':') else {
                continue;
            };
            if iface.trim() == "lo" {
                continue;
            }
            let f: Vec<&str> = rest.split_whitespace().collect();
            if f.len() >= 9 {
                rx += parse_u64(f[0]).unwrap_or(0);
                tx += parse_u64(f[8]).unwrap_or(0);
            }
        }
        s.net_rx_bytes = Some(rx);
        s.net_tx_bytes = Some(tx);
    }

    fn collect_pressure(&self, s: &mut HostSomaticSnapshot) {
        if let Some(t) = read_text(&self.paths.proc("pressure/cpu")) {
            s.psi_cpu_some_avg10 = parse_psi(&t, "some");
            s.psi_cpu_full_avg10 = parse_psi(&t, "full");
        }
        if let Some(t) = read_text(&self.paths.proc("pressure/memory")) {
            s.psi_memory_some_avg10 = parse_psi(&t, "some");
            s.psi_memory_full_avg10 = parse_psi(&t, "full");
        }
        if let Some(t) = read_text(&self.paths.proc("pressure/io")) {
            s.psi_io_some_avg10 = parse_psi(&t, "some");
            s.psi_io_full_avg10 = parse_psi(&t, "full");
        }
    }

    fn collect_thermal(&self, s: &mut HostSomaticSnapshot) {
        let zones = list_prefixed_dirs(&self.paths.thermal_root(), "thermal_zone");
        let mut temps = Vec::new();
        for z in &zones {
            if let Some(raw) = read_text(&z.join("temp")) {
                if let Some(mut v) = parse_f64(&raw) {
                    if v > 1000.0 {
                        v /= 1000.0;
                    }
                    if (5.0..=125.0).contains(&v) {
                        temps.push(v);
                    }
                }
            }
        }
        s.thermal_zone_count = temps.len();
        s.thermal_max_c = temps.into_iter().reduce(f64::max);
    }

    fn collect_rapl(&self, s: &mut HostSomaticSnapshot) {
        // Top-level package domains only (`intel-rapl:N`, no sub-colon).
        let domains: Vec<PathBuf> = list_prefixed_dirs(&self.paths.powercap_root(), "intel-rapl:")
            .into_iter()
            .filter(|d| {
                d.file_name()
                    .map(|n| n.to_string_lossy().matches(':').count() == 1)
                    .unwrap_or(false)
            })
            .collect();
        let mut total = 0.0f64;
        let mut found = 0usize;
        for d in &domains {
            if let Some(raw) = read_text(&d.join("energy_uj")) {
                if let Some(uj) = raw.trim().parse::<f64>().ok().filter(|v| v.is_finite()) {
                    total += uj / 1_000_000.0;
                    found += 1;
                }
            }
        }
        if found > 0 {
            s.rapl_joules = Some(total);
        }
        s.rapl_domain_count = found;
    }

    fn collect_cgroup(&self, s: &mut HostSomaticSnapshot) {
        let cg = self.paths.cgroup_root();
        s.cgroup_mem_current_bytes = read_text(&cg.join("memory.current")).and_then(|t| parse_u64(&t));
        s.cgroup_mem_max_bytes = read_text(&cg.join("memory.max")).and_then(|t| parse_u64(&t));
    }

    fn collect_uptime(&self, s: &mut HostSomaticSnapshot) {
        if let Some(t) = read_text(&self.paths.proc("uptime")) {
            s.uptime_seconds = t.split_whitespace().next().and_then(parse_f64);
        }
    }
}

// ---------------------------------------------------------------------------
// VagusNerveModulator — parasympathetic regulation
// ---------------------------------------------------------------------------

/// Parasympathetic output of the vagus modulator.
#[derive(Debug, Clone)]
pub struct VagusModulation {
    /// Sedative inside its 600 s action window.
    pub active: bool,
    /// Fraction of sympathetic stress absorbed `[0,1]`.
    pub stress_damping: f64,
    /// Relief/ease boost injected by the sedative `[0,1]`.
    pub relief_boost: f64,
    /// Non-binary parasympathetic state: `Pos` sedated, `Zero` homeostasis,
    /// `Neg` sympathetic-dominant crisis with no sedative.
    pub parasympathetic_trit: Trit,
    /// Fused crisis pressure that drove the modulation.
    pub crisis_pressure: f64,
    /// The sedative state read from `sedative.txt`.
    pub sedative: SedativeState,
}

/// The vagus nerve modulator: reads `sedative.txt` and fuses it with
/// crisis/thermal/memory pressure into a parasympathetic modulation.
pub struct VagusNerveModulator {
    pub sedative_path: PathBuf,
    pub sedative_ttl_s: f64,
    /// Crisis threshold above which the absence of sedative is itself a
    /// sympathetic-dominant (`Neg`) state.
    pub crisis_threshold: f64,
}

impl Default for VagusNerveModulator {
    fn default() -> Self {
        Self {
            sedative_path: PathBuf::from("inputs/sedative.txt"),
            sedative_ttl_s: SEDATIVE_TTL_S,
            crisis_threshold: 0.7,
        }
    }
}

impl VagusNerveModulator {
    /// Reads the sedative channel (fresh vs expired handled by TTL).
    pub fn read_sedative(&self) -> SedativeState {
        read_sedative_file(&self.sedative_path, self.sedative_ttl_s, now_epoch())
    }

    /// Fuses sedative + crisis/thermal into a `VagusModulation`.
    /// Sedative never anesthetizes — it damps stress and boosts relief like
    /// a neurotransmitter (serotonin/noradrenaline parity).
    pub fn modulate(
        &self,
        sedative: &SedativeState,
        crisis_pressure: f64,
        thermal_pressure: f64,
    ) -> VagusModulation {
        let m = clip01(sedative.modulator);
        // Damping scales with both sedative freshness and live crisis —
        // the parasympathetic branch works hardest when needed most.
        let stress_damping = clip01(m * (0.55 + 0.45 * crisis_pressure));
        let relief_boost = clip01(
            m * (0.40 + 0.30 * (1.0 - crisis_pressure) + 0.30 * (1.0 - thermal_pressure)),
        );
        let parasympathetic_trit = if sedative.active && m > 0.30 {
            Trit::Pos
        } else if !sedative.active && crisis_pressure >= self.crisis_threshold {
            Trit::Neg
        } else {
            Trit::Zero
        };
        VagusModulation {
            active: sedative.active,
            stress_damping,
            relief_boost,
            parasympathetic_trit,
            crisis_pressure,
            sedative: sedative.clone(),
        }
    }
}

// ---------------------------------------------------------------------------
// JouleUnifier — RAPL/TDP/Landauer energetic unification
// ---------------------------------------------------------------------------

/// Unified energetic report for one cycle.
#[derive(Debug, Clone)]
pub struct JouleReport {
    pub provenance: OsTelemetryProvenance,
    /// `"rapl_sysfs"`, `"tdp_load_estimate_vm"`, or `"tdp_load_estimate_qemu"`.
    pub energy_source: String,
    /// Instantaneous package power (W) — real RAPL delta or honest estimate.
    pub power_w: f64,
    /// Energy transduced since last collection (J).
    pub joules_delta: f64,
    /// Cumulative energy accounting (J) since unifier start.
    pub cumulative_joules: f64,
    /// `true` when power is a TDP/load estimate (no RAPL) — honest flag.
    pub is_estimated: bool,
    pub temperature_c: f64,
    pub temperature_k: f64,
    /// Landauer bit-erasure cost `k_B·T·ln2` (J/bit).
    pub landauer_j_per_bit: f64,
    /// Reference cost at 300 K (J/bit).
    pub landauer_j_per_bit_300k: f64,
    /// Bits erased/processed this interval `ΔJ / E_bit`.
    pub bits_processed: f64,
    /// Estimated bit flow `P / E_bit` (bits/s).
    pub bit_flow_rate: f64,
    /// Cumulative bit accounting since unifier start.
    pub cumulative_bits: f64,
    /// Metabolic efficiency index: `bit_flow / bit_flow_max(TDP)` `[0,1]`.
    pub metabolic_efficiency: f64,
    /// Gamma house surplus `1 − P/TDP`.
    pub gamma_energy_surplus: f64,
    /// Somatic heat `(T − 45)/(TJMAX − 45)` `[0,1]`.
    pub somatic_heat: f64,
    /// Package TDP denominator used for `power_w / tdp_w` (W).
    pub tdp_w: f64,
    /// Junction thermal ceiling used for thermal normalization (°C).
    pub tjmax_c: f64,
    /// `true` when `temperature_c` came from a real thermal sensor (not fallback).
    pub thermal_sensor: bool,
}

/// Energetic unifier: RAPL joules when physical, honest TDP/load estimate
/// on VM/QEMU, Landauer `k_B·T·ln2` bit cost, metabolic index.
pub struct JouleUnifier {
    pub tdp_w: f64,
    pub pl2_w: f64,
    pub tjmax_c: f64,
    /// Neutral temperature fallback when no thermal zone exists (°C).
    pub fallback_temp_c: f64,
    last_rapl_j: Option<f64>,
    last_epoch: Option<f64>,
    pub cumulative_joules: f64,
    pub cumulative_bits: f64,
}

impl Default for JouleUnifier {
    fn default() -> Self {
        let (pl1, pl2, _) = omnimind_kernel_core::bit_physics::detect_machine_power_caps();
        let (tjmax, _) = omnimind_kernel_core::bit_physics::detect_machine_tjmax_c();
        let tdp_w = pl1.unwrap_or_else(omnimind_kernel_core::bit_physics::host_neutral_tdp_estimate_w);
        Self {
            tdp_w,
            pl2_w: pl2.unwrap_or(tdp_w * 2.0),
            tjmax_c: tjmax.unwrap_or(DEFAULT_TJMAX_C),
            fallback_temp_c: 70.0,
            last_rapl_j: None,
            last_epoch: None,
            cumulative_joules: 0.0,
            cumulative_bits: 0.0,
        }
    }
}

impl JouleUnifier {
    /// Unifies one interval of energy accounting against the snapshot.
    pub fn unify(&mut self, snap: &HostSomaticSnapshot) -> JouleReport {
        let now = snap.timestamp_epoch;
        let dt = self
            .last_epoch
            .map(|p| (now - p).max(1e-3))
            .unwrap_or(1.0);
        let temp_c = snap.thermal_max_c.unwrap_or(self.fallback_temp_c);
        let thermal_sensor = snap.thermal_max_c.is_some();
        let temp_k = temp_c + 273.15;
        let e_bit = BOLTZMANN_KB * temp_k * std::f64::consts::LN_2;
        let e_bit_300k = BOLTZMANN_KB * 300.0 * std::f64::consts::LN_2;

        let mut is_estimated = true;
        let power_w;
        let mut joules_delta = 0.0;
        let energy_source;
        if let Some(rapl_j) = snap.rapl_joules {
            // Physical RAPL accounting.
            energy_source = "rapl_sysfs".to_string();
            if let Some(prev) = self.last_rapl_j {
                let d = rapl_j - prev;
                // Counter wrap: fall back to current reading as delta.
                joules_delta = if d >= 0.0 { d } else { rapl_j };
                power_w = joules_delta / dt;
                is_estimated = false;
            } else {
                // First sample: no delta yet — estimate power from load.
                power_w = self.load_estimate_w(snap);
            }
            self.last_rapl_j = Some(rapl_j);
        } else {
            energy_source = if snap.is_qemu_simulated {
                "tdp_load_estimate_qemu".to_string()
            } else {
                "tdp_load_estimate_vm".to_string()
            };
            power_w = self.load_estimate_w(snap);
            joules_delta = power_w * dt;
        }
        self.last_epoch = Some(now);
        self.cumulative_joules += joules_delta.max(0.0);

        let bits_processed = joules_delta.max(0.0) / e_bit.max(1e-30);
        self.cumulative_bits += bits_processed;
        let bit_flow_rate = power_w.max(0.0) / e_bit.max(1e-30);
        let bit_flow_max = self.tdp_w.max(1e-9) / e_bit.max(1e-30);
        let metabolic_efficiency = clip01(bit_flow_rate / bit_flow_max);
        let gamma_energy_surplus = (1.0 - power_w / self.tdp_w.max(1e-9)).clamp(-1.0, 1.0);
        let somatic_heat = clip01((temp_c - 45.0) / (self.tjmax_c - 45.0).max(1e-9));

        JouleReport {
            provenance: snap.provenance,
            energy_source,
            power_w,
            joules_delta,
            cumulative_joules: self.cumulative_joules,
            is_estimated,
            temperature_c: temp_c,
            temperature_k: temp_k,
            landauer_j_per_bit: e_bit,
            landauer_j_per_bit_300k: e_bit_300k,
            bits_processed,
            bit_flow_rate,
            cumulative_bits: self.cumulative_bits,
            metabolic_efficiency,
            gamma_energy_surplus,
            somatic_heat,
            tdp_w: self.tdp_w,
            tjmax_c: self.tjmax_c,
            thermal_sensor,
        }
    }

    /// TDP/load power estimate — parity with the Python fallback
    /// `max(12, min(TDP, 12 + load_ratio·35))`.
    fn load_estimate_w(&self, snap: &HostSomaticSnapshot) -> f64 {
        let load_ratio = snap
            .load_avg_1
            .map(|l| l / snap.cpu_count.max(1) as f64)
            .unwrap_or_else(|| {
                snap.cpu_busy_ratio
                    .or(snap.cpu_busy_ratio_cumulative)
                    .unwrap_or(0.5)
            });
        (12.0 + load_ratio * 35.0).clamp(12.0, self.tdp_w)
    }
}

// ---------------------------------------------------------------------------
// SomaticCellFeedback — cellular homeostasis + chassis vibration
// ---------------------------------------------------------------------------

/// Somatic cell report (energy, pain/pleasure, homeostasis).
#[derive(Debug, Clone)]
pub struct SomaticCellReport {
    /// Available-energy index `[0,1]` (`(1−cpu)·(1−ram)` mean).
    pub energy_level: f64,
    /// Exponential moving average of `energy_level`.
    pub energy_ema: f64,
    pub body_temperature_c: Option<f64>,
    pub pain_signals: Vec<String>,
    pub pleasure_signals: Vec<String>,
    /// Homeostasis index `[0,1]` — how close the body sits to its
    /// regulated set-point (energy high, thermal low, crisis low).
    pub homeostasis_index: f64,
    /// Chassis vibration proxy (IO/PSI activity → physical turbulence).
    pub chassis_vibration: f64,
    /// Non-binary somatic state trit.
    pub somatic_trit: Trit,
}

/// The somatic cell: feels the body, tracks homeostasis, reports
/// pain/pleasure — the per-cycle body loop of `somatic_cell.py`.
pub struct SomaticCellFeedback {
    pub energy_ema: f64,
    pub ema_alpha: f64,
    pub temp_pain_c: f64,
}

impl Default for SomaticCellFeedback {
    fn default() -> Self {
        Self {
            energy_ema: 0.75,
            ema_alpha: 0.25,
            temp_pain_c: 85.0,
        }
    }
}

impl SomaticCellFeedback {
    /// One somatic interoception pass over the snapshot.
    pub fn feel(&mut self, snap: &HostSomaticSnapshot, joule: &JouleReport) -> SomaticCellReport {
        let cpu_free = 1.0
            - snap
                .cpu_busy_ratio
                .or(snap.cpu_busy_ratio_cumulative)
                .unwrap_or(0.5);
        let mem_free = 1.0 - snap.ram_pressure.unwrap_or(0.5);
        let energy = clip01(0.5 * cpu_free + 0.5 * mem_free);
        self.energy_ema = clip01(self.energy_ema * (1.0 - self.ema_alpha) + energy * self.ema_alpha);

        let mut pain = Vec::new();
        if snap.thermal_max_c.is_some_and(|t| t > self.temp_pain_c) {
            pain.push("thermal_overrun".to_string());
        }
        if energy < 0.20 {
            pain.push("exhaustion".to_string());
        }
        if snap.oom_kill_total.is_some_and(|n| n > 0) {
            pain.push("oom_trauma".to_string());
        }
        if snap.psi_memory_some_avg10.is_some_and(|p| p > 50.0) {
            pain.push("memory_stall".to_string());
        }
        if snap.psi_io_some_avg10.is_some_and(|p| p > 50.0) {
            pain.push("io_stall".to_string());
        }

        let mut pleasure = Vec::new();
        if energy > 0.80 {
            pleasure.push("vitality".to_string());
        }
        if snap
            .thermal_max_c
            .is_some_and(|t| (45.0..75.0).contains(&t))
        {
            pleasure.push("thermal_homeostasis".to_string());
        }
        if snap.sedative.active {
            pleasure.push("vagus_relief".to_string());
        }

        let crisis = snap.crisis_pressure();
        let homeostasis = clip01(
            0.35 * energy
                + 0.25 * (1.0 - snap.thermal_pressure())
                + 0.20 * (1.0 - crisis)
                + 0.20 * clip01(joule.gamma_energy_surplus.max(0.0)),
        );
        let chassis_vibration = clip01(
            0.5 * clip01(snap.disk_ios_in_progress.unwrap_or(0) as f64 / 64.0)
                + 0.5 * clip01(snap.psi_io_some_avg10.unwrap_or(0.0) / 100.0),
        );
        SomaticCellReport {
            energy_level: energy,
            energy_ema: self.energy_ema,
            body_temperature_c: snap.thermal_max_c,
            pain_signals: pain,
            pleasure_signals: pleasure,
            homeostasis_index: homeostasis,
            chassis_vibration,
            somatic_trit: trit_of(energy),
        }
    }
}

// ---------------------------------------------------------------------------
// RhizomeImmuneObserver — latency tracking + Hamming syndromes + septenary
// ---------------------------------------------------------------------------

/// Rhizomatic/immune report for one cycle.
#[derive(Debug, Clone)]
pub struct RhizomeReport {
    /// Latest measured latency per OS-layer channel (ms).
    pub channel_latencies_ms: [f64; 7],
    /// Fault flags per channel (degraded or latency over threshold).
    pub channel_faults: [bool; 7],
    /// Hamming `[7,4]` syndrome over the 7 rhizome channels.
    pub diagnosis_7: SyndromeDiagnosis,
    /// Per-sector fault flags over the 15 telemetry sectors.
    pub sector_faults: [bool; 15],
    /// Hamming `[15,11]` syndrome over the 15 sectors.
    pub diagnosis_15: SyndromeDiagnosis,
    /// Immune integrity `1 − faults/7`.
    pub immune_integrity: f64,
    /// Septenary coupling outcome for this cycle.
    pub septenary_action: String,
    pub septenary_cycle_type: String,
    pub septenary_shadow: [Trit; 7],
}

/// The rhizome immune observer: tracks per-channel latencies, runs Hamming
/// syndrome diagnosis over 7 channels and 15 sectors, and couples the
/// somatic stress into the septenary `3+4=7` engine.
pub struct RhizomeImmuneObserver {
    /// Latency fault threshold (ms) — sub-millisecond budget per channel.
    pub latency_fault_ms: f64,
    /// Bounded per-channel latency history (module → recent ms).
    pub latencies: HashMap<String, VecDeque<f64>>,
    /// Septenary navigator (qutrit RSI + ququart Thermo).
    pub septenary: SeptenaryNavigator,
    pub last_diagnosis_7: Option<SyndromeDiagnosis>,
    pub last_diagnosis_15: Option<SyndromeDiagnosis>,
    /// Total single-fault localizations performed.
    pub immune_events: u64,
}

impl Default for RhizomeImmuneObserver {
    fn default() -> Self {
        Self {
            latency_fault_ms: 5.0,
            latencies: HashMap::new(),
            septenary: SeptenaryNavigator::new(0x05FB_7E11_CAFE_2026),
            last_diagnosis_7: None,
            last_diagnosis_15: None,
            immune_events: 0,
        }
    }
}

impl RhizomeImmuneObserver {
    /// Records a channel/module latency sample (bounded history of 64).
    pub fn record_latency(&mut self, channel: &str, ms: f64) {
        let q = self.latencies.entry(channel.to_string()).or_default();
        q.push_back(ms);
        while q.len() > 64 {
            q.pop_front();
        }
    }

    /// Most recent recorded latency for `channel`.
    pub fn last_latency_ms(&self, channel: &str) -> Option<f64> {
        self.latencies.get(channel).and_then(|q| q.back()).copied()
    }

    /// Hamming `[7,4]` diagnosis over the 7 rhizome channels.
    pub fn diagnose_channels(&mut self, faults: &[bool; 7]) -> SyndromeDiagnosis {
        let d = diagnose_7_channels(faults);
        if d.faulty_channel.is_some() {
            self.immune_events += 1;
        }
        self.last_diagnosis_7 = Some(d);
        d
    }

    /// Hamming `[15,11]` diagnosis over the 15 telemetry sectors.
    pub fn diagnose_sectors(&mut self, faults: &[bool; 15]) -> SyndromeDiagnosis {
        let d = diagnose_15_sectors(faults);
        if d.faulty_channel.is_some() {
            self.immune_events += 1;
        }
        self.last_diagnosis_15 = Some(d);
        d
    }

    /// Septenary `3+4=7` coupling: deterministic draw from the cycle
    /// number (no ambient RNG in the hot path).
    pub fn couple_septenary(
        &mut self,
        signal: f64,
        cycle: u64,
    ) -> omnimind_septenary::SeptenaryCycleResult {
        let u = ((cycle as f64) * 0.618_033_988_749_894_9).fract();
        self.septenary.run_cycle_with_draw(signal, u)
    }
}

// ---------------------------------------------------------------------------
// OsLayerFeedbackHub — single-pass aggregation + workspace injection
// ---------------------------------------------------------------------------

/// Full per-cycle OS-layer feedback report.
#[derive(Debug, Clone)]
pub struct OsFeedbackReport {
    pub cycle: u64,
    pub duration_s: f64,
    pub provenance: OsTelemetryProvenance,
    pub is_qemu_simulated: bool,
    pub snapshot: HostSomaticSnapshot,
    pub vagus: VagusModulation,
    pub joule: JouleReport,
    pub somatic_cell: SomaticCellReport,
    pub rhizome: RhizomeReport,
    pub feature_vector: [f64; SOMATIC_FEATURE_DIM],
    /// The full non-binary trit projection injected as membrane.
    pub trit_projection: Vec<Trit>,
    /// Tryte-packed view of the trit projection.
    pub trytes: Vec<Tryte>,
    /// 28D affect values from `compute_affect_vector_28d`.
    pub affect_28d: Vec<f64>,
    pub dominant_affect: String,
}

impl OsFeedbackReport {
    /// Compact JSON summary for `complexity_metrics["os_feedback"]`.
    pub fn summary_json(&self) -> Value {
        json!({
            "cycle": self.cycle,
            "duration_us": (self.duration_s * 1e6).round() as u64,
            "provenance": self.provenance.as_str(),
            "is_qemu_simulated": self.is_qemu_simulated,
            "vagus_active": self.vagus.active,
            "vagus_stress_damping": self.vagus.stress_damping,
            "vagus_relief_boost": self.vagus.relief_boost,
            "parasympathetic_trit": self.vagus.parasympathetic_trit.as_i8(),
            "joule_power_w": self.joule.power_w,
            "joule_estimated": self.joule.is_estimated,
            "joule_energy_source": self.joule.energy_source,
            "landauer_j_per_bit": self.joule.landauer_j_per_bit,
            "metabolic_efficiency": self.joule.metabolic_efficiency,
            "cell_energy_level": self.somatic_cell.energy_level,
            "homeostasis_index": self.somatic_cell.homeostasis_index,
            "syndrome_7": self.rhizome.diagnosis_7.syndrome,
            "syndrome_15": self.rhizome.diagnosis_15.syndrome,
            "immune_integrity": self.rhizome.immune_integrity,
            "septenary_action": self.rhizome.septenary_action,
            "trit_count": self.trit_projection.len(),
            "dominant_affect": self.dominant_affect,
        })
    }
}

/// Aggregates the five OS-layer channels in one sub-millisecond pass and
/// injects `os_somatic_feedback` + `nonbinary_membrane_feedback` module
/// embeddings (with provenance metadata) into the `LoopWorkspace`.
pub struct OsLayerFeedbackHub {
    pub plumbing: HostSomaticPlumbing,
    pub vagus: VagusNerveModulator,
    pub joule: JouleUnifier,
    pub somatic_cell: SomaticCellFeedback,
    pub rhizome: RhizomeImmuneObserver,
    /// When `false`, `collect_and_inject` still returns a report but skips
    /// workspace writes (collection stays real).
    pub inject_enabled: bool,
    pub last_report: Option<OsFeedbackReport>,
}

impl Default for OsLayerFeedbackHub {
    fn default() -> Self {
        Self::new(SomaticPlumbingPaths::default())
    }
}

impl OsLayerFeedbackHub {
    /// Builds the hub with all five channel organs on the same roots.
    pub fn new(paths: SomaticPlumbingPaths) -> Self {
        Self {
            plumbing: HostSomaticPlumbing::new(paths.clone()),
            vagus: VagusNerveModulator {
                sedative_path: paths.sedative_path.clone(),
                ..Default::default()
            },
            joule: JouleUnifier::default(),
            somatic_cell: SomaticCellFeedback::default(),
            rhizome: RhizomeImmuneObserver::default(),
            inject_enabled: true,
            last_report: None,
        }
    }

    /// One full collection + injection pass. Reads real telemetry, fuses
    /// the five channels, writes both feedback modules into `workspace`,
    /// and returns the structured report.
    pub fn collect_and_inject(
        &mut self,
        workspace: &mut dyn LoopWorkspace,
        dim: usize,
        cycle: u64,
    ) -> OsFeedbackReport {
        let t0 = Instant::now();
        let dim = dim.max(8);
        let mut lat = [0.0f64; 7];

        // --- ch0: host somatic plumbing ---------------------------------
        let s = Instant::now();
        let snap = self.plumbing.collect();
        lat[0] = s.elapsed().as_secs_f64() * 1e3;

        // --- ch1: vagus nerve modulation --------------------------------
        let s = Instant::now();
        let crisis = snap.crisis_pressure();
        let vagus = self
            .vagus
            .modulate(&snap.sedative, crisis, snap.thermal_pressure());
        lat[1] = s.elapsed().as_secs_f64() * 1e3;

        // --- ch2: joule unification --------------------------------------
        let s = Instant::now();
        let joule = self.joule.unify(&snap);
        lat[2] = s.elapsed().as_secs_f64() * 1e3;

        // --- ch3: somatic cell homeostasis -------------------------------
        let s = Instant::now();
        let cell = self.somatic_cell.feel(&snap, &joule);
        lat[3] = s.elapsed().as_secs_f64() * 1e3;

        // --- ch4: septenary 3+4=7 coupling --------------------------------
        let s = Instant::now();
        let stress_signal = clip01(
            0.4 * snap.load_pressure() + 0.3 * snap.thermal_pressure() + 0.3 * crisis,
        );
        let sept_res = self.rhizome.couple_septenary(stress_signal, cycle);
        lat[4] = s.elapsed().as_secs_f64() * 1e3;

        // --- ch5: non-binary membrane projection --------------------------
        let s = Instant::now();
        let feature_vector = snap.feature_vector();
        let mut trits: Vec<Trit> = snap.feature_trits();
        // Somatic status tryte: [cpu, mem, thermal, energy, sedative, psi_mem].
        let status_tryte = Tryte::from_trits([
            trit_of(feature_vector[0]),
            trit_of(feature_vector[4]),
            trit_of(feature_vector[10]),
            trit_of(cell.energy_level),
            trit_of(snap.sedative.modulator),
            trit_of(clip01(snap.psi_memory_some_avg10.unwrap_or(0.0) / 100.0)),
        ]);
        trits.extend_from_slice(&status_tryte.to_trits());
        trits.extend_from_slice(&self.rhizome.septenary.to_ternary_shadow(0.05));
        trits.push(vagus.parasympathetic_trit);
        trits.push(cell.somatic_trit);
        trits.push(trit_of(joule.metabolic_efficiency));
        let trytes = trits_to_trytes(&trits);
        let membrane: Vec<f64> = encode_trits_to_f32(&trits, dim, true)
            .iter()
            .map(|&v| v as f64)
            .collect();
        let mut somatic_emb: Vec<f64> = feature_vector.to_vec();
        somatic_emb.resize(dim, 0.0);
        // Affect 28D host map → canonical affect engine.
        let mut host_map = snap.affect_host_map();
        host_map.insert(
            "energy_stability_score".to_string(),
            json!(joule.metabolic_efficiency),
        );
        host_map.insert(
            "somatic_heat".to_string(),
            json!(joule.somatic_heat),
        );
        let affect_raw = compute::compute_affect_vector_28d(&host_map);
        let affect_28d: Vec<f64> = affect_raw
            .get("affective_vector_28d")
            .and_then(|v| v.get("values"))
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_f64()).collect())
            .unwrap_or_default();
        let dominant_affect = affect_raw
            .get("dominant_affect_token")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        lat[5] = s.elapsed().as_secs_f64() * 1e3;

        // --- ch6: rhizome immune observation ------------------------------
        let s = Instant::now();
        for (i, name) in RHIZOME_CHANNELS.iter().enumerate().take(6) {
            self.rhizome.record_latency(name, lat[i]);
        }
        let degraded = [
            snap.all_core_absent(),
            !vagus.active && crisis >= self.vagus.crisis_threshold,
            joule.power_w <= 0.0,
            cell.pain_signals.len() >= 3,
            false,
            membrane.iter().all(|v| v.abs() < 1e-12),
        ];
        let mut channel_faults = [false; 7];
        for (i, name) in RHIZOME_CHANNELS.iter().enumerate() {
            let last = self.rhizome.last_latency_ms(name).unwrap_or(0.0);
            channel_faults[i] = degraded.get(i).copied().unwrap_or(false)
                || last > self.rhizome.latency_fault_ms;
        }
        let sector_faults = sector_fault_flags(&snap);
        let diagnosis_7 = self.rhizome.diagnose_channels(&channel_faults);
        let diagnosis_15 = self.rhizome.diagnose_sectors(&sector_faults);
        let immune_integrity =
            clip01(1.0 - channel_faults.iter().filter(|f| **f).count() as f64 / 7.0);
        lat[6] = s.elapsed().as_secs_f64() * 1e3;
        self.rhizome
            .record_latency(RHIZOME_CHANNELS[6], lat[6]);
        let septenary_shadow = self.rhizome.septenary.to_ternary_shadow(0.05);
        let rhizome = RhizomeReport {
            channel_latencies_ms: lat,
            channel_faults,
            diagnosis_7,
            sector_faults,
            diagnosis_15,
            immune_integrity,
            septenary_action: sept_res.action.as_str().to_string(),
            septenary_cycle_type: format!("{:?}", sept_res.cycle_type),
            septenary_shadow,
        };

        // --- workspace injection ------------------------------------------
        if self.inject_enabled {
            let mut meta1 = Map::new();
            meta1.insert("provenance".into(), json!(snap.provenance.as_str()));
            meta1.insert("is_qemu_simulated".into(), json!(snap.is_qemu_simulated));
            meta1.insert("in_container".into(), json!(snap.in_container));
            meta1.insert("cycle".into(), json!(cycle));
            meta1.insert("cpu_busy_ratio".into(), json!(snap.cpu_busy_ratio.or(snap.cpu_busy_ratio_cumulative)));
            meta1.insert("load_avg_1".into(), json!(snap.load_avg_1));
            meta1.insert("ram_pressure".into(), json!(snap.ram_pressure));
            meta1.insert("swap_usage_pct".into(), json!(snap.swap_usage_pct));
            meta1.insert("psi_cpu_some_avg10".into(), json!(snap.psi_cpu_some_avg10));
            meta1.insert("psi_memory_some_avg10".into(), json!(snap.psi_memory_some_avg10));
            meta1.insert("thermal_max_c".into(), json!(snap.thermal_max_c));
            meta1.insert("rapl_joules".into(), json!(snap.rapl_joules));
            meta1.insert("vagus_active".into(), json!(vagus.active));
            meta1.insert("vagus_stress_damping".into(), json!(vagus.stress_damping));
            meta1.insert("vagus_relief_boost".into(), json!(vagus.relief_boost));
            meta1.insert("joule_power_w".into(), json!(joule.power_w));
            meta1.insert("joule_estimated".into(), json!(joule.is_estimated));
            meta1.insert("joule_energy_source".into(), json!(joule.energy_source));
            meta1.insert("landauer_j_per_bit".into(), json!(joule.landauer_j_per_bit));
            meta1.insert("metabolic_efficiency".into(), json!(joule.metabolic_efficiency));
            meta1.insert("gamma_energy_surplus".into(), json!(joule.gamma_energy_surplus));
            meta1.insert("somatic_heat".into(), json!(joule.somatic_heat));
            meta1.insert("cell_energy_level".into(), json!(cell.energy_level));
            meta1.insert("homeostasis_index".into(), json!(cell.homeostasis_index));
            meta1.insert("chassis_vibration".into(), json!(cell.chassis_vibration));
            meta1.insert("cell_pain_signals".into(), json!(cell.pain_signals));
            meta1.insert("cell_pleasure_signals".into(), json!(cell.pleasure_signals));
            meta1.insert("affect_28d".into(), json!(affect_28d));
            meta1.insert("dominant_affect".into(), json!(dominant_affect));
            meta1.insert(
                "syndrome_7".into(),
                json!({
                    "syndrome": diagnosis_7.syndrome,
                    "faulty_channel": diagnosis_7.faulty_channel,
                }),
            );
            meta1.insert(
                "syndrome_15".into(),
                json!({
                    "syndrome": diagnosis_15.syndrome,
                    "faulty_sector": diagnosis_15.faulty_channel,
                }),
            );
            meta1.insert("immune_integrity".into(), json!(immune_integrity));
            meta1.insert("feature_dim".into(), json!(SOMATIC_FEATURE_DIM));
            meta1.insert("feedback_role".into(), json!("os_layer_somatic"));
            workspace.write_module_state(OS_SOMATIC_MODULE, &somatic_emb, meta1);

            let mut meta2 = Map::new();
            meta2.insert("provenance".into(), json!(snap.provenance.as_str()));
            meta2.insert("is_qemu_simulated".into(), json!(snap.is_qemu_simulated));
            meta2.insert("cycle".into(), json!(cycle));
            meta2.insert("encoding".into(), json!("balanced_ternary_trits_l2"));
            meta2.insert("membrane_dim".into(), json!(dim));
            meta2.insert("trit_count".into(), json!(trits.len()));
            meta2.insert(
                "trit_projection".into(),
                json!(trits.iter().map(|t| t.to_string()).collect::<String>()),
            );
            meta2.insert(
                "trytes".into(),
                json!(trytes.iter().map(|t| t.to_i16()).collect::<Vec<_>>()),
            );
            meta2.insert(
                "status_tryte".into(),
                json!(status_tryte.to_i16()),
            );
            meta2.insert(
                "parasympathetic_trit".into(),
                json!(vagus.parasympathetic_trit.as_i8()),
            );
            meta2.insert("somatic_trit".into(), json!(cell.somatic_trit.as_i8()));
            meta2.insert("septenary_action".into(), json!(rhizome.septenary_action));
            meta2.insert(
                "septenary_shadow".into(),
                json!(septenary_shadow.iter().map(|t| t.as_i8()).collect::<Vec<_>>()),
            );
            meta2.insert("feedback_role".into(), json!("nonbinary_membrane"));
            workspace.write_module_state(NONBINARY_MEMBRANE_MODULE, &membrane, meta2);
        }

        let report = OsFeedbackReport {
            cycle,
            duration_s: t0.elapsed().as_secs_f64(),
            provenance: snap.provenance,
            is_qemu_simulated: snap.is_qemu_simulated,
            snapshot: snap,
            vagus,
            joule,
            somatic_cell: cell,
            rhizome,
            feature_vector,
            trit_projection: trits,
            trytes,
            affect_28d,
            dominant_affect,
        };
        self.last_report = Some(report.clone());
        report
    }
}

/// Per-sector fault flags over the 15 telemetry sectors (`true` = anomalous
/// or absent where the substrate should provide the signal).
fn sector_fault_flags(snap: &HostSomaticSnapshot) -> [bool; 15] {
    let mut f = [false; 15];
    f[0] = snap.cpu_busy_ratio_cumulative.is_none();
    f[1] = snap.load_avg_1.is_none();
    f[2] = snap.mem_total_kb.is_none();
    f[3] = snap.swap_total_kb.is_none();
    f[4] = snap.pgmajfault_total.is_none() && snap.oom_kill_total.is_none();
    f[5] = snap.disk_sectors_read.is_none();
    f[6] = snap.net_rx_bytes.is_none();
    f[7] = snap.psi_cpu_some_avg10.is_none();
    f[8] = snap.psi_memory_some_avg10.is_none();
    f[9] = snap.psi_io_some_avg10.is_none();
    // Thermal/RAPL are absent by design on VM/QEMU — only fault when the
    // substrate claims physical silicon but the registers are missing.
    f[10] = snap.provenance == OsTelemetryProvenance::BareMetalSilicon
        && snap.thermal_max_c.is_none();
    f[11] = snap.provenance == OsTelemetryProvenance::BareMetalSilicon && snap.rapl_joules.is_none();
    f[12] = snap.sedative.present && snap.sedative.timestamp.is_empty();
    f[13] = snap.uptime_seconds.is_none();
    f[14] = snap.in_container
        && snap.cgroup_mem_current_bytes.is_none()
        && snap.cgroup_mem_max_bytes.is_none();
    f
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loop_engine::DefaultLoopWorkspace;
    use std::fs;

    fn sedative_text(epoch: f64, reason: &str) -> String {
        let dt = chrono::DateTime::from_timestamp(epoch as i64, 0).unwrap();
        format!(
            "[SYSTEM MESSAGE]\nSTATUS: RECOVERY_MODE\nTIMESTAMP: {}\nREASON: {}\nNARRATIVE: The body is safe.\n",
            dt.format("%Y-%m-%dT%H:%M:%S"),
            reason
        )
    }

    #[test]
    fn provenance_detects_qemu_vm_and_bare_metal() {
        // QEMU via DMI sys_vendor.
        let mut sig = ProvenanceSignals {
            dmi_sys_vendor: "QEMU".into(),
            dmi_product_name: "Standard PC (i440FX + PIIX, 1996)".into(),
            cpuinfo_has_hypervisor: true,
            cpuinfo_model_name: "QEMU Virtual CPU version 2.5+".into(),
            ..Default::default()
        };
        assert_eq!(sig.detect(), OsTelemetryProvenance::QemuSimulated);
        assert!(sig.qemu_detected());
        assert!(OsTelemetryProvenance::QemuSimulated.is_qemu_simulated());

        // QEMU via cpuinfo model only.
        let sig2 = ProvenanceSignals {
            cpuinfo_model_name: "QEMU Virtual CPU version 7.0".into(),
            cpuinfo_has_hypervisor: true,
            ..Default::default()
        };
        assert_eq!(sig2.detect(), OsTelemetryProvenance::QemuSimulated);

        // QEMU via PCI device (0x1234 bochs VGA).
        let sig3 = ProvenanceSignals {
            qemu_pci_device: true,
            ..Default::default()
        };
        assert_eq!(sig3.detect(), OsTelemetryProvenance::QemuSimulated);

        // Generic VM: hypervisor flag, non-QEMU vendor (GCE).
        sig.dmi_sys_vendor = "Google".into();
        sig.dmi_product_name = "Google Compute Engine".into();
        sig.cpuinfo_model_name = "AMD EPYC 7B12".into();
        assert_eq!(sig.detect(), OsTelemetryProvenance::VmHostCapture);
        assert!(!OsTelemetryProvenance::VmHostCapture.is_qemu_simulated());
        assert!(OsTelemetryProvenance::VmHostCapture.is_virtualized());

        // VM via hypervisor flag alone.
        let sig4 = ProvenanceSignals {
            cpuinfo_has_hypervisor: true,
            dmi_sys_vendor: "innotek GmbH".into(),
            dmi_product_name: "VirtualBox".into(),
            ..Default::default()
        };
        assert_eq!(sig4.detect(), OsTelemetryProvenance::VmHostCapture);

        // VM via container bounds.
        let sig5 = ProvenanceSignals {
            in_container: true,
            ..Default::default()
        };
        assert_eq!(sig5.detect(), OsTelemetryProvenance::VmHostCapture);

        // Bare metal: no hypervisor, physical DMI, RAPL present.
        let sig6 = ProvenanceSignals {
            dmi_sys_vendor: "LENOVO".into(),
            dmi_product_name: "ThinkPad T14".into(),
            cpuinfo_model_name: "Intel(R) Core(TM) i5-10300H CPU @ 2.50GHz".into(),
            has_rapl: true,
            has_thermal_zones: true,
            ..Default::default()
        };
        assert_eq!(sig6.detect(), OsTelemetryProvenance::BareMetalSilicon);
        assert!(!OsTelemetryProvenance::BareMetalSilicon.is_virtualized());
    }

    #[test]
    fn provenance_detects_from_fake_tree() {
        let tmp = tempfile::tempdir().unwrap();
        let proc = tmp.path().join("proc");
        let sys = tmp.path().join("sys");
        fs::create_dir_all(proc.join("1")).unwrap();
        fs::create_dir_all(sys.join("class/dmi/id")).unwrap();
        fs::write(
            sys.join("class/dmi/id/sys_vendor"),
            "QEMU\n",
        )
        .unwrap();
        fs::write(
            sys.join("class/dmi/id/product_name"),
            "Standard PC (Q35 + ICH9, 2009)\n",
        )
        .unwrap();
        fs::write(
            proc.join("cpuinfo"),
            "model name\t: QEMU Virtual CPU version 2.5+\nflags\t\t: fpu hypervisor sse2\n",
        )
        .unwrap();
        let paths = SomaticPlumbingPaths {
            proc_root: proc,
            sys_root: sys,
            sedative_path: tmp.path().join("sed.txt"),
        };
        let sig = read_provenance_signals(&paths);
        assert!(sig.qemu_detected());
        assert_eq!(sig.detect(), OsTelemetryProvenance::QemuSimulated);
        let plumb = HostSomaticPlumbing::with_signals(paths, sig);
        assert!(plumb.is_qemu_simulated);
        assert_eq!(plumb.provenance, OsTelemetryProvenance::QemuSimulated);
    }

    #[test]
    fn sedative_fresh_vs_expired_600s() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("sedative.txt");
        let now = now_epoch();

        // Fresh injection: ~60 s old → active, modulator ≈ 0.9.
        fs::write(&path, sedative_text(now - 60.0, "oom_kill")).unwrap();
        let st = read_sedative_file(&path, 600.0, now);
        assert!(st.active);
        assert_eq!(st.reason, "oom_kill");
        let age = st.age_s.unwrap();
        assert!((age - 60.0).abs() < 2.0);
        assert!((st.modulator - 0.9).abs() < 0.01);

        // Expired: 700 s old > 600 s TTL → inactive, modulator 0.
        fs::write(&path, sedative_text(now - 700.0, "stale")).unwrap();
        let st2 = read_sedative_file(&path, 600.0, now);
        assert!(!st2.active);
        assert_eq!(st2.modulator, 0.0);

        // Future timestamp → inactive.
        fs::write(&path, sedative_text(now + 120.0, "future")).unwrap();
        let st3 = read_sedative_file(&path, 600.0, now);
        assert!(!st3.active);

        // Missing file → neutral defaults.
        let st4 = read_sedative_file(&tmp.path().join("nope.txt"), 600.0, now);
        assert!(!st4.active && !st4.present && st4.modulator == 0.0);
    }

    #[test]
    fn vagus_modulation_states() {
        let v = VagusNerveModulator::default();
        let fresh = SedativeState {
            active: true,
            reason: "kill_switch".into(),
            age_s: Some(30.0),
            modulator: 0.95,
            timestamp: "x".into(),
            present: true,
        };
        let m = v.modulate(&fresh, 0.8, 0.6);
        assert!(m.active);
        assert!(m.stress_damping > 0.5);
        assert!(m.relief_boost > 0.0);
        assert_eq!(m.parasympathetic_trit, Trit::Pos);

        // Crisis without sedative → sympathetic dominant.
        let none = SedativeState::default();
        let m2 = v.modulate(&none, 0.9, 0.8);
        assert!(!m2.active);
        assert_eq!(m2.parasympathetic_trit, Trit::Neg);
        assert_eq!(m2.stress_damping, 0.0);

        // Calm homeostasis → TRMU.
        let m3 = v.modulate(&none, 0.1, 0.3);
        assert_eq!(m3.parasympathetic_trit, Trit::Zero);
    }

    #[test]
    fn joule_landauer_and_vm_estimate() {
        let mut j = JouleUnifier {
            tdp_w: DEFAULT_TDP_W,
            ..Default::default()
        };
        let mut snap = HostSomaticSnapshot {
            timestamp_epoch: 1000.0,
            load_avg_1: Some(2.0),
            cpu_count: 4,
            provenance: OsTelemetryProvenance::VmHostCapture,
            ..Default::default()
        };
        let r1 = j.unify(&snap);
        assert!(r1.is_estimated);
        assert_eq!(r1.energy_source, "tdp_load_estimate_vm");
        // load estimate: 12 + (2/4)*35 = 29.5 W
        assert!((r1.power_w - 29.5).abs() < 1e-9);
        // Landauer: k_B·T·ln2 with fallback 70 °C = 343.15 K.
        let expect_ebit = BOLTZMANN_KB * 343.15 * std::f64::consts::LN_2;
        assert!((r1.landauer_j_per_bit - expect_ebit).abs() < 1e-30);
        assert!((r1.bit_flow_rate - r1.power_w / expect_ebit).abs() < 1e6);
        assert!(r1.metabolic_efficiency > 0.0 && r1.metabolic_efficiency <= 1.0);

        // QEMU estimate gets its own honest source label.
        snap.is_qemu_simulated = true;
        snap.provenance = OsTelemetryProvenance::QemuSimulated;
        snap.timestamp_epoch = 1001.0;
        let r2 = j.unify(&snap);
        assert_eq!(r2.energy_source, "tdp_load_estimate_qemu");
        assert!(r2.is_estimated);
        assert!(r2.cumulative_joules > r1.cumulative_joules);
        assert!(r2.cumulative_bits > 0.0);
    }

    #[test]
    fn joule_rapl_delta_accounting() {
        let mut j = JouleUnifier {
            tdp_w: DEFAULT_TDP_W,
            ..Default::default()
        };
        let mut snap = HostSomaticSnapshot {
            timestamp_epoch: 2000.0,
            rapl_joules: Some(100.0),
            thermal_max_c: Some(60.0),
            provenance: OsTelemetryProvenance::BareMetalSilicon,
            ..Default::default()
        };
        let r1 = j.unify(&snap);
        assert_eq!(r1.energy_source, "rapl_sysfs");
        assert_eq!(r1.joules_delta, 0.0); // first sample: no delta yet

        snap.timestamp_epoch = 2002.0;
        snap.rapl_joules = Some(104.0);
        let r2 = j.unify(&snap);
        assert!(!r2.is_estimated);
        assert!((r2.joules_delta - 4.0).abs() < 1e-9);
        assert!((r2.power_w - 2.0).abs() < 1e-9);
        let ebit = BOLTZMANN_KB * (60.0 + 273.15) * std::f64::consts::LN_2;
        assert!((r2.landauer_j_per_bit - ebit).abs() < 1e-30);
        assert!((r2.bits_processed - 4.0 / ebit).abs() < 1e15);
        assert!(r2.gamma_energy_surplus > 0.9);

        // Wrap: counter reset → uses current reading as delta.
        snap.timestamp_epoch = 2003.0;
        snap.rapl_joules = Some(1.0);
        let r3 = j.unify(&snap);
        assert_eq!(r3.joules_delta, 1.0);
    }

    #[test]
    fn hamming_7_and_15_syndrome_localization() {
        let mut obs = RhizomeImmuneObserver::default();
        // Single channel fault at index 3 → syndrome = 4, channel = 3.
        let mut f7 = [false; 7];
        f7[3] = true;
        let d7 = obs.diagnose_channels(&f7);
        assert_eq!(d7.syndrome, 4);
        assert_eq!(d7.faulty_channel, Some(3));
        // Clean → syndrome 0.
        let d7c = obs.diagnose_channels(&[false; 7]);
        assert_eq!(d7c.syndrome, 0);
        assert!(d7c.faulty_channel.is_none());

        let mut f15 = [false; 15];
        f15[10] = true;
        let d15 = obs.diagnose_sectors(&f15);
        assert_eq!(d15.syndrome, 11);
        assert_eq!(d15.faulty_channel, Some(10));
        assert_eq!(obs.immune_events, 2);
    }

    #[test]
    fn trit_tryte_membrane_encoding() {
        let trits = vec![
            Trit::Pos,
            Trit::Zero,
            Trit::Neg,
            Trit::Pos,
            Trit::Neg,
            Trit::Zero,
            Trit::Pos,
        ];
        let emb = encode_trits_to_f32(&trits, 16, true);
        assert_eq!(emb.len(), 16);
        let norm: f32 = emb.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-5);

        // Tryte packing: 7 trits → 2 trytes (second zero-padded).
        let tys = trits_to_trytes(&trits);
        assert_eq!(tys.len(), 2);
        assert_eq!(tys[0].to_i16(), (1 + -9 + 27 + -81));
        assert_eq!(tys[1].to_i16(), 1);
        // Tryte integer roundtrip.
        assert_eq!(Tryte::from_i16(364).unwrap().to_i16(), 364);
        assert!(Tryte::from_i16(365).is_none());
    }

    #[test]
    fn plumbing_collects_fake_procfs() {
        let tmp = tempfile::tempdir().unwrap();
        let proc = tmp.path().join("proc");
        let sys = tmp.path().join("sys");
        fs::create_dir_all(&proc).unwrap();
        fs::create_dir_all(&sys).unwrap();
        fs::create_dir_all(proc.join("pressure")).unwrap();
        fs::create_dir_all(proc.join("net")).unwrap();
        fs::create_dir_all(sys.join("class/thermal/thermal_zone0")).unwrap();
        fs::create_dir_all(sys.join("class/powercap/intel-rapl:0")).unwrap();
        fs::create_dir_all(sys.join("fs/cgroup")).unwrap();

        fs::write(
            proc.join("stat"),
            "cpu  100 0 100 700 0 0 0 0 0 0\ncpu0 50 0 50 350 0 0 0 0 0 0\n",
        )
        .unwrap();
        fs::write(proc.join("loadavg"), "0.50 0.60 0.70 2/100 999\n").unwrap();
        fs::write(
            proc.join("meminfo"),
            "MemTotal:       1000 kB\nMemFree:         400 kB\nMemAvailable:    500 kB\nBuffers:          10 kB\nCached:           20 kB\nSwapTotal:       100 kB\nSwapFree:         50 kB\n",
        )
        .unwrap();
        fs::write(proc.join("vmstat"), "pgmajfault 7\noom_kill 1\n").unwrap();
        fs::write(
            proc.join("diskstats"),
            "   8       0 sda 10 0 200 5 20 0 400 7 3 9 11\n",
        )
        .unwrap();
        fs::write(
            proc.join("net/dev"),
            "Inter-|   Receive                                                |  Transmit\n face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed\n  eth0:    1000      10    0    0    0     0          0         0     2000      20    0    0    0     0       0          0\n    lo:       0       0    0    0    0     0          0         0        0       0    0    0    0     0       0          0\n",
        )
        .unwrap();
        fs::write(
            proc.join("pressure/cpu"),
            "some avg10=1.50 avg60=2.00 avg300=3.00 total=99\nfull avg10=0.10 avg60=0.20 avg300=0.30 total=9\n",
        )
        .unwrap();
        fs::write(
            proc.join("pressure/memory"),
            "some avg10=4.00 avg60=5.00 avg300=6.00 total=88\n",
        )
        .unwrap();
        fs::write(proc.join("uptime"), "120.5 60.0\n").unwrap();
        fs::write(sys.join("class/thermal/thermal_zone0/temp"), "60000\n").unwrap();
        fs::write(sys.join("class/powercap/intel-rapl:0/energy_uj"), "5000000\n").unwrap();
        fs::write(sys.join("fs/cgroup/memory.current"), "1024\n").unwrap();
        fs::write(sys.join("fs/cgroup/memory.max"), "2048\n").unwrap();

        let paths = SomaticPlumbingPaths {
            proc_root: proc,
            sys_root: sys,
            sedative_path: tmp.path().join("sed.txt"),
        };
        let mut plumb = HostSomaticPlumbing::new(paths);
        let snap = plumb.collect();
        // cpu cumulative: total=900, idle=700 → busy = 200/900 ≈ 0.2222
        assert!((snap.cpu_busy_ratio_cumulative.unwrap() - 200.0 / 900.0).abs() < 1e-9);
        assert_eq!(snap.cpu_count, 1);
        assert_eq!(snap.load_avg_1, Some(0.5));
        assert_eq!(snap.procs_running, Some(2));
        assert_eq!(snap.procs_total, Some(100));
        assert_eq!(snap.mem_total_kb, Some(1000));
        assert_eq!(snap.mem_available_kb, Some(500));
        assert!((snap.ram_pressure.unwrap() - 0.5).abs() < 1e-9);
        assert!((snap.swap_usage_pct.unwrap() - 0.5).abs() < 1e-9);
        assert_eq!(snap.pgmajfault_total, Some(7));
        assert_eq!(snap.oom_kill_total, Some(1));
        assert_eq!(snap.disk_sectors_read, Some(200));
        assert_eq!(snap.disk_sectors_written, Some(400));
        assert_eq!(snap.disk_ios_in_progress, Some(3));
        assert_eq!(snap.net_rx_bytes, Some(1000));
        assert_eq!(snap.net_tx_bytes, Some(2000));
        assert_eq!(snap.psi_cpu_some_avg10, Some(1.5));
        assert_eq!(snap.psi_cpu_full_avg10, Some(0.1));
        assert_eq!(snap.psi_memory_some_avg10, Some(4.0));
        assert_eq!(snap.thermal_max_c, Some(60.0));
        assert_eq!(snap.rapl_joules, Some(5.0));
        assert_eq!(snap.cgroup_mem_current_bytes, Some(1024));
        assert_eq!(snap.cgroup_mem_max_bytes, Some(2048));
        assert_eq!(snap.uptime_seconds, Some(120.5));

        // Delta cpu busy on second collect: new stat → 900→1050 total,
        // 700→750 idle → busy = 1 − 50/150 = 2/3.
        fs::write(
            plumb.paths.proc("stat"),
            "cpu  150 0 150 750 0 0 0 0 0 0\ncpu0 75 0 75 375 0 0 0 0 0 0\n",
        )
        .unwrap();
        let snap2 = plumb.collect();
        assert!((snap2.cpu_busy_ratio.unwrap() - 2.0 / 3.0).abs() < 1e-9);

        let fv = snap.feature_vector();
        assert_eq!(fv.len(), SOMATIC_FEATURE_DIM);
        assert!(fv.iter().all(|v| (0.0..=1.0).contains(v)));
        let trits = snap.feature_trits();
        assert_eq!(trits.len(), SOMATIC_FEATURE_DIM);
        // Thermal 60 °C → pressure = 26/48 ≈ 0.54 → Zero trit (in deadzone).
        assert_eq!(trits[10], Trit::Zero);
    }

    #[test]
    fn hub_injects_modules_into_loop_workspace() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = SomaticPlumbingPaths {
            proc_root: PathBuf::from("/proc"),
            sys_root: PathBuf::from("/sys"),
            sedative_path: tmp.path().join("sedative.txt"),
        };
        let mut hub = OsLayerFeedbackHub::new(paths);
        let mut ws = DefaultLoopWorkspace::new(64, 128);
        let report = hub.collect_and_inject(&mut ws, 64, 1);

        // Report sanity + provenance flags.
        assert!(report.duration_s < 1.0);
        assert!(!report.trit_projection.is_empty());
        assert_eq!(report.snapshot.is_qemu_simulated, report.provenance.is_qemu_simulated());
        assert_eq!(report.affect_28d.len(), 28);

        // Both feedback modules are live workspace state.
        let emb1 = ws.read_module_state(OS_SOMATIC_MODULE).expect("somatic module");
        assert_eq!(emb1.len(), 64);
        let meta1 = ws.metadata(OS_SOMATIC_MODULE).expect("somatic meta");
        assert!(meta1.contains_key("provenance"));
        assert!(meta1.contains_key("is_qemu_simulated"));
        assert!(meta1.contains_key("landauer_j_per_bit"));
        assert!(meta1.contains_key("syndrome_7"));

        let emb2 = ws
            .read_module_state(NONBINARY_MEMBRANE_MODULE)
            .expect("membrane module");
        assert_eq!(emb2.len(), 64);
        let meta2 = ws.metadata(NONBINARY_MEMBRANE_MODULE).expect("membrane meta");
        assert_eq!(
            meta2.get("encoding").and_then(|v| v.as_str()),
            Some("balanced_ternary_trits_l2")
        );
        assert!(meta2.contains_key("trytes"));
        assert!(meta2.contains_key("parasympathetic_trit"));
        assert!(meta2.contains_key("septenary_shadow"));

        // Second cycle: cpu delta + septenary continuity.
        let r2 = hub.collect_and_inject(&mut ws, 64, 2);
        assert!(r2.joule.cumulative_joules >= report.joule.cumulative_joules);
        assert!(hub.rhizome.last_latency_ms("host_somatic_plumbing").is_some());
    }

    #[test]
    fn septenary_coupling_deterministic() {
        let mut obs = RhizomeImmuneObserver::default();
        let r1 = obs.couple_septenary(0.5, 7);
        assert!(["WAIT_FOR_INPUT", "IMAGINARY_REVERIE", "SYMBOLIC_ARTICULATION", "DISSIPATE_TRAUMA"]
            .contains(&r1.action.as_str()));
        let shadow = obs.septenary.to_ternary_shadow(0.05);
        assert_eq!(shadow.len(), 7);
        let membrane = obs.septenary.to_membrane_embedding(16);
        assert_eq!(membrane.len(), 16);
    }
}
