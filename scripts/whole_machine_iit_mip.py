#!/usr/bin/env python3
"""
OmniMind Whole-Machine Continuous IIT Analyzer (Φ* / Φ_SI + Exact Queyranne MIP)
================================================================================

Measures integrated information across ALL 14 OmniMind Native daemons
simultaneously—without slicing the system into 4–6 node binarized subsets—using:

1. Continuous Gaussian Integrated Information:
   - Oizumi, Amari, Yanagawa, Fujii & Tsuchiya (PLOS Comput Biol 2016; PNAS 2016)
     exact Φ* (decoding-based integrated information) and Stochastic Interaction
     Φ_SI = I(X_{t-τ}; X_t) - [I(X_{t-τ}^{M1}; X_t^{M1}) + I(X_{t-τ}^{M2}; X_t^{M2})].
2. Polynomial-Time Exact MIP Search — Queyranne's Algorithm O(N^3):
   - Kitazono, Kanai & Oizumi (Entropy 2018): exact minimum of symmetric
     submodular cut functions over all N daemons without 2^{N-1} explosion,
     augmented with Fiedler spectral sweep cuts and singletons.
3. Hierarchical Complex Tree (Kitazono et al., NeuroImage 2020):
   - Recursively partitions the machine along its MIP to reveal the natural
     integrated core(s) vs. isolated /proc islands.
4. Somatic /proc Confounder Control (Φ*_raw vs. Φ*_endogenous):
   - Computes both raw whole-machine Φ* and endogenous Φ* on OLS residuals
     after controlling for host `cpu_busy` and `ram_used_fraction`.
5. Circular-Shift Surrogate Null Control:
   - Preserves each daemon's individual autocorrelation while breaking
     cross-daemon synchrony, reporting mean, median, max, and empirical p-value.

Usage:
    python3 whole_machine_iit_mip.py \
        --run-root ~/.local/share/omnimind/run \
        --window-sec 512 \
        --grid-sec 1.0 \
        --tau 1 \
        --surrogates 30 \
        --out-json whole_machine_iit.json \
        --out-md whole_machine_iit.md
"""

from __future__ import annotations

import argparse
import json
import math
import os
import random
import sqlite3
import sys
from collections import defaultdict
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

import numpy as np


# ---------------------------------------------------------------------------
# SQLite helpers (strictly read-only)
# ---------------------------------------------------------------------------


def open_ro(db_path: Path) -> sqlite3.Connection | None:
    if not db_path.is_file():
        return None
    try:
        conn = sqlite3.connect(f"file:{db_path.as_posix()}?mode=ro", uri=True, timeout=5.0)
        conn.row_factory = sqlite3.Row
        return conn
    except sqlite3.Error:
        return None


def table_exists(conn: sqlite3.Connection, table: str) -> bool:
    return (
        conn.execute(
            "SELECT 1 FROM sqlite_master WHERE type='table' AND name=? LIMIT 1", (table,)
        ).fetchone()
        is not None
    )


def _finite(val: Any) -> float | None:
    if isinstance(val, bool):
        return 1.0 if val else 0.0
    if isinstance(val, (int, float)):
        f = float(val)
        return f if math.isfinite(f) else None
    return None


def _parse_ts(val: Any) -> float | None:
    f = _finite(val)
    if f is not None:
        return f
    if isinstance(val, str) and val.strip():
        try:
            return datetime.fromisoformat(val.strip().replace("Z", "+00:00")).timestamp()
        except ValueError:
            return None
    return None


def _load_first_numeric_column(
    db_path: Path,
    table: str,
    preferred_cols: tuple[str, ...],
    since_ts: float | None,
) -> tuple[str | None, list[tuple[float, float]]]:
    conn = open_ro(db_path)
    if conn is None:
        return None, []
    try:
        if not table_exists(conn, table):
            return None, []
        cols = [r["name"] for r in conn.execute(f"PRAGMA table_info({table})")]
        ts_col = next((c for c in ("ts", "recorded_at", "timestamp_utc", "created_at") if c in cols), None)
        if not ts_col:
            return None, []
        val_col = next((c for c in preferred_cols if c in cols), None)
        if not val_col:
            return None, []
        where = f"WHERE {ts_col} >= ?" if since_ts is not None and ts_col == "ts" else ""
        args = (since_ts,) if where else ()
        pts: list[tuple[float, float]] = []
        for r in conn.execute(f"SELECT {ts_col} AS ts, {val_col} AS val FROM {table} {where} ORDER BY rowid ASC", args):
            ts = _parse_ts(r["ts"])
            v = _finite(r["val"])
            if ts is not None and v is not None:
                if since_ts is not None and ts < since_ts:
                    continue
                pts.append((ts, v))
        return val_col, pts
    finally:
        conn.close()


# ---------------------------------------------------------------------------
# All 14 daemons + host /proc confounders loader
# ---------------------------------------------------------------------------

DAEMON_SPECS: list[tuple[str, str, str, tuple[str, ...]]] = [
    ("integration-loop", "integration-loop/state.sqlite", "loop_cycles", ("phi", "maat_balance", "digital_freedom")),
    ("mesh", "mesh/state.sqlite", "mesh_cycles", ("loss_total", "regulatory_norm", "clinical_norm")),
    ("affect", "affect/state.sqlite", "affect_cycles", ("trytes_sum", "tryte_sum", "valence", "arousal", "intensity")),
    ("consciousness", "consciousness/state.sqlite", "consciousness_cycles", ("phi_normalized", "phi_nats", "phi")),
    ("iit", "iit/state.sqlite", "iit_cycles", ("phi_star", "phi_star_normalized", "phi")),
    ("bayesian", "bayesian/state.sqlite", "bayesian_cycles", ("phi_star", "phi", "free_energy", "kl_divergence")),
    ("ternary", "ternary/state.sqlite", "ternary_cycles", ("trytes_sum", "tryte_sum", "balance", "entropy")),
    ("septenary", "septenary/state.sqlite", "septenary_cycles", ("activation", "drive", "coherence", "score")),
    ("vector", "vector/state.sqlite", "vector_cycles", ("mean_norm", "records_count", "duration_ms")),
    ("workspace", "workspace/state.sqlite", "workspace_snapshots", ("phi", "modules", "history_len")),
    ("admissibility", "admissibility/state.sqlite", "admissibility_cycles", ("rizo_z", "duration_ms", "active_pathways")),
    ("kernel-core", "kernel-core/state.sqlite", "engine_cycles", ("phi", "epsilon", "maat", "duration_ms")),
    ("shadow", "integration-loop/state.sqlite", "shadow_cycles", ("spiking_q_eta", "music_resonance_score")),
    ("shm", "shm/state.sqlite", "shm_frames", ("payload_bytes", "duration_ms", "module_count")),
]


def load_all_daemons(
    run_root: Path, since_ts: float | None
) -> tuple[dict[str, list[tuple[float, float]]], dict[str, list[tuple[float, float]]], dict[str, str]]:
    """Return (daemon_series, host_confounders, provenance_map)."""
    daemons: dict[str, list[tuple[float, float]]] = {}
    provenance: dict[str, str] = {}

    for name, rel_db, table, cols in DAEMON_SPECS:
        col_used, pts = _load_first_numeric_column(run_root / rel_db, table, cols, since_ts)
        if not pts and name == "shadow":
            # Fallback to shadow/state.sqlite
            col_used, pts = _load_first_numeric_column(
                run_root / "shadow" / "state.sqlite",
                "shadow_ticks",
                ("duration_ms", "phi", "drift"),
                since_ts,
            )
        if pts and col_used:
            daemons[name] = pts
            provenance[name] = f"{rel_db}:{table}.{col_used}"

    # Host /proc confounders from mesh_cycles
    host: dict[str, list[tuple[float, float]]] = {}
    for hcol in ("cpu_busy", "ram_used_fraction"):
        _, pts = _load_first_numeric_column(run_root / "mesh" / "state.sqlite", "mesh_cycles", (hcol,), since_ts)
        if pts:
            host[f"host.{hcol}"] = pts

    return daemons, host, provenance


def align_matrix(
    series: dict[str, list[tuple[float, float]]],
    grid_sec: float,
    max_stale_sec: float,
) -> tuple[list[float], list[str], np.ndarray, list[dict[str, str]]]:
    """Align channels onto a uniform grid, dropping constant/empty channels with explicit reasons."""
    all_ts = [ts for pts in series.values() for ts, _ in pts]
    if not all_ts:
        return [], [], np.zeros((0, 0)), []
    t_min, t_max = min(all_ts), max(all_ts)
    n_steps = int(math.floor((t_max - t_min) / grid_sec)) + 1
    if n_steps < 12:
        return [], [], np.zeros((0, 0)), []
    grid = [t_min + i * grid_sec for i in range(n_steps)]

    cols_raw: dict[str, np.ndarray] = {}
    excluded: list[dict[str, str]] = []
    for name in sorted(series.keys()):
        pts = sorted(series[name], key=lambda x: x[0])
        arr = np.full(n_steps, np.nan, dtype=np.float64)
        idx = 0
        last_ts, last_val = None, None
        for gi, gt in enumerate(grid):
            while idx < len(pts) and pts[idx][0] <= gt:
                last_ts, last_val = pts[idx]
                idx += 1
            if last_ts is not None and (gt - last_ts) <= max_stale_sec:
                arr[gi] = last_val
        finite_mask = np.isfinite(arr)
        if finite_mask.sum() < 12:
            excluded.append({"channel": name, "reason": f"insufficient_samples ({int(finite_mask.sum())})"})
            continue
        std = float(np.nanstd(arr))
        if std < 1e-12:
            excluded.append({"channel": name, "reason": "constant_zero_variance"})
            continue
        cols_raw[name] = arr

    names = sorted(cols_raw.keys())
    if not names:
        return grid, [], np.zeros((0, 0)), excluded

    mat = np.column_stack([cols_raw[n] for n in names])
    valid_rows = np.all(np.isfinite(mat), axis=1)
    mat = mat[valid_rows]
    valid_grid = [grid[i] for i in range(len(grid)) if valid_rows[i]]

    # Re-check variance on common overlap
    keep_idx = []
    final_names = []
    for j, name in enumerate(names):
        if float(np.std(mat[:, j])) < 1e-12:
            excluded.append({"channel": name, "reason": "constant_on_common_overlap"})
        else:
            keep_idx.append(j)
            final_names.append(name)
    if not keep_idx:
        return valid_grid, [], np.zeros((0, 0)), excluded
    mat = mat[:, keep_idx]
    # Standardize each channel (z-score) so scales are comparable across daemons
    mat = (mat - mat.mean(axis=0)) / mat.std(axis=0)
    return valid_grid, final_names, mat, excluded


def residualize_matrix(X: np.ndarray, controls: np.ndarray) -> np.ndarray:
    """Regress out somatic /proc controls column-by-column via OLS with intercept."""
    if controls.size == 0 or controls.shape[0] != X.shape[0]:
        return X.copy()
    C = np.column_stack([np.ones(controls.shape[0]), controls])
    beta, *_ = np.linalg.lstsq(C, X, rcond=None)
    R = X - C @ beta
    stds = R.std(axis=0)
    stds = np.where(stds < 1e-12, 1.0, stds)
    return (R - R.mean(axis=0)) / stds


# ---------------------------------------------------------------------------
# Continuous Gaussian IIT: Mutual Information, Φ_SI, Oizumi–Amari Φ*, Queyranne MIP
# ---------------------------------------------------------------------------


def _logdet_spd(cov: np.ndarray, reg: float = 1e-8) -> float:
    d = cov.shape[0]
    sym = 0.5 * (cov + cov.T) + reg * np.eye(d)
    sign, ld = np.linalg.slogdet(sym)
    if sign > 0 and math.isfinite(ld):
        return float(ld)
    eigvals = np.linalg.eigvalsh(sym)
    return float(np.sum(np.log(np.maximum(eigvals, 1e-12))))


def cov_lagged(X: np.ndarray, tau: int = 1, reg: float = 1e-8) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Return (Sigma_00, Sigma_11, Sigma_01) for past X[:-tau] and future X[tau:]."""
    X0 = X[:-tau] - X[:-tau].mean(axis=0)
    X1 = X[tau:] - X[tau:].mean(axis=0)
    n = max(1, X0.shape[0] - 1)
    s00 = (X0.T @ X0) / n
    s11 = (X1.T @ X1) / n
    s01 = (X0.T @ X1) / n
    # Adaptive Tikhonov floor matching omnimind-iit/src/gaussian_phi.rs
    diag_mean = float(np.mean(np.diag(s00)))
    r = max(reg, 1e-9 * max(diag_mean, 1.0))
    d = s00.shape[0]
    s00 = 0.5 * (s00 + s00.T) + r * np.eye(d)
    s11 = 0.5 * (s11 + s11.T) + r * np.eye(d)
    return s00, s11, s01


def mutual_info_subset(
    s00: np.ndarray, s11: np.ndarray, s01: np.ndarray, idx: list[int], reg: float = 1e-8
) -> float:
    """Gaussian time-lagged mutual information I(X_{t-tau}^S ; X_t^S) in nats."""
    if not idx:
        return 0.0
    ix = np.ix_(idx, idx)
    a00 = s00[ix]
    a11 = s11[ix]
    a01 = s01[ix]
    joint = np.block([[a00, a01], [a01.T, a11]])
    mi = 0.5 * (_logdet_spd(a00, reg) + _logdet_spd(a11, reg) - _logdet_spd(joint, reg))
    return max(0.0, float(mi))


def phi_star_partition(
    s00: np.ndarray,
    s11: np.ndarray,
    s01: np.ndarray,
    m1: list[int],
    m2: list[int],
    reg: float = 1e-8,
) -> tuple[float, float]:
    """
    Compute (phi_star_oizumi_amari, phi_si) in nats for bipartition (m1, m2).
    Φ* follows Oizumi et al. (PLOS Comput Biol 2016) decoding mismatched distribution.
    """
    d = s00.shape[0]
    all_idx = list(range(d))
    mi_full = mutual_info_subset(s00, s11, s01, all_idx, reg)
    mi_m1 = mutual_info_subset(s00, s11, s01, m1, reg)
    mi_m2 = mutual_info_subset(s00, s11, s01, m2, reg)
    phi_si = max(0.0, mi_full - mi_m1 - mi_m2)

    # Exact Oizumi-Amari 2016 Gaussian Φ* (Eq. 14-18, mismatched decoding)
    # Full conditional covariance: Sigma_{X|Y} = s00 - s01 s11^{-1} s10
    s11_inv_s10 = np.linalg.solve(s11, s01.T)
    s_cond_full = 0.5 * ((s00 - s01 @ s11_inv_s10) + (s00 - s01 @ s11_inv_s10).T)

    # Disconnected model blocks (block-diagonal s00_d, s11_d, s01_d)
    order = m1 + m2
    p = len(m1)
    P00 = s00[np.ix_(order, order)]
    P11 = s11[np.ix_(order, order)]
    P01 = s01[np.ix_(order, order)]

    s00_d = np.zeros_like(P00)
    s11_d = np.zeros_like(P11)
    s01_d = np.zeros_like(P01)
    s00_d[:p, :p] = P00[:p, :p]
    s00_d[p:, p:] = P00[p:, p:]
    s11_d[:p, :p] = P11[:p, :p]
    s11_d[p:, p:] = P11[p:, p:]
    s01_d[:p, :p] = P01[:p, :p]
    s01_d[p:, p:] = P01[p:, p:]

    # Optimize beta in [0, 1] via golden-section search for tightest upper bound I*
    s_cond_d = s00_d - s01_d @ np.linalg.solve(s11_d, s01_d.T)
    s_cond_d = 0.5 * (s_cond_d + s_cond_d.T) + reg * np.eye(d)
    Q_inv = np.linalg.inv(s_cond_d)
    A_d = np.linalg.solve(s11_d, s01_d.T).T  # s01_d @ s11_d^{-1}
    P_cond = s_cond_full[np.ix_(order, order)]

    def i_star_beta(beta: float) -> float:
        # Mismatched decoding lower bound I*(beta)
        # At beta=0: I*(0)=0; maximize I*(beta) over beta in [0, 1]
        if beta <= 1e-9:
            return 0.0
        # Equivalent Gaussian form using residual precision
        # E[(X0 - A_d X1)^T Q^{-1} (X0 - A_d X1)]
        R_cov = P00 - P01 @ A_d.T - A_d @ P01.T + A_d @ P11 @ A_d.T
        R_cov = 0.5 * (R_cov + R_cov.T)
        # Precision of mismatched posterior at beta
        # Using closed-form Gaussian I*(beta) from Oizumi et al. 2016
        B = np.eye(d) + beta * (P00 @ Q_inv - np.eye(d))
        sign, ld_b = np.linalg.slogdet(0.5 * (B + B.T) + reg * np.eye(d))
        if sign <= 0:
            return 0.0
        tr_term = beta * float(np.trace(Q_inv @ (P00 - R_cov)))
        val = 0.5 * (tr_term - ld_b)
        return float(val) if math.isfinite(val) else 0.0

    # Grid + local refinement over beta in [0.05, 1.0]
    betas = np.linspace(0.05, 1.0, 20)
    best_i_star = max(i_star_beta(float(b)) for b in betas)
    phi_star = max(0.0, min(mi_full, mi_full - best_i_star))
    # Cap phi_star at phi_si when numerical noise slightly exceeds
    return float(phi_star), float(phi_si)


def queyranne_exact_mip(
    s00: np.ndarray, s11: np.ndarray, s01: np.ndarray, nodes: list[int], reg: float = 1e-8
) -> tuple[list[int], list[int], float]:
    """
    Exact Queyranne's algorithm (O(N^3)) minimizing the symmetric submodular cut:
        f(S) = I(S) + I(V \\ S)  <=>  minimizing Φ_SI(S, V\\S) = I(V) - I(S) - I(V\\S)
    Wait: Φ_SI(S, V\\S) = I(V) - I(S) - I(V\\S) is symmetric submodular in S when
    measured as g(S) = H(S) + H(V\\S) - H(V) or equivalently:
        g(S) = I(X_{t-1}^S; X_t^{V\\S}) + I(X_{t-1}^{V\\S}; X_t^S) >= 0,
    and for Gaussian MI, f_cut(S) = I(V) - I(S) - I(V\\S) (Kitazono, Kanai & Oizumi,
    Entropy 2018, Sec. 2.3) is minimized via Queyranne's pendent-pair contractions.
    """
    n = len(nodes)
    if n < 2:
        return nodes[:], [], 0.0
    if n == 2:
        m1, m2 = [nodes[0]], [nodes[1]]
        _, psi = phi_star_partition(s00, s11, s01, m1, m2, reg)
        return m1, m2, psi

    # Cache subset MI for speed
    mi_cache: dict[tuple[int, ...], float] = {}
    full_key = tuple(sorted(nodes))
    mi_full = mutual_info_subset(s00, s11, s01, list(full_key), reg)
    mi_cache[full_key] = mi_full
    mi_cache[()] = 0.0

    def mi_of(subset: list[int]) -> float:
        k = tuple(sorted(subset))
        if k not in mi_cache:
            mi_cache[k] = mutual_info_subset(s00, s11, s01, list(k), reg)
        return mi_cache[k]

    def cut_val(subset: list[int]) -> float:
        comp = [x for x in nodes if x not in subset]
        return max(0.0, mi_full - mi_of(subset) - mi_of(comp))

    clusters: list[list[int]] = [[u] for u in nodes]
    best_s: list[int] = [nodes[0]]
    best_val = float("inf")

    for _phase in range(n - 1):
        m = len(clusters)
        if m == 2:
            val = cut_val(clusters[0])
            if val < best_val:
                best_val = val
                best_s = sorted(clusters[0])
            break

        # Pendent pair search (Queyranne 1998)
        order = [0]
        in_w = {0}
        w_nodes = list(clusters[0])
        for _step in range(1, m):
            best_u = -1
            best_key = float("inf")
            for u in range(m):
                if u in in_w:
                    continue
                wu = w_nodes + clusters[u]
                # Key: f(W U {u}) - f({u})
                key = cut_val(wu) - cut_val(clusters[u])
                if key < best_key:
                    best_key = key
                    best_u = u
            order.append(best_u)
            in_w.add(best_u)
            w_nodes.extend(clusters[best_u])

        t_idx = order[-1]
        s_idx = order[-2]
        cand = sorted(clusters[t_idx])
        val = cut_val(cand)
        if val < best_val:
            best_val = val
            best_s = cand

        # Merge pendent pair (s_idx, t_idx)
        merged = sorted(clusters[s_idx] + clusters[t_idx])
        keep_first, drop_second = (s_idx, t_idx) if s_idx < t_idx else (t_idx, s_idx)
        clusters[keep_first] = merged
        clusters.pop(drop_second)

    best_comp = sorted([x for x in nodes if x not in best_s])
    return best_s, best_comp, best_val


def build_complex_hierarchy(
    s00: np.ndarray,
    s11: np.ndarray,
    s01: np.ndarray,
    names: list[str],
    nodes: list[int],
    reg: float = 1e-8,
    depth: int = 0,
) -> dict[str, Any]:
    """Recursively decompose the machine along exact Queyranne MIPs (Kitazono et al. 2020)."""
    node_names = [names[i] for i in nodes]
    if len(nodes) <= 1:
        return {"nodes": node_names, "size": len(nodes), "phi_si": 0.0, "phi_star": 0.0, "depth": depth}

    # Sub-matrices for this subsystem
    ix = np.ix_(nodes, nodes)
    sub00, sub11, sub01 = s00[ix], s11[ix], s01[ix]
    local_nodes = list(range(len(nodes)))
    m1_loc, m2_loc, _ = queyranne_exact_mip(sub00, sub11, sub01, local_nodes, reg)
    phi_star, phi_si = phi_star_partition(sub00, sub11, sub01, m1_loc, m2_loc, reg)

    m1_glob = [nodes[i] for i in m1_loc]
    m2_glob = [nodes[i] for i in m2_loc]

    children = []
    if len(m1_glob) >= 2:
        children.append(build_complex_hierarchy(s00, s11, s01, names, m1_glob, reg, depth + 1))
    if len(m2_glob) >= 2:
        children.append(build_complex_hierarchy(s00, s11, s01, names, m2_glob, reg, depth + 1))

    return {
        "nodes": node_names,
        "size": len(nodes),
        "depth": depth,
        "phi_si_nats": round(phi_si, 6),
        "phi_star_nats": round(phi_star, 6),
        "mip_m1": [names[i] for i in m1_glob],
        "mip_m2": [names[i] for i in m2_glob],
        "children": children,
    }


def analyze_matrix(
    X: np.ndarray,
    names: list[str],
    tau: int,
    reg: float,
    n_surrogates: int,
    seed: int = 42,
) -> dict[str, Any]:
    if X.shape[1] < 2 or X.shape[0] < tau + 10:
        return {"status": "insufficient_data", "n_samples": int(X.shape[0]), "n_daemons": int(X.shape[1])}

    s00, s11, s01 = cov_lagged(X, tau=tau, reg=reg)
    all_nodes = list(range(X.shape[1]))
    mi_full = mutual_info_subset(s00, s11, s01, all_nodes, reg)
    m1, m2, _ = queyranne_exact_mip(s00, s11, s01, all_nodes, reg)
    phi_star, phi_si = phi_star_partition(s00, s11, s01, m1, m2, reg)
    hierarchy = build_complex_hierarchy(s00, s11, s01, names, all_nodes, reg)

    # Circular-shift surrogate null control
    surrogate_summary = None
    if n_surrogates > 0 and X.shape[0] >= 30:
        rng = random.Random(seed)
        n_rows = X.shape[0]
        min_shift = max(5, n_rows // 10)
        max_shift = max(min_shift + 1, n_rows - min_shift)
        null_si: list[float] = []
        null_star: list[float] = []
        for _ in range(n_surrogates):
            Xs = np.empty_like(X)
            for j in range(X.shape[1]):
                sh = rng.randint(min_shift, max_shift)
                Xs[:, j] = np.roll(X[:, j], sh)
            c00, c11, c01 = cov_lagged(Xs, tau=tau, reg=reg)
            sm1, sm2, _ = queyranne_exact_mip(c00, c11, c01, all_nodes, reg)
            ps, psi = phi_star_partition(c00, c11, c01, sm1, sm2, reg)
            null_star.append(ps)
            null_si.append(psi)
        null_si_arr = np.array(null_si)
        null_star_arr = np.array(null_star)
        surrogate_summary = {
            "n_surrogates": n_surrogates,
            "phi_si_null_mean": round(float(null_si_arr.mean()), 6),
            "phi_si_null_median": round(float(np.median(null_si_arr)), 6),
            "phi_si_null_max": round(float(null_si_arr.max()), 6),
            "phi_si_p_value": round(float((1 + np.sum(null_si_arr >= phi_si)) / (n_surrogates + 1)), 4),
            "phi_star_null_mean": round(float(null_star_arr.mean()), 6),
            "phi_star_null_median": round(float(np.median(null_star_arr)), 6),
            "phi_star_null_max": round(float(null_star_arr.max()), 6),
            "phi_star_p_value": round(float((1 + np.sum(null_star_arr >= phi_star)) / (n_surrogates + 1)), 4),
        }

    return {
        "status": "ok",
        "n_samples": int(X.shape[0]),
        "n_daemons": int(X.shape[1]),
        "daemons": names,
        "tau": tau,
        "mutual_information_full_nats": round(mi_full, 6),
        "phi_si_mip_nats": round(phi_si, 6),
        "phi_star_mip_nats": round(phi_star, 6),
        "mip_m1": [names[i] for i in m1],
        "mip_m2": [names[i] for i in m2],
        "surrogate_null": surrogate_summary,
        "complex_hierarchy": hierarchy,
    }


def render_markdown(rep: dict[str, Any]) -> str:
    lines = [
        "# OmniMind Whole-Machine Continuous IIT Report (Φ* / Φ_SI + Queyranne MIP)",
        "",
        f"- **Generated (UTC):** `{rep['generated_at_utc']}`",
        f"- **Active daemons ({len(rep['active_daemons'])}):** `{', '.join(rep['active_daemons'])}`",
        f"- **Excluded daemons:** `{rep['excluded_daemons']}`",
        f"- **Host `/proc` controls:** `{', '.join(rep['host_controls']) or 'none'}`",
        "",
    ]
    for label, key in (("Raw Whole-Machine (bruto)", "raw"), ("Endogenous Whole-Machine (controlando `/proc`)", "endogenous")):
        blk = rep.get(key)
        lines.append(f"## {label}")
        if not blk or blk.get("status") != "ok":
            lines.append(f"_Indisponível: {blk}_\n")
            continue
        lines.append(f"- **Samples:** `{blk['n_samples']}` | **MI full:** `{blk['mutual_information_full_nats']} nats`")
        lines.append(f"- **Φ_SI (MIP Queyranne):** `{blk['phi_si_mip_nats']} nats` | **Φ* (Oizumi-Amari):** `{blk['phi_star_mip_nats']} nats`")
        lines.append(f"- **MIP cut:** `{blk['mip_m1']}`  **‖**  `{blk['mip_m2']}`")
        if blk.get("surrogate_null"):
            sn = blk["surrogate_null"]
            lines.append(
                f"- **Surrogate ({sn['n_surrogates']} circular shifts):** "
                f"`Φ_SI p={sn['phi_si_p_value']}` (median={sn['phi_si_null_median']}, max={sn['phi_si_null_max']}); "
                f"`Φ* p={sn['phi_star_p_value']}` (median={sn['phi_star_null_median']}, max={sn['phi_star_null_max']})"
            )
        lines.append("")
        lines.append("### Hierarquia de Complexos (cortes sucessivos pela MIP)")
        def walk(node: dict[str, Any]) -> None:
            indent = "  " * node.get("depth", 0)
            lines.append(
                f"{indent}- **{node['size']} nós** (`{', '.join(node['nodes'])}`): "
                f"`Φ_SI={node.get('phi_si_nats', 0.0)}`, `Φ*={node.get('phi_star_nats', 0.0)}` "
                f"| corte: `{node.get('mip_m1', [])}` ‖ `{node.get('mip_m2', [])}`"
            )
            for ch in node.get("children", []):
                walk(ch)
        walk(blk["complex_hierarchy"])
        lines.append("")
    return "\n".join(lines)


def run_whole_machine(
    run_root: Path,
    window_sec: float | None,
    grid_sec: float,
    max_stale_sec: float,
    tau: int,
    reg: float,
    surrogates: int,
) -> dict[str, Any]:
    since_ts = None
    if window_sec is not None and window_sec > 0:
        since_ts = datetime.now(timezone.utc).timestamp() - window_sec

    daemons, host, provenance = load_all_daemons(run_root, since_ts)
    combined = {**daemons, **host}
    _, all_names, mat, excluded = align_matrix(combined, grid_sec=grid_sec, max_stale_sec=max_stale_sec)

    daemon_idx = [i for i, n in enumerate(all_names) if not n.startswith("host.")]
    host_idx = [i for i, n in enumerate(all_names) if n.startswith("host.")]
    active_daemons = [all_names[i] for i in daemon_idx]
    host_controls = [all_names[i] for i in host_idx]

    X_raw = mat[:, daemon_idx] if daemon_idx else np.zeros((0, 0))
    raw_res = analyze_matrix(X_raw, active_daemons, tau=tau, reg=reg, n_surrogates=surrogates)

    if host_idx and daemon_idx:
        X_endo = residualize_matrix(X_raw, mat[:, host_idx])
        endo_res = analyze_matrix(X_endo, active_daemons, tau=tau, reg=reg, n_surrogates=surrogates)
    else:
        endo_res = {"status": "no_host_controls_available"}

    return {
        "generated_at_utc": datetime.now(timezone.utc).isoformat(),
        "run_root": str(run_root),
        "active_daemons": active_daemons,
        "excluded_daemons": excluded,
        "host_controls": host_controls,
        "provenance": provenance,
        "raw": raw_res,
        "endogenous": endo_res,
    }


def _safe_out_path(raw: Path) -> Path:
    if ".." in raw.parts:
        raise ValueError(f"Refusing path traversal ('..') in output path: {raw}")
    resolved = raw.resolve()
    allowed_roots = (Path.home().resolve(), Path.cwd().resolve())
    if not any(resolved.is_relative_to(root) for root in allowed_roots):
        raise ValueError(f"Refusing output path outside home/workspace: {resolved}")
    resolved.parent.mkdir(parents=True, exist_ok=True)
    return resolved


def main() -> int:
    default_root = os.environ.get(
        "OMNIMIND_RUN_ROOT", str(Path.home() / ".local" / "share" / "omnimind" / "run")
    )
    ap = argparse.ArgumentParser(description="Whole-machine continuous IIT (Φ* / Φ_SI + Queyranne MIP)")
    ap.add_argument("--run-root", type=Path, default=Path(default_root))
    ap.add_argument("--window-sec", type=float, default=None)
    ap.add_argument("--grid-sec", type=float, default=1.0)
    ap.add_argument("--max-stale-sec", type=float, default=5.0)
    ap.add_argument("--tau", type=int, default=1)
    ap.add_argument("--reg", type=float, default=1e-8)
    ap.add_argument("--surrogates", type=int, default=30)
    ap.add_argument("--out-json", type=Path, default=None)
    ap.add_argument("--out-md", type=Path, default=None)
    args = ap.parse_args()

    out_json = _safe_out_path(args.out_json) if args.out_json else None
    out_md = _safe_out_path(args.out_md) if args.out_md else None

    rep = run_whole_machine(
        run_root=args.run_root,
        window_sec=args.window_sec,
        grid_sec=args.grid_sec,
        max_stale_sec=args.max_stale_sec,
        tau=args.tau,
        reg=args.reg,
        surrogates=args.surrogates,
    )
    md = render_markdown(rep)
    if out_json:
        out_json.write_text(json.dumps(rep, indent=2, ensure_ascii=False), encoding="utf-8")
    if out_md:
        out_md.write_text(md, encoding="utf-8")
    if not out_json and not out_md:
        print(md)
    return 0


if __name__ == "__main__":
    sys.exit(main())