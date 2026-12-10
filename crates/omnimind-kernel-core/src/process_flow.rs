// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Process-flow observation — procedural flow channel (technical).
//!
//! Enumerates processes visible in the current PID namespace and computes each
//! one's contribution to CPU, memory and IO telemetry, including an explicit
//! account of processes that exist but cannot be read (hidepid, permissions,
//! short-lived entries). This is the dual-mode observation layer: inside a
//! container it observes the namespace rooted at the container init (PID 1);
//! on bare metal it observes the full host table.
//!
//! No narrative/qualitative claims: outputs are bounded contributions,
//! concentration (Herfindahl index), and a `(T, I, F)` coverage reading.
//! - `T` = readable fraction (observability support)
//! - `F` = top-1 CPU share (independent contention/dominance evidence)
//! - `I` = invisible fraction, or `1.0` while no delta evidence exists
//!
//! The i5 spiking glial-vagus bridge (`spiking_glial_vagus_bridge.py`) is a
//! 9-neuron habituation/sensitization model over memory/swap/thermal/drift; its
//! *inputs* are equivalent to this module's aggregates, but the spiking model
//! itself is not ported here — this layer only measures flow.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

/// Previous per-process counters keyed by PID.
type PrevCounters = BTreeMap<u32, (u64, Option<(u64, u64)>)>;

/// Raw per-process sample from `/proc/<pid>/`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProcessSample {
    pub pid: u32,
    pub comm: String,
    pub state: char,
    pub cpu_ticks: u64,
    pub rss_pages: u64,
    pub threads: u64,
    /// `rchar`/`wchar` (all read/write syscalls) when `/proc/<pid>/io` is readable.
    pub io_bytes: Option<(u64, u64)>,
}

/// Per-process share of the observed telemetry.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FlowContribution {
    pub pid: u32,
    pub comm: String,
    pub cpu_share: f64,
    pub mem_share: f64,
    pub io_share: Option<f64>,
}

/// Per-process informational throughput (Landauer-equivalent bits/s).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProcessBitShare {
    pub pid: u32,
    pub comm: String,
    pub bits_s: f64,
    pub bit_share: f64,
}

/// Aggregate of the physical bit layer over the observed process flow.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProcessBitAggregate {
    /// Total erasure-equivalent bits/s implied by measured package power.
    pub total_bits_s: f64,
    /// Shannon entropy (bits) of the per-process bit-share distribution.
    pub entropy_bits: f64,
    /// Fraction of bits attributed to processes not matching the managed
    /// name heuristic (annotation only: absence of the "omni" token).
    pub foreign_bit_share: f64,
    /// Process spawn+exit rate per second since the previous sample.
    pub churn_per_s: Option<f64>,
    /// Top contributors by bits/s (max 10).
    pub per_process_top: Vec<ProcessBitShare>,
    /// Human-readable statement of the managed-name heuristic used.
    pub managed_heuristic: String,
}

/// PID-namespace context of one observation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NamespaceInfo {
    /// `comm` of PID 1 in this namespace (container init or host init).
    pub pid1_comm: Option<String>,
    pub pid_count: usize,
    pub readable_count: usize,
    pub invisible_count: usize,
    /// Heuristic container detection (`/.dockerenv`, cgroup, `container=`).
    pub container_hint: bool,
}

/// One flow observation with bounded contributions and coverage reading.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProcessFlowSnapshot {
    pub timestamp: String,
    pub namespace: NamespaceInfo,
    /// CPU-share concentration (Herfindahl; sum of squared shares).
    pub cpu_concentration: Option<f64>,
    /// Top contributors ordered by CPU share (max 10; ties by pid).
    pub top: Vec<FlowContribution>,
    /// `[T, I, F]` reading of "flow is observable and distributed".
    pub tif: [f64; 3],
    pub delta_available: bool,
    /// Physical bit-layer aggregate (present only when a total bit flow was
    /// supplied and CPU shares exist).
    #[serde(default)]
    pub bit_flow: Option<ProcessBitAggregate>,
}

/// Observer holding previous counters for delta-based shares.
#[derive(Debug, Clone, Default)]
pub struct ProcessFlowObserver {
    prev: PrevCounters,
    prev_pids: std::collections::BTreeSet<u32>,
    prev_instant: Option<std::time::Instant>,
    pub history: VecDeque<ProcessFlowSnapshot>,
    pub history_cap: usize,
}

impl ProcessFlowObserver {
    pub fn new() -> Self {
        Self {
            prev: BTreeMap::new(),
            prev_pids: std::collections::BTreeSet::new(),
            prev_instant: None,
            history: VecDeque::new(),
            history_cap: 256,
        }
    }

    /// Samples the current namespace and updates the bounded history.
    pub fn sample(&mut self) -> ProcessFlowSnapshot {
        self.sample_with_bits(None)
    }

    /// Samples and, when `total_bits_s` is supplied, derives the per-process
    /// bit layer (erasure-equivalent bits/s shares), entropy, foreign share
    /// and churn.
    pub fn sample_with_bits(&mut self, total_bits_s: Option<f64>) -> ProcessFlowSnapshot {
        let (samples, invisible) = collect_proc_samples();
        let now = std::time::Instant::now();
        let churn = match (self.prev_instant, self.prev_pids.is_empty()) {
            (Some(last), false) => {
                let dt = now.duration_since(last).as_secs_f64();
                if dt > 1e-6 {
                    let current: std::collections::BTreeSet<u32> =
                        samples.iter().map(|s| s.pid).collect();
                    let spawned = current.difference(&self.prev_pids).count();
                    let exited = self.prev_pids.difference(&current).count();
                    Some((spawned + exited) as f64 / dt)
                } else {
                    None
                }
            }
            _ => None,
        };
        let snapshot = fuse_with_bits(&self.prev, &samples, invisible, total_bits_s, churn);
        self.prev = samples
            .iter()
            .map(|s| (s.pid, (s.cpu_ticks, s.io_bytes)))
            .collect();
        self.prev_pids = samples.iter().map(|s| s.pid).collect();
        self.prev_instant = Some(now);
        if self.history.len() >= self.history_cap {
            self.history.pop_front();
        }
        self.history.push_back(snapshot.clone());
        snapshot
    }
}

/// Managed-name heuristic: the process comm contains the `omni` token
/// (case-insensitive). This is an annotation, not an authorization boundary.
pub fn is_managed_comm(comm: &str) -> bool {
    comm.to_ascii_lowercase().contains("omni")
}

/// Shannon entropy (bits) of a share distribution (zero shares ignored).
pub fn bit_entropy_bits(shares: &[f64]) -> f64 {
    -shares
        .iter()
        .filter(|s| **s > 0.0)
        .map(|s| s * s.log2())
        .sum::<f64>()
}

/// Fraction of bits attributed to non-managed names.
pub fn foreign_bit_share(items: &[ProcessBitShare]) -> f64 {
    items
        .iter()
        .filter(|i| !is_managed_comm(&i.comm))
        .map(|i| i.bit_share)
        .sum()
}

/// Parses `/proc/<pid>/stat` content. `comm` may contain spaces and `)`.
pub fn parse_proc_stat(pid: u32, stat: &str) -> Option<ProcessSample> {
    let open = stat.find('(')?;
    let close = stat.rfind(')')?;
    if close <= open {
        return None;
    }
    let comm = stat[open + 1..close].to_string();
    let rest: Vec<&str> = stat[close + 1..].split_whitespace().collect();
    // rest[0] = field 3 (state); field N is rest[N-3].
    let state = rest.first()?.chars().next()?;
    let cpu_ticks = rest.get(11)?.parse::<u64>().ok()? + rest.get(12)?.parse::<u64>().ok()?; // utime + stime
    let threads = rest.get(17)?.parse::<u64>().ok()?; // num_threads (field 20)
    let rss_pages = rest.get(21)?.parse::<u64>().ok()?; // rss (field 24)
    Some(ProcessSample {
        pid,
        comm,
        state,
        cpu_ticks,
        rss_pages,
        threads,
        io_bytes: None,
    })
}

/// Reads `rchar`/`wchar` from `/proc/<pid>/io`; `None` when not readable.
fn read_proc_io(pid: u32) -> Option<(u64, u64)> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/io")).ok()?;
    let (mut rchar, mut wchar) = (None, None);
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("rchar: ") {
            rchar = v.trim().parse::<u64>().ok();
        } else if let Some(v) = line.strip_prefix("wchar: ") {
            wchar = v.trim().parse::<u64>().ok();
        }
    }
    Some((rchar?, wchar?))
}

/// Collects all visible processes; returns `(samples, invisible_count)`.
/// Entries that exist but cannot be parsed (permissions/hidepid/races) are
/// counted as invisible instead of being silently dropped.
pub fn collect_proc_samples() -> (Vec<ProcessSample>, usize) {
    let mut samples = Vec::new();
    let mut invisible = 0usize;
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return (samples, invisible);
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid) = name.to_str().and_then(|s| s.parse::<u32>().ok()) else {
            continue;
        };
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat"));
        let mut sample = match stat.ok().and_then(|text| parse_proc_stat(pid, &text)) {
            Some(s) => s,
            None => {
                invisible += 1;
                continue;
            }
        };
        sample.io_bytes = read_proc_io(pid);
        samples.push(sample);
    }
    (samples, invisible)
}

/// Kernel `container=` hint from PID 1 environment (best-effort, heuristic).
fn container_hint_from_pid1() -> bool {
    if std::path::Path::new("/.dockerenv").exists() {
        return true;
    }
    if let Ok(cgroup) = std::fs::read_to_string("/proc/1/cgroup") {
        let lower = cgroup.to_ascii_lowercase();
        if ["docker", "kubepods", "lxc", "containerd"]
            .iter()
            .any(|k| lower.contains(k))
        {
            return true;
        }
    }
    if let Ok(env) = std::fs::read("/proc/1/environ") {
        if env
            .split(|b| *b == 0)
            .any(|kv| kv.starts_with(b"container="))
        {
            return true;
        }
    }
    false
}

/// Fuses samples with previous counters into shares + coverage reading.
pub fn fuse(
    prev: &PrevCounters,
    samples: &[ProcessSample],
    invisible: usize,
) -> ProcessFlowSnapshot {
    fuse_with_bits(prev, samples, invisible, None, None)
}

/// Full fuse including the optional physical bit layer.
pub fn fuse_with_bits(
    prev: &PrevCounters,
    samples: &[ProcessSample],
    invisible: usize,
    total_bits_s: Option<f64>,
    churn_per_s: Option<f64>,
) -> ProcessFlowSnapshot {
    let total_rss: u64 = samples.iter().map(|s| s.rss_pages).sum();
    let mut cpu_delta_total = 0u64;
    let mut io_delta_total = 0u64;
    let mut per_pid: Vec<(u32, u64, Option<u64>)> = Vec::with_capacity(samples.len());
    for s in samples {
        let (d_cpu, d_io) = match prev.get(&s.pid) {
            Some((last_cpu, last_io)) => {
                let d = s.cpu_ticks.saturating_sub(*last_cpu);
                let dio = match (s.io_bytes, last_io) {
                    (Some((r, w)), Some((lr, lw))) => {
                        Some((r.saturating_sub(*lr)).saturating_add(w.saturating_sub(*lw)))
                    }
                    _ => None,
                };
                (d, dio)
            }
            // New process inside the window: its lifetime counters are not a
            // delta, so it contributes zero to rate shares.
            None => (0, None),
        };
        cpu_delta_total += d_cpu;
        if let Some(io) = d_io {
            io_delta_total += io;
        }
        per_pid.push((s.pid, d_cpu, d_io));
    }
    let delta_available = !prev.is_empty();

    let by_pid: BTreeMap<u32, &ProcessSample> = samples.iter().map(|s| (s.pid, s)).collect();
    let mut contributions: Vec<FlowContribution> = per_pid
        .iter()
        .map(|(pid, d_cpu, d_io)| {
            let s = by_pid[pid];
            FlowContribution {
                pid: *pid,
                comm: s.comm.clone(),
                cpu_share: if cpu_delta_total > 0 {
                    *d_cpu as f64 / cpu_delta_total as f64
                } else {
                    0.0
                },
                mem_share: if total_rss > 0 {
                    s.rss_pages as f64 / total_rss as f64
                } else {
                    0.0
                },
                io_share: d_io.map(|io| {
                    if io_delta_total > 0 {
                        io as f64 / io_delta_total as f64
                    } else {
                        0.0
                    }
                }),
            }
        })
        .collect();
    contributions.sort_by(|a, b| {
        b.cpu_share
            .partial_cmp(&a.cpu_share)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.pid.cmp(&b.pid))
    });

    let cpu_concentration = if cpu_delta_total > 0 {
        Some(
            contributions
                .iter()
                .map(|c| c.cpu_share * c.cpu_share)
                .sum(),
        )
    } else {
        None
    };

    let readable = samples.len();
    let total = readable + invisible;
    let t = if total > 0 {
        readable as f64 / total as f64
    } else {
        0.0
    };
    let f = contributions.first().map(|c| c.cpu_share).unwrap_or(0.0);
    let i = if !delta_available {
        1.0
    } else if total > 0 {
        invisible as f64 / total as f64
    } else {
        1.0
    };

    let pid1_comm = samples.iter().find(|s| s.pid == 1).map(|s| s.comm.clone());

    let bit_flow = total_bits_s.and_then(|total_bits| {
        if !(total_bits.is_finite() && total_bits >= 0.0) || cpu_delta_total == 0 {
            return None;
        }
        let items: Vec<ProcessBitShare> = contributions
            .iter()
            .filter(|c| c.cpu_share > 0.0)
            .map(|c| ProcessBitShare {
                pid: c.pid,
                comm: c.comm.clone(),
                bits_s: c.cpu_share * total_bits,
                bit_share: c.cpu_share,
            })
            .collect();
        let shares: Vec<f64> = items.iter().map(|i| i.bit_share).collect();
        let mut top_items = items.clone();
        top_items.sort_by(|a, b| {
            b.bits_s
                .partial_cmp(&a.bits_s)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.pid.cmp(&b.pid))
        });
        top_items.truncate(10);
        Some(ProcessBitAggregate {
            total_bits_s: total_bits,
            entropy_bits: bit_entropy_bits(&shares),
            foreign_bit_share: foreign_bit_share(&items),
            churn_per_s,
            per_process_top: top_items,
            managed_heuristic: "comm contains 'omni' (case-insensitive)".to_string(),
        })
    });

    ProcessFlowSnapshot {
        timestamp: chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
        namespace: NamespaceInfo {
            pid1_comm,
            pid_count: total,
            readable_count: readable,
            invisible_count: invisible,
            container_hint: container_hint_from_pid1(),
        },
        cpu_concentration,
        top: contributions.into_iter().take(10).collect(),
        tif: [t, i, f],
        delta_available,
        bit_flow,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_stat_with_spaces_in_comm() {
        let line = "4242 (my proc) S 1 4242 4242 0 -1 4194560 100 0 0 0 7 3 0 0 20 0 5 0 12345 100000 500 18446744073709551615";
        let s = parse_proc_stat(4242, line).unwrap();
        assert_eq!(s.comm, "my proc");
        assert_eq!(s.state, 'S');
        assert_eq!(s.cpu_ticks, 10); // 7 + 3
        assert_eq!(s.threads, 5);
        assert_eq!(s.rss_pages, 500);
    }

    #[test]
    fn test_shares_and_concentration() {
        let samples = vec![
            ProcessSample {
                pid: 10,
                comm: "a".into(),
                state: 'R',
                cpu_ticks: 100,
                rss_pages: 100,
                threads: 1,
                io_bytes: Some((1000, 0)),
            },
            ProcessSample {
                pid: 20,
                comm: "b".into(),
                state: 'S',
                cpu_ticks: 50,
                rss_pages: 300,
                threads: 1,
                io_bytes: Some((0, 1000)),
            },
        ];
        let prev = BTreeMap::from([
            (10u32, (60u64, Some((0u64, 0u64)))),
            (20u32, (30u64, Some((0u64, 0u64)))),
        ]);
        let snap = fuse(&prev, &samples, 0);
        assert!(snap.delta_available);
        assert_eq!(snap.top.len(), 2);
        // CPU deltas: 40 and 20 → shares 2/3 and 1/3.
        assert!((snap.top[0].cpu_share - 2.0 / 3.0).abs() < 1e-9);
        assert!((snap.top[0].mem_share - 0.25).abs() < 1e-9);
        // HHI = (2/3)² + (1/3)² = 5/9.
        assert!((snap.cpu_concentration.unwrap() - 5.0 / 9.0).abs() < 1e-9);
        // T=1 (all readable), I=0, F=2/3.
        assert_eq!(snap.tif[0], 1.0);
        assert_eq!(snap.tif[1], 0.0);
        assert!((snap.tif[2] - 2.0 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn test_first_sample_is_indeterminate_for_deltas() {
        let samples = vec![ProcessSample {
            pid: 1,
            comm: "init".into(),
            state: 'S',
            cpu_ticks: 10,
            rss_pages: 10,
            threads: 1,
            io_bytes: None,
        }];
        let snap = fuse(&BTreeMap::new(), &samples, 2);
        assert!(!snap.delta_available);
        assert_eq!(snap.tif[1], 1.0); // I = 1 without delta evidence
        assert_eq!(snap.tif[0], 1.0 / 3.0); // readable 1 of 3
        assert_eq!(snap.namespace.invisible_count, 2);
    }

    #[test]
    fn test_live_sample_observes_namespace() {
        let mut obs = ProcessFlowObserver::new();
        let snap = obs.sample();
        assert!(snap.namespace.pid_count >= 1);
        assert!(snap.namespace.readable_count >= 1);
        // PID 1 is always present in the namespace view.
        assert!(snap.namespace.pid1_comm.is_some());
        // Second sample provides deltas.
        let snap2 = obs.sample();
        assert!(snap2.delta_available);
        assert_eq!(obs.history.len(), 2);
    }

    #[test]
    fn test_bit_entropy_and_managed_heuristic() {
        assert!((bit_entropy_bits(&[0.5, 0.5]) - 1.0).abs() < 1e-12);
        assert_eq!(bit_entropy_bits(&[1.0]), 0.0);
        assert_eq!(bit_entropy_bits(&[]), 0.0);
        assert!(is_managed_comm("omnimind-sovere"));
        assert!(is_managed_comm("OMNIWORKER"));
        assert!(!is_managed_comm("python3"));
    }

    #[test]
    fn test_fuse_with_bits_shares_and_foreign() {
        let samples = vec![
            ProcessSample {
                pid: 10,
                comm: "omnimind-a".into(),
                state: 'R',
                cpu_ticks: 100,
                rss_pages: 10,
                threads: 1,
                io_bytes: None,
            },
            ProcessSample {
                pid: 20,
                comm: "python3".into(),
                state: 'S',
                cpu_ticks: 50,
                rss_pages: 10,
                threads: 1,
                io_bytes: None,
            },
        ];
        let prev = BTreeMap::from([(10u32, (60u64, None)), (20u32, (30u64, None))]);
        let snap = fuse_with_bits(&prev, &samples, 0, Some(1000.0), Some(1.5));
        let bits = snap.bit_flow.expect("bit aggregate present");
        assert_eq!(bits.total_bits_s, 1000.0);
        assert_eq!(bits.per_process_top.len(), 2);
        assert!((bits.per_process_top[0].bits_s - 2000.0 / 3.0).abs() < 1e-6);
        assert!((bits.foreign_bit_share - 1.0 / 3.0).abs() < 1e-9);
        // H(p) = -(2/3 log2 2/3 + 1/3 log2 1/3) ≈ 0.9183 bits.
        assert!((bits.entropy_bits - 0.9182958340544896).abs() < 1e-9);
        assert_eq!(bits.churn_per_s, Some(1.5));
        // Without a bit total, no aggregate is fabricated.
        let plain = fuse_with_bits(&prev, &samples, 0, None, None);
        assert!(plain.bit_flow.is_none());
    }

    #[test]
    fn test_history_cap() {
        let mut obs = ProcessFlowObserver {
            history_cap: 3,
            ..ProcessFlowObserver::new()
        };
        for _ in 0..5 {
            obs.sample();
        }
        assert_eq!(obs.history.len(), 3);
    }
}
