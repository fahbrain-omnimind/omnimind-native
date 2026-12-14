#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Pluralist Consciousness & Information-Theory Probe (Coexistence without Mixing).

Evaluates the same live/restored OmniMind daemon state across four distinct,
non-interchangeable theoretical formalisms:
  1. IIT 4.0 (PyPhi `IIT_4_0_2026`, ibits) + Gaussian Phi* (`run/iit/metrics.json`, nats)
  2. GWT / Global Latent Workspace (VanRullen & Kanai / Devillers: ignition, broadcast,
     demi-cycle, cycle-consistency, InfoNCE)
  3. Causal / Information Dynamics (`integration-loop`: multi-information, plitogenic
     contradiction, 2nd-order damping_ratio_xi)
  4. FEP / Dunker Affective Mediation (`play_sublimation`, `heavy_damping`, `free_energy`)

Preserves each theory's own units and ontology (`mixing_allowed: false`), while
measuring their normalized cross-formalism disagreement as `productive_tension`
(emitting a `KnowledgeDomainSignal`-compatible payload for Mesh 464D).
"""

from __future__ import annotations

import argparse
import json
import math
import os
import sqlite3
import tempfile
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F

SUPER_CLUSTERS: tuple[tuple[str, tuple[str, ...]], ...] = (
    ("core_loop", ("integration-loop", "kernel-core", "workspace")),
    ("geometry_mesh", ("mesh", "vector", "ternary", "septenary")),
    ("cognition_iit", ("consciousness", "iit", "bayesian", "affect")),
    ("guardian_shadow", ("shadow", "admissibility", "shm")),
)


def _default_run_root() -> Path:
    env = os.environ.get("OMNIMIND_RUN_ROOT")
    return Path(env) if env else Path.home() / ".local" / "share" / "omnimind" / "run"


def _read_json(path: Path) -> dict[str, Any]:
    if not path.is_file():
        return {}
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return {}


def _read_daemon_series(run_root: Path, daemon: str, limit: int = 256) -> np.ndarray:
    db_path = run_root / daemon / "state.sqlite"
    if not db_path.is_file():
        return np.array([], dtype=float)
    try:
        con = sqlite3.connect(f"{db_path.resolve().as_uri()}?mode=ro", uri=True, timeout=2.0)
    except sqlite3.Error:
        return np.array([], dtype=float)
    try:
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


def _collect_cluster_latents(run_root: Path, window: int = 256) -> dict[str, torch.Tensor]:
    """Build per-cluster multivariate trajectories (T, d_k) from daemon SQLite series."""
    raw: dict[str, np.ndarray] = {}
    min_len = window
    for cname, members in SUPER_CLUSTERS:
        cols = []
        for m in members:
            s = _read_daemon_series(run_root, m, limit=window)
            if len(s) >= 16:
                cols.append(s)
        if not cols:
            raise ValueError(f"No series found for cluster {cname} under {run_root}")
        c_min = min(len(c) for c in cols)
        min_len = min(min_len, c_min)
        raw[cname] = np.column_stack([c[-c_min:] for c in cols])

    latents: dict[str, torch.Tensor] = {}
    for cname, mat in raw.items():
        seg = mat[-min_len:]
        mean = seg.mean(axis=0, keepdims=True)
        std = np.where(seg.std(axis=0, keepdims=True) > 1e-8, seg.std(axis=0, keepdims=True), 1.0)
        z = np.clip((seg - mean) / std, -4.0, 4.0)
        latents[cname] = torch.tensor(z, dtype=torch.float32)
    return latents


class GlobalLatentWorkspaceProbe(nn.Module):
    """Minimal Global Latent Workspace (VanRullen & Kanai / Devillers formalism)."""

    def __init__(self, dims: dict[str, int], gw_dim: int = 8, hidden: int = 32):
        super().__init__()
        self.names = list(dims)
        self.enc = nn.ModuleDict({
            k: nn.Sequential(nn.Linear(d, hidden), nn.GELU(), nn.Linear(hidden, gw_dim))
            for k, d in dims.items()
        })
        self.dec = nn.ModuleDict({
            k: nn.Sequential(nn.Linear(gw_dim, hidden), nn.GELU(), nn.Linear(hidden, d))
            for k, d in dims.items()
        })
        self.logit_scale = nn.Parameter(torch.tensor(math.log(1.0 / 0.07)))

    def encode(self, k: str, z: torch.Tensor) -> torch.Tensor:
        return torch.tanh(self.enc[k](z))

    def decode(self, k: str, g: torch.Tensor) -> torch.Tensor:
        return self.dec[k](g)

    def fuse(self, zs: dict[str, torch.Tensor]) -> torch.Tensor:
        s = sum(self.enc[k](z) for k, z in zs.items()) / len(zs)
        return torch.tanh(s)


def _info_nce(a: torch.Tensor, b: torch.Tensor, logit_scale: torch.Tensor) -> torch.Tensor:
    a, b = F.normalize(a, dim=1), F.normalize(b, dim=1)
    logits = logit_scale.exp().clamp(max=50.0) * (a @ b.t())
    y = torch.arange(len(a))
    return 0.5 * (F.cross_entropy(logits, y) + F.cross_entropy(logits.t(), y))


def evaluate_gwt(latents: dict[str, torch.Tensor], steps: int = 200) -> dict[str, float]:
    torch.manual_seed(0)
    dims = {k: v.shape[1] for k, v in latents.items()}
    n_samples = next(iter(latents.values())).shape[0]
    gw = GlobalLatentWorkspaceProbe(dims=dims, gw_dim=8, hidden=32)
    opt = torch.optim.AdamW(gw.parameters(), lr=3e-3, weight_decay=1e-4)

    bs = min(64, n_samples)
    for _ in range(steps):
        idx = torch.randint(0, n_samples, (bs,))
        batch = {k: v[idx] for k, v in latents.items()}
        loss_demi = sum(F.mse_loss(gw.decode(k, gw.encode(k, z)), z) for k, z in batch.items()) / len(batch)
        g_fused = gw.fuse(batch)
        loss_fuse = sum(F.mse_loss(gw.decode(k, g_fused), z) for k, z in batch.items()) / len(batch)
        # Cycle consistency across adjacent clusters
        names = gw.names
        loss_cycle = torch.zeros(())
        loss_nce = torch.zeros(())
        for i in range(len(names)):
            a, b = names[i], names[(i + 1) % len(names)]
            ga = gw.encode(a, batch[a])
            back_a = gw.decode(a, gw.encode(b, gw.decode(b, ga)))
            loss_cycle = loss_cycle + F.mse_loss(back_a, batch[a])
            loss_nce = loss_nce + _info_nce(gw.enc[a](batch[a]), gw.enc[b](batch[b]), gw.logit_scale)
        loss = loss_demi + loss_fuse + 0.2 * (loss_cycle / len(names)) + 0.1 * (loss_nce / len(names))
        opt.zero_grad()
        loss.backward()
        opt.step()

    with torch.no_grad():
        demi = float(sum(F.mse_loss(gw.decode(k, gw.encode(k, z)), z) for k, z in latents.items()) / len(latents))
        g_fused = gw.fuse(latents)
        broadcast_mse = float(sum(F.mse_loss(gw.decode(k, g_fused), z) for k, z in latents.items()) / len(latents))
        names = gw.names
        cyc_vals = []
        nce_vals = []
        for i in range(len(names)):
            a, b = names[i], names[(i + 1) % len(names)]
            ga = gw.encode(a, latents[a])
            back_a = gw.decode(a, gw.encode(b, gw.decode(b, ga)))
            cyc_vals.append(float(F.mse_loss(back_a, latents[a])))
            nce_vals.append(float(_info_nce(gw.enc[a](latents[a]), gw.enc[b](latents[b]), gw.logit_scale)))
        cycle_mse = float(np.mean(cyc_vals))
        info_nce = float(np.mean(nce_vals))
        ignition_coherence = float(1.0 / (1.0 + cycle_mse))
    return {
        "demi_cycle_mse": round(demi, 6),
        "broadcast_fusion_mse": round(broadcast_mse, 6),
        "cycle_consistency_mse": round(cycle_mse, 6),
        "contrastive_info_nce": round(info_nce, 6),
        "ignition_coherence": round(ignition_coherence, 6),
    }


def main() -> int:
    ap = argparse.ArgumentParser(description="Pluralist information/consciousness probe")
    ap.add_argument("--run-root", type=Path, default=_default_run_root())
    ap.add_argument("--audit-dir", type=Path, default=Path(tempfile.gettempdir()) / "omnimind" / "audits")
    ap.add_argument("--window", type=int, default=256)
    args = ap.parse_args()

    latents = _collect_cluster_latents(args.run_root, window=args.window)
    gwt = evaluate_gwt(latents, steps=200)

    iit_metrics = _read_json(args.run_root / "iit" / "metrics.json")
    il_metrics = _read_json(args.run_root / "integration-loop" / "metrics.json")
    eng = il_metrics.get("domain", {}).get("engine", {})

    # Load latest IIT 4.0 offline report if present
    iit4_files = sorted(args.audit_dir.glob("iit4_mesh_*.json"))
    iit4 = _read_json(iit4_files[-1]) if iit4_files else {}

    iit_phi_star = float((iit_metrics.get("domain", {}).get("phi") or {}).get("value") or 0.0)
    iit_ceiling = float(((iit_metrics.get("domain", {}).get("phi") or {}).get("ceiling") or {}).get("value") or 1.0)
    iit_norm = float(np.clip(iit_phi_star / max(iit_ceiling, 1e-6), 0.0, 1.0))

    gwt_norm = float(np.clip(gwt["ignition_coherence"], 0.0, 1.0))
    causal_norm = float(np.clip(float(eng.get("plitogenic_contradiction") or 0.5), 0.0, 1.0))
    fep_norm = float(np.clip(float(eng.get("dunker_play_sublimation") or 0.5), 0.0, 1.0))

    axes = [iit_norm, gwt_norm, causal_norm, fep_norm]
    productive_tension = float(np.clip(np.std(axes) * 2.0, 0.0, 1.0))

    ts = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    out = {
        "timestamp_utc": ts,
        "mixing_allowed": False,
        "run_root": str(args.run_root),
        "formalisms": {
            "iit_gaussian": {
                "phi_star_nats": iit_phi_star,
                "mi_ceiling_nats": iit_ceiling,
                "normalized_ratio": round(iit_norm, 6),
                "unit": "nats",
            },
            "iit4_pyphi_offline": {
                "formalism": iit4.get("formalism"),
                "varphi_s_ibits": iit4.get("varphi_s_ibits"),
                "big_phi_ibits": iit4.get("big_phi_ibits"),
                "distinctions_count": iit4.get("distinctions_count"),
                "unit": "ibits",
            },
            "gwt_global_latent_workspace": {
                **gwt,
                "unit": "latent_mse_and_nce",
            },
            "causal_and_second_order": {
                "damping_ratio_xi": eng.get("damping_ratio_xi"),
                "natural_period_tau": eng.get("natural_period_tau"),
                "jacobian_stable": eng.get("jacobian_stable"),
                "plitogenic_contradiction": eng.get("plitogenic_contradiction"),
                "phi_star_geometric_multi_info": eng.get("phi_star_geometric"),
            },
            "fep_dunker_affect": {
                "dunker_play_sublimation": eng.get("dunker_play_sublimation"),
                "dunker_heavy_damping": eng.get("dunker_heavy_damping"),
                "dunker_curiosity_boost": eng.get("dunker_curiosity_boost"),
                "recommended_stance": eng.get("dl_recommended_stance"),
            },
        },
        "productive_tension": {
            "normalized_axes": {
                "iit_ratio": round(iit_norm, 6),
                "gwt_ignition_coherence": round(gwt_norm, 6),
                "causal_plitogenic": round(causal_norm, 6),
                "fep_dunker_play": round(fep_norm, 6),
            },
            "tension_score": round(productive_tension, 6),
            "knowledge_domain_signal": {
                "domain": {"Custom": "plural_consciousness_tension"},
                "novelty": round(gwt_norm, 6),
                "coherence": round(1.0 - gwt["broadcast_fusion_mse"] / (1.0 + gwt["broadcast_fusion_mse"]), 6),
                "contradiction_density": round(productive_tension, 6),
                "processing_cost": round(float(np.clip(1.0 - float(eng.get("dunker_heavy_damping") or 1.0), 0.0, 1.0)), 6),
            },
        },
    }

    args.audit_dir.mkdir(parents=True, exist_ok=True)
    json_path = args.audit_dir / f"plural_consciousness_probe_{ts}.json"
    json_path.write_text(json.dumps(out, indent=2), encoding="utf-8")
    print(json.dumps(out, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
