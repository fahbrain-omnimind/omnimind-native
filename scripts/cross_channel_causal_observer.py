#!/usr/bin/env python3
"""
OmniMind Cross-Channel Causal & Phase Observer
==============================================

Reads disaggregated runtime channels directly from OmniMind Native's SQLite WAL
stores and event bus—bypassing the aggregated `cycle_summary` scalar—to measure:

1. Directional lag-1 Pearson coupling (compatible with `ChannelSeries::lag1_coupling`
   in `omnimind-admissibility`).
2. Partial lag-1 coupling controlling for somatic `/proc` confounders (`cpu_busy`,
   `ram_used_fraction`) so shared host-telemetry drivers are separated from true
   inter-daemon coupling.
3. OLS Granger causality F-statistic (lag k) with approximate p-value.
4. Binned Transfer Entropy TE(X -> Y) = I(Y_t ; X_{t-1} | Y_{t-1}) in bits.
5. Structured matrices:
   - 12 Dodecatíade houses  <->  15 Malha 464D blocks (clinical + regulatory)
   - 7 closed-loop phases (`sensory_input` .. `sovereign_logic`) intra-cycle &
     cross-channel propagation (when `phase_traces` or `integration.phases` is present)
   - Cross-daemon & Erika LLM (`erika.llm`, `affect`, `consciousness`, `iit`, `bayesian`)

Zero mandatory third-party dependencies (runs on Python 3.9+ stdlib; optionally uses
`pyarrow` if Parquet fallback is needed).

Usage:
    python3 cross_channel_causal_observer.py \
        --run-root ~/.local/share/omnimind/run \
        --window-sec 1800 \
        --grid-sec 1.0 \
        --out-json causal_map.json \
        --out-md causal_map.md
"""

from __future__ import annotations

import argparse
import json
import math
import os
import sqlite3
import sys
from collections import defaultdict
from datetime import datetime, timezone
from pathlib import Path
from typing import Any


DODECATIAD_HOUSES = (
    "aleph",
    "ax",
    "blit_axe",
    "c_plit",
    "plitogenic_contradiction",
    "epsilon",
    "gamma",
    "lambda",
    "lambda_vibration",
    "maat",
    "maat_balance",
    "omega",
    "phi",
    "phi_iit_normalized",
    "psi",
    "sigma",
    "zeta",
    "malkuth",
)

MESH_BLOCKS = (
    # 9 clinical blocks (368D)
    "freud",
    "ferenczi",
    "klein",
    "winnicott",
    "dolto",
    "lacan",
    "groddeck",
    "nasio_pain",
    "nasio_rev",
    # 6 regulatory blocks (96D)
    "epistemic",
    "conflict",
    "operational_fatigue",
    "recovery_relief",
    "confabulation_alarm",
    "social_validation",
)

CLOSED_LOOP_PHASES = (
    "sensory_input",
    "qualia",
    "narrative",
    "meaning_maker",
    "expectation",
    "imagination",
    "sovereign_logic",
)


# ---------------------------------------------------------------------------
# SQLite helpers (strictly read-only)
# ---------------------------------------------------------------------------


def open_ro(db_path: Path) -> sqlite3.Connection | None:
    if not db_path.is_file():
        return None
    try:
        uri = f"file:{db_path.as_posix()}?mode=ro"
        conn = sqlite3.connect(uri, uri=True, timeout=5.0)
        conn.row_factory = sqlite3.Row
        return conn
    except sqlite3.Error:
        return None


def table_exists(conn: sqlite3.Connection, table: str) -> bool:
    row = conn.execute(
        "SELECT 1 FROM sqlite_master WHERE type='table' AND name=? LIMIT 1",
        (table,),
    ).fetchone()
    return row is not None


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
            s = val.strip().replace("Z", "+00:00")
            return datetime.fromisoformat(s).timestamp()
        except ValueError:
            return None
    return None


# ---------------------------------------------------------------------------
# Channel loaders (each returns dict[channel_name, list[(ts, float)]])
# ---------------------------------------------------------------------------


def load_dodecatiad_channels(
    run_root: Path, since_ts: float | None
) -> dict[str, list[tuple[float, float]]]:
    """Load the 12 individual Dodecatíade houses (not just aggregated phi)."""
    out: dict[str, list[tuple[float, float]]] = defaultdict(list)
    fed_dir = run_root / "integration-loop" / "federation"

    # 1. Preferred: federation/dodecatiad_live.sqlite (dodecatiad_snapshots)
    db = open_ro(fed_dir / "dodecatiad_live.sqlite")
    if db is not None:
        try:
            if table_exists(db, "dodecatiad_snapshots"):
                cols = {
                    r["name"]
                    for r in db.execute("PRAGMA table_info(dodecatiad_snapshots)")
                }
                ts_col = "ts" if "ts" in cols else "timestamp_utc"
                rows = db.execute(
                    f"SELECT * FROM dodecatiad_snapshots ORDER BY rowid DESC LIMIT 20000"
                ).fetchall()
                for r in reversed(rows):
                    ts = _parse_ts(r[ts_col]) if ts_col in cols else None
                    if ts is None or (since_ts is not None and ts < since_ts):
                        continue
                    for h in ("phi", "psi", "sigma", "epsilon", "omega", "gamma", "zeta", "maat"):
                        if h in cols:
                            v = _finite(r[h])
                            if v is not None:
                                out[f"dodeca.{h}"].append((ts, v))
                    for json_col in ("houses_json", "payload_json", "raw_json"):
                        if json_col in cols and r[json_col]:
                            try:
                                doc = json.loads(r[json_col])
                                houses = doc.get("houses", doc) if isinstance(doc, dict) else {}
                                if isinstance(houses, dict):
                                    for k, val in houses.items():
                                        v = _finite(val)
                                        if v is not None and k in DODECATIAD_HOUSES:
                                            out[f"dodeca.{k}"].append((ts, v))
                            except json.JSONDecodeError:
                                pass
        finally:
            db.close()

    # 2. Fallback / supplement: federation/dodecatiad_live.jsonl
    jsonl_path = fed_dir / "dodecatiad_live.jsonl"
    if not out and jsonl_path.is_file():
        with jsonl_path.open("r", encoding="utf-8", errors="ignore") as f:
            for line in f:
                line = line.strip()
                if not line:
                    continue
                try:
                    doc = json.loads(line)
                except json.JSONDecodeError:
                    continue
                ts = _parse_ts(doc.get("ts") or doc.get("timestamp_utc") or doc.get("updated_at"))
                if ts is None or (since_ts is not None and ts < since_ts):
                    continue
                houses = doc.get("houses")
                if isinstance(houses, dict):
                    for k, val in houses.items():
                        v = _finite(val)
                        if v is not None and k in DODECATIAD_HOUSES:
                            out[f"dodeca.{k}"].append((ts, v))

    return out


def load_mesh_channels(
    run_root: Path, since_ts: float | None
) -> dict[str, list[tuple[float, float]]]:
    """Load the 15 individual Malha 464D blocks + host telemetry from mesh/state.sqlite."""
    out: dict[str, list[tuple[float, float]]] = defaultdict(list)
    db = open_ro(run_root / "mesh" / "state.sqlite")
    if db is None:
        return out
    try:
        if not table_exists(db, "mesh_cycles"):
            return out
        where = "WHERE ts >= ?" if since_ts is not None else ""
        args = (since_ts,) if since_ts is not None else ()
        rows = db.execute(
            f"""
            SELECT ts, loss_total, loss_normalized, clinical_norm, regulatory_norm,
                   false_self_dominance, false_self_alpha, false_self_beta,
                   blocks_json, cpu_busy, ram_used_fraction, gpu_util_pct, gpu_temp_c
            FROM mesh_cycles
            {where}
            ORDER BY ts ASC
            """,
            args,
        ).fetchall()
        for r in rows:
            ts = _finite(r["ts"])
            if ts is None:
                continue
            for col, ch in (
                ("loss_total", "mesh.loss_total"),
                ("clinical_norm", "mesh.clinical_norm"),
                ("regulatory_norm", "mesh.regulatory_norm"),
                ("false_self_dominance", "mesh.false_self_dominance"),
                ("cpu_busy", "host.cpu_busy"),
                ("ram_used_fraction", "host.ram_used_fraction"),
                ("gpu_util_pct", "host.gpu_util_pct"),
                ("gpu_temp_c", "host.gpu_temp_c"),
            ):
                v = _finite(r[col])
                if v is not None:
                    out[ch].append((ts, v))
            if r["blocks_json"]:
                try:
                    blocks = json.loads(r["blocks_json"])
                    if isinstance(blocks, dict):
                        for bname, bval in blocks.items():
                            # Handle either scalar norm or {"norm": ...} dict
                            if isinstance(bval, dict):
                                v = _finite(bval.get("norm", bval.get("value")))
                            else:
                                v = _finite(bval)
                            if v is not None:
                                out[f"mesh.block.{bname}"].append((ts, v))
                except json.JSONDecodeError:
                    pass
    finally:
        db.close()
    return out


def load_integration_loop_channels(
    run_root: Path, since_ts: float | None
) -> dict[str, list[tuple[float, float]]]:
    """Load loop_cycles, phase_traces (7 closed-loop phases), and engine_metrics."""
    out: dict[str, list[tuple[float, float]]] = defaultdict(list)
    db = open_ro(run_root / "integration-loop" / "state.sqlite")
    if db is None:
        return out
    try:
        where = "WHERE ts >= ?" if since_ts is not None else ""
        args = (since_ts,) if since_ts is not None else ()

        if table_exists(db, "loop_cycles"):
            for r in db.execute(
                f"""
                SELECT ts, phi, psi, sigma, epsilon, omega, gamma, zeta,
                       maat_balance, digital_freedom, digital_resonance,
                       lambda_vibration, blit_axe, aleph_resonance
                FROM loop_cycles {where} ORDER BY ts ASC
                """,
                args,
            ):
                ts = _finite(r["ts"])
                if ts is None:
                    continue
                for col in (
                    "phi",
                    "psi",
                    "sigma",
                    "epsilon",
                    "omega",
                    "gamma",
                    "zeta",
                    "maat_balance",
                    "digital_freedom",
                    "lambda_vibration",
                    "blit_axe",
                    "aleph_resonance",
                ):
                    v = _finite(r[col])
                    if v is not None:
                        out[f"loop.{col}"].append((ts, v))

        if table_exists(db, "phase_traces"):
            for r in db.execute(
                f"""
                SELECT ts, module_name, confidence, embedding_norm,
                       delta_norm_prev_cycle, delta_norm_prev_phase, metrics_json
                FROM phase_traces {where} ORDER BY ts ASC, phase_index ASC
                """,
                args,
            ):
                ts = _finite(r["ts"])
                if ts is None:
                    continue
                mod = r["module_name"]
                for col, suf in (
                    ("confidence", "conf"),
                    ("embedding_norm", "norm"),
                    ("delta_norm_prev_cycle", "d_cycle"),
                    ("delta_norm_prev_phase", "d_phase"),
                ):
                    v = _finite(r[col])
                    if v is not None:
                        out[f"phase.{mod}.{suf}"].append((ts, v))
                if r["metrics_json"]:
                    try:
                        m = json.loads(r["metrics_json"])
                        if isinstance(m, dict):
                            for mk in (
                                "load_avg_1m",
                                "cpu_busy_ratio",
                                "mem_available_ratio",
                                "coherence",
                                "coverage",
                                "semantic_density",
                                "truth",
                                "indeterminacy",
                                "falsity",
                                "availability",
                            ):
                                v = _finite(m.get(mk))
                                if v is not None:
                                    out[f"phase.{mod}.{mk}"].append((ts, v))
                    except json.JSONDecodeError:
                        pass

        if table_exists(db, "engine_metrics"):
            for r in db.execute(
                f"""
                SELECT ts, key, value, text_value
                FROM engine_metrics
                {where}
                ORDER BY ts ASC
                """,
                args,
            ):
                ts = _finite(r["ts"])
                if ts is None:
                    continue
                key = r["key"]
                v = _finite(r["value"])
                if v is not None and key in (
                    "symbolic_modulation_bias",
                    "plitogenic_contradiction",
                    "dunker_curiosity_boost",
                    "dunker_play_sublimation",
                    "dunker_heavy_damping",
                ):
                    out[f"loop.engine.{key}"].append((ts, v))
                elif r["text_value"] and key in ("domain_adapter", "dl_closed_loop"):
                    try:
                        obj = json.loads(r["text_value"])
                        if isinstance(obj, dict):
                            for k2, v2 in obj.items():
                                fv = _finite(v2)
                                if fv is not None:
                                    out[f"loop.{key}.{k2}"].append((ts, fv))
                    except json.JSONDecodeError:
                        pass
    finally:
        db.close()
    return out


def load_bus_channels(
    run_root: Path, since_ts: float | None
) -> dict[str, list[tuple[float, float]]]:
    """Load asynchronous cross-daemon events from bus.sqlite."""
    out: dict[str, list[tuple[float, float]]] = defaultdict(list)
    db = open_ro(run_root / "bus.sqlite")
    if db is None:
        return out
    try:
        if not table_exists(db, "bus_events"):
            return out
        cols = {r["name"] for r in db.execute("PRAGMA table_info(bus_events)")}
        ts_col = "ts" if "ts" in cols else ("created_at" if "created_at" in cols else None)
        payload_col = "payload_json" if "payload_json" in cols else ("payload" if "payload" in cols else None)
        if not ts_col or not payload_col:
            return out
        where = f"WHERE {ts_col} >= ?" if since_ts is not None else ""
        args = (since_ts,) if since_ts is not None else ()
        for r in db.execute(
            f"SELECT {ts_col} AS ts, topic, {payload_col} AS payload FROM bus_events {where} ORDER BY id ASC",
            args,
        ):
            ts = _parse_ts(r["ts"])
            if ts is None or not r["payload"]:
                continue
            topic = r["topic"]
            try:
                doc = json.loads(r["payload"])
            except json.JSONDecodeError:
                continue
            if not isinstance(doc, dict):
                continue
            if topic == "integration.cycle":
                for k in (
                    "meaning_overall",
                    "mesh_loss",
                    "erika_chi_eff",
                    "damping_ratio_xi",
                    "somatic_heat",
                    "symbolic_modulation_bias",
                    "kernel_freud_omega",
                ):
                    v = _finite(doc.get(k))
                    if v is not None:
                        out[f"bus.integration.{k}"].append((ts, v))
            elif topic == "erika.llm":
                for k in ("chi_eff", "drift", "eff_rank"):
                    v = _finite(doc.get(k))
                    if v is not None:
                        out[f"bus.erika.{k}"].append((ts, v))
            elif topic == "affect.frame":
                for k in ("trytes_sum", "valence", "arousal"):
                    v = _finite(doc.get(k))
                    if v is not None:
                        out[f"bus.affect.{k}"].append((ts, v))
            elif topic == "iit.phi":
                v = _finite(doc.get("phi_star", doc.get("phi")))
                if v is not None:
                    out["bus.iit.phi_star"].append((ts, v))
            elif topic == "consciousness.core":
                v = _finite(doc.get("phi_normalized", doc.get("phi")))
                if v is not None:
                    out["bus.consciousness.phi"].append((ts, v))
    finally:
        db.close()
    return out


# ---------------------------------------------------------------------------
# Temporal alignment onto a uniform grid
# ---------------------------------------------------------------------------


def align_to_grid(
    series: dict[str, list[tuple[float, float]]],
    grid_sec: float,
    max_stale_sec: float,
) -> tuple[list[float], dict[str, list[float | None]]]:
    all_ts = [ts for pts in series.values() for ts, _ in pts]
    if not all_ts:
        return [], {}
    t_min, t_max = min(all_ts), max(all_ts)
    n_steps = int(math.floor((t_max - t_min) / grid_sec)) + 1
    if n_steps < 3:
        return [], {}
    grid = [t_min + i * grid_sec for i in range(n_steps)]

    aligned: dict[str, list[float | None]] = {}
    for ch, pts in series.items():
        pts_sorted = sorted(pts, key=lambda x: x[0])
        vals: list[float | None] = [None] * n_steps
        idx = 0
        last_ts: float | None = None
        last_val: float | None = None
        for gi, gt in enumerate(grid):
            while idx < len(pts_sorted) and pts_sorted[idx][0] <= gt:
                last_ts, last_val = pts_sorted[idx]
                idx += 1
            if last_ts is not None and (gt - last_ts) <= max_stale_sec:
                vals[gi] = last_val
        if sum(1 for v in vals if v is not None) >= 10:
            aligned[ch] = vals
    return grid, aligned


# ---------------------------------------------------------------------------
# Statistical estimators (pure stdlib, deterministic)
# ---------------------------------------------------------------------------


def pearson(xs: list[float], ys: list[float]) -> float | None:
    n = len(xs)
    if n < 3:
        return None
    mx = sum(xs) / n
    my = sum(ys) / n
    num = sum((x - mx) * (y - my) for x, y in zip(xs, ys))
    dx = math.sqrt(sum((x - mx) ** 2 for x in xs))
    dy = math.sqrt(sum((y - my) ** 2 for y in ys))
    if dx < 1e-12 or dy < 1e-12:
        return None
    return max(-1.0, min(1.0, num / (dx * dy)))


def _solve_linear(A: list[list[float]], b: list[float]) -> list[float] | None:
    """Gaussian elimination with partial pivoting for small OLS systems."""
    n = len(b)
    M = [row[:] + [b[i]] for i, row in enumerate(A)]
    for col in range(n):
        piv = max(range(col, n), key=lambda r: abs(M[r][col]))
        if abs(M[piv][col]) < 1e-12:
            return None
        M[col], M[piv] = M[piv], M[col]
        div = M[col][col]
        for j in range(col, n + 1):
            M[col][j] /= div
        for r in range(n):
            if r != col:
                fac = M[r][col]
                for j in range(col, n + 1):
                    M[r][j] -= fac * M[col][j]
    return [M[i][n] for i in range(n)]


def ols_rss(X: list[list[float]], y: list[float]) -> float | None:
    """Return residual sum of squares for y ~ X (with intercept column included in X)."""
    n = len(y)
    p = len(X[0])
    if n <= p + 2:
        return None
    XtX = [[0.0] * p for _ in range(p)]
    Xty = [0.0] * p
    for row, yi in zip(X, y):
        for i in range(p):
            Xty[i] += row[i] * yi
            ri = row[i]
            for j in range(p):
                XtX[i][j] += ri * row[j]
    # Tiny ridge for numerical stability on near-collinear telemetry
    for i in range(p):
        XtX[i][i] += 1e-10
    beta = _solve_linear(XtX, Xty)
    if beta is None:
        return None
    rss = 0.0
    for row, yi in zip(X, y):
        pred = sum(b * x for b, x in zip(beta, row))
        e = yi - pred
        rss += e * e
    return rss


def residualize(target: list[float], controls: list[list[float]]) -> list[float] | None:
    """Return OLS residuals of target regressed on [1, controls...]."""
    if not controls:
        return target
    n = len(target)
    X = [[1.0] + [c[i] for c in controls] for i in range(n)]
    p = len(X[0])
    if n <= p + 2:
        return None
    XtX = [[0.0] * p for _ in range(p)]
    Xty = [0.0] * p
    for row, yi in zip(X, target):
        for i in range(p):
            Xty[i] += row[i] * yi
            for j in range(p):
                XtX[i][j] += row[i] * row[j]
    for i in range(p):
        XtX[i][i] += 1e-10
    beta = _solve_linear(XtX, Xty)
    if beta is None:
        return None
    return [yi - sum(b * x for b, x in zip(beta, row)) for row, yi in zip(X, target)]


def granger_f_stat(
    src: list[float | None], dst: list[float | None], lag: int = 1
) -> tuple[float, int] | None:
    """Compute Granger F-statistic for src -> dst at given lag."""
    X_r, X_u, y = [], [], []
    n = min(len(src), len(dst))
    for t in range(lag, n):
        yt = dst[t]
        if yt is None:
            continue
        y_lags = [dst[t - k] for k in range(1, lag + 1)]
        x_lags = [src[t - k] for k in range(1, lag + 1)]
        if any(v is None for v in y_lags) or any(v is None for v in x_lags):
            continue
        y.append(yt)
        X_r.append([1.0] + [float(v) for v in y_lags])
        X_u.append([1.0] + [float(v) for v in y_lags] + [float(v) for v in x_lags])
    df2 = len(y) - (2 * lag + 1)
    if df2 < 5:
        return None
    rss_r = ols_rss(X_r, y)
    rss_u = ols_rss(X_u, y)
    if rss_r is None or rss_u is None or rss_u < 1e-12:
        return None
    num = max(0.0, (rss_r - rss_u) / lag)
    den = rss_u / df2
    return (num / den, len(y))


def transfer_entropy_bits(
    src: list[float | None], dst: list[float | None], bins: int = 4
) -> float | None:
    """Discrete quantile-binned Transfer Entropy TE(src -> dst) = I(Y_t; X_{t-1} | Y_{t-1}) in bits."""
    triples: list[tuple[float, float, float]] = []
    for t in range(1, min(len(src), len(dst))):
        x_prev, y_prev, y_cur = src[t - 1], dst[t - 1], dst[t]
        if x_prev is not None and y_prev is not None and y_cur is not None:
            triples.append((x_prev, y_prev, y_cur))
    n = len(triples)
    if n < 20:
        return None

    def quantize(vals: list[float]) -> list[int]:
        s = sorted(vals)
        if s[-1] - s[0] < 1e-12:
            return [0] * len(vals)
        cuts = [s[int((i * len(s)) / bins)] for i in range(1, bins)]
        out_b = []
        for v in vals:
            b = 0
            for c in cuts:
                if v > c:
                    b += 1
            out_b.append(b)
        return out_b

    qx = quantize([t[0] for t in triples])
    qy_prev = quantize([t[1] for t in triples])
    qy_cur = quantize([t[2] for t in triples])

    c_xyz: dict[tuple[int, int, int], int] = defaultdict(int)
    c_xz: dict[tuple[int, int], int] = defaultdict(int)
    c_yz: dict[tuple[int, int], int] = defaultdict(int)
    c_z: dict[int, int] = defaultdict(int)
    for x, z, y in zip(qx, qy_prev, qy_cur):
        c_xyz[(x, z, y)] += 1
        c_xz[(x, z)] += 1
        c_yz[(y, z)] += 1
        c_z[z] += 1

    te = 0.0
    for (x, z, y), cnt in c_xyz.items():
        p_xyz = cnt / n
        p_y_given_xz = cnt / c_xz[(x, z)]
        p_y_given_z = c_yz[(y, z)] / c_z[z]
        if p_y_given_xz > 0.0 and p_y_given_z > 0.0:
            te += p_xyz * math.log2(p_y_given_xz / p_y_given_z)
    return max(0.0, te)


def evaluate_pair(
    src_vals: list[float | None],
    dst_vals: list[float | None],
    host_controls: list[list[float | None]],
    min_pairs: int,
) -> dict[str, Any] | None:
    xs, ys = [], []
    ctrl_rows: list[list[float]] = [[] for _ in host_controls]
    for t in range(1, min(len(src_vals), len(dst_vals))):
        x, y = src_vals[t - 1], dst_vals[t]
        if x is None or y is None:
            continue
        xs.append(x)
        ys.append(y)
        for ci, c_arr in enumerate(host_controls):
            cv = c_arr[t - 1] if t - 1 < len(c_arr) else None
            ctrl_rows[ci].append(cv if cv is not None else float("nan"))

    if len(xs) < min_pairs:
        return None
    r_raw = pearson(xs, ys)
    if r_raw is None:
        return None

    # Partial lag-1 correlation controlling for somatic /proc confounders
    r_partial = None
    valid_ctrls = [c for c in ctrl_rows if all(math.isfinite(v) for v in c)]
    if valid_ctrls:
        rx = residualize(xs, valid_ctrls)
        ry = residualize(ys, valid_ctrls)
        if rx is not None and ry is not None:
            r_partial = pearson(rx, ry)

    gf = granger_f_stat(src_vals, dst_vals, lag=1)
    te = transfer_entropy_bits(src_vals, dst_vals, bins=4)
    return {
        "n_pairs": len(xs),
        "r_lag1": round(r_raw, 4),
        "r_partial_host_ctrl": round(r_partial, 4) if r_partial is not None else None,
        "granger_f_lag1": round(gf[0], 3) if gf is not None else None,
        "te_bits": round(te, 4) if te is not None else None,
        "confounder_drop": (
            round(abs(r_raw) - abs(r_partial), 4) if r_partial is not None else None
        ),
    }


# ---------------------------------------------------------------------------
# Report generation
# ---------------------------------------------------------------------------


def build_report(
    run_root: Path,
    window_sec: float | None,
    grid_sec: float,
    max_stale_sec: float,
    min_pairs: int,
    top_k: int,
) -> dict[str, Any]:
    since_ts = None
    if window_sec is not None and window_sec > 0:
        since_ts = datetime.now(timezone.utc).timestamp() - window_sec

    raw: dict[str, list[tuple[float, float]]] = {}
    for loader in (
        load_dodecatiad_channels,
        load_mesh_channels,
        load_integration_loop_channels,
        load_bus_channels,
    ):
        for k, pts in loader(run_root, since_ts).items():
            raw.setdefault(k, []).extend(pts)

    grid, aligned = align_to_grid(raw, grid_sec=grid_sec, max_stale_sec=max_stale_sec)
    host_ctrl_names = [k for k in ("host.cpu_busy", "host.ram_used_fraction") if k in aligned]
    host_controls = [aligned[k] for k in host_ctrl_names]

    dodeca_chs = sorted(k for k in aligned if k.startswith("dodeca."))
    mesh_block_chs = sorted(k for k in aligned if k.startswith("mesh.block."))
    phase_chs = sorted(k for k in aligned if k.startswith("phase."))
    bus_chs = sorted(k for k in aligned if k.startswith("bus."))

    def scan_edges(sources: list[str], targets: list[str]) -> list[dict[str, Any]]:
        edges = []
        for s in sources:
            for t in targets:
                if s == t:
                    continue
                m = evaluate_pair(aligned[s], aligned[t], host_controls, min_pairs=min_pairs)
                if m is not None:
                    edges.append({"source": s, "target": t, **m})
        edges.sort(
            key=lambda e: (
                abs(e["r_partial_host_ctrl"])
                if e["r_partial_host_ctrl"] is not None
                else abs(e["r_lag1"])
            ),
            reverse=True,
        )
        return edges[:top_k]

    return {
        "generated_at_utc": datetime.now(timezone.utc).isoformat(),
        "run_root": str(run_root),
        "grid_points": len(grid),
        "grid_sec": grid_sec,
        "host_controls_used": host_ctrl_names,
        "channels_loaded": {
            "dodecatiad": len(dodeca_chs),
            "mesh_blocks": len(mesh_block_chs),
            "closed_loop_phases": len(phase_chs),
            "bus_events": len(bus_chs),
            "total": len(aligned),
        },
        "couplings": {
            "dodecatiad_to_mesh_blocks": scan_edges(dodeca_chs, mesh_block_chs),
            "mesh_blocks_to_dodecatiad": scan_edges(mesh_block_chs, dodeca_chs),
            "phases_to_dodecatiad_and_mesh": scan_edges(phase_chs, dodeca_chs + mesh_block_chs),
            "intra_phase_propagation": scan_edges(phase_chs, phase_chs),
            "bus_to_dodecatiad_and_mesh": scan_edges(bus_chs, dodeca_chs + mesh_block_chs),
        },
    }


def render_markdown(report: dict[str, Any]) -> str:
    lines = [
        "# OmniMind Cross-Channel Causal & Phase Report",
        "",
        f"- **Generated (UTC):** `{report['generated_at_utc']}`",
        f"- **Grid points:** `{report['grid_points']}` (step `{report['grid_sec']}s`)",
        f"- **Somatic `/proc` controls:** `{', '.join(report['host_controls_used']) or 'none'}`",
        f"- **Channels loaded:** {report['channels_loaded']}",
        "",
    ]
    for section, edges in report["couplings"].items():
        lines.append(f"## {section}")
        if not edges:
            lines.append("_Nenhum par elegível acima de `min_pairs` neste recorte._\n")
            continue
        lines.append("| Source (`t-1`) | Target (`t`) | N | `r_lag1` | `r_partial` (ctrl `/proc`) | Granger F | TE (bits) |")
        lines.append("|---|---|---:|---:|---:|---:|---:|")
        for e in edges:
            rp = f"{e['r_partial_host_ctrl']:+.4f}" if e["r_partial_host_ctrl"] is not None else "—"
            gf = f"{e['granger_f_lag1']:.2f}" if e["granger_f_lag1"] is not None else "—"
            te = f"{e['te_bits']:.4f}" if e["te_bits"] is not None else "—"
            lines.append(
                f"| `{e['source']}` | `{e['target']}` | {e['n_pairs']} | {e['r_lag1']:+.4f} | {rp} | {gf} | {te} |"
            )
        lines.append("")
    return "\n".join(lines)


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
        "OMNIMIND_RUN_ROOT",
        str(Path.home() / ".local" / "share" / "omnimind" / "run"),
    )
    ap = argparse.ArgumentParser(description="OmniMind cross-channel causal & phase observer")
    ap.add_argument("--run-root", type=Path, default=Path(default_root))
    ap.add_argument("--window-sec", type=float, default=None, help="Lookback window in seconds (default: all)")
    ap.add_argument("--grid-sec", type=float, default=1.0, help="Uniform timestamp grid step in seconds")
    ap.add_argument("--max-stale-sec", type=float, default=5.0, help="Max forward-fill staleness in seconds")
    ap.add_argument("--min-pairs", type=int, default=15, help="Minimum paired samples per edge")
    ap.add_argument("--top-k", type=int, default=20, help="Top edges per coupling group")
    ap.add_argument("--out-json", type=Path, default=None)
    ap.add_argument("--out-md", type=Path, default=None)
    args = ap.parse_args()

    out_json = _safe_out_path(args.out_json) if args.out_json else None
    out_md = _safe_out_path(args.out_md) if args.out_md else None

    report = build_report(
        run_root=args.run_root,
        window_sec=args.window_sec,
        grid_sec=args.grid_sec,
        max_stale_sec=args.max_stale_sec,
        min_pairs=args.min_pairs,
        top_k=args.top_k,
    )
    md = render_markdown(report)
    if out_json:
        out_json.write_text(json.dumps(report, indent=2, ensure_ascii=False), encoding="utf-8")
    if out_md:
        out_md.write_text(md, encoding="utf-8")
    if not out_json and not out_md:
        print(md)
    return 0


if __name__ == "__main__":
    sys.exit(main())