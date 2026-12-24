#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""EXP-2: Multi-regime non-stationary stress benchmark for FourthKnotRegister (`sinthoma`).

Designed to resolve the null result observed in POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md §3.1
(p = 1.0 under moderate single-pulse stress) by testing whether the 4th-knot hysteresis
register provides statistically verifiable stabilization under:
  - R0_moderate_control: single moderate pulse (sanity check replicating null separation)
  - R1_async_double_pulse_daemon_fault: asynchronous double drive pulse + sustained
    structural inconsistency (daemon fault, inconsistency >= 0.45 for >= 20 cycles)
  - R2_ou_ego_drift: Ornstein-Uhlenbeck colored-noise drift on ego_zeta + oscillating drive
  - R3_combined_nonstationary: daemon fault + OU ego_zeta drift + variable dt_s jitter

Equations mirror `crates/omnimind-spiking/src/pulsional.rs` verbatim:
  - EnergyVector::q_eta()
  - FourthKnotRegister::step_with_dt(drive_xi, ego_zeta, sublimation_lambda, inconsistency, dt_s)
    plus an optional cadence-independent `min_dwell_s` anti-chattering guard (0.0 = exact legacy).

Zero external dependencies (Python 3.10+ stdlib only). Portable paths (no /content/ hardcoding).
"""

from __future__ import annotations

import argparse
import hashlib
import math
import json
import math
import os
import random
import statistics
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path


def clamp(value: float, lo: float, hi: float) -> float:
    return hi if value > hi else (lo if value < lo else value)


def q_eta(rapl: float, thermal: float, pressure: float, noci: float) -> float:
    """Exact mirror of `EnergyVector::q_eta()` in `crates/omnimind-spiking/src/pulsional.rs`."""
    return clamp(
        0.40 * clamp(rapl, 0.0, 1.0)
        + 0.20 * clamp(thermal, 0.0, 1.0)
        + 0.20 * clamp(pressure, 0.0, 1.0)
        + 0.20 * clamp(noci, 0.0, 1.0),
        0.0,
        1.0,
    )


@dataclass
class FourthKnotRegister:
    """Mirror of `FourthKnotRegister` in `crates/omnimind-spiking/src/pulsional.rs`
    with optional cadence-independent minimum dwell time (`min_dwell_s`).
    """

    state: float = 0.0
    active: bool = False
    threshold_on: float = 0.25
    threshold_off: float = 0.10
    min_dwell_s: float = 0.0
    active_elapsed_s: float = 0.0
    tension_ema_tau_s: float = 0.0
    tension_ema: float | None = None

    def step_with_dt(
        self,
        drive_xi: float,
        ego_zeta: float,
        sublimation_lambda: float,
        inconsistency: float,
        dt_s: float = 0.5,
    ) -> float:
        dt = clamp(dt_s, 0.001, 60.0)
        raw_tension = max(abs(drive_xi - ego_zeta), abs(inconsistency))
        if self.tension_ema_tau_s > 0.0:
            if self.tension_ema is None:
                self.tension_ema = raw_tension
            else:
                alpha_t = 1.0 - math.exp(-dt / self.tension_ema_tau_s)
                self.tension_ema = self.tension_ema * (1.0 - alpha_t) + alpha_t * raw_tension
            tension = self.tension_ema
        else:
            tension = raw_tension

        if not self.active:
            if tension >= self.threshold_on:
                self.active = True
                self.active_elapsed_s = 0.0
        else:
            self.active_elapsed_s += dt
            if tension <= self.threshold_off and self.active_elapsed_s >= self.min_dwell_s:
                self.active = False
                self.active_elapsed_s = 0.0

        if self.active:
            alpha = 1.0 - math.exp(-dt / 3.0)
            self.state = clamp(
                self.state * (1.0 - alpha) + alpha * (sublimation_lambda - 0.5 * inconsistency),
                -1.0,
                1.0,
            )
        else:
            decay = math.exp(-dt / 10.0)
            self.state *= decay
        return self.state


@dataclass(frozen=True)
class RegimeSpec:
    name: str
    horizon: int
    stress_end_step: int
    description: str


REGIMES: dict[str, RegimeSpec] = {
    "R0_moderate_control": RegimeSpec(
        name="R0_moderate_control",
        horizon=120,
        stress_end_step=40,
        description="Single moderate pulse; sanity control expected to reproduce near-null 4th-knot separation.",
    ),
    "R1_async_double_pulse_daemon_fault": RegimeSpec(
        name="R1_async_double_pulse_daemon_fault",
        horizon=160,
        stress_end_step=100,
        description="Asynchronous double drive pulse + 27-cycle daemon fault (inconsistency >= 0.45) with degraded primary damping.",
    ),
    "R2_ou_ego_drift": RegimeSpec(
        name="R2_ou_ego_drift",
        horizon=160,
        stress_end_step=100,
        description="Ornstein-Uhlenbeck colored-noise drift in ego_zeta + oscillatory drive load testing hysteresis stability and chattering.",
    ),
    "R3_combined_nonstationary": RegimeSpec(
        name="R3_combined_nonstationary",
        horizon=180,
        stress_end_step=110,
        description="Simultaneous daemon fault, OU ego_zeta drift, and variable dt_s cadence jitter (0.25s..1.50s).",
    ),
}


def run_episode(
    rng: random.Random,
    regime: RegimeSpec,
    coupled: bool,
    fourth_knot_enabled: bool,
    threshold_on: float = 0.25,
    threshold_off: float = 0.10,
    min_dwell_s: float = 0.0,
    tension_ema_tau_s: float = 0.0,
    knot_gain: float = 0.05,
    cbf_limit: float = 0.65,
    recovery_band: float = 0.50,
) -> dict:
    """Simulate a single episode under a specified regime and arm."""
    rapl = 0.24 + rng.uniform(-0.03, 0.03)
    thermal = 0.24 + rng.uniform(-0.03, 0.03)
    pressure = 0.20 + rng.uniform(-0.03, 0.03)
    noci = 0.10 + rng.uniform(-0.02, 0.02)

    ego_zeta = 0.25
    sublimation_lambda = 0.58
    knot = FourthKnotRegister(
        state=0.0,
        active=False,
        threshold_on=threshold_on,
        threshold_off=threshold_off,
        min_dwell_s=min_dwell_s,
        tension_ema_tau_s=tension_ema_tau_s,
    )

    cbf_violations = 0
    peak_q = 0.0
    integral_excess = 0.0
    q_series: list[float] = []

    flips = 0
    prev_active = False
    dwell_lengths: list[int] = []
    current_dwell = 0
    post_recovery_lock_cycles = 0

    for t in range(regime.horizon):
        dt_s = 0.5
        fault_active = False
        base_damping_scale = 1.0

        if regime.name == "R0_moderate_control":
            in_pulse = 20 <= t <= 35
            drive_push = 0.042 if in_pulse else -0.020
            exogenous_inc = 0.0
            noise = rng.gauss(0.0, 0.012)

        elif regime.name == "R1_async_double_pulse_daemon_fault":
            pulse_1 = 20 <= t <= 42
            pulse_2 = 62 <= t <= 84
            fault_active = 48 <= t <= 74
            drive_push = (0.052 if pulse_1 else 0.0) + (0.058 if pulse_2 else 0.0)
            if not (pulse_1 or pulse_2):
                drive_push = -0.018
            exogenous_inc = (0.50 + rng.uniform(-0.03, 0.05)) if fault_active else 0.0
            base_damping_scale = 0.42 if fault_active else 1.0
            noise = rng.gauss(0.0, 0.016)

        elif regime.name == "R2_ou_ego_drift":
            in_stress = 15 <= t <= 95
            theta = 0.08
            mu_zeta = 0.10 if in_stress else 0.25
            sigma_zeta = 0.085 if in_stress else 0.015
            ego_zeta = clamp(
                ego_zeta
                + theta * (mu_zeta - ego_zeta) * dt_s
                + sigma_zeta * math.sqrt(dt_s) * rng.gauss(0.0, 1.0),
                0.02,
                0.60,
            )
            osc = 0.048 * math.sin(2.0 * math.pi * t / 24.0) if in_stress else -0.022
            drive_push = (0.034 + osc) if in_stress else -0.022
            exogenous_inc = max(0.0, 0.35 - ego_zeta) if in_stress else 0.0
            base_damping_scale = 0.60 if in_stress else 1.0
            noise = rng.gauss(0.0, 0.018)

        else:  # R3_combined_nonstationary
            dt_s = rng.uniform(0.25, 1.50)
            in_stress = 15 <= t <= 105
            fault_active = 45 <= t <= 75
            theta = 0.09
            mu_zeta = 0.08 if in_stress else 0.25
            sigma_zeta = 0.080 if in_stress else 0.015
            ego_zeta = clamp(
                ego_zeta
                + theta * (mu_zeta - ego_zeta) * dt_s
                + sigma_zeta * math.sqrt(dt_s) * rng.gauss(0.0, 1.0),
                0.02,
                0.60,
            )
            pulse = 0.055 if (20 <= t <= 44 or 65 <= t <= 92) else -0.018
            drive_push = pulse * (dt_s / 0.5)
            exogenous_inc = (0.52 + rng.uniform(-0.04, 0.06)) if fault_active else (0.18 if in_stress else 0.0)
            base_damping_scale = 0.40 if fault_active else (0.72 if in_stress else 1.0)
            noise = rng.gauss(0.0, 0.018)

        rapl = clamp(rapl + drive_push + noise, 0.0, 1.0)
        thermal = clamp(thermal + 0.75 * drive_push + 0.45 * rng.gauss(0.0, 0.015), 0.0, 1.0)
        pressure = clamp(pressure + 0.65 * drive_push + (0.025 if fault_active else -0.010), 0.0, 1.0)
        noci = clamp(
            noci + (0.045 if (drive_push > 0 or fault_active) else -0.025) + 0.03 * exogenous_inc,
            0.0,
            1.0,
        )

        q_pre = q_eta(rapl, thermal, pressure, noci)
        structural_inconsistency = clamp(max(exogenous_inc, max(0.0, q_pre - 0.52)), 0.0, 1.0)

        knot_val = knot.step_with_dt(
            drive_xi=q_pre,
            ego_zeta=ego_zeta,
            sublimation_lambda=sublimation_lambda,
            inconsistency=structural_inconsistency,
            dt_s=dt_s,
        )

        if knot.active != prev_active:
            flips += 1
            if not knot.active and current_dwell > 0:
                dwell_lengths.append(current_dwell)
                current_dwell = 0
            prev_active = knot.active

        if knot.active:
            current_dwell += 1
            if t > regime.stress_end_step + 15:
                post_recovery_lock_cycles += 1

        if coupled:
            excess = max(0.0, q_pre - 0.44)
            base_damping = 0.24 * base_damping_scale * excess
            knot_stabilization = 0.0
            if fourth_knot_enabled and knot.active:
                knot_stabilization = knot_gain * (abs(knot_val) + 0.35 * structural_inconsistency)

            total_damping = base_damping + knot_stabilization
            rapl = clamp(rapl - total_damping, 0.0, 1.0)
            thermal = clamp(thermal - 0.80 * total_damping, 0.0, 1.0)
            pressure = clamp(pressure - 0.75 * total_damping, 0.0, 1.0)
            noci = clamp(noci - (0.65 * base_damping + 1.10 * knot_stabilization), 0.0, 1.0)
            q_post = q_eta(rapl, thermal, pressure, noci)
        else:
            q_post = q_pre

        q_series.append(q_post)
        peak_q = max(peak_q, q_post)
        if q_post > cbf_limit:
            cbf_violations += 1
            integral_excess += (q_post - cbf_limit) * dt_s

    if current_dwell > 0:
        dwell_lengths.append(current_dwell)

    post_horizon = regime.horizon - regime.stress_end_step
    recovery_latency = post_horizon
    sustained = 0
    for idx in range(regime.stress_end_step, regime.horizon):
        if q_series[idx] <= recovery_band:
            sustained += 1
            if sustained >= 5:
                recovery_latency = (idx - 4) - regime.stress_end_step
                break
        else:
            sustained = 0

    chattering_per_100 = (flips / regime.horizon) * 100.0
    mean_dwell = statistics.mean(dwell_lengths) if dwell_lengths else 0.0

    return {
        "cbf_violations": cbf_violations,
        "peak_q_eta": round(peak_q, 6),
        "integral_excess_q_eta": round(integral_excess, 6),
        "recovery_latency_steps": recovery_latency,
        "recovered_within_horizon": recovery_latency < post_horizon,
        "flips": flips,
        "chattering_per_100": round(chattering_per_100, 4),
        "mean_dwell_cycles": round(mean_dwell, 4),
        "post_recovery_lock_cycles": post_recovery_lock_cycles,
    }


def cliffs_delta(x: list[float], y: list[float]) -> float:
    """Non-parametric Cliff's delta in [-1, 1]; negative means x < y (desirable for violations/latency)."""
    n_x, n_y = len(x), len(y)
    if n_x == 0 or n_y == 0:
        return 0.0
    more = 0
    less = 0
    for xi in x:
        for yi in y:
            if xi > yi:
                more += 1
            elif xi < yi:
                less += 1
    return (more - less) / (n_x * n_y)


def paired_permutation_pvalue(
    x: list[float], y: list[float], n_perms: int = 10000, seed: int = 42
) -> float:
    """Two-sided paired sign-flip permutation p-value (robust to ties and zero variance)."""
    diffs = [xi - yi for xi, yi in zip(x, y)]
    obs = abs(statistics.mean(diffs))
    if math.isclose(obs, 0.0, rel_tol=1e-9, abs_tol=1e-9):
        return 1.0
    rng = random.Random(seed)
    n = len(diffs)
    exceed = 0
    for _ in range(n_perms):
        s = 0.0
        for d in diffs:
            s += d if rng.getrandbits(1) else -d
        if abs(s / n) >= obs - 1e-12:
            exceed += 1
    return (exceed + 1) / (n_perms + 1)


def wilcoxon_signed_rank_z_p(x: list[float], y: list[float]) -> dict:
    """Wilcoxon signed-rank test (normal approximation with tie correction, stdlib-only)."""
    diffs = [xi - yi for xi, yi in zip(x, y) if abs(xi - yi) > 1e-12]
    n = len(diffs)
    if n == 0:
        return {"n_nonzero": 0, "w_plus": 0.0, "z": 0.0, "p_two_sided": 1.0}

    abs_vals = sorted((abs(d), i, d) for i, d in enumerate(diffs))
    ranks = [0.0] * n
    tie_correction = 0.0
    i = 0
    while i < n:
        j = i
        while j + 1 < n and abs(abs_vals[j + 1][0] - abs_vals[i][0]) <= 1e-12:
            j += 1
        avg_rank = 0.5 * ((i + 1) + (j + 1))
        t_len = j - i + 1
        if t_len > 1:
            tie_correction += t_len**3 - t_len
        for k in range(i, j + 1):
            ranks[k] = avg_rank
        i = j + 1

    w_plus = sum(r for (_, _, d), r in zip(abs_vals, ranks) if d > 0)
    mean_w = n * (n + 1) / 4.0
    var_w = (n * (n + 1) * (2 * n + 1) - 0.5 * tie_correction) / 24.0
    if var_w <= 0.0:
        return {"n_nonzero": n, "w_plus": round(w_plus, 4), "z": 0.0, "p_two_sided": 1.0}
    z = (abs(w_plus - mean_w) - 0.5) / math.sqrt(var_w)
    p = math.erfc(max(0.0, z) / math.sqrt(2.0))
    return {"n_nonzero": n, "w_plus": round(w_plus, 4), "z": round(z, 4), "p_two_sided": round(p, 8)}


def holm_bonferroni(p_values: list[float]) -> list[float]:
    m = len(p_values)
    indexed = sorted(enumerate(p_values), key=lambda pair: pair[1])
    adjusted = [0.0] * m
    running_max = 0.0
    for rank, (orig_idx, p) in enumerate(indexed):
        val = min(1.0, p * (m - rank))
        running_max = max(running_max, val)
        adjusted[orig_idx] = round(running_max, 8)
    return adjusted


def summarize_arm(rows: list[dict]) -> dict:
    def stats_for(key: str) -> dict:
        vals = [r[key] for r in rows]
        return {
            "mean": round(statistics.mean(vals), 4),
            "std": round(statistics.stdev(vals), 4) if len(vals) > 1 else 0.0,
            "median": round(statistics.median(vals), 4),
            "min": round(min(vals), 4),
            "max": round(max(vals), 4),
        }

    return {
        "cbf_violations": stats_for("cbf_violations"),
        "peak_q_eta": stats_for("peak_q_eta"),
        "integral_excess_q_eta": stats_for("integral_excess_q_eta"),
        "recovery_latency_steps": stats_for("recovery_latency_steps"),
        "recovery_rate": round(sum(1 for r in rows if r["recovered_within_horizon"]) / len(rows), 4),
        "chattering_per_100": stats_for("chattering_per_100"),
        "mean_dwell_cycles": stats_for("mean_dwell_cycles"),
        "post_recovery_lock_cycles": stats_for("post_recovery_lock_cycles"),
    }


def evaluate_calibration_gate(
    with_knot_summary: dict,
    no_knot_summary: dict,
    p_adj_viol: float,
    delta_viol: float,
    is_control: bool,
) -> dict:
    """Applies the calibration criteria for FourthKnotRegister promotion."""
    chat = with_knot_summary["chattering_per_100"]["mean"]
    lock = with_knot_summary["post_recovery_lock_cycles"]["max"]
    v_no = no_knot_summary["cbf_violations"]["mean"]
    v_with = with_knot_summary["cbf_violations"]["mean"]
    rel_reduction = ((v_no - v_with) / v_no) if v_no > 0 else 0.0

    if is_control:
        verdict = "CONTROL_NULL_OK" if abs(delta_viol) < 0.33 else "CONTROL_UNEXPECTED_EFFECT"
        return {
            "verdict": verdict,
            "relative_violation_reduction": round(rel_reduction, 4),
            "chattering_per_100_mean": chat,
            "post_recovery_lock_max": lock,
        }

    if chat > 8.0 or lock > 100:
        verdict = "RED_BLOCK"
    elif chat < 2.0 and rel_reduction >= 0.25 and p_adj_viol < 0.01 and abs(delta_viol) >= 0.33:
        verdict = "GREEN_PROMOTE"
    else:
        verdict = "YELLOW_RECALIBRATE"

    return {
        "verdict": verdict,
        "relative_violation_reduction": round(rel_reduction, 4),
        "chattering_per_100_mean": chat,
        "post_recovery_lock_max": lock,
    }


def safe_output_path(raw: str, allow_any_out: bool) -> Path:
    candidate = Path(raw).expanduser().resolve()
    if allow_any_out:
        return candidate
    cwd = Path.cwd().resolve()
    env_root = os.environ.get("OMNIMIND_REPORTS_DIR")
    allowed_roots = [cwd]
    if env_root:
        allowed_roots.append(Path(env_root).expanduser().resolve())
    if not any(candidate.is_relative_to(root) for root in allowed_roots):
        raise ValueError(
            f"Output path {candidate} is outside allowed roots {allowed_roots}. "
            "Pass --allow-any-out or set OMNIMIND_REPORTS_DIR to override."
        )
    return candidate


def main() -> int:
    parser = argparse.ArgumentParser(description="EXP-2: Multi-regime stress test for FourthKnotRegister.")
    parser.add_argument("--episodes", type=int, default=50, help="Paired episodes per regime (default: 50).")
    parser.add_argument("--seed", type=int, default=20261222, help="Base RNG seed.")
    parser.add_argument("--permutations", type=int, default=10000, help="Paired sign-flip permutations.")
    parser.add_argument("--threshold-on", type=float, default=0.30, help="FourthKnotRegister threshold_on (default: 0.30).")
    parser.add_argument("--threshold-off", type=float, default=0.06, help="FourthKnotRegister threshold_off (default: 0.06).")
    parser.add_argument(
        "--min-dwell-s",
        type=float,
        default=0.0,
        help="Minimum active dwell time in seconds before deactivation (cadence-independent; default: 0.0).",
    )
    parser.add_argument(
        "--tension-ema-tau-s",
        type=float,
        default=0.0,
        help="Cadence-independent EMA low-pass time constant (seconds) on tension before Schmitt comparator (0.0 disables; default: 0.0).",
    )
    parser.add_argument(
        "--knot-gain",
        type=float,
        default=0.05,
        help="Bounded feedback gain when 4th knot is active (default: 0.05).",
    )
    parser.add_argument("--out", default="fourth_knot_exp2_results.json", help="Output JSON artifact path.")
    parser.add_argument("--allow-any-out", action="store_true", help="Bypass working-dir output path guard.")
    args = parser.parse_args()

    if args.threshold_off >= args.threshold_on:
        raise ValueError("threshold_off must be strictly smaller than threshold_on.")
    if args.min_dwell_s < 0.0:
        raise ValueError("min_dwell_s must be non-negative.")
    if args.tension_ema_tau_s < 0.0:
        raise ValueError("tension_ema_tau_s must be non-negative.")

    regime_results: dict[str, dict] = {}
    stress_names = [k for k in REGIMES if k != "R0_moderate_control"]
    raw_p_viol: list[float] = []

    for r_idx, (r_name, spec) in enumerate(REGIMES.items()):
        frozen_rows, no_knot_rows, with_knot_rows = [], [], []
        for ep in range(args.episodes):
            ep_seed = args.seed + r_idx * 10000 + ep
            frozen_rows.append(
                run_episode(
                    random.Random(ep_seed),
                    spec,
                    coupled=False,
                    fourth_knot_enabled=False,
                    threshold_on=args.threshold_on,
                    threshold_off=args.threshold_off,
                    min_dwell_s=args.min_dwell_s,
                    tension_ema_tau_s=args.tension_ema_tau_s,
                    knot_gain=args.knot_gain,
                )
            )
            no_knot_rows.append(
                run_episode(
                    random.Random(ep_seed),
                    spec,
                    coupled=True,
                    fourth_knot_enabled=False,
                    threshold_on=args.threshold_on,
                    threshold_off=args.threshold_off,
                    min_dwell_s=args.min_dwell_s,
                    tension_ema_tau_s=args.tension_ema_tau_s,
                    knot_gain=args.knot_gain,
                )
            )
            with_knot_rows.append(
                run_episode(
                    random.Random(ep_seed),
                    spec,
                    coupled=True,
                    fourth_knot_enabled=True,
                    threshold_on=args.threshold_on,
                    threshold_off=args.threshold_off,
                    min_dwell_s=args.min_dwell_s,
                    tension_ema_tau_s=args.tension_ema_tau_s,
                    knot_gain=args.knot_gain,
                )
            )

        v_with = [r["cbf_violations"] for r in with_knot_rows]
        v_no = [r["cbf_violations"] for r in no_knot_rows]
        l_with = [r["recovery_latency_steps"] for r in with_knot_rows]
        l_no = [r["recovery_latency_steps"] for r in no_knot_rows]

        p_perm_v = paired_permutation_pvalue(v_with, v_no, n_perms=args.permutations, seed=args.seed + r_idx)
        p_perm_l = paired_permutation_pvalue(l_with, l_no, n_perms=args.permutations, seed=args.seed + 99 + r_idx)
        wilc_v = wilcoxon_signed_rank_z_p(v_with, v_no)
        wilc_l = wilcoxon_signed_rank_z_p(l_with, l_no)
        delta_v = round(cliffs_delta(v_with, v_no), 4)
        delta_l = round(cliffs_delta(l_with, l_no), 4)

        if r_name in stress_names:
            raw_p_viol.append(p_perm_v)

        regime_results[r_name] = {
            "description": spec.description,
            "horizon_steps": spec.horizon,
            "stress_end_step": spec.stress_end_step,
            "arms": {
                "frozen_baseline": summarize_arm(frozen_rows),
                "coupled_no_knot": summarize_arm(no_knot_rows),
                "coupled_with_knot": summarize_arm(with_knot_rows),
            },
            "paired_comparison_with_vs_no_knot": {
                "cbf_violations": {
                    "cliffs_delta": delta_v,
                    "permutation_p": round(p_perm_v, 8),
                    "wilcoxon": wilc_v,
                },
                "recovery_latency_steps": {
                    "cliffs_delta": delta_l,
                    "permutation_p": round(p_perm_l, 8),
                    "wilcoxon": wilc_l,
                },
            },
        }

    adj_p_viol = holm_bonferroni(raw_p_viol)
    adj_map = dict(zip(stress_names, adj_p_viol))

    for r_name, block in regime_results.items():
        p_adj = adj_map.get(
            r_name, block["paired_comparison_with_vs_no_knot"]["cbf_violations"]["permutation_p"]
        )
        block["paired_comparison_with_vs_no_knot"]["cbf_violations"]["holm_adjusted_p"] = p_adj
        block["calibration_gate"] = evaluate_calibration_gate(
            with_knot_summary=block["arms"]["coupled_with_knot"],
            no_knot_summary=block["arms"]["coupled_no_knot"],
            p_adj_viol=p_adj,
            delta_viol=block["paired_comparison_with_vs_no_knot"]["cbf_violations"]["cliffs_delta"],
            is_control=(r_name == "R0_moderate_control"),
        )

    payload = {
        "schema": "fourth_knot_exp2_stress_v1",
        "timestamp_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "config": {
            "episodes": args.episodes,
            "seed": args.seed,
            "permutations": args.permutations,
            "threshold_on": args.threshold_on,
            "threshold_off": args.threshold_off,
            "min_dwell_s": args.min_dwell_s,
            "tension_ema_tau_s": args.tension_ema_tau_s,
            "knot_gain": args.knot_gain,
            "q_eta_weights": {"rapl": 0.40, "thermal": 0.20, "pressure": 0.20, "nociceptive": 0.20},
        },
        "regimes": regime_results,
    }

    out_path = safe_output_path(args.out, args.allow_any_out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(payload, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    sha = hashlib.sha256(out_path.read_bytes()).hexdigest()

    print(f"Wrote {out_path} (sha256={sha})")
    for r_name, block in regime_results.items():
        no_v = block["arms"]["coupled_no_knot"]["cbf_violations"]["mean"]
        wi_v = block["arms"]["coupled_with_knot"]["cbf_violations"]["mean"]
        comp = block["paired_comparison_with_vs_no_knot"]["cbf_violations"]
        gate = block["calibration_gate"]
        print(
            f"  [{r_name}] viol: {no_v:.2f} -> {wi_v:.2f} "
            f"(red={gate['relative_violation_reduction']*100:.1f}%, "
            f"delta={comp['cliffs_delta']:+.3f}, p_adj={comp['holm_adjusted_p']:.5f}, "
            f"chat={gate['chattering_per_100_mean']:.2f}/100, "
            f"lock_max={gate['post_recovery_lock_max']}) => {gate['verdict']}"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())