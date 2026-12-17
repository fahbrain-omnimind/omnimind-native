#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Unified Music Resonance (F0/F1/F2/F3) + Quimb MPS Battery with JSONL fingerprinting.

Exposes explicit regime (F0=silence, F1=real_music, F2=phase_shuffled, F3=endogenous_ART),
alpha, seed, and SHA-256 config_fingerprint per JSONL trial, coupling spectral features
and F3 alpha adaptation with Quimb MPS entanglement entropy.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

import numpy as np
import quimb.tensor as qtn


def _config_fingerprint(cfg: dict[str, Any]) -> str:
    canonical = json.dumps(cfg, sort_keys=True, separators=(",", ":"))
    return hashlib.sha256(canonical.encode("utf-8")).hexdigest()[:16]


def _synthetic_audio_features(regime: str, seed: int, sr: int = 22050, dur_s: float = 1.0) -> dict[str, float]:
    rng = np.random.default_rng(seed)
    t = np.linspace(0.0, dur_s, int(sr * dur_s), endpoint=False)
    if regime == "F0":
        sig = rng.normal(0.0, 1e-4, size=t.shape)
    else:
        # Multi-harmonic afro-brazilian rhythmic envelope (~110 BPM)
        env = 0.5 + 0.5 * np.sin(2.0 * np.pi * (110.0 / 60.0) * t)
        sig = env * (0.6 * np.sin(2.0 * np.pi * 220.0 * t) + 0.4 * np.sin(2.0 * np.pi * 440.0 * t))
        if regime == "F2":
            # Phase-shuffled control: preserves power spectrum, destroys temporal phase coherence
            spec = np.fft.rfft(sig)
            phases = rng.uniform(0.0, 2.0 * np.pi, size=spec.shape)
            phases[0] = 0.0
            sig = np.fft.irfft(np.abs(spec) * np.exp(1j * phases), n=len(sig))

    rms = float(np.sqrt(np.mean(sig ** 2)))
    spec = np.abs(np.fft.rfft(sig))
    freqs = np.fft.rfftfreq(len(sig), 1.0 / sr)
    denom = float(np.sum(spec)) + 1e-12
    centroid_hz = float(np.sum(freqs * spec) / denom)
    # Kuramoto R proxy across 8 sub-bands
    bands = np.array_split(spec[1:65], 8)
    band_phases = np.array([np.angle(np.mean(b) + 1j * np.std(b)) for b in bands])
    kuramoto_r = float(np.abs(np.mean(np.exp(1j * band_phases))))
    return {"rms": round(rms, 6), "centroid_hz": round(centroid_hz, 2), "kuramoto_r": round(kuramoto_r, 6)}


def _quimb_mps_metrics(alpha: float, kuramoto_r: float, seed: int, max_bond: int = 8) -> dict[str, Any]:
    circ = qtn.CircuitMPS(6, max_bond=max_bond)
    rng = np.random.default_rng(seed)
    for q in range(6):
        theta = float(np.clip(alpha * 40.0 + kuramoto_r * 0.8 + rng.normal(0.0, 0.05), 0.05, np.pi - 0.05))
        circ.apply_gate("RY", theta, q)
    for q in range(5):
        circ.apply_gate("CRX", float(np.clip(kuramoto_r * 0.9, 0.05, np.pi)), q, q + 1)
    psi = circ.psi
    ent = float(psi.entropy(3))
    bond = int(max(psi.ind_sizes().values()))
    return {"quimb_entropy_mid": round(ent, 6), "quimb_max_bond": bond}


def _f3_adapt_alpha(alpha: float, resonance_score: float) -> tuple[float, str]:
    if resonance_score > 0.08:
        return min(0.025, alpha * 1.1), "ajuda"
    if resonance_score < -0.18:
        return max(0.003, alpha * 0.65), "atrapalha"
    return min(0.025, max(0.003, alpha * 1.05)), "neutro"


def main() -> int:
    default_audits = Path(os.environ.get("OMNIMIND_AUDITS_DIR", str(Path.home() / ".local/share/omnimind/audits")))
    ap = argparse.ArgumentParser(description="Unified F0-F3 Music + Quimb MPS Battery")
    ap.add_argument("--regimes", default="F0,F1,F2,F3")
    ap.add_argument("--alphas", default="0.005,0.008,0.012")
    ap.add_argument("--seeds", default="42,1337,2026")
    ap.add_argument("--out-jsonl", default=str(default_audits / "unified_music_f0_f3_quimb_trials.jsonl"))
    args = ap.parse_args()

    regimes = [r.strip() for r in args.regimes.split(",") if r.strip()]
    alphas = [float(a.strip()) for a in args.alphas.split(",") if a.strip()]
    seeds = [int(s.strip()) for s in args.seeds.split(",") if s.strip()]

    raw_out = Path(args.out_jsonl)
    if ".." in raw_out.parts:
        raise ValueError("Refusing path traversal ('..') in --out-jsonl")
    out_path = raw_out.resolve()
    allowed_roots = [Path.home().resolve(), Path("/tmp").resolve(), Path.cwd().resolve()]
    if not any(out_path.is_relative_to(root) for root in allowed_roots):
        raise ValueError(f"Refusing --out-jsonl outside allowed directories: {out_path}")
    out_path.parent.mkdir(parents=True, exist_ok=True)

    summary: dict[str, list[float]] = {r: [] for r in regimes}
    records = []
    for regime in regimes:
        for base_alpha in alphas:
            for seed in seeds:
                alpha = 0.0 if regime == "F0" else base_alpha
                feat = _synthetic_audio_features(regime, seed)
                res_score = round((feat["kuramoto_r"] - 0.5) * 0.4, 4) if regime != "F0" else 0.0
                verdict = "neutro"
                if regime == "F3":
                    alpha, verdict = _f3_adapt_alpha(alpha, res_score)
                qm = _quimb_mps_metrics(alpha, feat["kuramoto_r"], seed)
                cfg = {"regime": regime, "base_alpha": base_alpha, "seed": seed, "backend": "quimb_mps"}
                rec = {
                    "timestamp_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
                    "regime": regime,
                    "base_alpha": base_alpha,
                    "effective_alpha": round(alpha, 6),
                    "seed": seed,
                    "verdict": verdict,
                    "resonance_score": res_score,
                    "config_fingerprint": _config_fingerprint(cfg),
                    **feat,
                    **qm,
                }
                records.append(rec)
                summary[regime].append(qm["quimb_entropy_mid"])

    with out_path.open("w", encoding="utf-8") as fh:
        for r in records:
            fh.write(json.dumps(r) + "\n")

    agg = {
        r: {
            "n": len(v),
            "quimb_entropy_mean": round(float(np.mean(v)), 6),
            "quimb_entropy_std": round(float(np.std(v)), 6),
        }
        for r, v in summary.items()
    }
    print(json.dumps({"ok": True, "trials": len(records), "out_jsonl": str(out_path), "by_regime": agg}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
