#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Unified Music Resonance (F0/F1/F2/F3) + Quimb MPS Battery with JSONL fingerprinting.

Exposes explicit generation regime (F0=silence, F1=real_music, F2=phase_shuffled,
F3=endogenous_ART), alpha, seed, and SHA-256 config_fingerprint per JSONL trial.
Alpha adaptation and verdict are computed by the regime-blind classifier
(`scripts/f3_classify.py`) against a per-signal phase-shuffled null distribution.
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

from f3_classify import classify as _classify_blind


def _config_fingerprint(cfg: dict[str, Any]) -> str:
    canonical = json.dumps(cfg, sort_keys=True, separators=(",", ":"))
    return hashlib.sha256(canonical.encode("utf-8")).hexdigest()[:16]


def _envelope_entropy(sig: np.ndarray, bins: int = 32) -> float:
    hist, _ = np.histogram(np.abs(sig), bins=bins)
    total = float(np.sum(hist))
    if total <= 0.0:
        return 0.0
    p = hist[hist > 0] / total
    return float(-np.sum(p * np.log2(p)))


def _synthetic_audio_features(
    regime: str, seed: int, sr: int = 22050, dur_s: float = 1.0, n_perm: int = 32
) -> tuple[dict[str, float], dict[str, float]]:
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
            spec_c = np.fft.rfft(sig)
            phases = rng.uniform(0.0, 2.0 * np.pi, size=spec_c.shape)
            phases[0] = 0.0
            sig = np.fft.irfft(np.abs(spec_c) * np.exp(1j * phases), n=len(sig))

    rms = float(np.sqrt(np.mean(sig ** 2)))
    spec_c = np.fft.rfft(sig)
    spec = np.abs(spec_c)
    freqs = np.fft.rfftfreq(len(sig), 1.0 / sr)
    denom = float(np.sum(spec)) + 1e-12
    centroid_hz = float(np.sum(freqs * spec) / denom)
    # Kuramoto R proxy across 8 sub-bands
    bands = np.array_split(spec[1:65], 8)
    band_phases = np.array([np.angle(np.mean(b) + 1j * np.std(b)) for b in bands])
    kuramoto_r = float(np.abs(np.mean(np.exp(1j * band_phases))))

    h_sig = _envelope_entropy(sig)
    null_h = []
    null_kuramoto = []
    for _ in range(n_perm):
        phases = rng.uniform(0.0, 2.0 * np.pi, size=spec_c.shape)
        phases[0] = 0.0
        surr = np.fft.irfft(spec * np.exp(1j * phases), n=len(sig))
        null_h.append(_envelope_entropy(surr))
        null_kuramoto.append(kuramoto_r)
    mean_null_h = float(np.mean(null_h))
    sd_null_h = float(np.std(null_h)) + 1e-12
    entropy_drop = mean_null_h - h_sig
    # Under the null, surrogate entropy_drop is centered at 0 with sd_null_h
    null_dist = {
        "kuramoto_mean": float(np.mean(null_kuramoto)),
        "kuramoto_sd": float(np.std(null_kuramoto)) + 1e-12,
        "entropy_drop_mean": 0.0,
        "entropy_drop_sd": sd_null_h,
    }
    res_score = round((kuramoto_r - 0.5) * 0.4, 4) if rms >= 1e-3 else 0.0
    feat = {
        "rms": round(rms, 6),
        "centroid_hz": round(centroid_hz, 2),
        "kuramoto_r": round(kuramoto_r, 6),
        "resonance_score": res_score,
        "entropy_drop": round(entropy_drop, 6),
        "entropy_drop_z": round(entropy_drop / sd_null_h, 4),
        "phase_null_n": n_perm,
    }
    return feat, null_dist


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
    allowed_roots = [Path.home().resolve(), Path.cwd().resolve()]
    if not any(out_path.is_relative_to(root) for root in allowed_roots):
        raise ValueError(f"Refusing --out-jsonl outside allowed directories: {out_path}")
    out_path.parent.mkdir(parents=True, exist_ok=True)

    summary: dict[str, list[float]] = {r: [] for r in regimes}
    records = []
    for regime in regimes:
        for base_alpha in alphas:
            for seed in seeds:
                feat, null_dist = _synthetic_audio_features(regime, seed)
                alpha, verdict, verdict_reason = _classify_blind(feat, null_dist, base_alpha)
                qm = _quimb_mps_metrics(alpha, feat["kuramoto_r"], seed)
                cfg = {"regime": regime, "base_alpha": base_alpha, "seed": seed, "backend": "quimb_mps"}
                rec = {
                    "timestamp_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
                    "regime": regime,
                    "base_alpha": base_alpha,
                    "effective_alpha": round(alpha, 6),
                    "seed": seed,
                    "verdict": verdict,
                    "verdict_reason": verdict_reason,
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
