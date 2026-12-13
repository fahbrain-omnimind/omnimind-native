#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""E91/CHSH QKD simulation & falsification probe on the VM.

Models an idealized E91 singlet source (|Psi->) across 3 Alice / 3 Bob bases:
  - Alice angles: 0, pi/4, pi/2
  - Bob angles:   pi/4, pi/2, 3*pi/4
Evaluates CHSH S = E(A1,B1) - E(A1,B3) + E(A3,B1) + E(A3,B3) and QBER on
matching bases under:
  1. Ideal channel (no Eve, no noise) -> expects S > 2.0 (~2*sqrt(2)), QBER ~ 0
  2. Depolarizing noise (p=0.15) -> checks S degradation & QBER rise
  3. Intercept-resend Eve attack -> expects S <= 2.0 (classic bound) and QBER ~ 25%

Writes JSON + Markdown report to ``audit_dir`` (mode 0700/0600).
"""

from __future__ import annotations

import argparse
import json
import math
import os
import tempfile
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

import numpy as np


def _default_audit_dir() -> Path:
    env_dir = os.environ.get("OMNI_AUDIT_DIR")
    if env_dir:
        return Path(env_dir)
    return Path(tempfile.gettempdir()) / "omnimind" / "audits"


def _singlet_corr(theta_a: float, theta_b: float) -> float:
    # For |Psi-> singlet measured along planar angles theta_a, theta_b:
    # E(a, b) = -cos(2*(theta_a - theta_b)) when using polarizer angles,
    # or -cos(theta_a - theta_b) for Bloch-sphere spin-1/2 directions.
    return -math.cos(theta_a - theta_b)


def simulate_e91(
    n_pairs: int = 20000,
    noise_p: float = 0.0,
    eve_intercept_prob: float = 0.0,
    seed: int = 42,
) -> dict[str, Any]:
    rng = np.random.default_rng(seed)
    # Bloch-sphere angles for maximal CHSH violation on (A1,B1),(A1,B3),(A3,B1),(A3,B3):
    # A1=0, A2=pi/4, A3=pi/2; B1=pi/4, B2=pi/2, B3=3*pi/4
    a_angles = [0.0, math.pi / 4.0, math.pi / 2.0]
    b_angles = [math.pi / 4.0, math.pi / 2.0, 3.0 * math.pi / 4.0]

    a_choices = rng.integers(0, 3, size=n_pairs)
    b_choices = rng.integers(0, 3, size=n_pairs)

    chsh_bins: dict[tuple[int, int], list[int]] = {
        (0, 0): [],
        (0, 2): [],
        (2, 0): [],
        (2, 2): [],
    }
    key_matches = 0
    key_errors = 0

    for i in range(n_pairs):
        ia = int(a_choices[i])
        ib = int(b_choices[i])
        ta = a_angles[ia]
        tb = b_angles[ib]

        if rng.random() < eve_intercept_prob:
            # Eve measures in random basis {0, pi/4, pi/2} and resends product state
            te = a_angles[int(rng.integers(0, 3))]
            e_bit = 1 if rng.random() < 0.5 else -1
            # P(outcome = e_bit | angle t) = cos^2((t - te)/2)
            pa = math.cos((ta - te) / 2.0) ** 2
            pb = math.cos((tb - te) / 2.0) ** 2
            va = e_bit if rng.random() < pa else -e_bit
            vb = -e_bit if rng.random() < pb else e_bit
        else:
            # Singlet |Psi-> with depolarizing noise probability noise_p
            if rng.random() < noise_p:
                va = 1 if rng.random() < 0.5 else -1
                vb = 1 if rng.random() < 0.5 else -1
            else:
                va = 1 if rng.random() < 0.5 else -1
                # P(vb = -va) = (1 + cos(ta - tb))/2  => E(va*vb) = -cos(ta - tb)
                p_anti = (1.0 + math.cos(ta - tb)) / 2.0
                vb = -va if rng.random() < p_anti else va

        # Matching bases for key generation: (A2,B1) -> (1,0) and (A3,B2) -> (2,1)
        if (ia == 1 and ib == 0) or (ia == 2 and ib == 1):
            key_matches += 1
            # For singlet, ideal Bob bit is -va (anti-correlated)
            if vb != -va:
                key_errors += 1
        elif (ia, ib) in chsh_bins:
            chsh_bins[(ia, ib)].append(va * vb)

    e00 = float(np.mean(chsh_bins[(0, 0)]))
    e02 = float(np.mean(chsh_bins[(0, 2)]))
    e20 = float(np.mean(chsh_bins[(2, 0)]))
    e22 = float(np.mean(chsh_bins[(2, 2)]))
    # S = |E(A1,B1) - E(A1,B3) + E(A3,B1) + E(A3,B3)|
    chsh_s = abs(e00 - e02 + e20 + e22)
    qber = (key_errors / key_matches) if key_matches > 0 else 0.0
    abort_key = (chsh_s <= 2.0) or (qber > 0.11)

    return {
        "n_pairs": n_pairs,
        "noise_p": noise_p,
        "eve_intercept_prob": eve_intercept_prob,
        "chsh_s": round(chsh_s, 4),
        "qber": round(qber, 4),
        "sifted_key_bits": key_matches,
        "abort_key": abort_key,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="E91/CHSH QKD Falsification Probe")
    parser.add_argument("--audit-dir", type=Path, default=_default_audit_dir())
    parser.add_argument("--pairs", type=int, default=20000)
    args = parser.parse_args()

    ideal = simulate_e91(n_pairs=args.pairs, noise_p=0.0, eve_intercept_prob=0.0, seed=42)
    noisy = simulate_e91(n_pairs=args.pairs, noise_p=0.15, eve_intercept_prob=0.0, seed=43)
    eve = simulate_e91(n_pairs=args.pairs, noise_p=0.0, eve_intercept_prob=1.0, seed=44)

    falsification_ok = (
        (ideal["chsh_s"] > 2.0 and not ideal["abort_key"])
        and (eve["chsh_s"] <= 2.0 and eve["qber"] >= 0.20 and eve["abort_key"])
    )

    ts = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    payload = {
        "timestamp_utc": ts,
        "falsification_ok": falsification_ok,
        "scenarios": {
            "ideal": ideal,
            "depolarizing_p15": noisy,
            "eve_intercept_resend": eve,
        },
    }

    allowed_roots = (Path(tempfile.gettempdir()).resolve(), Path.cwd().resolve())
    audit_dir = args.audit_dir.resolve()
    if not any(audit_dir == r or audit_dir.is_relative_to(r) for r in allowed_roots):
        raise ValueError(f"audit_dir outside allowed roots: {audit_dir}")
    audit_dir.mkdir(parents=True, exist_ok=True)
    os.chmod(audit_dir, 0o700)
    json_path = audit_dir / f"e91_probe_{ts}.json"
    md_path = audit_dir / f"e91_probe_{ts}.md"
    json_path.write_text(json.dumps(payload, indent=2), encoding="utf-8")
    os.chmod(json_path, 0o600)

    lines = [
        f"# E91 / CHSH QKD Falsification Probe — {ts}",
        "",
        f"- **Falsification Contract**: `{'PASS' if falsification_ok else 'FAIL'}`",
        "",
        "| Scenario | CHSH S | QBER | Sifted Bits | Abort Key |",
        "|---|---:|---:|---:|---|",
    ]
    for name, sc in payload["scenarios"].items():
        lines.append(
            f"| {name} | {sc['chsh_s']:.4f} | {sc['qber']:.4f} | "
            f"{sc['sifted_key_bits']} | {sc['abort_key']} |"
        )
    md_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    os.chmod(md_path, 0o600)

    print(json.dumps({
        "ok": True,
        "falsification_ok": falsification_ok,
        "ideal": ideal,
        "depolarizing_p15": noisy,
        "eve_intercept_resend": eve,
        "json_report": str(json_path),
        "md_report": str(md_path),
    }, indent=2))
    return 0 if falsification_ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
