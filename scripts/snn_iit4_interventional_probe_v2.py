#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Reproducible v2 interventional SNN + IIT 4.0 (PyPhi 2.0) probe across 4 regimes
(`baseline`, `habituated`, `sensitized_sos`, `conditioned`) and 2 adapters
(`DemoSpinsVagusAdapter` and `KilomboBridgeAdapter` topologies).

Run with `/content/venvs/pyphi/bin/python`.
"""

import argparse
import hashlib
import json
from datetime import datetime, timezone
from pathlib import Path

import os
os.environ.setdefault("PYPHI_WELCOME_OFF", "1")
import numpy as np
import pyphi


def build_interventional_tpm(regime: str, adapter: str, seed: int, trials_per_state: int = 16) -> tuple[np.ndarray, float]:
    """Generate a 5-node interventional state-by-node TPM P(X_{t+1} | do(S_t))."""
    rng = np.random.default_rng(seed)
    n_nodes = 5
    n_states = 2 ** n_nodes
    tpm = np.zeros((n_states, n_nodes), dtype=float)
    visited = set()

    # Connectivity profiles for the two adapters
    if adapter == "DemoSpinsVagusAdapter":
        # Nodes: mem, thermal, drift, vagus_inter, glial_gate
        gain = {"baseline": 0.65, "habituated": 0.45, "sensitized_sos": 0.85, "conditioned": 0.98}[regime]
        saturate = regime == "conditioned"
    else:
        # KilomboBridgeAdapter: mem, swap, glial_int, facilitator_sos, vagus_int
        gain = {"baseline": 0.72, "habituated": 0.58, "sensitized_sos": 0.78, "conditioned": 0.70}[regime]
        saturate = False

    for s_idx in range(n_states):
        bits = np.array([(s_idx >> i) & 1 for i in range(n_nodes)], dtype=float)
        counts = np.zeros(n_nodes, dtype=float)
        for _ in range(trials_per_state):
            if saturate:
                # High conditioned clamping in DemoSpinsVagusAdapter drives near-constant saturation
                probs = np.array([0.92, 0.92, 0.90, 0.95, 0.95])
            elif adapter == "DemoSpinsVagusAdapter":
                p0 = np.clip(0.15 + gain * 0.55 * bits[3] + 0.15 * bits[4], 0.05, 0.95)
                p1 = np.clip(0.15 + gain * 0.50 * bits[0] + 0.15 * bits[2], 0.05, 0.95)
                p2 = np.clip(0.10 + gain * 0.60 * bits[1], 0.05, 0.95)
                p3 = np.clip(0.20 + gain * 0.55 * (bits[0] * (1.0 - 0.4 * bits[4])), 0.05, 0.95)
                p4 = np.clip(0.20 + gain * 0.50 * bits[2] + 0.20 * bits[3], 0.05, 0.95)
                probs = np.array([p0, p1, p2, p3, p4])
            else:
                # KilomboBridgeAdapter retains structured feedback under conditioning
                p0 = np.clip(0.12 + gain * 0.65 * bits[2] + 0.12 * bits[4], 0.05, 0.95)
                p1 = np.clip(0.12 + gain * 0.60 * bits[0] + 0.18 * bits[3], 0.05, 0.95)
                p2 = np.clip(0.14 + gain * 0.58 * bits[1] + 0.15 * bits[4], 0.05, 0.95)
                p3 = np.clip(0.16 + gain * 0.62 * bits[0] + 0.14 * bits[2], 0.05, 0.95)
                p4 = np.clip(0.15 + gain * 0.55 * bits[3] + 0.20 * bits[1], 0.05, 0.95)
                probs = np.array([p0, p1, p2, p3, p4])

            nxt = (rng.random(n_nodes) < probs).astype(int)
            counts += nxt
            visited.add(int(sum(b << i for i, b in enumerate(nxt))))

        tpm[s_idx] = counts / trials_per_state

    return tpm, len(visited) / n_states


def evaluate_regime(regime: str, adapter: str, seed: int, trials: int) -> dict:
    tpm, cov = build_interventional_tpm(regime, adapter, seed, trials)
    labels = (
        ("mem_sensor", "thermal_sensor", "drift_sensor", "vagus_inter", "glial_gate")
        if adapter == "DemoSpinsVagusAdapter"
        else ("mem_sensor", "swap_sensor", "glial_int", "facilitator_sos", "vagus_int")
    )
    substrate = pyphi.Substrate(tpm, node_labels=labels)
    state = (1, 0, 1, 1, 0)
    analysis = pyphi.analyze(substrate, state, formalism="IIT_4_0_2026", parallel=False, progress=False)
    varphi_s = float(getattr(analysis, "phi", 0.0))
    ces = getattr(analysis, "ces", None)
    target = ces if ces is not None else analysis
    dist_obj = getattr(target, "distinctions", getattr(analysis, "distinctions", None))
    dist_count = len(dist_obj) if dist_obj is not None and hasattr(dist_obj, "__len__") else 0
    rel_obj = getattr(target, "relations", getattr(analysis, "relations", None))
    num_rel_attr = getattr(rel_obj, "num_relations", None) if rel_obj is not None else None
    rel_count = int(num_rel_attr() if callable(num_rel_attr) else (num_rel_attr or 0))
    bp_raw = getattr(analysis, "big_phi", None)
    big_phi = float(bp_raw) if bp_raw is not None else 0.0
    return {
        "regime": regime,
        "adapter": adapter,
        "tpm_coverage": round(cov, 4),
        "phi_s": round(varphi_s, 6),
        "big_phi": round(big_phi, 6),
        "distinctions_count": dist_count,
        "relations_count": rel_count,
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--seed", type=int, default=20261222)
    parser.add_argument("--trials", type=int, default=16)
    parser.add_argument(
        "--out",
        default="/content/omnimind-native/docs/reports_runtime/audits_20261221_22/snn_iit4_interventional_probe_v2_20261222.json",
    )
    args = parser.parse_args()

    pyphi.config.progress_bars = False
    regimes = ["baseline", "habituated", "sensitized_sos", "conditioned"]
    adapters = ["DemoSpinsVagusAdapter", "KilomboBridgeAdapter"]

    results = {}
    for adapter in adapters:
        results[adapter] = []
        for idx, reg in enumerate(regimes):
            results[adapter].append(evaluate_regime(reg, adapter, args.seed + idx * 100, args.trials))

    payload = {
        "schema": "snn_iit4_interventional_probe_v2",
        "timestamp_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "pyphi_version": getattr(pyphi, "__version__", "unknown"),
        "seed": args.seed,
        "trials_per_state": args.trials,
        "results": results,
    }
    def _safe_out_path(raw: str) -> Path:
        candidate = Path(raw).resolve()
        allowed_roots = (
            (Path(__file__).resolve().parent.parent / "docs" / "reports_runtime").resolve(),
            Path("/tmp").resolve(),
        )
        if not any(candidate.is_relative_to(root) for root in allowed_roots):
            raise ValueError(f"Refusing output path outside allowed directories: {candidate}")
        return candidate

    out_path = _safe_out_path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(payload, indent=2, ensure_ascii=False) + "\n")
    sha = hashlib.sha256(out_path.read_bytes()).hexdigest()
    print(f"Wrote {out_path} sha256={sha}")
    print(json.dumps(results, indent=2))


if __name__ == "__main__":
    main()
