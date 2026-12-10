// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Machine state estimation — technical proprioceptive channel.
//!
//! This module fuses observable OS/runtime telemetry into a bounded state
//! vector with explicit provenance and no narrative/qualitative claims. Each
//! channel declares one proposition and reads `T` (support), `F` (opposition)
//! and `I` (indeterminacy) from *independent* evidence families, following the
//! neutrosophic cube discipline `[0,1]³` (no `F = 1 − T` collapse). A missing
//! reading is `None` with `I = 1` — absence is evidence, not a benign default.
//!
//! Theoretical framing: state estimation / observable fusion over bounded
//! control inputs (pressure-stall information, run-queue occupancy, thermal
//! margin, allocation headroom). No consciousness or subjective-state claims.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

/// Fixed channel order for the exported vector.
pub const CHANNEL_ORDER: [&str; 7] = [
    "cpu_headroom",
    "memory_headroom",
    "io_headroom",
    "thermal_margin",
    "proc_pressure",
    "quantum_allocation",
    "execution_clean",
];

/// Per-channel bounded observation plus its `(T, I, F)` reading.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChannelEstimate {
    /// Normalized observation in `[0,1]`; `None` when no reading is available.
    pub value: Option<f64>,
    /// `[T, I, F]` — support, indeterminacy, opposition.
    pub tif: [f64; 3],
    /// Provenance of the reading (sysfs/proc path or derived input name).
    pub source: String,
}

/// One threshold-derived anomaly.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StateAnomaly {
    pub channel: String,
    pub kind: String,
    pub value: f64,
}

/// Fused state estimate for one sampling instant.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StateEstimate {
    pub timestamp: String,
    pub channels: BTreeMap<String, ChannelEstimate>,
    /// Fixed-order vector (`0.5` where absent — consult `mask`).
    pub vector: [f64; 7],
    /// `true` where the channel had a reading.
    pub mask: [bool; 7],
    pub anomalies: Vec<StateAnomaly>,
}

/// Raw inputs for one estimation step. All fields are optional so callers can
/// distinguish "not measured" from "measured zero".
#[derive(Debug, Clone)]
pub struct StateInputs {
    pub load1: Option<f64>,
    pub cpu_count: Option<usize>,
    pub mem_used_ratio: Option<f64>,
    pub psi_cpu_some_avg10: Option<f64>,
    pub psi_mem_some_avg10: Option<f64>,
    pub psi_io_some_avg10: Option<f64>,
    pub pswpin_rate: Option<f64>,
    pub pswpout_rate: Option<f64>,
    pub procs_running: Option<u64>,
    pub cpu_temp_c: Option<f64>,
    /// Junction limit used only for margin normalization (documented constant).
    pub tjmax_c: f64,
    /// Lower bound of the useful thermal band (margin = (tjmax−t)/(tjmax−40)).
    pub thermal_floor_c: f64,
    pub quantum_allocated: Option<usize>,
    pub quantum_capacity: Option<usize>,
    pub errors_last_cycle: u64,
}

impl Default for StateInputs {
    fn default() -> Self {
        Self {
            load1: None,
            cpu_count: None,
            mem_used_ratio: None,
            psi_cpu_some_avg10: None,
            psi_mem_some_avg10: None,
            psi_io_some_avg10: None,
            pswpin_rate: None,
            pswpout_rate: None,
            procs_running: None,
            cpu_temp_c: None,
            tjmax_c: 100.0,
            thermal_floor_c: 40.0,
            quantum_allocated: None,
            quantum_capacity: None,
            errors_last_cycle: 0,
        }
    }
}

/// Reads `some avg10` from `/proc/pressure/{cpu,memory,io}` (percent units).
fn read_pressure_some_avg10(kind: &str) -> Option<f64> {
    let text = std::fs::read_to_string(format!("/proc/pressure/{kind}")).ok()?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("some ") {
            for field in rest.split_whitespace() {
                if let Some(v) = field.strip_prefix("avg10=") {
                    return v.parse::<f64>().ok();
                }
            }
        }
    }
    None
}

/// Reads `(pswpin, pswpout)` page counters from `/proc/vmstat`.
fn read_pswp_totals() -> Option<(u64, u64)> {
    let text = std::fs::read_to_string("/proc/vmstat").ok()?;
    let (mut pin, mut pout) = (None, None);
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("pswpin ") {
            pin = v.trim().parse::<u64>().ok();
        } else if let Some(v) = line.strip_prefix("pswpout ") {
            pout = v.trim().parse::<u64>().ok();
        }
    }
    Some((pin?, pout?))
}

/// Last swap sample for delta-rate computation (`pages/s`).
fn swap_sample() -> &'static std::sync::Mutex<Option<(u64, u64, std::time::Instant)>> {
    static LAST: std::sync::OnceLock<std::sync::Mutex<Option<(u64, u64, std::time::Instant)>>> =
        std::sync::OnceLock::new();
    LAST.get_or_init(|| std::sync::Mutex::new(None))
}

/// Samples the swap counter delta since the previous call (`None` on first call).
fn sample_swap_rates() -> (Option<f64>, Option<f64>) {
    let Some((pin, pout)) = read_pswp_totals() else {
        return (None, None);
    };
    let now = std::time::Instant::now();
    let mut guard = match swap_sample().lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    let rates = match *guard {
        Some((last_in, last_out, last_t)) => {
            let dt = now.duration_since(last_t).as_secs_f64();
            if dt > 1e-6 {
                (
                    Some((pin.saturating_sub(last_in)) as f64 / dt),
                    Some((pout.saturating_sub(last_out)) as f64 / dt),
                )
            } else {
                (None, None)
            }
        }
        None => (None, None),
    };
    *guard = Some((pin, pout, now));
    rates
}

impl StateInputs {
    /// Captures OS-observable inputs (load, memory, PSI, swap, run queue, temp).
    /// Runtime-specific inputs (quantum allocation, cycle errors) stay `None`
    /// until the caller sets them. Swap rates come from `/proc/vmstat` deltas
    /// between successive `capture()` calls (first call yields `None`).
    pub fn capture() -> Self {
        let vm = crate::thermal::VmFullTelemetrySnapshot::capture();
        let (pswpin_rate, pswpout_rate) = sample_swap_rates();
        Self {
            load1: Some(vm.load1),
            cpu_count: Some(vm.cpu_count),
            mem_used_ratio: Some(vm.mem_used_ratio()),
            psi_cpu_some_avg10: read_pressure_some_avg10("cpu"),
            psi_mem_some_avg10: read_pressure_some_avg10("memory"),
            psi_io_some_avg10: read_pressure_some_avg10("io"),
            pswpin_rate,
            pswpout_rate,
            procs_running: Some(vm.procs_running),
            cpu_temp_c: crate::thermal::read_cpu_temp_celsius(),
            ..Self::default()
        }
    }
}

/// Thresholds for anomaly classification (documented, configurable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateThresholds {
    /// Normalized pressure at/above which a resource counts as saturated.
    pub saturated: f64,
    /// Thermal margin at/below which the system is thermally constrained.
    pub thermal_constrained_margin: f64,
    /// Absolute temperature at/above which throttle risk is flagged.
    pub throttle_c: f64,
}

impl Default for StateThresholds {
    fn default() -> Self {
        Self {
            saturated: 0.80,
            thermal_constrained_margin: 0.15,
            throttle_c: 80.0,
        }
    }
}

fn clip01(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

fn psi_pressure(avg10: Option<f64>) -> Option<f64> {
    avg10.map(|v| clip01(v / 100.0))
}

/// State estimator with bounded history (deltas available to callers).
#[derive(Debug, Clone, Default)]
pub struct StateEstimator {
    pub thresholds: StateThresholds,
    pub history: VecDeque<StateEstimate>,
}

impl StateEstimator {
    pub fn new(thresholds: StateThresholds) -> Self {
        Self {
            thresholds,
            history: VecDeque::new(),
        }
    }

    fn channel(value: Option<f64>, tif: [f64; 3], source: &str) -> ChannelEstimate {
        ChannelEstimate {
            value: value.map(clip01),
            tif: [clip01(tif[0]), clip01(tif[1]), clip01(tif[2])],
            source: source.to_string(),
        }
    }

    /// Fuses inputs into a [`StateEstimate`] and appends to bounded history.
    pub fn estimate(&mut self, inputs: &StateInputs) -> StateEstimate {
        let mut channels = BTreeMap::new();
        let mut anomalies = Vec::new();

        // 1. cpu_headroom — proposition "the CPU has expansion headroom".
        //    T = 1 − load/cores (utilization support); F = PSI CPU stall
        //    (independent contention evidence); I = 1 when load is unreadable.
        let cpu_value = match (inputs.load1, inputs.cpu_count) {
            (Some(load), Some(cores)) if cores > 0 => Some(clip01(1.0 - load / cores as f64)),
            _ => None,
        };
        let cpu_f = psi_pressure(inputs.psi_cpu_some_avg10).unwrap_or(0.0);
        let cpu_i = if cpu_value.is_some() { 0.0 } else { 1.0 };
        let cpu = Self::channel(
            cpu_value,
            [cpu_value.unwrap_or(0.0), cpu_i, cpu_f],
            "/proc/loadavg+/proc/stat",
        );
        if let Some(load) = inputs.load1 {
            if let Some(cores) = inputs.cpu_count.filter(|c| *c > 0) {
                let pressure = clip01(load / cores as f64);
                if pressure >= self.thresholds.saturated {
                    anomalies.push(StateAnomaly {
                        channel: "cpu_headroom".into(),
                        kind: "saturated".into(),
                        value: pressure,
                    });
                }
            }
        }
        if cpu.value.is_none() {
            anomalies.push(StateAnomaly {
                channel: "cpu_headroom".into(),
                kind: "no_reading".into(),
                value: 0.0,
            });
        }
        channels.insert("cpu_headroom".into(), cpu);

        // 2. memory_headroom — proposition "memory has headroom".
        //    T = 1 − used ratio; F = PSI memory stall (independent); I = absent.
        let mem_value = inputs.mem_used_ratio.map(|u| clip01(1.0 - u));
        let mem_f = psi_pressure(inputs.psi_mem_some_avg10).unwrap_or(0.0);
        let mem_i = if mem_value.is_some() { 0.0 } else { 1.0 };
        let mem = Self::channel(
            mem_value,
            [mem_value.unwrap_or(0.0), mem_i, mem_f],
            "/proc/meminfo",
        );
        if let Some(used) = inputs.mem_used_ratio {
            if used >= self.thresholds.saturated {
                anomalies.push(StateAnomaly {
                    channel: "memory_headroom".into(),
                    kind: "saturated".into(),
                    value: clip01(used),
                });
            }
        }
        if mem.value.is_none() {
            anomalies.push(StateAnomaly {
                channel: "memory_headroom".into(),
                kind: "no_reading".into(),
                value: 0.0,
            });
        }
        channels.insert("memory_headroom".into(), mem);

        // 3. io_headroom — proposition "the IO path is not stalled".
        //    T = 1 − PSI IO stall; F = swap write churn (independent paging
        //    evidence, saturating at 1000 pages/s); I = absent.
        let io_stall = psi_pressure(inputs.psi_io_some_avg10);
        let io_value = io_stall.map(|p| clip01(1.0 - p));
        let churn = match (inputs.pswpin_rate, inputs.pswpout_rate) {
            (Some(i), Some(o)) => Some(clip01((i + o) / 1000.0)),
            _ => None,
        };
        let io = Self::channel(
            io_value,
            [
                io_value.unwrap_or(0.0),
                if io_value.is_some() { 0.0 } else { 1.0 },
                churn.unwrap_or(0.0),
            ],
            "/proc/pressure/io+/proc/vmstat",
        );
        if let Some(p) = io_stall {
            if p >= self.thresholds.saturated {
                anomalies.push(StateAnomaly {
                    channel: "io_headroom".into(),
                    kind: "stalled".into(),
                    value: p,
                });
            }
        }
        if io.value.is_none() {
            anomalies.push(StateAnomaly {
                channel: "io_headroom".into(),
                kind: "no_reading".into(),
                value: 0.0,
            });
        }
        channels.insert("io_headroom".into(), io);

        // 4. thermal_margin — proposition "thermal margin is available".
        //    T = (tjmax − t)/(tjmax − floor); F = throttle proximity
        //    (threshold source, active only near the junction limit); I = absent.
        let (th_value, th_f) = match inputs.cpu_temp_c {
            Some(t) => {
                let span = (inputs.tjmax_c - inputs.thermal_floor_c).max(1.0);
                let margin = clip01((inputs.tjmax_c - t) / span);
                let proximity = clip01(
                    (t - self.thresholds.throttle_c)
                        / (inputs.tjmax_c - self.thresholds.throttle_c).max(1.0),
                );
                (Some(margin), proximity)
            }
            None => (None, 0.0),
        };
        let thermal = Self::channel(
            th_value,
            [
                th_value.unwrap_or(0.0),
                if th_value.is_some() { 0.0 } else { 1.0 },
                th_f,
            ],
            "/sys/class/hwmon/temp*_input",
        );
        if let Some(margin) = th_value {
            if margin <= self.thresholds.thermal_constrained_margin {
                anomalies.push(StateAnomaly {
                    channel: "thermal_margin".into(),
                    kind: "thermally_constrained".into(),
                    value: margin,
                });
            }
        }
        if let Some(t) = inputs.cpu_temp_c {
            if t >= self.thresholds.throttle_c {
                anomalies.push(StateAnomaly {
                    channel: "thermal_margin".into(),
                    kind: "throttle_risk".into(),
                    value: t,
                });
            }
        }
        if thermal.value.is_none() {
            anomalies.push(StateAnomaly {
                channel: "thermal_margin".into(),
                kind: "no_reading".into(),
                value: 0.0,
            });
        }
        channels.insert("thermal_margin".into(), thermal);

        // 5. proc_pressure — proposition "the run queue is not saturated".
        //    T = 1 − procs/cores; F = 0 (queue length is the only observable
        //    here); I = absent.
        let proc_value = match (inputs.procs_running, inputs.cpu_count) {
            (Some(procs), Some(cores)) if cores > 0 => {
                Some(clip01(1.0 - procs as f64 / cores as f64))
            }
            _ => None,
        };
        let procs = Self::channel(
            proc_value,
            [
                proc_value.unwrap_or(0.0),
                if proc_value.is_some() { 0.0 } else { 1.0 },
                0.0,
            ],
            "/proc/loadavg(run queue)",
        );
        if procs.value.is_none() {
            anomalies.push(StateAnomaly {
                channel: "proc_pressure".into(),
                kind: "no_reading".into(),
                value: 0.0,
            });
        }
        channels.insert("proc_pressure".into(), procs);

        // 6. quantum_allocation — proposition "quantum allocation is under
        //    capacity". T = free capacity ratio; F = 0; I = absent when the
        //    allocation pair is not supplied by the runtime.
        let q_value = match (inputs.quantum_allocated, inputs.quantum_capacity) {
            (Some(a), Some(c)) if c > 0 => Some(clip01(1.0 - a as f64 / c as f64)),
            _ => None,
        };
        let quantum = Self::channel(
            q_value,
            [
                q_value.unwrap_or(0.0),
                if q_value.is_some() { 0.0 } else { 1.0 },
                0.0,
            ],
            "runtime:quantum_allocator",
        );
        if quantum.value.is_none() {
            anomalies.push(StateAnomaly {
                channel: "quantum_allocation".into(),
                kind: "no_reading".into(),
                value: 0.0,
            });
        }
        channels.insert("quantum_allocation".into(), quantum);

        // 7. execution_clean — proposition "the last cycle executed cleanly".
        //    T = 1 iff no errors; F = min(1, errors/10) (independent magnitude
        //    evidence); I = 0 (the counter is always observable).
        let e = inputs.errors_last_cycle;
        let clean = Self::channel(
            Some(if e == 0 { 1.0 } else { 0.0 }),
            [if e == 0 { 1.0 } else { 0.0 }, 0.0, clip01(e as f64 / 10.0)],
            "runtime:cycle_errors",
        );
        if e > 0 {
            anomalies.push(StateAnomaly {
                channel: "execution_clean".into(),
                kind: "recent_errors".into(),
                value: e as f64,
            });
        }
        channels.insert("execution_clean".into(), clean);

        // Fixed-order export vector (`0.5` for absent channels; mask marks them).
        let mut vector = [0.5f64; 7];
        let mut mask = [false; 7];
        for (i, name) in CHANNEL_ORDER.iter().enumerate() {
            if let Some(ch) = channels.get(*name) {
                if let Some(v) = ch.value {
                    vector[i] = v;
                    mask[i] = true;
                }
            }
        }

        let estimate = StateEstimate {
            timestamp: chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
            channels,
            vector,
            mask,
            anomalies,
        };
        if self.history.len() >= 1024 {
            self.history.pop_front();
        }
        self.history.push_back(estimate.clone());
        estimate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saturated_cpu() -> StateInputs {
        StateInputs {
            load1: Some(16.0),
            cpu_count: Some(8),
            psi_cpu_some_avg10: Some(90.0),
            ..Default::default()
        }
    }

    #[test]
    fn test_saturated_cpu_channel_and_anomaly() {
        let mut est = StateEstimator::default();
        let out = est.estimate(&saturated_cpu());
        let cpu = &out.channels["cpu_headroom"];
        assert_eq!(cpu.value, Some(0.0));
        // T=0, I=0, F=0.9 (independent PSI stall evidence).
        assert!((cpu.tif[2] - 0.9).abs() < 1e-9);
        assert!(out
            .anomalies
            .iter()
            .any(|a| a.channel == "cpu_headroom" && a.kind == "saturated"));
        assert_eq!(out.vector[0], 0.0);
        assert!(out.mask[0]);
    }

    #[test]
    fn test_absent_reading_is_indeterminate() {
        let mut est = StateEstimator::default();
        let out = est.estimate(&StateInputs::default());
        // No loadavg/PSI/temp → 6 of 7 channels absent (I=1); only the
        // cycle-error counter is always observable.
        assert!(!out.mask[0..6].iter().any(|m| *m));
        assert!(out.mask[6], "execution_clean is observable by definition");
        let cpu = &out.channels["cpu_headroom"];
        assert_eq!(cpu.value, None);
        assert_eq!(cpu.tif[1], 1.0);
        assert_eq!(
            out.anomalies
                .iter()
                .filter(|a| a.kind == "no_reading")
                .count(),
            6
        );
    }

    #[test]
    fn test_thermal_margin_and_throttle_risk() {
        let mut est = StateEstimator::default();
        let out = est.estimate(&StateInputs {
            cpu_temp_c: Some(90.0),
            tjmax_c: 100.0,
            thermal_floor_c: 40.0,
            ..Default::default()
        });
        let th = &out.channels["thermal_margin"];
        assert!((th.value.unwrap() - 10.0 / 60.0).abs() < 1e-9);
        // F = (90−80)/(100−80) = 0.5 (independent threshold source).
        assert!((th.tif[2] - 0.5).abs() < 1e-9);
        assert!(out
            .anomalies
            .iter()
            .any(|a| a.channel == "thermal_margin" && a.kind == "throttle_risk"));
    }

    #[test]
    fn test_execution_errors_channel() {
        let mut est = StateEstimator::default();
        let out = est.estimate(&StateInputs {
            errors_last_cycle: 2,
            ..Default::default()
        });
        let clean = &out.channels["execution_clean"];
        assert_eq!(clean.value, Some(0.0));
        assert!((clean.tif[2] - 0.2).abs() < 1e-9);
        assert!(out
            .anomalies
            .iter()
            .any(|a| a.channel == "execution_clean" && a.kind == "recent_errors"));
    }

    #[test]
    fn test_quantum_allocation_mask() {
        let mut est = StateEstimator::default();
        let with = est.estimate(&StateInputs {
            quantum_allocated: Some(27),
            quantum_capacity: Some(54),
            ..Default::default()
        });
        let q = &with.channels["quantum_allocation"];
        assert!((q.value.unwrap() - 0.5).abs() < 1e-9);
        let without = est.estimate(&StateInputs::default());
        assert!(!without.mask[5]);
        assert_eq!(without.vector[5], 0.5);
    }

    #[test]
    fn test_history_bounded_and_deterministic() {
        let mut est = StateEstimator::default();
        let inputs = saturated_cpu();
        let a = est.estimate(&inputs);
        let b = est.estimate(&inputs);
        assert_eq!(a.vector, b.vector);
        assert_eq!(a.channels, b.channels);
        for _ in 0..1030 {
            est.estimate(&inputs);
        }
        assert_eq!(est.history.len(), 1024);
    }
}

// ---------------------------------------------------------------------------
// Glial layer decision (vagus/glia semantics, rule-based)
// ---------------------------------------------------------------------------

/// Phagocytosis-layer semantics from the i5 glial-vagus bridge, expressed as a
/// pure decision over measured pressure. No spiking dynamics are simulated;
/// the rules mirror the operational meaning (allow/observe/compress/quarantine)
/// and require *persistent* pressure for the stronger layers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GlialLayer {
    Allow,
    Observe,
    Compress,
    Quarantine,
}

impl GlialLayer {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Observe => "observe",
            Self::Compress => "compress",
            Self::Quarantine => "quarantine",
        }
    }
}

/// Decision plus the reason and persistence streak that produced it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlialLayerDecision {
    pub layer: GlialLayer,
    pub reason: String,
    pub pressure: f64,
    pub persistent_streak: u32,
}

/// Tracks persistence of pressure evidence across estimation steps.
#[derive(Debug, Clone, Default)]
pub struct GlialLayerTracker {
    pub streak: u32,
    pub last: Option<GlialLayerDecision>,
}

impl GlialLayerTracker {
    /// Decides the layer from the fused estimate.
    ///
    /// - `pressure` = max(1 − cpu/memory/io headroom, throttle proximity).
    /// - A step counts as evidence when pressure ≥ 0.70 or any anomaly is
    ///   `saturated`/`stalled`/`throttle_risk`.
    /// - `streak >= 3` (persistent, i.e. did not habituate) escalates:
    ///   pressure ≥ 0.85 → quarantine; ≥ 0.70 → compress; else observe.
    /// - Without persistence the layer is allow (low pressure) or observe.
    pub fn decide(&mut self, estimate: &StateEstimate) -> GlialLayerDecision {
        let headroom_min = ["cpu_headroom", "memory_headroom", "io_headroom"]
            .iter()
            .filter_map(|name| estimate.channels.get(*name))
            .filter_map(|c| c.value)
            .fold(1.0f64, f64::min);
        let pressure = clip01(1.0 - headroom_min);
        let flagged = estimate
            .anomalies
            .iter()
            .any(|a| matches!(a.kind.as_str(), "saturated" | "stalled" | "throttle_risk"));
        if pressure >= 0.70 || flagged {
            self.streak = self.streak.saturating_add(1);
        } else {
            self.streak = 0;
        }
        let (layer, reason) = if self.streak >= 3 && pressure >= 0.85 {
            (
                GlialLayer::Quarantine,
                "persistent high pressure (≥0.85, streak≥3)".to_string(),
            )
        } else if self.streak >= 3 && pressure >= 0.70 {
            (
                GlialLayer::Compress,
                "persistent pressure (≥0.70, streak≥3)".to_string(),
            )
        } else if pressure >= 0.70 || flagged {
            (
                GlialLayer::Observe,
                "pressure flagged but not persistent".to_string(),
            )
        } else {
            (GlialLayer::Allow, "pressure below threshold".to_string())
        };
        let decision = GlialLayerDecision {
            layer,
            reason,
            pressure,
            persistent_streak: self.streak,
        };
        self.last = Some(decision.clone());
        decision
    }
}

#[cfg(test)]
mod glial_tests {
    use super::*;

    fn estimate_with_pressure(pressure: f64) -> StateEstimate {
        let mut est = StateEstimator::default();
        // load/cores = pressure on an 8-core box.
        est.estimate(&StateInputs {
            load1: Some(pressure * 8.0),
            cpu_count: Some(8),
            ..Default::default()
        })
    }

    #[test]
    fn test_low_pressure_allows() {
        let mut tracker = GlialLayerTracker::default();
        let d = tracker.decide(&estimate_with_pressure(0.2));
        assert_eq!(d.layer, GlialLayer::Allow);
        assert_eq!(d.persistent_streak, 0);
    }

    #[test]
    fn test_transient_pressure_observes() {
        let mut tracker = GlialLayerTracker::default();
        let d = tracker.decide(&estimate_with_pressure(0.75));
        assert_eq!(d.layer, GlialLayer::Observe);
        assert_eq!(d.persistent_streak, 1);
    }

    #[test]
    fn test_persistent_pressure_compresses_then_quarantines() {
        let mut tracker = GlialLayerTracker::default();
        for _ in 0..3 {
            tracker.decide(&estimate_with_pressure(0.78));
        }
        let d = tracker.decide(&estimate_with_pressure(0.78));
        assert_eq!(d.layer, GlialLayer::Compress);
        for _ in 0..3 {
            tracker.decide(&estimate_with_pressure(0.95));
        }
        let q = tracker.decide(&estimate_with_pressure(0.95));
        assert_eq!(q.layer, GlialLayer::Quarantine);
        assert!(q.pressure >= 0.85);
    }

    #[test]
    fn test_habituation_resets_streak() {
        let mut tracker = GlialLayerTracker::default();
        for _ in 0..4 {
            tracker.decide(&estimate_with_pressure(0.9));
        }
        tracker.decide(&estimate_with_pressure(0.1));
        assert_eq!(tracker.streak, 0);
        let d = tracker.decide(&estimate_with_pressure(0.9));
        assert_eq!(d.layer, GlialLayer::Observe);
    }
}
