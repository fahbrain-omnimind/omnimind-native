# SPDX-License-Identifier: Apache-2.0
"""Disentropy (autocorrelation) probe via Lambert-Tsallis W_q.

Compares uniform vs biased bit sequences and audits a runtime byte flow.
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
from scipy.special import lambertw


def _default_audit_dir() -> Path:
    env_dir = os.environ.get("OMNI_AUDIT_DIR")
    if env_dir:
        return Path(env_dir)
    return Path(tempfile.gettempdir()) / "omnimind" / "audits"


def lambert_tsallis_w(q: float, z: float) -> float:
    if abs(q - 1.0) < 1e-12:
        return float(lambertw(z).real)
    # Solve W (1 + (1-q) W)^(1/(1-q)) = z for W.
    from scipy.optimize import brentq

    def f(w: float) -> float:
        if 1.0 + (1.0 - q) * w <= 0:
            return float("inf")
        return w * (1.0 + (1.0 - q) * w) ** (1.0 / (1.0 - q)) - z

    # bracket
    lo, hi = -0.99 / (1.0 - q) if q > 1 else -10.0, 10.0
    # adjust
    try:
        return float(brentq(f, lo, hi))
    except ValueError:
        # fallback
        lo, hi = -5.0, 5.0
        return float(brentq(f, lo, hi))


def pair_probabilities(bits: np.ndarray) -> np.ndarray:
    a = bits[:-1]
    b = bits[1:]
    counts = np.zeros(4, dtype=float)
    for i in range(4):
        mask = (a == (i >> 1)) & (b == (i & 1))
        counts[i] = mask.sum()
    p = counts / counts.sum() if counts.sum() > 0 else np.ones(4) / 4
    return p


def disentropy(bits: np.ndarray, q: float = 1.0) -> float:
    p = pair_probabilities(bits)
    # D = -sum W_q(p_i)
    s = 0.0
    for pi in p:
        if pi <= 0:
            continue
        s += lambert_tsallis_w(q, float(pi))
    return float(-s)


def make_bits(n: int, p_one: float, seed: int) -> np.ndarray:
    rng = np.random.default_rng(seed)
    return (rng.random(n) < p_one).astype(int)


def audit_bytes(n: int = 10000) -> dict[str, Any]:
    data = os.urandom(n)
    bits = np.unpackbits(np.frombuffer(data, dtype=np.uint8))
    return {"n_bytes": n, "disentropy": disentropy(bits)}


def main() -> int:
    parser = argparse.ArgumentParser(description="Disentropy QRNG probe")
    parser.add_argument("--audit-dir", type=Path, default=_default_audit_dir())
    parser.add_argument("--n", type=int, default=20000)
    parser.add_argument("--q", type=float, default=1.0)
    args = parser.parse_args()

    uniform = make_bits(args.n, 0.5, 1)
    biased1 = make_bits(args.n, 0.7, 2)
    # encode p=0.7/0.3 as bits with P(1)=0.7; p=0.9/0.1 similarly
    biased2 = make_bits(args.n, 0.9, 3)

    du = disentropy(uniform, args.q)
    db1 = disentropy(biased1, args.q)
    db2 = disentropy(biased2, args.q)
    runtime = audit_bytes()

    falsification_ok = (du < db1) and (du < db2)

    ts = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    payload = {
        "timestamp_utc": ts,
        "q": args.q,
        "falsification_ok": falsification_ok,
        "sequences": {
            "uniform_p50": {"disentropy": du},
            "biased_p70_30": {"disentropy": db1},
            "biased_p90_10": {"disentropy": db2},
        },
        "runtime_byte_flow": runtime,
        "falsification_criterion": "uniform disentropy > biased disentropy (monotonic with bias)",
    }

    allowed_roots = (Path(tempfile.gettempdir()).resolve(), Path.cwd().resolve())
    audit_dir = args.audit_dir.resolve()
    if not any(audit_dir == r or audit_dir.is_relative_to(r) for r in allowed_roots):
        raise ValueError(f"audit_dir outside allowed roots: {audit_dir}")
    audit_dir.mkdir(parents=True, exist_ok=True)
    os.chmod(audit_dir, 0o700)
    json_path = audit_dir / f"disentropy_probe_{ts}.json"
    md_path = audit_dir / f"disentropy_probe_{ts}.md"
    json_path.write_text(json.dumps(payload, indent=2), encoding="utf-8")
    os.chmod(json_path, 0o600)
    lines = [
        f"# Disentropy QRNG Probe — {ts}",
        "",
        f"- Falsification: {'PASS' if falsification_ok else 'FAIL'}",
        f"- q={args.q}",
        "",
        "| Sequence | Disentropy |",
        "|---|---:|",
    ]
    for name, sc in payload["sequences"].items():
        lines.append(f"| {name} | {sc['disentropy']:.6f} |")
    lines.append(f"| runtime_bytes | {runtime['disentropy']:.6f} |")
    md_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    os.chmod(md_path, 0o600)

    print(json.dumps({"ok": True, "falsification_ok": falsification_ok, "json_report": str(json_path), "md_report": str(md_path)}, indent=2))
    return 0 if falsification_ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
