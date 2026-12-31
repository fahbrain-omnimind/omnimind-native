#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Offline IIT 4.0 (PyPhi 2.0, Albantakis et al. 2023 / Mayner, Marshall & Tononi 2026)
empirical inter-daemon analysis for the OmniMind runtime (CPU-only).

Reads aligned scalar time series from active/restored daemon SQLite databases
under ``run_root`` (``state.sqlite`` via read-only URI), filters each daemon to
its canonical physical metric key, aligns trajectories onto a shared timestamp
grid, binarizes against a fixed baseline reference threshold, estimates an
observational TPM posterior via ``pyphi.estimate.estimate_substrate``, reports
TPM state coverage, evaluates ``pyphi.analyze`` and ``substrate.complexes``,
and optionally runs ``phi_posterior`` Monte Carlo uncertainty propagation.
"""

from __future__ import annotations

import argparse
import inspect
import json
import logging
import os
import resource
import sqlite3
import sys
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

import numpy as np

os.environ.setdefault("PYPHI_WELCOME_OFF", "1")
import pyphi  # type: ignore  # noqa: E402
import pyphi.estimate as pyphi_estimate  # type: ignore  # noqa: E402

from path_safety import default_audit_dir

SUPER_CLUSTERS: tuple[tuple[str, tuple[str, ...]], ...] = (
    ("core_loop", ("integration-loop", "kernel-core", "workspace")),
    ("geometry_mesh", ("mesh", "vector", "ternary", "septenary")),
    ("cognition_iit", ("consciousness", "iit", "bayesian", "affect")),
    ("guardian_shadow", ("shadow", "admissibility", "shm")),
)

SUPER_CLUSTERS_5: tuple[tuple[str, tuple[str, ...]], ...] = (
    ("core_loop", ("integration-loop", "kernel-core", "workspace")),
    ("geometry_mesh", ("mesh", "vector", "ternary", "septenary")),
    ("cognition_iit", ("consciousness", "iit", "bayesian")),
    ("affect_dunker", ("affect",)),
    ("guardian_shadow", ("shadow", "admissibility", "shm")),
)

DEFAULT_DAEMON_NODES: tuple[str, ...] = (
    "integration-loop",
    "kernel-core",
    "workspace",
    "mesh",
    "affect",
    "consciousness",
    "iit",
    "bayesian",
)

# Explicit canonical metric key per daemon so multi-metric tables never interleave
# unrelated physical quantities into a single series.
CANONICAL_DAEMON_KEYS: dict[str, str] = {
    "integration-loop": "cycle_summary",
    "kernel-core": "maat",
    "workspace": "workspace.cycle",
    "mesh": "norm_s",
    "vector": "nonzero_trit_ratio",
    "ternary": "tryte_sum",
    "septenary": "thermo_entropy_bits",
    "consciousness": "phi_normalized",
    "iit": "phi_star",
    "bayesian": "phi_star_nats",
    "affect": "tryte_sum",
    "shadow": "mem_used_pct",
    "admissibility": "admissibility.duration_ms",
    "shm": "shm.mem_used_fraction",
}

# Richer per-cycle table metrics discovered in live daemon state.sqlite DBs.
# Format: daemon -> (table_name, ts_col, value_col)
CYCLE_TABLE_METRICS: dict[str, tuple[str, str, str]] = {
    "integration-loop": ("loop_cycles", "ts", "phi"),
    "mesh": ("mesh_cycles", "ts", "norm_s"),
    "vector": ("vector_cycles", "ts", "cosine_us"),
    "ternary": ("ternary_cycles", "ts", "entropy_bits"),
    "septenary": ("septenary_cycles", "ts", "input_signal"),
    "consciousness": ("consciousness_cycles", "ts", "phi_normalized"),
    "iit": ("iit_cycles", "ts", "phi_star"),
    "bayesian": ("bayesian_cycles", "ts", "phi_star_nats"),
    "affect": ("affect_cycles", "ts", "frame28_entropy"),
    "admissibility": ("admissibility_cycles", "ts", "rizo_z"),
}


def _default_base_dir() -> Path:
    env_root = os.environ.get("OMNIMIND_RUN_ROOT")
    if env_root:
        return Path(env_root)
    return Path.home() / ".local" / "share" / "omnimind" / "run"


def _rss_mb() -> float:
    raw = float(resource.getrusage(resource.RUSAGE_SELF).ru_maxrss)
    # macOS reports ru_maxrss in bytes; Linux reports KiB.
    divisor = (1024.0 * 1024.0) if sys.platform == "darwin" else 1024.0
    return raw / divisor


def _read_daemon_metrics(run_root: Path, daemon: str) -> dict[str, Any]:
    path = run_root / daemon / "metrics.json"
    if not path.is_file():
        return {"daemon": daemon, "present": False, "operational": False}
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return {"daemon": daemon, "present": True, "operational": False}
    status = str(data.get("status", "unknown"))
    cycles_ok = int(data.get("cycles_ok", 0) or 0)
    cycles_total = int(data.get("cycles_total", 0) or 0)
    return {
        "daemon": daemon,
        "present": True,
        "status": status,
        "operational": status == "operational",
        "cycles_ok": cycles_ok,
        "cycles_total": cycles_total,
        "ok_ratio": (cycles_ok / cycles_total) if cycles_total > 0 else 0.0,
        "metric_key": CANONICAL_DAEMON_KEYS.get(daemon, "auto"),
    }


def _read_cycle_table_series(
    con: sqlite3.Connection,
    table: str,
    ts_col: str,
    val_col: str,
    limit: int,
) -> tuple[np.ndarray, np.ndarray, str]:
    """Read timestamped numeric series from a daemon's `*_cycles` table."""
    for ident in (table, ts_col, val_col):
        if not ident.isidentifier():
            return np.array([], dtype=float), np.array([], dtype=float), ""
    try:
        rows = con.execute(
            f"SELECT {ts_col}, {val_col} FROM {table} "
            f"WHERE {ts_col} IS NOT NULL AND {val_col} IS NOT NULL "
            f"ORDER BY {ts_col} DESC LIMIT ?",
            (limit,),
        ).fetchall()
    except sqlite3.Error:
        return np.array([], dtype=float), np.array([], dtype=float), ""
    pts = [
        (float(r[0]), float(r[1]))
        for r in reversed(rows)
        if r[0] is not None and r[1] is not None and np.isfinite(float(r[0])) and np.isfinite(float(r[1]))
    ]
    if len(pts) < 4:
        return np.array([], dtype=float), np.array([], dtype=float), ""
    ts_arr = np.asarray([p[0] for p in pts], dtype=float)
    val_arr = np.asarray([p[1] for p in pts], dtype=float)
    if float(np.max(val_arr) - np.min(val_arr)) < 1e-12:
        return np.array([], dtype=float), np.array([], dtype=float), ""
    return ts_arr, val_arr, f"{table}.{val_col}"


def _read_daemon_series(
    run_root: Path,
    daemon: str,
    limit: int = 2048,
    metric_source: str = "auto",
) -> tuple[np.ndarray, np.ndarray, str]:
    """Read timestamped metric series from `<run_root>/<daemon>/state.sqlite`."""
    db_path = run_root / daemon / "state.sqlite"
    if not db_path.is_file():
        return np.array([], dtype=float), np.array([], dtype=float), ""
    try:
        uri = f"{db_path.resolve().as_uri()}?mode=ro"
        con = sqlite3.connect(uri, uri=True, timeout=2.0)
    except sqlite3.Error:
        return np.array([], dtype=float), np.array([], dtype=float), ""
    try:
        if metric_source in ("auto", "cycle_tables") and daemon in CYCLE_TABLE_METRICS:
            table, ts_col, val_col = CYCLE_TABLE_METRICS[daemon]
            ts_arr, val_arr, key_used = _read_cycle_table_series(con, table, ts_col, val_col, limit)
            if ts_arr.size >= 4:
                return ts_arr, val_arr, key_used
            if metric_source == "cycle_tables":
                return np.array([], dtype=float), np.array([], dtype=float), ""

        key = CANONICAL_DAEMON_KEYS.get(daemon)
        rows: list[tuple[Any, Any]] = []
        if key:
            rows = con.execute(
                "SELECT ts, value FROM service_metrics "
                "WHERE key = ? AND ts IS NOT NULL AND value IS NOT NULL "
                "ORDER BY ts DESC LIMIT ?",
                (key, limit),
            ).fetchall()
        if not rows:
            # Fallback to the most frequent non-constant key if canonical key is missing
            key_row = con.execute(
                "SELECT key FROM service_metrics "
                "WHERE ts IS NOT NULL AND value IS NOT NULL "
                "GROUP BY key HAVING MAX(value) > MIN(value) "
                "ORDER BY COUNT(*) DESC LIMIT 1"
            ).fetchone()
            if key_row is not None:
                key = str(key_row[0])
                rows = con.execute(
                    "SELECT ts, value FROM service_metrics "
                    "WHERE key = ? AND ts IS NOT NULL AND value IS NOT NULL "
                    "ORDER BY ts DESC LIMIT ?",
                    (key, limit),
                ).fetchall()
            else:
                key = ""
        pts = [
            (float(r[0]), float(r[1]))
            for r in reversed(rows)
            if r[0] is not None and r[1] is not None and np.isfinite(float(r[0])) and np.isfinite(float(r[1]))
        ]
        if not pts:
            return np.array([], dtype=float), np.array([], dtype=float), key or ""
        ts_arr = np.asarray([p[0] for p in pts], dtype=float)
        val_arr = np.asarray([p[1] for p in pts], dtype=float)
        return ts_arr, val_arr, f"service_metrics.{key}" if key else ""
    except sqlite3.Error:
        return np.array([], dtype=float), np.array([], dtype=float), ""
    finally:
        con.close()


def _align_timestamp_series(
    raw_series: list[tuple[np.ndarray, np.ndarray]],
    window: int,
    bucket_s: float = 1.0,
) -> tuple[np.ndarray, dict[str, Any]]:
    """Align timestamped series onto a common uniform timestamp grid.

    Returns `(aligned_values_matrix, alignment_metadata)` where `aligned_values_matrix`
    has shape `(T, N)` with `T <= window` covering the overlapping time span across nodes,
    and each node also preserves its full baseline statistics for fixed thresholding.
    """
    valid = [(ts, val) for ts, val in raw_series if ts.size >= 4 and val.size >= 4]
    if len(valid) != len(raw_series):
        raise ValueError("One or more nodes have insufficient timestamped samples (< 4)")

    t_start = max(float(ts[0]) for ts, _ in valid)
    t_end = min(float(ts[-1]) for ts, _ in valid)
    if t_end <= t_start:
        raise ValueError(f"No overlapping timestamp range across nodes ({t_start} >= {t_end})")

    # Build a uniform grid ending at t_end with spacing bucket_s, capped to `window` steps
    n_steps = min(int(np.floor((t_end - t_start) / bucket_s)) + 1, window)
    if n_steps < 4:
        raise ValueError(f"Insufficient overlapping buckets (n_steps={n_steps})")
    grid = t_end - np.arange(n_steps - 1, -1, -1, dtype=float) * bucket_s

    aligned_cols = []
    for ts, val in valid:
        # Stepwise causal sample-and-hold (zero-order hold) onto each timestamp bucket
        idx = np.searchsorted(ts, grid, side="right") - 1
        idx = np.clip(idx, 0, len(val) - 1)
        aligned_cols.append(val[idx])

    aligned = np.column_stack(aligned_cols)
    meta = {
        "bucket_s": float(bucket_s),
        "overlap_start_ts": float(grid[0]),
        "overlap_end_ts": float(grid[-1]),
        "overlap_span_s": float(grid[-1] - grid[0]),
        "aligned_steps": int(n_steps),
    }
    return aligned, meta


def _binarize_series(
    aligned: np.ndarray,
    baseline_series: list[np.ndarray],
    threshold_mode: str = "adaptive",
) -> tuple[np.ndarray, list[dict[str, Any]]]:
    """Binarize aligned `(T, N)` matrix using adaptive window or fixed baseline median.

    `threshold_mode="adaptive"` computes the median/mean within the aligned window so
    slow-drifting daemons retain state transitions instead of flattening to all-0/all-1.
    `threshold_mode="fixed"` preserves the full `baseline_series` threshold.
    """
    n = aligned.shape[1]
    bits = np.zeros_like(aligned, dtype=int)
    node_stats: list[dict[str, Any]] = []
    for i in range(n):
        if threshold_mode == "adaptive":
            ref = aligned[:, i]
        else:
            ref = baseline_series[i] if baseline_series[i].size > 0 else aligned[:, i]
        r_min = float(np.min(ref))
        r_max = float(np.max(ref))
        if abs(r_max - r_min) < 1e-12:
            bits[:, i] = 0
            node_stats.append({"threshold": r_min, "constant": True, "ones_fraction": 0.0})
        else:
            thresh = float(np.median(ref))
            col_bits = (aligned[:, i] > thresh).astype(int)
            if col_bits.sum() == 0 or col_bits.sum() == col_bits.size:
                thresh = float(np.mean(ref))
                col_bits = (aligned[:, i] > thresh).astype(int)
            bits[:, i] = col_bits
            node_stats.append({
                "threshold": round(thresh, 6),
                "constant": False,
                "ones_fraction": round(float(np.mean(col_bits)), 4),
            })
    return bits, node_stats


def _binarize_with_fixed_baseline(
    aligned: np.ndarray,
    baseline_series: list[np.ndarray],
) -> tuple[np.ndarray, list[dict[str, Any]]]:
    """Backward-compatible wrapper for fixed-baseline binarization."""
    return _binarize_series(aligned, baseline_series, threshold_mode="fixed")


def _compute_tpm_coverage(bits: np.ndarray) -> dict[str, Any]:
    """Compute empirical state visitation coverage across the 2^N state space."""
    t_len, n = bits.shape
    n_states = 1 << n
    counts = np.zeros(n_states, dtype=np.int64)
    for t in range(t_len - 1):
        s_idx = 0
        for i in range(n):
            if bits[t, i]:
                s_idx |= 1 << i
        counts[s_idx] += 1
    visited = int(np.count_nonzero(counts))
    nonzero_counts = counts[counts > 0]
    return {
        "visited_states": visited,
        "total_states": n_states,
        "coverage_fraction": round(visited / n_states, 6),
        "transitions_observed": int(max(0, t_len - 1)),
        "mean_samples_per_visited": round(float(np.mean(nonzero_counts)), 3) if visited > 0 else 0.0,
        "max_samples_per_state": int(np.max(counts)) if n_states > 0 else 0,
    }


def _build_empirical_substrate(
    run_root: Path,
    mode: str = "superclusters",
    n_daemons: int = 4,
    window: int = 512,
    baseline_limit: int = 2048,
    bucket_s: float = 1.0,
    threshold_mode: str = "adaptive",
    metric_source: str = "auto",
) -> tuple[pyphi.Substrate, Any, tuple[int, ...], dict[str, Any], dict[str, Any], dict[str, Any]]:
    fetch_limit = max(baseline_limit, window + 256)
    if mode == "daemons":
        nodes = DEFAULT_DAEMON_NODES[: max(2, min(n_daemons, len(DEFAULT_DAEMON_NODES)))]
        labels = nodes
        raw_series = []
        summaries: dict[str, Any] = {}
        for d in nodes:
            ts_arr, val_arr, key_used = _read_daemon_series(
                run_root, d, limit=fetch_limit, metric_source=metric_source
            )
            raw_series.append((ts_arr, val_arr))
            info = _read_daemon_metrics(run_root, d)
            info["resolved_key"] = key_used
            info["baseline_samples"] = int(val_arr.size)
            summaries[d] = info
        aligned_vals, align_meta = _align_timestamp_series(raw_series, window=window, bucket_s=bucket_s)
        baseline_vals = [val_arr for _, val_arr in raw_series]
    else:
        clusters = SUPER_CLUSTERS_5 if mode == "superclusters5" else SUPER_CLUSTERS
        labels = tuple(name for name, _ in clusters)
        cluster_series: list[tuple[np.ndarray, np.ndarray]] = []
        summaries = {}
        for cname, members in clusters:
            member_infos = [_read_daemon_metrics(run_root, m) for m in members]
            member_raw = [
                _read_daemon_series(run_root, m, limit=fetch_limit, metric_source=metric_source)
                for m in members
            ]
            valid_raw = [(ts_arr, val_arr) for ts_arr, val_arr, _ in member_raw if ts_arr.size >= 4]
            if not valid_raw:
                raise ValueError(f"Cluster {cname} has no valid timestamped member series")
            c_aligned, _ = _align_timestamp_series(valid_raw, window=fetch_limit, bucket_s=bucket_s)
            # Standardize each member over its baseline before averaging into cluster signal
            z_cols = []
            for j in range(c_aligned.shape[1]):
                col = c_aligned[:, j]
                std = float(np.std(col))
                z_cols.append((col - float(np.mean(col))) / (std if std > 1e-12 else 1.0))
            agg_val = np.mean(np.column_stack(z_cols), axis=1)
            t_end = min(float(ts_arr[-1]) for ts_arr, _ in valid_raw)
            agg_ts = t_end - np.arange(len(agg_val) - 1, -1, -1, dtype=float) * bucket_s
            cluster_series.append((agg_ts, agg_val))
            op_count = sum(1 for info in member_infos if info.get("operational"))
            avg_ok_ratio = float(np.mean([float(info.get("ok_ratio", 0.0)) for info in member_infos]))
            summaries[cname] = {
                "members": member_infos,
                "resolved_keys": {m: k for m, (_, _, k) in zip(members, member_raw)},
                "operational_count": op_count,
                "total_members": len(members),
                "avg_ok_ratio": round(avg_ok_ratio, 4),
                "baseline_samples": int(len(agg_val)),
            }
        aligned_vals, align_meta = _align_timestamp_series(cluster_series, window=window, bucket_s=bucket_s)
        baseline_vals = [val_arr for _, val_arr in cluster_series]

    bits, bin_stats = _binarize_series(aligned_vals, baseline_vals, threshold_mode=threshold_mode)
    coverage = _compute_tpm_coverage(bits)
    align_meta["threshold_mode"] = threshold_mode
    align_meta["metric_source"] = metric_source
    align_meta["binarization"] = dict(zip(labels, bin_stats))

    label_kw = (
        "unit_labels"
        if "unit_labels" in inspect.signature(pyphi_estimate.estimate_substrate).parameters
        else "node_labels"
    )
    posterior = pyphi_estimate.estimate_substrate(
        bits,
        regime="observational",
        prior=0.5,
        **{label_kw: labels},
    )
    substrate = posterior.mean_substrate()
    current_state = tuple(int(bits[-1, i]) for i in range(bits.shape[1]))
    return substrate, posterior, current_state, summaries, coverage, align_meta


def _extract_sia_telemetry(analysis: Any) -> dict[str, Any]:
    """Safely extract System Integrated Information (SIA) and cut telemetry."""
    sia = getattr(analysis, "sia", None)
    if sia is None:
        return {"available": False}
    partition = getattr(sia, "partition", None)
    cut = getattr(sia, "cut", None) or partition
    cause = getattr(sia, "cause", None)
    effect = getattr(sia, "effect", None)
    return {
        "available": True,
        "sia_phi_ibits": float(getattr(sia, "phi", getattr(analysis, "phi", 0.0))),
        "cut": str(cut) if cut is not None else None,
        "cause_state": str(getattr(cause, "state", cause)) if cause is not None else None,
        "effect_state": str(getattr(effect, "state", effect)) if effect is not None else None,
        "partition": str(partition) if partition is not None else None,
    }


def _extract_ces_metrics(analysis: Any, formalism: str) -> tuple[int, int, float, float | None]:
    """Extract distinctions and relations safely from `analysis.ces` (PyPhi 2.0)."""
    ces = getattr(analysis, "ces", None)
    target = ces if ces is not None else analysis
    distinctions_obj = getattr(target, "distinctions", getattr(analysis, "distinctions", None))
    distinctions_count = len(distinctions_obj) if distinctions_obj is not None and hasattr(distinctions_obj, "__len__") else 0

    if formalism == "IIT_3_0":
        return distinctions_count, 0, 0.0, None

    rel_obj = getattr(target, "relations", getattr(analysis, "relations", None))
    num_rel_attr = getattr(rel_obj, "num_relations", None) if rel_obj is not None else None
    if num_rel_attr is not None:
        relations_count = int(num_rel_attr() if callable(num_rel_attr) else num_rel_attr)
    elif rel_obj is not None and hasattr(rel_obj, "__len__"):
        relations_count = len(rel_obj)
    elif rel_obj is not None:
        try:
            relations_count = sum(1 for _ in rel_obj)
        except TypeError:
            relations_count = 0
    else:
        relations_count = 0
    sum_rel_attr = getattr(target, "sum_phi_relations", None)
    if sum_rel_attr is None and rel_obj is not None:
        sum_rel_attr = getattr(rel_obj, "sum_phi", 0.0)
    rel_phi = float(sum_rel_attr() if callable(sum_rel_attr) else (sum_rel_attr or 0.0))

    big_phi_raw = getattr(analysis, "big_phi", None)
    big_phi = float(big_phi_raw) if big_phi_raw is not None else None
    return distinctions_count, relations_count, rel_phi, big_phi


def run_offline_analysis(
    run_root: Path,
    audit_dir: Path,
    formalism: str = "IIT_4_0_2026",
    mode: str = "superclusters",
    n_daemons: int = 4,
    window: int = 512,
    baseline_limit: int = 2048,
    bucket_s: float = 1.0,
    parallel: bool = False,
    progress: bool = False,
    with_complexes: bool = False,
    posterior_samples: int = 0,
    log_file: Path | None = None,
    threshold_mode: str = "adaptive",
    metric_source: str = "auto",
) -> dict[str, Any]:
    pyphi_logger = logging.getLogger("pyphi")
    prev_level = pyphi_logger.level
    added_handlers: list[logging.Handler] = []
    formatter = logging.Formatter("%(asctime)s [%(levelname)s] %(name)s: %(message)s")
    if log_file is not None:
        log_file.parent.mkdir(parents=True, exist_ok=True)
        fh = logging.FileHandler(log_file, mode="a", encoding="utf-8")
        fh.setFormatter(formatter)
        pyphi_logger.addHandler(fh)
        added_handlers.append(fh)
    if progress or log_file is not None:
        pyphi_logger.setLevel(logging.INFO)

    try:
        rss_before_mb = _rss_mb()
        wall_start = time.perf_counter()
        cpu_start = time.process_time()

        substrate, posterior, state, summaries, coverage, align_meta = _build_empirical_substrate(
            run_root,
            mode=mode,
            n_daemons=n_daemons,
            window=window,
            baseline_limit=baseline_limit,
            bucket_s=bucket_s,
            threshold_mode=threshold_mode,
            metric_source=metric_source,
        )
        n_nodes = len(substrate.node_labels)
        if n_nodes >= 7:
            pyphi_logger.warning(
                "High combinatorial cost: nodes=%d (tpm_states=%d) in CPU-only mode",
                n_nodes,
                1 << n_nodes,
            )
        pyphi_logger.info(
            "Starting pyphi.analyze formalism=%s mode=%s nodes=%d tpm_states=%d window=%d coverage=%.4f",
            formalism,
            mode,
            n_nodes,
            1 << n_nodes,
            window,
            coverage["coverage_fraction"],
        )
        analysis = pyphi.analyze(
            substrate,
            state,
            formalism=formalism,
            parallel=parallel,
            progress=progress,
        )

        complexes_data: list[dict[str, Any]] | None = None
        if with_complexes:
            cxs = list(
                substrate.complexes(
                    state,
                    formalism=formalism,
                    parallel=parallel,
                    progress=False,
                )
            )
            complexes_data = []
            for cx in cxs:
                indices = getattr(cx, "node_indices", None)
                if indices is not None:
                    cx_labels = [str(substrate.node_labels[idx]) for idx in indices]
                else:
                    sub = getattr(cx, "subsystem", None)
                    raw_labels = getattr(cx, "node_labels", None) or getattr(sub, "node_labels", None)
                    cx_labels = [str(x) for x in raw_labels] if raw_labels is not None else []
                complexes_data.append({
                    "node_indices": list(indices) if indices is not None else [],
                    "node_labels": cx_labels,
                    "phi": float(getattr(cx, "phi", 0.0)),
                    "is_maximal": bool(getattr(cx, "is_maximal", False)),
                })

        posterior_data: dict[str, Any] | None = None
        if posterior_samples > 0:
            pp = pyphi_estimate.phi_posterior(
                posterior,
                state,
                n_samples=posterior_samples,
                seed=42,
                formalism=formalism,
                parallel=parallel,
                progress=False,
            )
            q_fn = getattr(pp, "quantiles", None)
            q_vals = q_fn((0.05, 0.5, 0.95)) if callable(q_fn) else None
            posterior_data = {
                "n_samples": int(posterior_samples),
                "p_positive": float(getattr(pp, "p_positive", 0.0)),
                "p_unreachable": float(getattr(pp, "p_unreachable", 0.0)),
                "quantiles_05_50_95": [float(v) for v in q_vals] if q_vals is not None else None,
            }

        wall_time_s = time.perf_counter() - wall_start
        cpu_time_s = time.process_time() - cpu_start
        peak_rss_mb = _rss_mb()
        pyphi_logger.info(
            "Completed pyphi.analyze wall_time_s=%.4f cpu_time_s=%.4f peak_rss_mb=%.2f",
            wall_time_s,
            cpu_time_s,
            peak_rss_mb,
        )
    finally:
        for h in added_handlers:
            pyphi_logger.removeHandler(h)
            h.close()
        pyphi_logger.setLevel(prev_level)

    ts = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    distinctions_count, relations_count, rel_phi, big_phi = _extract_ces_metrics(analysis, formalism)
    sia_telemetry = _extract_sia_telemetry(analysis)
    unit = "bits" if formalism == "IIT_3_0" else "ibits"
    resource_telemetry = {
        "n_nodes": len(substrate.node_labels),
        "tpm_states": 1 << len(substrate.node_labels),
        "window": int(window),
        "baseline_limit": int(baseline_limit),
        "bucket_s": float(bucket_s),
        "threshold_mode": threshold_mode,
        "metric_source": metric_source,
        "parallel": bool(parallel),
        "cpu_count": os.cpu_count(),
        "wall_time_s": round(wall_time_s, 4),
        "cpu_time_s": round(cpu_time_s, 4),
        "rss_before_mb": round(rss_before_mb, 2),
        "peak_rss_mb": round(peak_rss_mb, 2),
    }

    result: dict[str, Any] = {
        "timestamp_utc": ts,
        "metric_id": f"iit4_pyphi_{formalism.lower()}_empirical_tpm_v3",
        "formalism": formalism,
        "unit": unit,
        "pyphi_version": str(getattr(pyphi, "__version__", "unknown")),
        "run_root": str(run_root),
        "mode": mode,
        "node_labels": list(substrate.node_labels),
        "state": list(state),
        "transitions_observed": int(coverage["transitions_observed"]),
        "varphi_s_ibits": float(analysis.phi),
        "big_phi_ibits": big_phi,
        "distinctions_count": int(distinctions_count),
        "relations_count": int(relations_count),
        "relations_sum_phi_ibits": rel_phi,
        "tpm_coverage": coverage,
        "alignment_meta": align_meta,
        "sia_telemetry": sia_telemetry,
        "complexes": complexes_data,
        "phi_posterior": posterior_data,
        "resource_telemetry": resource_telemetry,
        "log_file": str(log_file) if log_file is not None else None,
        "nodes_summary": summaries,
        "scope_note": (
            "Offline CPU-only IIT 4.0 observational TPM posterior analysis over timestamp-aligned "
            "daemon SQLite DBs with fixed baseline thresholding (Albantakis et al. 2023; Mayner et al. 2026)."
        ),
    }

    allowed_roots = (
        Path(tempfile.gettempdir()).resolve(),
        Path.cwd().resolve(),
        (Path.home() / ".local" / "share" / "omnimind").resolve(),
    )
    safe_audit = audit_dir.resolve()
    if not any(safe_audit == r or safe_audit.is_relative_to(r) for r in allowed_roots):
        raise ValueError(f"audit_dir outside allowed roots: {safe_audit}")
    safe_audit.mkdir(parents=True, exist_ok=True)
    os.chmod(safe_audit, 0o700)

    json_path = safe_audit / f"iit4_mesh_{ts}.json"
    md_path = safe_audit / f"iit4_mesh_{ts}.md"
    json_path.write_text(json.dumps(result, indent=2), encoding="utf-8")
    os.chmod(json_path, 0o600)

    lines = [
        f"# IIT 4.0 Offline Empirical Analysis — {ts}",
        "",
        f"- **PyPhi**: `{result['pyphi_version']}` | **Formalism**: `{formalism}` | **Unit**: `{unit}`",
        f"- **Run root**: `{run_root}` | **Mode**: `{mode}` | **Transitions**: `{coverage['transitions_observed']}`",
        f"- **State**: `{result['state']}` over `{result['node_labels']}`",
        f"- **TPM Coverage**: `{coverage['visited_states']}/{coverage['total_states']}` (`{coverage['coverage_fraction']:.2%}`, mean `{coverage['mean_samples_per_visited']}` samples/visited)",
        f"- **System Integrated Information (varphi_s)**: `{result['varphi_s_ibits']:.6f} {unit}`",
        f"- **Structure Integrated Information (Phi)**: `{result['big_phi_ibits']}`",
        f"- **Distinctions**: `{distinctions_count}` | **Relations**: `{relations_count}` (sum(phi)=`{rel_phi:.6f} {unit}`)",
        f"- **Cost Telemetry**: `wall={resource_telemetry['wall_time_s']}s` | `cpu={resource_telemetry['cpu_time_s']}s` | `peak_rss={resource_telemetry['peak_rss_mb']} MB` | `tpm_states={resource_telemetry['tpm_states']}`",
        f"- **SIA Cut**: `{sia_telemetry.get('cut')}`",
    ]
    if complexes_data is not None:
        lines.append(f"- **Exclusion Complexes (`substrate.complexes`)**: `{len(complexes_data)}` found")
    md_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    os.chmod(md_path, 0o600)

    result["json_report"] = str(json_path)
    result["md_report"] = str(md_path)
    return result


def main() -> int:
    parser = argparse.ArgumentParser(description="Offline CPU-only IIT 4.0 VM daemon empirical analysis")
    parser.add_argument("--run-root", type=Path, default=_default_base_dir())
    parser.add_argument("--audit-dir", type=Path, default=default_audit_dir())
    parser.add_argument("--formalism", choices=("IIT_4_0_2026", "IIT_4_0_2023", "IIT_3_0"), default="IIT_4_0_2026")
    parser.add_argument("--mode", choices=("superclusters", "superclusters5", "daemons"), default="superclusters")
    parser.add_argument("--n-daemons", type=int, default=4)
    parser.add_argument("--window", type=int, default=512)
    parser.add_argument("--baseline-limit", type=int, default=2048)
    parser.add_argument("--bucket-s", type=float, default=1.0)
    parser.add_argument("--threshold-mode", choices=("adaptive", "fixed"), default="adaptive")
    parser.add_argument("--metric-source", choices=("auto", "cycle_tables", "service_metrics"), default="auto")
    parser.add_argument("--parallel", action="store_true")
    parser.add_argument("--progress", action="store_true")
    parser.add_argument("--with-complexes", action="store_true")
    parser.add_argument("--posterior-samples", type=int, default=0)
    parser.add_argument("--log-file", type=Path, default=None)
    args = parser.parse_args()

    res = run_offline_analysis(
        args.run_root,
        args.audit_dir,
        formalism=args.formalism,
        mode=args.mode,
        n_daemons=args.n_daemons,
        window=args.window,
        baseline_limit=args.baseline_limit,
        bucket_s=args.bucket_s,
        parallel=args.parallel,
        progress=args.progress,
        with_complexes=args.with_complexes,
        posterior_samples=args.posterior_samples,
        log_file=args.log_file,
        threshold_mode=args.threshold_mode,
        metric_source=args.metric_source,
    )
    print(json.dumps({
        "ok": True,
        "pyphi_version": res["pyphi_version"],
        "formalism": res["formalism"],
        "mode": res["mode"],
        "unit": res["unit"],
        "transitions_observed": res["transitions_observed"],
        "state": res["state"],
        "varphi_s_ibits": res["varphi_s_ibits"],
        "big_phi_ibits": res["big_phi_ibits"],
        "distinctions_count": res["distinctions_count"],
        "relations_count": res["relations_count"],
        "relations_sum_phi_ibits": res["relations_sum_phi_ibits"],
        "tpm_coverage": res["tpm_coverage"],
        "complexes": res["complexes"],
        "phi_posterior": res["phi_posterior"],
        "resource_telemetry": res["resource_telemetry"],
        "json_report": res["json_report"],
        "md_report": res["md_report"],
    }, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
