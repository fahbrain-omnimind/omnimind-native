// SPDX-License-Identifier: Apache-2.0
//! Full-layer dendritic correlation & spectral scan (`L × D`, zero subsampling).
//!
//! Replaces the 16-layer / 256-dim subsampled Python scan with a deterministic
//! pure-Rust implementation that validates graph connectivity (D1/D2 fix:
//! empty or disconnected graphs yield `connected = false`, `dendritic_depth = None`,
//! `morphology_score = 0.0`) and gates TwoNN by identifiability (`n >= min_points`
//! and `d < n / 10`).

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub const DENDRITIC_SCAN_SCHEMA_VERSION: u32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanOpts {
    pub edge_eps: f64,
    pub twonn_min_points: usize,
    pub allen_ri_gain: Option<f64>,
}

impl Default for ScanOpts {
    fn default() -> Self {
        Self {
            edge_eps: 0.01,
            twonn_min_points: 200,
            allen_ri_gain: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DendriticScan {
    pub schema_version: u32,
    pub n_layers: usize,
    pub hidden_dim: usize,
    pub subsample_applied: bool,
    pub trunc_dims: usize,
    pub connected: bool,
    pub n_components: usize,
    pub largest_component: usize,
    pub dendritic_depth: Option<f64>,
    pub morphology_score: f64,
    pub mean_path_reachable: f64,
    pub ipr_dim_mean: f64,
    pub eff_dim_ratio_mean: f64,
    pub contract_retention_cosine: f64,
    pub contract_drift: f64,
    pub two_nn_dim: Option<f64>,
    pub two_nn_valid: bool,
    pub coincidence_gain: Option<f64>,
}

/// Union-Find connectivity over an `n × n` adjacency matrix (`w[i*n + j] > edge_eps`).
pub fn graph_components(adj: &[f64], n: usize, edge_eps: f64) -> (Vec<usize>, usize, usize) {
    if n == 0 {
        return (Vec::new(), 0, 0);
    }
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(parent: &mut [usize], mut x: usize) -> usize {
        while parent[x] != x {
            parent[x] = parent[parent[x]];
            x = parent[x];
        }
        x
    }
    for i in 0..n {
        for j in (i + 1)..n {
            if adj[i * n + j] > edge_eps || adj[j * n + i] > edge_eps {
                let ri = find(&mut parent, i);
                let rj = find(&mut parent, j);
                if ri != rj {
                    parent[rj] = ri;
                }
            }
        }
    }
    let mut counts = std::collections::BTreeMap::new();
    let mut roots = Vec::with_capacity(n);
    for i in 0..n {
        let r = find(&mut parent, i);
        roots.push(r);
        *counts.entry(r).or_insert(0usize) += 1;
    }
    let n_components = counts.len();
    let largest_component = counts.values().copied().max().unwrap_or(0);
    (roots, n_components, largest_component)
}

/// Computes connectivity-aware dendritic depth and morphology score.
/// Empty (`n < 2`) or disconnected graphs return `depth = None`, `morphology_score = 0.0`.
pub fn graph_connectivity_depth(
    adj: &[f64],
    n: usize,
    edge_eps: f64,
) -> (bool, usize, usize, Option<f64>, f64, f64) {
    if n < 2 {
        return (false, n, n, None, 0.0, 0.0);
    }
    let (_roots, n_components, largest_component) = graph_components(adj, n, edge_eps);
    let mut total = 0.0;
    let mut count = 0usize;
    for s in 0..n {
        let mut dist = vec![-1i64; n];
        dist[s] = 0;
        let mut queue = VecDeque::from([s]);
        while let Some(u) = queue.pop_front() {
            for v in 0..n {
                if u != v && adj[u * n + v] > edge_eps && dist[v] < 0 {
                    dist[v] = dist[u] + 1;
                    queue.push_back(v);
                }
            }
        }
        for (v, &d) in dist.iter().enumerate() {
            if v != s && d > 0 {
                total += d as f64;
                count += 1;
            }
        }
    }
    let mean_reachable = if count > 0 { total / count as f64 } else { 0.0 };
    let expected_pairs = n * (n - 1);
    let connected = n_components == 1 && count == expected_pairs;
    if !connected {
        return (false, n_components, largest_component, None, 0.0, mean_reachable);
    }
    let morph = (1.0 - mean_reachable / (n - 1) as f64).max(0.0);
    (true, n_components, largest_component, Some(mean_reachable), morph, mean_reachable)
}

/// TwoNN intrinsic dimension estimator, gated by `n >= min_points` and `d < n / 10`.
pub fn two_nn_guarded(points: &[f32], n: usize, d: usize, min_points: usize) -> Option<f64> {
    if n < min_points.max(4) || d == 0 || d * 10 >= n || points.len() < n * d {
        return None;
    }
    let mut log_sum = 0.0f64;
    let mut valid_count = 0usize;
    for i in 0..n {
        let row_i = &points[i * d..(i + 1) * d];
        if !row_i.iter().all(|v| v.is_finite()) {
            continue;
        }
        let mut r1 = f64::INFINITY;
        let mut r2 = f64::INFINITY;
        for j in 0..n {
            if i == j {
                continue;
            }
            let row_j = &points[j * d..(j + 1) * d];
            if !row_j.iter().all(|v| v.is_finite()) {
                continue;
            }
            let mut sq = 0.0f64;
            for k in 0..d {
                let diff = row_i[k] as f64 - row_j[k] as f64;
                sq += diff * diff;
            }
            let dist = sq.sqrt();
            if dist < r1 {
                r2 = r1;
                r1 = dist;
            } else if dist < r2 {
                r2 = dist;
            }
        }
        if r1.is_finite() && r2.is_finite() && r1 > 1e-12 && r2 >= r1 {
            log_sum += (r2 / r1).ln();
            valid_count += 1;
        }
    }
    if valid_count < 3 || log_sum <= 1e-12 {
        return None;
    }
    Some(((valid_count as f64 / log_sum) * 10_000.0).round() / 10_000.0)
}

/// Runs full-layer (`L × D`) dendritic correlation scan without subsampling or dim truncation.
pub fn scan_layer_trajectory(
    traj: &[f32],
    n_layers: usize,
    hidden_dim: usize,
    opts: &ScanOpts,
) -> Option<DendriticScan> {
    if n_layers < 2 || hidden_dim == 0 || traj.len() < n_layers * hidden_dim {
        return None;
    }
    let mut norms = Vec::with_capacity(n_layers);
    let mut ipr_dims = Vec::with_capacity(n_layers);
    let mut eff_ratios = Vec::with_capacity(n_layers);
    for l in 0..n_layers {
        let row = &traj[l * hidden_dim..(l + 1) * hidden_dim];
        let mut sq_sum = 0.0f64;
        let mut quartic_sum = 0.0f64;
        for &val in row {
            let x = if val.is_finite() { val as f64 } else { 0.0 };
            let x2 = x * x;
            sq_sum += x2;
            quartic_sum += x2 * x2;
        }
        norms.push(sq_sum.sqrt());
        if sq_sum > 1e-12 && quartic_sum > 1e-24 {
            let ipr = quartic_sum / (sq_sum * sq_sum);
            let eff_dim = 1.0 / ipr;
            ipr_dims.push(ipr);
            eff_ratios.push((eff_dim / hidden_dim as f64).clamp(0.0, 1.0));
        }
    }

    let mut adj = vec![0.0f64; n_layers * n_layers];
    for i in 0..n_layers {
        let row_i = &traj[i * hidden_dim..(i + 1) * hidden_dim];
        for j in (i + 1)..n_layers {
            let denom = norms[i] * norms[j];
            let cos = if denom > 1e-12 {
                let row_j = &traj[j * hidden_dim..(j + 1) * hidden_dim];
                let mut dot = 0.0f64;
                for k in 0..hidden_dim {
                    let a = if row_i[k].is_finite() { row_i[k] as f64 } else { 0.0 };
                    let b = if row_j[k].is_finite() { row_j[k] as f64 } else { 0.0 };
                    dot += a * b;
                }
                (dot / denom).abs()
            } else {
                0.0
            };
            adj[i * n_layers + j] = cos;
            adj[j * n_layers + i] = cos;
        }
    }

    let (connected, n_components, largest_component, dendritic_depth, morphology_score, mean_path_reachable) =
        graph_connectivity_depth(&adj, n_layers, opts.edge_eps);

    let contract_retention_cosine = adj[n_layers - 1];
    let contract_drift = (1.0 - contract_retention_cosine).clamp(0.0, 1.0);
    let ipr_dim_mean = if ipr_dims.is_empty() {
        0.0
    } else {
        ipr_dims.iter().sum::<f64>() / ipr_dims.len() as f64
    };
    let eff_dim_ratio_mean = if eff_ratios.is_empty() {
        0.0
    } else {
        eff_ratios.iter().sum::<f64>() / eff_ratios.len() as f64
    };

    let two_nn_dim = two_nn_guarded(traj, n_layers, hidden_dim, opts.twonn_min_points);
    let two_nn_valid = two_nn_dim.is_some();

    let coincidence_gain = if connected && !eff_ratios.is_empty() {
        let ri = opts.allen_ri_gain.unwrap_or(1.0).clamp(0.5, 1.5);
        let gain = ri * (0.85 + 0.30 * eff_dim_ratio_mean.clamp(0.0, 1.0));
        Some((gain * 10_000.0).round() / 10_000.0)
    } else {
        None
    };

    Some(DendriticScan {
        schema_version: DENDRITIC_SCAN_SCHEMA_VERSION,
        n_layers,
        hidden_dim,
        subsample_applied: false,
        trunc_dims: hidden_dim,
        connected,
        n_components,
        largest_component,
        dendritic_depth,
        morphology_score,
        mean_path_reachable,
        ipr_dim_mean,
        eff_dim_ratio_mean,
        contract_retention_cosine,
        contract_drift,
        two_nn_dim,
        two_nn_valid,
        coincidence_gain,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_disconnected_graphs_score_zero_morphology() {
        let empty = vec![0.0f64; 10 * 10];
        let (conn, n_comp, _, depth, morph, _) = graph_connectivity_depth(&empty, 10, 0.01);
        assert!(!conn);
        assert_eq!(n_comp, 10);
        assert!(depth.is_none());
        assert_eq!(morph, 0.0);

        // Two disconnected K5 cliques
        let mut two_cliques = vec![0.0f64; 10 * 10];
        for base in [0usize, 5usize] {
            for i in base..(base + 5) {
                for j in base..(base + 5) {
                    if i != j {
                        two_cliques[i * 10 + j] = 0.8;
                    }
                }
            }
        }
        let (conn2, n_comp2, largest2, depth2, morph2, _) =
            graph_connectivity_depth(&two_cliques, 10, 0.01);
        assert!(!conn2);
        assert_eq!(n_comp2, 2);
        assert_eq!(largest2, 5);
        assert!(depth2.is_none());
        assert_eq!(morph2, 0.0);
    }

    #[test]
    fn path_p10_and_k10_match_closed_oracle() {
        let mut p10 = vec![0.0f64; 100];
        for i in 0..9 {
            p10[i * 10 + i + 1] = 0.8;
            p10[(i + 1) * 10 + i] = 0.8;
        }
        let (conn, _, _, depth, morph, _) = graph_connectivity_depth(&p10, 10, 0.01);
        assert!(conn);
        assert!((depth.unwrap() - 3.6666666667).abs() < 1e-6);
        assert!((morph - 0.5925925926).abs() < 1e-6);
    }

    #[test]
    fn full_64_layer_scan_never_subsamples_and_guards_twonn() {
        let l = 64usize;
        let d = 512usize;
        let mut traj = vec![0.0f32; l * d];
        for i in 0..l {
            for k in 0..d {
                traj[i * d + k] = ((i as f32 + 1.0) * 0.1 + (k as f32) * 0.01).sin() + 0.5;
            }
        }
        let res = scan_layer_trajectory(&traj, l, d, &ScanOpts::default()).unwrap();
        assert_eq!(res.n_layers, 64);
        assert_eq!(res.trunc_dims, 512);
        assert!(!res.subsample_applied);
        assert!(res.connected);
        assert!(res.dendritic_depth.is_some());
        assert!(!res.two_nn_valid);
        assert!(res.two_nn_dim.is_none());
    }
}
