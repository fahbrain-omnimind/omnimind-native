#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Offline IIT 4.0 (PyPhi 2.0, Albantakis et al. 2023 / Mayner, Marshall & Tononi 2026)
empirical inter-daemon analysis for the OmniMind runtime (CPU-only).

Reads real aligned time series from active/restored daemon SQLite databases
under ``run_root`` (``state.sqlite`` via read-only URI), binarizes each node
trajectory around its empirical median, estimates the empirical state-by-node
TPM P(X_{i,t+1}=1 | S_t) from observed transitions (with Laplace smoothing),
and executes ``pyphi.analyze(..., formalism="IIT_4_0_2026")``.
"""

from __future__ import annotations

import argparse
import json
import logging
import os
import resource
import sqlite3
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

import numpy as np

os.environ.setdefault("PYPHI_WELCOME_OFF", "1")
import pyphi  # type: ignore  # noqa: E402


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


def _default_base_dir() -> Path:
    env_root = os.environ.get("OMNIMIND_RUN_ROOT")
    if env_root:
        return Path(env_root)
    return Path.home() / ".local" / "share" / "omnimind" / "run"


def _default_audit_dir() -> Path:
    env_dir = os.environ.get("OMNI_AUDIT_DIR")
    if env_dir:
        return Path(env_dir)
    return Path(tempfile.gettempdir()) / "omnimind" / "audits"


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
    }


def _read_daemon_series(run_root: Path, daemon: str, limit: int = 512) -> np.ndarray:
    """Read a real scalar metric time series from `<run_root>/<daemon>/state.sqlite` (mode=ro)."""
    db_path = run_root / daemon / "state.sqlite"
    if not db_path.is_file():
        return np.array([], dtype=float)
    try:
        uri = f"{db_path.resolve().as_uri()}?mode=ro"
        con = sqlite3.connect(uri, uri=True, timeout=2.0)
    except sqlite3.Error:
        return np.array([], dtype=float)
    try:
        # Prefer service_metrics numeric values (present across all 14 services)
        rows = con.execute(
            "SELECT value FROM service_metrics WHERE value IS NOT NULL ORDER BY cycle DESC LIMIT ?",
            (limit,),
        ).fetchall()
        vals = [float(r[0]) for r in reversed(rows) if r[0] is not None and np.isfinite(float(r[0]))]
        return np.asarray(vals, dtype=float)
    except sqlite3.Error:
        return np.array([], dtype=float)
    finally:
        con.close()


def _binarize_series(series: np.ndarray) -> np.ndarray:
    if series.size == 0:
        return np.array([], dtype=int)
    med = float(np.median(series))
    bits = (series > med).astype(int)
    if bits.sum() == 0 or bits.sum() == bits.size:
        mean = float(np.mean(series))
        bits = (series >= mean).astype(int)
    return bits


def _estimate_empirical_tpm(
    node_series: list[np.ndarray],
    alpha: float = 0.5,
) -> tuple[np.ndarray, tuple[int, ...], int]:
    """Estimate state-by-node TPM P(X_{i,t+1}=1 | S_t) directly from empirical transitions."""
    n = len(node_series)
    min_len = min((len(s) for s in node_series), default=0)
    if min_len < 4:
        raise ValueError(f"Insufficient aligned samples across nodes (min_len={min_len})")

    aligned = np.column_stack([_binarize_series(s[-min_len:]) for s in node_series])
    n_states = 1 << n
    ones = np.zeros((n_states, n), dtype=float)
    counts = np.zeros(n_states, dtype=float)

    for t in range(min_len - 1):
        s_idx = 0
        for i in range(n):
            if aligned[t, i]:
                s_idx |= 1 << i
        counts[s_idx] += 1.0
        ones[s_idx, :] += aligned[t + 1, :]

    # Laplace/Dirichlet smoothing ensures well-defined conditional probabilities [0, 1]
    tpm = (ones + alpha) / (counts[:, None] + 2.0 * alpha)
    current_state = tuple(int(aligned[-1, i]) for i in range(n))
    return tpm, current_state, min_len - 1


def _build_empirical_substrate(
    run_root: Path,
    mode: str = "superclusters",
    n_daemons: int = 4,
    window: int = 512,
) -> tuple[pyphi.Substrate, tuple[int, ...], dict[str, Any], int]:
    if mode == "daemons":
        nodes = DEFAULT_DAEMON_NODES[: max(2, min(n_daemons, len(DEFAULT_DAEMON_NODES)))]
        labels = nodes
        node_series = [_read_daemon_series(run_root, d, limit=window) for d in nodes]
        summaries = {d: _read_daemon_metrics(run_root, d) for d in nodes}
    else:
        clusters = SUPER_CLUSTERS_5 if mode == "superclusters5" else SUPER_CLUSTERS
        labels = tuple(name for name, _ in clusters)
        node_series = []
        summaries = {}
        for cname, members in clusters:
            member_infos = [_read_daemon_metrics(run_root, m) for m in members]
            member_series = [_read_daemon_series(run_root, m, limit=window) for m in members]
            valid = [s for s in member_series if len(s) > 0]
            if valid:
                m_min = min(len(s) for s in valid)
                # Aggregate standardized z-scores across cluster members
                z_stack = []
                for s in valid:
                    seg = s[-m_min:]
                    std = float(np.std(seg))
                    z_stack.append((seg - float(np.mean(seg))) / (std if std > 1e-12 else 1.0))
                agg_series = np.mean(np.column_stack(z_stack), axis=1)
            else:
                agg_series = np.array([], dtype=float)
            node_series.append(agg_series)
            op_count = sum(1 for info in member_infos if info.get("operational"))
            avg_ok_ratio = float(np.mean([float(info.get("ok_ratio", 0.0)) for info in member_infos]))
            summaries[cname] = {
                "members": member_infos,
                "operational_count": op_count,
                "total_members": len(members),
                "avg_ok_ratio": round(avg_ok_ratio, 4),
                "samples_used": int(len(agg_series)),
            }

    tpm, current_state, transitions = _estimate_empirical_tpm(node_series)
    substrate = pyphi.Substrate(tpm, node_labels=labels)
    return substrate, current_state, summaries, transitions


def _extract_sia_telemetry(analysis: Any) -> dict[str, Any]:
    """Safely extract System Integrated Information (SIA) and cut telemetry from a PyPhi analysis."""
    sia = getattr(analysis, "sia", None)
    if sia is None:
        return {"available": False}
    cut = getattr(sia, "cut", None)
    cause = getattr(sia, "cause", None)
    effect = getattr(sia, "effect", None)
    return {
        "available": True,
        "sia_phi_ibits": float(getattr(sia, "phi", getattr(analysis, "phi", 0.0))),
        "cut": str(cut) if cut is not None else None,
        "cause_state": str(getattr(cause, "state", cause)) if cause is not None else None,
        "effect_state": str(getattr(effect, "state", effect)) if effect is not None else None,
        "partition": str(getattr(sia, "partition", None)) if getattr(sia, "partition", None) is not None else None,
    }


def run_offline_analysis(
    run_root: Path,
    audit_dir: Path,
    formalism: str = "IIT_4_0_2026",
    mode: str = "superclusters",
    n_daemons: int = 4,
    window: int = 512,
    parallel: bool = False,
    progress: bool = False,
    log_file: Path | None = None,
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
        rss_before_mb = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024.0
        wall_start = time.perf_counter()
        cpu_start = time.process_time()

        substrate, state, summaries, transitions = _build_empirical_substrate(
            run_root, mode=mode, n_daemons=n_daemons, window=window
        )
        pyphi_logger.info(
            "Starting pyphi.analyze formalism=%s mode=%s nodes=%d tpm_states=%d window=%d parallel=%s",
            formalism,
            mode,
            len(substrate.node_labels),
            1 << len(substrate.node_labels),
            window,
            parallel,
        )
        analysis = pyphi.analyze(
            substrate,
            state,
            formalism=formalism,
            parallel=parallel,
            progress=progress,
        )
        wall_time_s = time.perf_counter() - wall_start
        cpu_time_s = time.process_time() - cpu_start
        peak_rss_mb = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024.0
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
    distinctions_count = len(analysis.distinctions) if hasattr(analysis, "distinctions") else 0
    rel_obj = getattr(analysis, "relations", None)
    relations_count = len(rel_obj) if rel_obj is not None and hasattr(rel_obj, "__len__") else 0
    rel_attr = getattr(rel_obj, "sum_phi", 0.0) if rel_obj is not None else 0.0
    rel_phi = float(rel_attr() if callable(rel_attr) else rel_attr)
    sia_telemetry = _extract_sia_telemetry(analysis)
    resource_telemetry = {
        "n_nodes": len(substrate.node_labels),
        "tpm_states": 1 << len(substrate.node_labels),
        "window": int(window),
        "parallel": bool(parallel),
        "cpu_count": os.cpu_count(),
        "wall_time_s": round(wall_time_s, 4),
        "cpu_time_s": round(cpu_time_s, 4),
        "rss_before_mb": round(rss_before_mb, 2),
        "peak_rss_mb": round(peak_rss_mb, 2),
    }

    result: dict[str, Any] = {
        "timestamp_utc": ts,
        "metric_id": f"iit4_pyphi_{formalism.lower()}_empirical_tpm_v2",
        "formalism": formalism,
        "unit": "ibits",
        "pyphi_version": str(getattr(pyphi, "__version__", "unknown")),
        "run_root": str(run_root),
        "mode": mode,
        "node_labels": list(substrate.node_labels),
        "state": list(state),
        "transitions_observed": int(transitions),
        "varphi_s_ibits": float(analysis.phi),
        "big_phi_ibits": float(analysis.big_phi) if getattr(analysis, "big_phi", None) is not None else None,
        "distinctions_count": int(distinctions_count),
        "relations_count": int(relations_count),
        "relations_sum_phi_ibits": rel_phi,
        "sia_telemetry": sia_telemetry,
        "resource_telemetry": resource_telemetry,
        "log_file": str(log_file) if log_file is not None else None,
        "nodes_summary": summaries,
        "scope_note": (
            "Offline CPU-only IIT 4.0 analysis over empirical state transitions from daemon SQLite DBs "
            "(Albantakis et al. 2023; Mayner, Marshall & Tononi 2026)."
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
        f"- **PyPhi**: `{result['pyphi_version']}` | **Formalism**: `{formalism}` | **Unit**: `ibits`",
        f"- **Run root**: `{run_root}` | **Mode**: `{mode}` | **Transitions**: `{transitions}`",
        f"- **State**: `{result['state']}` over `{result['node_labels']}`",
        f"- **System Integrated Information (varphi_s)**: `{result['varphi_s_ibits']:.6f} ibits`",
        f"- **Structure Integrated Information (Phi)**: `{result['big_phi_ibits']}`",
        f"- **Distinctions**: `{distinctions_count}` | **Relations**: `{relations_count}` (sum(phi)=`{rel_phi:.6f} ibits`)",
        f"- **Cost Telemetry**: `wall={resource_telemetry['wall_time_s']}s` | `cpu={resource_telemetry['cpu_time_s']}s` | `peak_rss={resource_telemetry['peak_rss_mb']} MB` | `tpm_states={resource_telemetry['tpm_states']}`",
        f"- **SIA Cut**: `{sia_telemetry.get('cut')}`",
    ]
    md_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    os.chmod(md_path, 0o600)

    result["json_report"] = str(json_path)
    result["md_report"] = str(md_path)
    return result


def main() -> int:
    parser = argparse.ArgumentParser(description="Offline CPU-only IIT 4.0 VM daemon empirical analysis")
    parser.add_argument("--run-root", type=Path, default=_default_base_dir())
    parser.add_argument("--audit-dir", type=Path, default=_default_audit_dir())
    parser.add_argument("--formalism", choices=("IIT_4_0_2026", "IIT_4_0_2023", "IIT_3_0"), default="IIT_4_0_2026")
    parser.add_argument("--mode", choices=("superclusters", "superclusters5", "daemons"), default="superclusters")
    parser.add_argument("--n-daemons", type=int, default=4)
    parser.add_argument("--window", type=int, default=512)
    parser.add_argument("--parallel", action="store_true")
    parser.add_argument("--progress", action="store_true")
    parser.add_argument("--log-file", type=Path, default=None)
    args = parser.parse_args()

    res = run_offline_analysis(
        args.run_root,
        args.audit_dir,
        formalism=args.formalism,
        mode=args.mode,
        n_daemons=args.n_daemons,
        window=args.window,
        parallel=args.parallel,
        progress=args.progress,
        log_file=args.log_file,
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
        "resource_telemetry": res["resource_telemetry"],
        "sia_telemetry": res["sia_telemetry"],
        "json_report": res["json_report"],
        "md_report": res["md_report"],
    }, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
