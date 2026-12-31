#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""PyPhi v2 (IIT 4.0 / IIT 3.0) empirical cross-channel causal explorer for OmniMind Native.

Replaces single-scalar `cycle_summary` aggregation with provenance-tracked causal
sub-circuits (`N = 4..6` nodes per recorte) aligned on Unix `ts` grids:
  - Recorte A: Malha Viva Bus + LLM + Shadow (`chi_eff_norm`, `spiking_q_eta`,
               `music_resonance_score`, `mesh_loss`, `dodec_maat`)
  - Recorte B: Polos Constitutivos da Dodecatíade (`aleph`, `sigma`, `epsilon`,
               `omega`, `zeta`, `maat` — explicitly tagged as common-cause encoding test)
  - Recorte C: Controle Homeostático + Admissibilidade (`regulatory_norm`,
               `admissibility_duration`, `admissibility_rizo`, `epsilon`, `qbf_bias`)
  - Recorte D: Fases do Loop Fechado (`sensory_input` .. `sovereign_logic` from `phase_traces`)

Strictly read-only (`file:...?mode=ro`) on `run_root`. Requires PyPhi 2.0 venv.
"""

from __future__ import annotations

import argparse
import hashlib
import inspect
import json
import math
import os
import resource
import sqlite3
import sys
import time
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

import numpy as np

os.environ.setdefault("PYPHI_WELCOME_OFF", "1")
import pyphi  # type: ignore  # noqa: E402
import pyphi.estimate as pyphi_estimate  # type: ignore  # noqa: E402


# ---------------------------------------------------------------------------
# Read-only SQLite & time-series alignment helpers
# ---------------------------------------------------------------------------

def _open_ro(db_path: Path) -> sqlite3.Connection | None:
    if not db_path.exists():
        return None
    uri = f"file:{db_path.resolve()}?mode=ro"
    return sqlite3.connect(uri, uri=True, timeout=5.0)


def _table_exists(conn: sqlite3.Connection, table: str) -> bool:
    row = conn.execute(
        "SELECT 1 FROM sqlite_master WHERE type='table' AND name=?",
        (table,),
    ).fetchone()
    return row is not None


def _align_series_to_grid(
    series: dict[str, list[tuple[float, float]]],
    grid_ts: np.ndarray,
    max_stale_s: float = 5.0,
) -> dict[str, np.ndarray]:
    """Step-hold align `(ts, val)` pairs onto `grid_ts` without interpolating sparse gaps beyond `max_stale_s`."""
    aligned: dict[str, np.ndarray] = {}
    for name, pts in series.items():
        arr = np.full(len(grid_ts), np.nan, dtype=np.float64)
        if not pts:
            aligned[name] = arr
            continue
        pts_sorted = sorted(pts, key=lambda x: x[0])
        j = 0
        n_pts = len(pts_sorted)
        for i, t in enumerate(grid_ts):
            while j + 1 < n_pts and pts_sorted[j + 1][0] <= t:
                j += 1
            if pts_sorted[j][0] <= t and (t - pts_sorted[j][0]) <= max_stale_s:
                arr[i] = pts_sorted[j][1]
        aligned[name] = arr
    return aligned


# ---------------------------------------------------------------------------
# Channel loaders by Recorte (A, B, C, D)
# ---------------------------------------------------------------------------

def _load_loop_cycles(run_root: Path, min_ts: float) -> dict[str, list[tuple[float, float]]]:
    db = run_root / "integration-loop" / "state.sqlite"
    out: dict[str, list[tuple[float, float]]] = {
        "aleph": [], "sigma": [], "epsilon": [], "omega": [], "zeta": [], "maat": [],
    }
    conn = _open_ro(db)
    if conn is None:
        return out
    try:
        if not _table_exists(conn, "loop_cycles"):
            return out
        rows = conn.execute(
            "SELECT ts, aleph_resonance, sigma, epsilon, omega, zeta, maat_balance "
            "FROM loop_cycles WHERE ts >= ? ORDER BY ts ASC",
            (min_ts,),
        ).fetchall()
        for ts, aleph, sigma, eps, omega, zeta, maat in rows:
            t = float(ts)
            for k, v in (
                ("aleph", aleph), ("sigma", sigma), ("epsilon", eps),
                ("omega", omega), ("zeta", zeta), ("maat", maat),
            ):
                if v is not None and math.isfinite(float(v)):
                    out[k].append((t, float(v)))
    finally:
        conn.close()
    return out


def _load_shadow_cycles(run_root: Path, min_ts: float) -> dict[str, list[tuple[float, float]]]:
    db = run_root / "integration-loop" / "state.sqlite"
    out: dict[str, list[tuple[float, float]]] = {"spiking_q_eta": [], "music_resonance_score": []}
    conn = _open_ro(db)
    if conn is None:
        return out
    try:
        if not _table_exists(conn, "shadow_cycles"):
            return out
        rows = conn.execute(
            "SELECT ts, spiking_q_eta, music_resonance_score FROM shadow_cycles "
            "WHERE ts >= ? ORDER BY ts ASC",
            (min_ts,),
        ).fetchall()
        for ts, q_eta, res_score in rows:
            t = float(ts)
            if q_eta is not None and math.isfinite(float(q_eta)):
                out["spiking_q_eta"].append((t, float(q_eta)))
            if res_score is not None and math.isfinite(float(res_score)):
                out["music_resonance_score"].append((t, float(res_score)))
    finally:
        conn.close()
    return out


def _load_phase_traces(run_root: Path, min_ts: float) -> dict[str, list[tuple[float, float]]]:
    db = run_root / "integration-loop" / "state.sqlite"
    phases = ("sensory_input", "qualia", "narrative", "meaning_maker", "expectation", "sovereign_logic")
    out: dict[str, list[tuple[float, float]]] = {f"phase_{p}": [] for p in phases}
    conn = _open_ro(db)
    if conn is None:
        return out
    try:
        if not _table_exists(conn, "phase_traces"):
            return out
        rows = conn.execute(
            "SELECT ts, module_name, embedding_norm, delta_norm_prev_phase "
            "FROM phase_traces WHERE ts >= ? ORDER BY ts ASC, phase_index ASC",
            (min_ts,),
        ).fetchall()
        for ts, mod, norm, d_prev in rows:
            key = f"phase_{mod}"
            if key not in out:
                continue
            val = norm if norm is not None else d_prev
            if val is not None and math.isfinite(float(val)):
                out[key].append((float(ts), float(val)))
    finally:
        conn.close()
    return out


def _load_mesh_channels(run_root: Path, min_ts: float) -> dict[str, list[tuple[float, float]]]:
    db = run_root / "mesh" / "state.sqlite"
    out: dict[str, list[tuple[float, float]]] = {"mesh_loss": [], "regulatory_norm": []}
    conn = _open_ro(db)
    if conn is None:
        return out
    try:
        if _table_exists(conn, "mesh_cycles"):
            rows = conn.execute(
                "SELECT ts, loss_total, regulatory_norm FROM mesh_cycles WHERE ts >= ? ORDER BY ts ASC",
                (min_ts,),
            ).fetchall()
            for ts, loss_tot, reg_norm in rows:
                t = float(ts)
                if loss_tot is not None and math.isfinite(float(loss_tot)):
                    out["mesh_loss"].append((t, float(loss_tot)))
                if reg_norm is not None and math.isfinite(float(reg_norm)):
                    out["regulatory_norm"].append((t, float(reg_norm)))
        if not out["mesh_loss"] and _table_exists(conn, "service_metrics"):
            rows = conn.execute(
                "SELECT ts, key, value FROM service_metrics WHERE ts >= ? AND key IN ('loss_total','loss.loss_total.value','regulatory_norm') ORDER BY ts ASC",
                (min_ts,),
            ).fetchall()
            for ts, key, val in rows:
                if val is None or not math.isfinite(float(val)):
                    continue
                target = "regulatory_norm" if key == "regulatory_norm" else "mesh_loss"
                out[target].append((float(ts), float(val)))
    finally:
        conn.close()
    return out


def _load_admissibility_channels(run_root: Path, min_ts: float) -> dict[str, list[tuple[float, float]]]:
    db = run_root / "admissibility" / "state.sqlite"
    out: dict[str, list[tuple[float, float]]] = {"admissibility_duration": [], "admissibility_rizo": []}
    conn = _open_ro(db)
    if conn is None:
        return out
    try:
        if _table_exists(conn, "service_metrics"):
            rows = conn.execute(
                "SELECT ts, key, value FROM service_metrics WHERE ts >= ? AND key IN ('cycle_duration_ms','admissibility.duration_ms','rizo_z','admissibility.rizo_z') ORDER BY ts ASC",
                (min_ts,),
            ).fetchall()
            for ts, key, val in rows:
                if val is None or not math.isfinite(float(val)):
                    continue
                target = "admissibility_rizo" if "rizo" in key else "admissibility_duration"
                out[target].append((float(ts), float(val)))
    finally:
        conn.close()
    return out


def _load_bus_channels(run_root: Path, min_ts: float) -> dict[str, list[tuple[float, float]]]:
    db = run_root / "bus" / "bus.sqlite"
    out: dict[str, list[tuple[float, float]]] = {"chi_eff_norm": [], "qbf_bias": []}
    conn = _open_ro(db)
    if conn is None:
        return out
    try:
        if not _table_exists(conn, "bus_events"):
            return out
        rows = conn.execute(
            "SELECT ts, topic, payload FROM bus_events WHERE ts >= ? AND topic IN ('erika.llm','cn.state') ORDER BY seq ASC",
            (min_ts,),
        ).fetchall()
        for ts, topic, payload_raw in rows:
            try:
                payload = json.loads(payload_raw)
            except Exception:
                continue
            t = float(ts)
            if topic == "erika.llm":
                chi = payload.get("chi_eff_mean")
                if chi is not None and math.isfinite(float(chi)):
                    out["chi_eff_norm"].append((t, float(chi) / 20.0))
            elif topic == "cn.state":
                qbf = payload.get("qbf_bias")
                if qbf is not None and math.isfinite(float(qbf)):
                    out["qbf_bias"].append((t, float(qbf)))
    finally:
        conn.close()
    return out


# ---------------------------------------------------------------------------
# Discretization & Quality Gates (F1)
# ---------------------------------------------------------------------------

def _discretize_series(
    vals: np.ndarray,
    method: str = "delta_mad",
    alphabet: int = 2,
) -> tuple[np.ndarray | None, dict[str, Any], str | None]:
    """Discretize 1D series without silent constant-to-zero collapse."""
    finite_mask = np.isfinite(vals)
    coverage = float(np.mean(finite_mask))
    if coverage < 0.50:
        return None, {"coverage": coverage}, f"insufficient_coverage:{coverage:.3f}"

    clean = vals.copy()
    # Forward-fill small gaps only within valid coverage
    last = float(vals[finite_mask][0])
    for i in range(len(clean)):
        if math.isfinite(clean[i]):
            last = clean[i]
        else:
            clean[i] = last

    unique_count = int(len(np.unique(np.round(clean, 8))))
    med = float(np.median(clean))
    mad = float(np.median(np.abs(clean - med)))

    min_unique = 2 if alphabet > 2 else 8
    if unique_count < min_unique or (alphabet == 2 and math.isclose(mad, 0.0, abs_tol=1e-12)):
        return None, {"unique_values": unique_count, "mad": mad, "coverage": coverage}, "constant_reference"

    if alphabet == 3:
        if method == "level_percentil":
            q33, q67 = np.percentile(clean, [33.33, 66.67])
            bits = np.where(clean < q33, 0, np.where(clean > q67, 2, 1)).astype(np.int8)
            thr = float(q67 - q33)
        else:
            deltas = np.diff(clean, prepend=clean[0])
            d_med = float(np.median(deltas))
            d_mad = float(np.median(np.abs(deltas - d_med)))
            band = max(d_mad, 1e-9)
            bits = np.where(deltas < d_med - band, 0, np.where(deltas > d_med + band, 2, 1)).astype(np.int8)
            thr = band
        diag = {
            "alphabet": 3,
            "coverage": round(coverage, 4),
            "unique_values": unique_count,
            "mad": round(mad, 6),
            "threshold": round(thr, 6),
            "state_counts": {str(k): int(np.sum(bits == k)) for k in (0, 1, 2)},
        }
        return bits, diag, None

    if method == "level_percentil":
        bits = (clean > med).astype(np.int8)
        thr = med
    elif method == "delta_percentil":
        deltas = np.diff(clean, prepend=clean[0])
        thr = float(np.percentile(np.abs(deltas), 50))
        bits = (deltas > thr).astype(np.int8)
    else:  # delta_mad
        deltas = np.diff(clean, prepend=clean[0])
        thr = 0.0  # strict directional delta b_t = 1[delta > 0]
        bits = (deltas > thr).astype(np.int8)

    ones_frac = float(np.mean(bits))
    diag = {
        "alphabet": 2,
        "coverage": round(coverage, 4),
        "unique_values": unique_count,
        "mad": round(mad, 6),
        "threshold": round(thr, 6),
        "ones_fraction": round(ones_frac, 4),
    }
    if ones_frac <= 0.05 or ones_frac >= 0.95:
        return None, diag, f"degenerate_ones_fraction:{ones_frac:.4f}"

    return bits, diag, None


# ---------------------------------------------------------------------------
# PyPhi execution & structured telemetry
# ---------------------------------------------------------------------------

def _extract_sia_structured(analysis: Any) -> dict[str, Any]:
    sia = getattr(analysis, "sia", None)
    if sia is None:
        return {"available": False}
    part = getattr(sia, "partition", None)
    cut = getattr(sia, "cut", None)
    return {
        "available": True,
        "sia_phi": float(getattr(sia, "phi", getattr(analysis, "phi", 0.0))),
        "cut_str": str(cut) if cut is not None else None,
        "partition_type": type(part).__name__ if part is not None else None,
        "partition_parts": [list(p) for p in part] if part is not None and hasattr(part, "__iter__") else None,
    }


def _run_pyphi_on_matrix(
    bits: np.ndarray,
    labels: list[str],
    formalism: str,
    posterior_samples: int = 0,
    with_complexes: bool = True,
    surrogate_runs: int = 0,
    seed: int = 42,
    alphabet: int = 2,
    mip_search: str = "EXACT",
    compute_mode: str = "full",
) -> dict[str, Any]:
    t0 = time.perf_counter()
    est_params = inspect.signature(pyphi_estimate.estimate_substrate).parameters
    label_kw = "unit_labels" if "unit_labels" in est_params else "node_labels"
    est_kwargs: dict[str, Any] = {label_kw: labels}
    if alphabet > 2 and "alphabet" in est_params:
        est_kwargs["alphabet"] = [alphabet] * bits.shape[1]
    posterior = pyphi_estimate.estimate_substrate(
        bits,
        regime="observational",
        prior=0.05,
        **est_kwargs,
    )
    substrate = posterior.mean_substrate()
    state = tuple(int(bits[-1, i]) for i in range(bits.shape[1]))
    tpm_arr = substrate.tpm.to_joint() if hasattr(substrate.tpm, "to_joint") else substrate.tpm
    tpm_sha256 = hashlib.sha256(np.ascontiguousarray(tpm_arr).tobytes()).hexdigest()

    compute_arg = "sia" if compute_mode == "sia" else None
    if formalism == "IIT_4_0_2026" and mip_search == "UPPER_BOUND":
        with pyphi.config.override(**pyphi.iit4_2026, mip_search="UPPER_BOUND"):
            effective_mip = str(pyphi.config.formalism.iit.mip_search)
            analysis = pyphi.analyze(substrate, state, parallel=False, progress=False, compute=compute_arg)
    else:
        effective_mip = str(pyphi.config.formalism.iit.mip_search)
        analysis = pyphi.analyze(substrate, state, formalism=formalism, parallel=False, progress=False, compute=compute_arg)

    sia_obj = getattr(analysis, "sia", analysis)
    phi_raw = getattr(sia_obj, "phi", getattr(analysis, "phi", None))
    varphi_s = float(phi_raw) if phi_raw is not None and math.isfinite(float(phi_raw)) else None

    ces = getattr(analysis, "ces", None)
    target = ces if ces is not None else analysis
    dist_obj = getattr(target, "distinctions", getattr(analysis, "distinctions", None))
    dist_count = len(dist_obj) if dist_obj is not None and hasattr(dist_obj, "__len__") else 0

    rel_count = 0
    rel_sum_phi = 0.0
    big_phi: float | None = None
    big_phi_suspect = False
    if formalism != "IIT_3_0":
        rel_obj = getattr(target, "relations", getattr(analysis, "relations", None))
        num_rel_attr = getattr(rel_obj, "num_relations", None) if rel_obj is not None else None
        if num_rel_attr is not None:
            rel_count = int(num_rel_attr() if callable(num_rel_attr) else num_rel_attr)
        elif rel_obj is not None and hasattr(rel_obj, "__len__"):
            rel_count = len(rel_obj)
        else:
            rel_count = 0
        sum_attr = getattr(target, "sum_phi_relations", None)
        if sum_attr is None and rel_obj is not None:
            sum_attr = getattr(rel_obj, "sum_phi", 0.0)
        rel_sum_phi = float(sum_attr() if callable(sum_attr) else (sum_attr or 0.0))
        bp_raw = getattr(analysis, "big_phi", None)
        if bp_raw is not None:
            big_phi = float(bp_raw)
            if not math.isfinite(big_phi) or (rel_sum_phi > 0 and big_phi > 10.0 * rel_sum_phi):
                big_phi_suspect = True

    complexes_out: list[dict[str, Any]] | None = None
    if with_complexes:
        cxs = list(substrate.complexes(state, formalism=formalism, parallel=False, progress=False))
        complexes_out = []
        for cx in cxs:
            idxs = getattr(cx, "node_indices", [])
            complexes_out.append({
                "node_indices": list(idxs),
                "node_labels": [labels[i] for i in idxs] if idxs else [],
                "phi": float(getattr(cx, "phi", 0.0)),
                "is_maximal": bool(getattr(cx, "is_maximal", False)),
            })

    posterior_out: dict[str, Any] | None = None
    if posterior_samples > 0:
        pp = pyphi_estimate.phi_posterior(
            posterior, state, n_samples=posterior_samples, seed=seed, formalism=formalism, parallel=False, progress=False
        )
        q_fn = getattr(pp, "quantiles", None)
        q_vals = q_fn((0.05, 0.5, 0.95)) if callable(q_fn) else None
        posterior_out = {
            "n_samples": posterior_samples,
            "p_positive": float(getattr(pp, "p_positive", 0.0)),
            "p_unreachable": float(getattr(pp, "p_unreachable", 0.0)),
            "quantiles_05_50_95": [float(v) for v in q_vals] if q_vals is not None else None,
        }

    surrogate_out: dict[str, Any] | None = None
    if surrogate_runs > 0:
        rng = np.random.default_rng(seed)
        null_phis: list[float] = []
        for _ in range(surrogate_runs):
            perm = bits.copy()
            for col in range(perm.shape[1]):
                rng.shuffle(perm[:, col])
            p_post = pyphi_estimate.estimate_substrate(perm, regime="observational", prior=0.05, **{label_kw: labels})
            p_sub = p_post.mean_substrate()
            p_state = tuple(int(perm[-1, i]) for i in range(perm.shape[1]))
            p_an = pyphi.analyze(p_sub, p_state, formalism=formalism, parallel=False, progress=False)
            null_phis.append(float(getattr(p_an, "phi", 0.0)))
        null_arr = np.array(null_phis, dtype=np.float64)
        p_val = float(np.mean(null_arr >= varphi_s))
        surrogate_out = {
            "n_runs": surrogate_runs,
            "null_mean": float(np.mean(null_arr)),
            "null_p95": float(np.percentile(null_arr, 95)),
            "p_value": p_val,
        }

    # TPM state coverage
    states_int = np.zeros(len(bits), dtype=np.int64)
    for col in range(bits.shape[1]):
        states_int = (states_int * alphabet) + bits[:, col].astype(np.int64)
    visited = int(len(np.unique(states_int)))
    total_states = int(alphabet ** bits.shape[1])

    return {
        "formalism": formalism,
        "effective_mip_search": effective_mip,
        "alphabet": alphabet,
        "compute": compute_mode,
        "tpm_sha256": tpm_sha256,
        "unit": "bits" if formalism == "IIT_3_0" else "ibits",
        "n_nodes": len(labels),
        "labels": labels,
        "state": list(state),
        "varphi_s": varphi_s,
        "big_phi": big_phi,
        "big_phi_suspect": big_phi_suspect,
        "distinctions_count": dist_count,
        "relations_count": rel_count,
        "relations_sum_phi": rel_sum_phi,
        "tpm_coverage": {
            "visited_states": visited,
            "total_states": total_states,
            "coverage_fraction": round(visited / total_states, 4),
            "transitions": int(max(0, len(bits) - 1)),
        },
        "sia": _extract_sia_structured(analysis),
        "complexes": complexes_out,
        "phi_posterior": posterior_out,
        "surrogate_null": surrogate_out,
        "wall_time_s": round(time.perf_counter() - t0, 4),
    }


# ---------------------------------------------------------------------------
# Synthetic positive & negative controls
# ---------------------------------------------------------------------------

def run_synthetic_controls(formalisms: list[str], seed: int = 42) -> dict[str, Any]:
    rng = np.random.default_rng(seed)
    t_len = 512
    # Negative control: 4 independent Bernoulli(0.5) nodes
    neg_bits = rng.integers(0, 2, size=(t_len, 4), dtype=np.int8)
    # Positive control: coupled ring with noisy lag-1 feedback
    pos_bits = np.zeros((t_len, 4), dtype=np.int8)
    pos_bits[0] = rng.integers(0, 2, size=4, dtype=np.int8)
    for t in range(1, t_len):
        for i in range(4):
            prev_neighbor = pos_bits[t - 1, (i - 1) % 4]
            self_prev = pos_bits[t - 1, i]
            p = 0.80 if (prev_neighbor ^ self_prev) == 1 else 0.20
            pos_bits[t, i] = 1 if rng.random() < p else 0

    out: dict[str, Any] = {}
    for form in formalisms:
        out[form] = {
            "negative_independent": _run_pyphi_on_matrix(
                neg_bits, ["ind_0", "ind_1", "ind_2", "ind_3"], form, with_complexes=False
            ),
            "positive_coupled_ring": _run_pyphi_on_matrix(
                pos_bits, ["ring_0", "ring_1", "ring_2", "ring_3"], form, with_complexes=False
            ),
        }
    return out


# ---------------------------------------------------------------------------
# Recorte assembly & runner
# ---------------------------------------------------------------------------

RECORTES_META = {
    "A": {
        "title": "Malha Viva Bus + LLM + Shadow",
        "common_cause_warning": False,
        "nodes": ["chi_eff_norm", "spiking_q_eta", "music_resonance_score", "mesh_loss", "maat"],
    },
    "B": {
        "title": "Polos Constitutivos da Dodecatíade (Teste de Codificação / Causa Comum)",
        "common_cause_warning": True,
        "nodes": ["aleph", "sigma", "epsilon", "omega", "zeta", "maat"],
    },
    "C": {
        "title": "Controle Homeostático + Admissibilidade",
        "common_cause_warning": False,
        "nodes": ["regulatory_norm", "admissibility_duration", "admissibility_rizo", "epsilon", "qbf_bias"],
    },
    "D": {
        "title": "Fases do Loop Fechado (phase_traces)",
        "common_cause_warning": False,
        "nodes": ["phase_sensory_input", "phase_qualia", "phase_narrative", "phase_meaning_maker", "phase_expectation", "phase_sovereign_logic"],
    },
}


def run_recortes(
    run_root: Path,
    recortes: list[str],
    window_sec: int,
    bucket_s: float,
    binarizacao: str,
    formalisms: list[str],
    posterior_samples: int,
    with_complexes: bool,
    surrogate_runs: int,
    dry_run: bool,
    alphabet: int = 2,
    mip_search: str = "EXACT",
    compute_mode: str = "full",
) -> dict[str, Any]:
    now_ts = time.time()
    min_ts = now_ts - float(window_sec)
    grid_ts = np.arange(min_ts, now_ts, bucket_s, dtype=np.float64)

    raw_pool: dict[str, list[tuple[float, float]]] = {}
    raw_pool.update(_load_loop_cycles(run_root, min_ts))
    raw_pool.update(_load_shadow_cycles(run_root, min_ts))
    raw_pool.update(_load_phase_traces(run_root, min_ts))
    raw_pool.update(_load_mesh_channels(run_root, min_ts))
    raw_pool.update(_load_admissibility_channels(run_root, min_ts))
    raw_pool.update(_load_bus_channels(run_root, min_ts))

    results: dict[str, Any] = {}
    for rec_id in recortes:
        meta = RECORTES_META[rec_id]
        cand_names = meta["nodes"]
        sub_series = {k: raw_pool.get(k, []) for k in cand_names}
        max_stale = 120.0 if rec_id == "A" else 5.0
        aligned = _align_series_to_grid(sub_series, grid_ts, max_stale_s=max_stale)

        valid_cols: list[np.ndarray] = []
        valid_labels: list[str] = []
        node_diag: dict[str, Any] = {}
        exclusions: dict[str, str] = {}

        for name in cand_names:
            bits, diag, err = _discretize_series(aligned[name], method=binarizacao, alphabet=alphabet)
            diag["raw_samples"] = len(sub_series[name])
            node_diag[name] = diag
            if err is not None or bits is None:
                exclusions[name] = err or "excluded"
            else:
                valid_cols.append(bits)
                valid_labels.append(name)

        rec_out: dict[str, Any] = {
            "title": meta["title"],
            "common_cause_warning": meta["common_cause_warning"],
            "candidate_nodes": cand_names,
            "active_nodes": valid_labels,
            "exclusions": exclusions,
            "node_diagnostics": node_diag,
            "grid_len": int(len(grid_ts)),
        }

        if dry_run:
            rec_out["status"] = "dry_run"
        elif len(valid_labels) < 2:
            rec_out["status"] = "skipped_insufficient_nodes"
        else:
            bits_mat = np.column_stack(valid_cols)
            rec_out["status"] = "evaluated"
            rec_out["formalisms"] = {}
            for form in formalisms:
                try:
                    rec_out["formalisms"][form] = _run_pyphi_on_matrix(
                        bits_mat,
                        valid_labels,
                        formalism=form,
                        posterior_samples=posterior_samples,
                        with_complexes=with_complexes,
                        surrogate_runs=surrogate_runs,
                        alphabet=alphabet,
                        mip_search=mip_search,
                        compute_mode=compute_mode,
                    )
                except Exception as exc:  # noqa: BLE001
                    rec_out["formalisms"][form] = {
                        "status": "error",
                        "error": str(exc),
                        "phi": None,
                    }
        results[rec_id] = rec_out
    return results


def main() -> int:
    default_root = Path(os.environ.get("OMNIMIND_RUN_ROOT", str(Path.home() / ".local/share/omnimind/run")))
    default_audit = Path(os.environ.get("OMNIMIND_AUDIT_DIR", str(Path.home() / ".local/share/omnimind/audits")))

    ap = argparse.ArgumentParser(description="OmniMind PyPhi v2 empirical cross-channel explorer")
    ap.add_argument("--run-root", type=Path, default=default_root)
    ap.add_argument("--audit-dir", type=Path, default=default_audit)
    ap.add_argument("--recorte", default="all", help="A, B, C, D, or all (comma-separated allowed)")
    ap.add_argument("--window-sec", type=int, default=512)
    ap.add_argument("--bucket-s", type=float, default=1.0)
    ap.add_argument("--binarizacao", choices=["delta_mad", "delta_percentil", "level_percentil"], default="delta_mad")
    ap.add_argument("--formalismos", default="IIT_4_0_2026")
    ap.add_argument("--posterior-samples", type=int, default=0)
    ap.add_argument("--surrogate", type=int, default=0)
    ap.add_argument("--with-complexes", action="store_true")
    ap.add_argument("--run-controls", action="store_true")
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--alphabet", type=int, choices=[2, 3], default=2)
    ap.add_argument("--mip-search", choices=["EXACT", "UPPER_BOUND"], default="EXACT")
    ap.add_argument("--compute", choices=["full", "sia"], default="full")
    args = ap.parse_args()

    recortes = ["A", "B", "C", "D"] if args.recorte == "all" else [r.strip().upper() for r in args.recorte.split(",") if r.strip()]
    formalisms = [f.strip() for f in args.formalismos.split(",") if f.strip()]

    payload: dict[str, Any] = {
        "timestamp_utc": datetime.now(timezone.utc).isoformat(),
        "pyphi_version": getattr(pyphi, "__version__", "unknown"),
        "run_root": str(args.run_root),
        "window_sec": args.window_sec,
        "bucket_s": args.bucket_s,
        "binarizacao": args.binarizacao,
        "formalisms": formalisms,
    }
    if args.run_controls:
        payload["synthetic_controls"] = run_synthetic_controls(formalisms)
    payload["recortes"] = run_recortes(
        run_root=args.run_root,
        recortes=recortes,
        window_sec=args.window_sec,
        bucket_s=args.bucket_s,
        binarizacao=args.binarizacao,
        formalisms=formalisms,
        posterior_samples=args.posterior_samples,
        with_complexes=args.with_complexes,
        surrogate_runs=args.surrogate,
        dry_run=args.dry_run,
        alphabet=args.alphabet,
        mip_search=args.mip_search,
        compute_mode=args.compute,
    )

    def _sanitize_json(obj: Any) -> Any:
        if isinstance(obj, float):
            return obj if math.isfinite(obj) else None
        if isinstance(obj, dict):
            return {k: _sanitize_json(v) for k, v in obj.items()}
        if isinstance(obj, list):
            return [_sanitize_json(v) for v in obj]
        return obj

    args.audit_dir.mkdir(parents=True, exist_ok=True)
    ts_tag = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    out_json = args.audit_dir / f"iit4_v2_{ts_tag}.json"
    out_json.write_text(json.dumps(_sanitize_json(payload), indent=2, allow_nan=False), encoding="utf-8")
    os.chmod(out_json, 0o600)
    print(json.dumps({"ok": True, "json_report": str(out_json), "recortes_keys": list(payload["recortes"].keys())}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
