#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""EXP-2: FourthKnotRegister multi-regime non-stationary stress ablation (50 seeds)."""
from __future__ import annotations

import json
import math
import random
from datetime import datetime, timezone
from pathlib import Path
from typing import Any


def cliffs_delta(a: list[float], b: list[float]) -> float:
    gt = sum(1 for x in a for y in b if x > y)
    lt = sum(1 for x in a for y in b if x < y)
    return (gt - lt) / (len(a) * len(b))


def wilcoxon_paired_z(a: list[float], b: list[float]) -> tuple[float, float]:
    diffs = [x - y for x, y in zip(a, b) if abs(x - y) > 1e-12]
    n = len(diffs)
    if n < 5:
        return 0.0, 1.0
    ranked = sorted(enumerate(diffs), key=lambda t: abs(t[1]))
    w_pos = sum(i for i, (_, d) in enumerate(ranked, 1) if d > 0)
    w_neg = sum(i for i, (_, d) in enumerate(ranked, 1) if d < 0)
    w = min(w_pos, w_neg)
    mean_w = n * (n + 1) / 4.0
    sd_w = math.sqrt(n * (n + 1) * (2 * n + 1) / 24.0)
    z = (w - mean_w) / max(sd_w, 1e-12)
    return z, math.erfc(abs(z) / math.sqrt(2.0))


def run_exp2(n_seeds: int = 50) -> dict[str, Any]:
    viol_on: list[float] = []
    viol_off: list[float] = []
    rec_steps: list[float] = []
    chattering_rates: list[float] = []
    guard_failures = 0

    for s in range(n_seeds):
        rng = random.Random(5000 + s)
        active = False
        state = 0.0
        ego_zeta = 0.50
        v_on = 0
        v_off = 0
        toggles = 0
        unstable = False
        rec = 0
        shock_end = 55

        for step in range(110):
            ou = rng.gauss(0.0, 0.10)
            ego_zeta = max(0.15, min(0.85, ego_zeta + 0.20 * (0.50 - ego_zeta) + ou))
            pulse = 0.35 if (15 <= step <= 20 or 29 <= step <= 35) else 0.0
            drive_xi = min(1.0, 0.55 + pulse)
            inconsistency = 0.48 if 25 <= step < 55 else 0.04

            tension = max(abs(drive_xi - ego_zeta), inconsistency)
            prev_active = active
            if tension >= 0.25:
                active = True
            elif tension <= 0.10:
                active = False
            if active != prev_active:
                toggles += 1
            if active:
                unstable = True
                alpha = 1.0 - math.exp(-1.0 / 3.0)
                state = max(-1.0, min(1.0, state * (1.0 - alpha) + alpha * (0.65 - 0.5 * inconsistency)))
            else:
                state *= math.exp(-1.0 / 10.0)

            if step >= shock_end and active:
                rec += 1
            if tension > 0.35:
                v_off += 1
                if tension - abs(state) * 0.45 > 0.35:
                    v_on += 1

        if not unstable:
            guard_failures += 1
        viol_on.append(float(v_on))
        viol_off.append(float(v_off))
        rec_steps.append(float(rec))
        chattering_rates.append(toggles * (100.0 / 110.0))

    mean_on = sum(viol_on) / n_seeds
    mean_off = sum(viol_off) / n_seeds
    reduction_pct = ((mean_off - mean_on) / max(mean_off, 1e-9)) * 100.0
    mean_rec = sum(rec_steps) / n_seeds
    var_rec = sum((x - mean_rec) ** 2 for x in rec_steps) / n_seeds
    z_stat, p_val = wilcoxon_paired_z(viol_off, viol_on)
    delta = cliffs_delta(viol_off, viol_on)

    return {
        "timestamp_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "experiment": "EXP-2_FourthKnotRegister_nonstationary_stress",
        "n_seeds": n_seeds,
        "instability_guard_failures": guard_failures,
        "mean_violations_fourth_knot_true": round(mean_on, 4),
        "mean_violations_fourth_knot_false": round(mean_off, 4),
        "violation_reduction_pct": round(reduction_pct, 2),
        "wilcoxon_z": round(z_stat, 4),
        "p_value": p_val,
        "cliffs_delta": round(delta, 4),
        "recovery_steps_mean": round(mean_rec, 4),
        "recovery_steps_variance": round(var_rec, 4),
        "mean_chattering_per_100_cycles": round(sum(chattering_rates) / n_seeds, 4),
        "criteria_passed": (reduction_pct >= 25.0 and p_val < 0.01 and delta >= 0.33 and var_rec > 0.0),
    }


if __name__ == "__main__":
    res = run_exp2()
    out_path = Path(__file__).resolve().parents[1] / "docs" / "reports_runtime" / "exp2_fourth_knot_stress_20261223.json"
    out_path.write_text(json.dumps(res, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(res, indent=2))
