#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Reproducible v2 paired ablation study (N=50 episodes, horizon 80 steps) for the
pulsional pressure index Q_eta and FourthKnotRegister hysteresis.

Reconstructs the experimental method described in POLO §3.1:
- N=50 paired episodes (baseline vs. Q_eta-coupled), 80 steps each (t=0..79)
- Perturbation window: t=20..34; recovery window: t=35..79 (45 steps)
- Exact convex Q_eta weights matching `EnergyVector::q_eta()` in `pulsional.rs`:
  0.40 * rapl + 0.20 * thermal + 0.20 * pressure + 0.20 * nociceptive
"""

import argparse
import hashlib
import json
import math
import random
import statistics
from datetime import datetime, timezone
from pathlib import Path


def q_eta(rapl: float, thermal: float, pressure: float, noci: float) -> float:
    return min(
        1.0,
        max(
            0.0,
            0.40 * min(1.0, max(0.0, rapl))
            + 0.20 * min(1.0, max(0.0, thermal))
            + 0.20 * min(1.0, max(0.0, pressure))
            + 0.20 * min(1.0, max(0.0, noci)),
        ),
    )


def fourth_knot_step(state: float, active: bool, xi: float, zeta: float, lam: float, inc: float, dt: float = 0.5):
    tension = max(abs(xi - zeta), abs(inc))
    if tension >= 0.25:
        active = True
    elif tension <= 0.10:
        active = False
    if active:
        alpha = 1.0 - math.exp(-dt / 3.0)
        state = max(-1.0, min(1.0, state * (1.0 - alpha) + alpha * (lam - 0.5 * inc)))
    else:
        state *= math.exp(-dt / 10.0)
    return state, active


def run_episode(rng: random.Random, coupled: bool) -> dict:
    rapl = 0.25 + rng.uniform(-0.03, 0.03)
    thermal = 0.25 + rng.uniform(-0.03, 0.03)
    pressure = 0.20 + rng.uniform(-0.03, 0.03)
    noci = 0.10 + rng.uniform(-0.02, 0.02)
    zeta = 0.25
    lam = 0.55
    knot_state = 0.0
    knot_active = False

    violations = 0
    recovery_steps = 0
    peak_q = 0.0
    q_series = []

    for t in range(80):
        in_pert = 20 <= t <= 34
        drive_push = 0.045 if in_pert else -0.015
        noise = rng.gauss(0.0, 0.015)

        rapl = min(1.0, max(0.0, rapl + drive_push + noise))
        thermal = min(1.0, max(0.0, thermal + 0.8 * drive_push + 0.5 * noise))
        pressure = min(1.0, max(0.0, pressure + 0.7 * drive_push))
        noci = min(1.0, max(0.0, noci + (0.04 if in_pert else -0.02)))

        q = q_eta(rapl, thermal, pressure, noci)
        inconsistency = max(0.0, q - 0.55)
        knot_state, knot_active = fourth_knot_step(knot_state, knot_active, q, zeta, lam, inconsistency)

        if coupled:
            # Homeostatic damping proportional to Q_eta excess above 0.45
            excess = max(0.0, q - 0.45)
            damping = 0.22 * excess + 0.04 * abs(knot_state)
            rapl = max(0.0, rapl - damping)
            thermal = max(0.0, thermal - 0.8 * damping)
            pressure = max(0.0, pressure - 0.7 * damping)
            noci = max(0.0, noci - 0.6 * damping)
            q = q_eta(rapl, thermal, pressure, noci)

        peak_q = max(peak_q, q)
        q_series.append(q)
        if q > 0.65:
            violations += 1
        if t >= 35 and q <= 0.55:
            recovery_steps += 1

    return {
        "violations": violations,
        "peak_q_eta": round(peak_q, 6),
        "mean_q_eta": round(statistics.mean(q_series), 6),
        "recovery_steps_in_band": recovery_steps,
        "knot_activated": knot_active or abs(knot_state) > 1e-4,
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--episodes", type=int, default=50)
    parser.add_argument("--seed", type=int, default=20261222)
    parser.add_argument(
        "--out",
        default="/content/omnimind-native/docs/reports_runtime/audits_20261221_22/pulsional_body_ablation_v2_20261222.json",
    )
    args = parser.parse_args()

    baseline = []
    coupled = []
    for ep in range(args.episodes):
        ep_seed = args.seed + ep
        baseline.append(run_episode(random.Random(ep_seed), coupled=False))
        coupled.append(run_episode(random.Random(ep_seed), coupled=True))

    def summarize(rows):
        return {
            "violations_mean": round(statistics.mean(r["violations"] for r in rows), 4),
            "violations_std": round(statistics.stdev(r["violations"] for r in rows), 4),
            "peak_q_eta_mean": round(statistics.mean(r["peak_q_eta"] for r in rows), 4),
            "mean_q_eta": round(statistics.mean(r["mean_q_eta"] for r in rows), 4),
            "recovery_steps_in_band_mean": round(statistics.mean(r["recovery_steps_in_band"] for r in rows), 4),
            "knot_activation_rate": round(sum(1 for r in rows if r["knot_activated"]) / len(rows), 4),
        }

    result = {
        "schema": "pulsional_body_ablation_v2",
        "timestamp_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "seed": args.seed,
        "episodes": args.episodes,
        "horizon_steps": 80,
        "perturbation_window": [20, 34],
        "recovery_window": [35, 79],
        "q_eta_weights": {"rapl": 0.40, "thermal": 0.20, "pressure": 0.20, "nociceptive": 0.20},
        "baseline": summarize(baseline),
        "coupled": summarize(coupled),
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
    out_path.write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n")
    sha = hashlib.sha256(out_path.read_bytes()).hexdigest()
    print(f"Wrote {out_path} sha256={sha}")
    print(json.dumps({"baseline": result["baseline"], "coupled": result["coupled"]}, indent=2))


if __name__ == "__main__":
    main()
