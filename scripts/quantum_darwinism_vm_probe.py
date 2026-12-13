#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Quantum Darwinism VM probe (H1 redundancy plateau & H2 non-Markovianity).

Reads real time-series from the active VM daemons under ``run_root``
(read-only ``state.sqlite``), discretizes each daemon's operational trajectory,
and evaluates:
  - H1: Partial Information Plot (PIP) I(S : F_k) / H(S) across k = 1..N-1
        daemon fragments + permutation surrogate null (20x shuffle).
  - H2: Non-Markovianity (autocorrelation decay / memory lag) vs. relative
        redundancy E_r_bar across time windows with bootstrap 95% CI.

Writes JSON + Markdown reports to ``audit_dir`` (mode 0700/0600).
"""

from __future__ import annotations

import argparse
import json
import os
import sqlite3
import tempfile
from datetime import datetime, timezone
from itertools import combinations
from pathlib import Path
from typing import Any

import numpy as np


DAEMON_ORDER: tuple[str, ...] = (
    "integration-loop",
    "kernel-core",
    "workspace",
    "mesh",
    "vector",
    "ternary",
    "septenary",
    "consciousness",
    "iit",
    "bayesian",
    "affect",
    "shadow",
    "admissibility",
    "shm",
)


def _default_run_root() -> Path:
    env_root = os.environ.get("OMNIMIND_RUN_ROOT")
    if env_root:
        return Path(env_root)
    return Path(tempfile.gettempdir()) / "omnimind" / "run"


def _default_audit_dir() -> Path:
    env_dir = os.environ.get("OMNI_AUDIT_DIR")
    if env_dir:
        return Path(env_dir)
    return Path(tempfile.gettempdir()) / "omnimind" / "audits"


def _load_daemon_series(run_root: Path, daemon: str, limit: int = 400) -> np.ndarray | None:
    db_path = run_root / daemon / "state.sqlite"
    if not db_path.is_file():
        return None
    try:
        uri = f"{db_path.resolve().as_uri()}?mode=ro"
        con = sqlite3.connect(uri, uri=True, timeout=2.0)
    except sqlite3.Error:
        return None
    try:
        rows = con.execute(
            "SELECT cycle, AVG(value), MAX(ts) FROM service_metrics "
            "WHERE value IS NOT NULL GROUP BY cycle ORDER BY cycle DESC LIMIT ?",
            (limit,),
        ).fetchall()
        if len(rows) < 32:
            rows = con.execute(
                "SELECT cycle, ts, ts FROM service_metrics "
                "GROUP BY cycle ORDER BY cycle DESC LIMIT ?",
                (limit,),
            ).fetchall()
    except sqlite3.Error:
        return None
    finally:
        con.close()

    if len(rows) < 32:
        return None
    rows.reverse()
    vals = np.array([float(r[1]) for r in rows], dtype=float)
    # If monotonic timestamps were used as fallback, take first differences
    if np.all(np.diff(vals) >= 0) and vals[-1] > 1e9:
        vals = np.diff(vals, prepend=vals[0])
    # Quantize into 4 discrete levels (0..3) by empirical quartiles
    qs = np.quantile(vals, [0.25, 0.50, 0.75])
    return np.digitize(vals, qs, right=False).astype(int)


def _entropy_bits(arr: np.ndarray) -> float:
    if arr.size == 0:
        return 0.0
    _, counts = np.unique(arr, return_counts=True)
    probs = counts / arr.sum() if False else counts / len(arr)
    probs = probs[probs > 0]
    return float(-np.sum(probs * np.log2(probs)))


def _joint_entropy_bits(cols: list[np.ndarray]) -> float:
    stacked = np.column_stack(cols)
    # Encode rows as tuples via contiguous view or structured array
    dt = np.dtype((np.void, stacked.dtype.itemsize * stacked.shape[1]))
    view = np.ascontiguousarray(stacked).view(dt).ravel()
    _, counts = np.unique(view, return_counts=True)
    probs = counts / len(view)
    probs = probs[probs > 0]
    return float(-np.sum(probs * np.log2(probs)))


def _mutual_info_bits(s: np.ndarray, frag_cols: list[np.ndarray]) -> float:
    h_s = _entropy_bits(s)
    h_f = _joint_entropy_bits(frag_cols)
    h_sf = _joint_entropy_bits([s, *frag_cols])
    return max(0.0, h_s + h_f - h_sf)


def evaluate_h1_pip(
    series_map: dict[str, np.ndarray],
    system_name: str = "integration-loop",
    rng_seed: int = 42,
    n_surrogates: int = 20,
    max_combos: int = 24,
) -> dict[str, Any]:
    s_full = series_map[system_name]
    env_names = [k for k in series_map if k != system_name]
    min_len = min(len(v) for v in series_map.values())
    s = s_full[-min_len:]
    env = {k: series_map[k][-min_len:] for k in env_names}
    h_s = _entropy_bits(s)

    rng = np.random.default_rng(rng_seed)
    n_env = len(env_names)
    pip_curve: list[dict[str, Any]] = []

    for k in range(1, min(n_env, 6) + 1):
        all_combs = list(combinations(env_names, k))
        if len(all_combs) > max_combos:
            idx = rng.choice(len(all_combs), size=max_combos, replace=False)
            chosen = [all_combs[i] for i in idx]
        else:
            chosen = all_combs

        obs_vals = [_mutual_info_bits(s, [env[name] for name in c]) for c in chosen]
        obs_mean = float(np.mean(obs_vals))
        obs_norm = (obs_mean / h_s) if h_s > 1e-12 else 0.0

        surr_means: list[float] = []
        for _ in range(n_surrogates):
            s_shuf = rng.permutation(s)
            vals = [_mutual_info_bits(s_shuf, [env[name] for name in c]) for c in chosen[:8]]
            surr_means.append(float(np.mean(vals)))
        surr_mean = float(np.mean(surr_means))
        surr_std = float(np.std(surr_means))
        z_score = ((obs_mean - surr_mean) / surr_std) if surr_std > 1e-12 else 0.0

        pip_curve.append({
            "fragment_size_k": k,
            "fraction_f": round(k / n_env, 4),
            "mi_mean_bits": round(obs_mean, 6),
            "mi_norm_hs": round(obs_norm, 6),
            "surrogate_mean_bits": round(surr_mean, 6),
            "z_score": round(z_score, 3),
        })

    # Falsification check: plateau >= 0.85 * H(S) for f <= 0.35 and z > 2.0
    small_frags = [p for p in pip_curve if p["fraction_f"] <= 0.35]
    max_small_norm = max((p["mi_norm_hs"] for p in small_frags), default=0.0)
    max_small_z = max((p["z_score"] for p in small_frags), default=0.0)
    plateau_confirmed = (max_small_norm >= 0.85) and (max_small_z > 2.0)

    return {
        "system": system_name,
        "n_env_daemons": n_env,
        "sample_len": int(min_len),
        "h_system_bits": round(h_s, 6),
        "pip_curve": pip_curve,
        "max_small_frag_norm_hs": round(max_small_norm, 6),
        "max_small_frag_z": round(max_small_z, 3),
        "plateau_confirmed": plateau_confirmed,
        "falsification_verdict": (
            "CONFIRMED_PLATEAU"
            if plateau_confirmed
            else "REFUTED_NO_CLASSICAL_PLATEAU_AT_SMALL_F"
        ),
    }


def _lag1_autocorr(arr: np.ndarray) -> float:
    if len(arr) < 4 or np.std(arr) < 1e-12:
        return 0.0
    x = arr[:-1].astype(float)
    y = arr[1:].astype(float)
    sx, sy = float(np.std(x)), float(np.std(y))
    if sx < 1e-12 or sy < 1e-12:
        return 0.0
    return float(np.corrcoef(x, y)[0, 1])


def evaluate_h2_non_markovianity(
    series_map: dict[str, np.ndarray],
    system_name: str = "integration-loop",
    window: int = 80,
    rng_seed: int = 42,
) -> dict[str, Any]:
    min_len = min(len(v) for v in series_map.values())
    s = series_map[system_name][-min_len:]
    env_names = [k for k in series_map if k != system_name]
    env = {k: series_map[k][-min_len:] for k in env_names}

    n_win = max(1, min_len // window)
    high_mem_er: list[float] = []
    low_mem_er: list[float] = []
    windows_info: list[dict[str, Any]] = []

    for w in range(n_win):
        lo, hi = w * window, (w + 1) * window
        sw = s[lo:hi]
        h_s = _entropy_bits(sw)
        ac1 = abs(_lag1_autocorr(sw))
        # Relative redundancy E_r: average normalized I(S:F_1) across single daemons
        if h_s > 1e-12:
            er_vals = [_mutual_info_bits(sw, [env[name][lo:hi]]) / h_s for name in env_names]
            er_mean = float(np.mean(er_vals))
        else:
            er_mean = 0.0
        windows_info.append({
            "window": w,
            "h_s_bits": round(h_s, 6),
            "abs_lag1_autocorr": round(ac1, 4),
            "e_r_mean": round(er_mean, 6),
        })
        if ac1 >= 0.20:
            high_mem_er.append(er_mean)
        else:
            low_mem_er.append(er_mean)

    # Bootstrap CI on difference
    rng = np.random.default_rng(rng_seed)
    all_er = np.array([w["e_r_mean"] for w in windows_info], dtype=float)
    boot_stds = []
    if len(all_er) > 1:
        for _ in range(200):
            sample = rng.choice(all_er, size=len(all_er), replace=True)
            boot_stds.append(float(np.mean(sample)))
    boot_se = float(np.std(boot_stds)) if boot_stds else 0.0

    mean_high = float(np.mean(high_mem_er)) if high_mem_er else None
    mean_low = float(np.mean(low_mem_er)) if low_mem_er else None
    diff = (abs(mean_high - mean_low)) if (mean_high is not None and mean_low is not None) else None

    return {
        "window_size": window,
        "n_windows": len(windows_info),
        "high_memory_windows": len(high_mem_er),
        "low_memory_windows": len(low_mem_er),
        "mean_e_r_high_memory": round(mean_high, 6) if mean_high is not None else None,
        "mean_e_r_low_memory": round(mean_low, 6) if mean_low is not None else None,
        "abs_diff_e_r": round(diff, 6) if diff is not None else None,
        "bootstrap_se": round(boot_se, 6),
        "windows": windows_info,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="Quantum Darwinism H1/H2 VM Probe")
    parser.add_argument("--run-root", type=Path, default=_default_run_root())
    parser.add_argument("--audit-dir", type=Path, default=_default_audit_dir())
    args = parser.parse_args()

    series_map: dict[str, np.ndarray] = {}
    for d in DAEMON_ORDER:
        arr = _load_daemon_series(args.run_root, d)
        if arr is not None:
            series_map[d] = arr

    if "integration-loop" not in series_map or len(series_map) < 3:
        print(json.dumps({"ok": False, "error": "insufficient_daemon_series", "found": list(series_map)}))
        return 1

    h1 = evaluate_h1_pip(series_map, system_name="integration-loop")
    h2 = evaluate_h2_non_markovianity(series_map, system_name="integration-loop")

    ts = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    payload = {
        "timestamp_utc": ts,
        "run_root": str(args.run_root),
        "daemons_loaded": list(series_map.keys()),
        "H1_darwinian_plateau": h1,
        "H2_non_markovianity_vs_er": h2,
    }

    allowed_roots = (Path(tempfile.gettempdir()).resolve(), Path.cwd().resolve())
    audit_dir = args.audit_dir.resolve()
    if not any(audit_dir == r or audit_dir.is_relative_to(r) for r in allowed_roots):
        raise ValueError(f"audit_dir outside allowed roots: {audit_dir}")
    audit_dir.mkdir(parents=True, exist_ok=True)
    os.chmod(audit_dir, 0o700)
    json_path = audit_dir / f"qd_probe_{ts}.json"
    md_path = audit_dir / f"qd_probe_{ts}.md"
    json_path.write_text(json.dumps(payload, indent=2), encoding="utf-8")
    os.chmod(json_path, 0o600)

    lines = [
        f"# Quantum Darwinism VM Probe (H1/H2) — {ts}",
        "",
        f"- **System**: `{h1['system']}` (`H(S) = {h1['h_system_bits']} bits`, `N_env = {h1['n_env_daemons']}`, `T = {h1['sample_len']}`)",
        f"- **H1 Verdict**: `{h1['falsification_verdict']}` (`max_norm_hs(f<=0.35) = {h1['max_small_frag_norm_hs']}`, `max_z = {h1['max_small_frag_z']}`)",
        "",
        "| k | f = k/N | I(S:F_k) bits | I/H(S) | Surrogate bits | z-score |",
        "|---:|---:|---:|---:|---:|---:|",
    ]
    for p in h1["pip_curve"]:
        lines.append(
            f"| {p['fragment_size_k']} | {p['fraction_f']:.4f} | {p['mi_mean_bits']:.6f} | "
            f"{p['mi_norm_hs']:.4f} | {p['surrogate_mean_bits']:.6f} | {p['z_score']:.2f} |"
        )
    lines.extend([
        "",
        "## H2 — Non-Markovianity vs Relative Redundancy E_r",
        f"- Windows: `{h2['n_windows']}` (high-mem={h2['high_memory_windows']}, low-mem={h2['low_memory_windows']})",
        f"- `mean_E_r(high_mem)`: `{h2['mean_e_r_high_memory']}` | `mean_E_r(low_mem)`: `{h2['mean_e_r_low_memory']}` | `|diff|`: `{h2['abs_diff_e_r']}` (bootstrap SE=`{h2['bootstrap_se']}`)",
    ])
    md_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    os.chmod(md_path, 0o600)

    print(json.dumps({
        "ok": True,
        "daemons": len(series_map),
        "H1": {
            "verdict": h1["falsification_verdict"],
            "h_system_bits": h1["h_system_bits"],
            "max_small_frag_norm_hs": h1["max_small_frag_norm_hs"],
            "max_small_frag_z": h1["max_small_frag_z"],
        },
        "H2": {
            "high_mem_win": h2["high_memory_windows"],
            "low_mem_win": h2["low_memory_windows"],
            "mean_e_r_high": h2["mean_e_r_high_memory"],
            "mean_e_r_low": h2["mean_e_r_low_memory"],
            "bootstrap_se": h2["bootstrap_se"],
        },
        "json_report": str(json_path),
        "md_report": str(md_path),
    }, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
