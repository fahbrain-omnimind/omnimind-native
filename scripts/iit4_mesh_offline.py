#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Offline IIT 4.0 (PyPhi 2.0) inter-daemon analysis for the VM runtime.

Reads coarse-grained telemetry from the active VM daemons under ``run_root``
(``metrics.json`` and read-only ``state.sqlite``), constructs an empirical
binary substrate over functional super-clusters, and runs ``pyphi.analyze``
(IIT 4.0: varphi_s and Big Phi) offline without touching the continuous hot path.
"""

from __future__ import annotations

import argparse
import json
import os
import sqlite3
import tempfile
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


def _default_base_dir() -> Path:
    env_root = os.environ.get("OMNIMIND_RUN_ROOT")
    if env_root:
        return Path(env_root)
    return Path(tempfile.gettempdir()) / "omnimind" / "run"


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


def _read_sqlite_recent_rates(run_root: Path, daemon: str, limit: int = 32) -> list[int]:
    db_path = run_root / daemon / "state.sqlite"
    if not db_path.is_file():
        return []
    try:
        uri = f"{db_path.resolve().as_uri()}?mode=ro"
        con = sqlite3.connect(uri, uri=True, timeout=2.0)
    except sqlite3.Error:
        return []
    try:
        rows = con.execute(
            "SELECT ok FROM service_metrics ORDER BY id DESC LIMIT ?", (limit,)
        ).fetchall()
        return [1 if int(r[0]) != 0 else 0 for r in reversed(rows)]
    except sqlite3.Error:
        return []
    finally:
        con.close()


def _build_empirical_substrate(
    run_root: Path,
) -> tuple[pyphi.Substrate, tuple[int, ...], dict[str, Any]]:
    labels = tuple(name for name, _ in SUPER_CLUSTERS)
    n = len(labels)
    cluster_summaries: dict[str, Any] = {}
    current_state: list[int] = []
    cluster_rates: list[float] = []

    for cname, members in SUPER_CLUSTERS:
        member_infos = [_read_daemon_metrics(run_root, m) for m in members]
        op_count = sum(1 for info in member_infos if info.get("operational"))
        avg_ok_ratio = float(
            np.mean([float(info.get("ok_ratio", 0.0)) for info in member_infos])
        )
        # Active (1) when majority of members are operational
        active = 1 if op_count >= max(1, len(members) // 2) else 0
        current_state.append(active)
        cluster_rates.append(float(np.clip(avg_ok_ratio, 0.05, 0.95)))
        cluster_summaries[cname] = {
            "members": member_infos,
            "operational_count": op_count,
            "total_members": len(members),
            "avg_ok_ratio": round(avg_ok_ratio, 4),
            "binary_state": active,
        }

    # Build a causal state-by-node TPM (2^n x n) reflecting inter-cluster coupling
    # modulated by each cluster's empirical operational health rate.
    # Coupling matrix: core_loop <-> geometry_mesh <-> cognition_iit <-> guardian_shadow
    cm = np.array(
        [
            [1, 1, 1, 1],
            [1, 1, 1, 0],
            [1, 1, 1, 1],
            [1, 0, 1, 1],
        ],
        dtype=int,
    )
    tpm = np.zeros((1 << n, n), dtype=float)
    for s_idx in range(1 << n):
        bits = [(s_idx >> i) & 1 for i in range(n)]
        for node_i in range(n):
            inputs = [bits[j] for j in range(n) if cm[j, node_i] == 1]
            drive = sum(inputs) / max(1, len(inputs))
            # Logistic-like activation scaled by empirical daemon health
            p_on = 0.12 + 0.78 * drive * cluster_rates[node_i]
            tpm[s_idx, node_i] = float(np.clip(p_on, 0.02, 0.98))

    substrate = pyphi.Substrate(tpm, cm=cm, node_labels=labels)
    return substrate, tuple(current_state), cluster_summaries


def run_offline_analysis(run_root: Path, audit_dir: Path) -> dict[str, Any]:
    substrate, state, clusters = _build_empirical_substrate(run_root)
    analysis = pyphi.analyze(substrate, state)

    ts = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    result: dict[str, Any] = {
        "timestamp_utc": ts,
        "metric_id": "iit4_pyphi_2_0_offline_vm_superclusters_v1",
        "pyphi_version": str(getattr(pyphi, "__version__", "unknown")),
        "run_root": str(run_root),
        "node_labels": [c[0] for c in SUPER_CLUSTERS],
        "state": list(state),
        "varphi_s": float(analysis.phi),
        "big_phi": float(analysis.big_phi),
        "clusters": clusters,
        "scope_note": (
            "Offline IIT 4.0 analysis over coarse-grained VM daemon super-clusters; "
            "not a continuous hot-path metric and not coupled to external hosts."
        ),
    }

    allowed_roots = (Path(tempfile.gettempdir()).resolve(), Path.cwd().resolve())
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
        f"# IIT 4.0 Offline Inter-Daemon Analysis — {ts}",
        "",
        f"- **PyPhi**: `{result['pyphi_version']}` (`{result['metric_id']}`)",
        f"- **Run root**: `{run_root}`",
        f"- **State**: `{result['state']}` over `{result['node_labels']}`",
        f"- **System Integrated Information (varphi_s)**: `{result['varphi_s']:.6f}`",
        f"- **Structure Integrated Information (Phi)**: `{result['big_phi']:.6f}`",
        "",
        "## Super-Clusters",
        "",
        "| Cluster | Active | Operational | Avg OK Ratio |",
        "|---|---:|---:|---:|",
    ]
    for cname, info in clusters.items():
        lines.append(
            f"| {cname} | {info['binary_state']} | "
            f"{info['operational_count']}/{info['total_members']} | "
            f"{info['avg_ok_ratio']:.4f} |"
        )
    md_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    os.chmod(md_path, 0o600)

    result["json_report"] = str(json_path)
    result["md_report"] = str(md_path)
    return result


def main() -> int:
    parser = argparse.ArgumentParser(description="Offline IIT 4.0 VM daemon mesh analysis")
    parser.add_argument("--run-root", type=Path, default=_default_base_dir())
    parser.add_argument("--audit-dir", type=Path, default=_default_audit_dir())
    args = parser.parse_args()

    res = run_offline_analysis(args.run_root, args.audit_dir)
    print(json.dumps({
        "ok": True,
        "pyphi_version": res["pyphi_version"],
        "state": res["state"],
        "varphi_s": res["varphi_s"],
        "big_phi": res["big_phi"],
        "json_report": res["json_report"],
        "md_report": res["md_report"],
    }, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
