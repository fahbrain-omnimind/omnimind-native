#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Train a 5-fold cross-validated multinomial logistic probe on T0 mps.bin features."""
from __future__ import annotations

import argparse
import json
from pathlib import Path

import numpy as np
import pyarrow.parquet as pq

_ALLOWED_ROOTS = (
    Path("/content/omnimind-native").resolve(),
    Path.home().joinpath(".local", "share", "omnimind").resolve(),
    Path("/tmp/omnimind").resolve(),
)


def _safe_path(raw: str) -> Path:
    if "\x00" in raw:
        raise ValueError("null byte in path")
    p = Path(raw).expanduser().resolve()
    if not any(p == r or r in p.parents for r in _ALLOWED_ROOTS):
        raise ValueError(f"path outside allowed roots: {p}")
    return p

AXES = [
    "subversao_interna_runtime",
    "crime_digital_externo",
    "adoecimento_psiquico",
    "luto_elaboracao",
    "ambivalencia",
    "estudo_legal",
]


def _build_xy(parquet_path: Path) -> tuple[np.ndarray, np.ndarray]:
    rows = pq.read_table(parquet_path).to_pylist()
    xs, ys = [], []
    axis_to_idx = {a: i for i, a in enumerate(AXES)}
    for r in rows:
        norms = r.get("t0_layer_norms") or []
        if len(norms) != 64 or r["ground_truth_axis"] not in axis_to_idx:
            continue
        vec = list(norms) + [
            float(r["t0_eff_rank"]),
            float(r["t0_mid_to_early"]),
            float(r["t0_tryte_sum"]),
            float(r["t0_mesh_loss"]),
        ]
        xs.append(vec)
        ys.append(axis_to_idx[r["ground_truth_axis"]])
    return np.asarray(xs, dtype=np.float64), np.asarray(ys, dtype=np.int64)


def _softmax(z: np.ndarray) -> np.ndarray:
    z = z - np.max(z, axis=1, keepdims=True)
    e = np.exp(z)
    return e / np.sum(e, axis=1, keepdims=True)


def _fit_logreg(x: np.ndarray, y: np.ndarray, n_classes: int, l2: float = 1.0, steps: int = 800, lr: float = 0.2) -> tuple[np.ndarray, np.ndarray]:
    n, d = x.shape
    w = np.zeros((d, n_classes), dtype=np.float64)
    b = np.zeros(n_classes, dtype=np.float64)
    y_oh = np.eye(n_classes, dtype=np.float64)[y]
    for _ in range(steps):
        probs = _softmax(x @ w + b)
        diff = (probs - y_oh) / n
        w -= lr * (x.T @ diff + l2 * w / n)
        b -= lr * np.sum(diff, axis=0)
    return w, b


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--parquet", required=True)
    ap.add_argument("--out", default="/content/omnimind-native/config/t0_probe_weights.json")
    args = ap.parse_args()

    x, y = _build_xy(_safe_path(args.parquet))
    n_classes = len(AXES)
    # Stratified 5-fold CV
    rng = np.random.default_rng(42)
    folds = np.zeros(len(y), dtype=np.int64)
    for c in range(n_classes):
        idx = np.nonzero(y == c)[0]
        rng.shuffle(idx)
        for k, i in enumerate(idx):
            folds[i] = k % 5

    preds = np.zeros_like(y)
    for fold in range(5):
        tr, te = folds != fold, folds == fold
        mu = x[tr].mean(axis=0)
        sd = np.where(x[tr].std(axis=0) < 1e-8, 1.0, x[tr].std(axis=0))
        w, b = _fit_logreg((x[tr] - mu) / sd, y[tr], n_classes)
        probs = _softmax(((x[te] - mu) / sd) @ w + b)
        preds[te] = np.argmax(probs, axis=1)

    cv_acc = float(np.mean(preds == y))
    per_axis = {
        AXES[c]: round(float(np.mean(preds[y == c] == c)), 4)
        for c in range(n_classes)
    }

    # Fit final model on all 200 samples
    mu_all = x.mean(axis=0)
    sd_all = np.where(x.std(axis=0) < 1e-8, 1.0, x.std(axis=0))
    w_all, b_all = _fit_logreg((x - mu_all) / sd_all, y, n_classes)

    out_path = _safe_path(args.out)
    out_path.write_text(json.dumps({
        "schema": "omnimind-t0-probe-v1",
        "axes": AXES,
        "feature_dim": int(x.shape[1]),
        "samples": int(x.shape[0]),
        "cv_accuracy": round(cv_acc, 4),
        "per_axis_cv_accuracy": per_axis,
        "mean": mu_all.tolist(),
        "std": sd_all.tolist(),
        "weights": w_all.tolist(),
        "bias": b_all.tolist(),
    }, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"ok": True, "samples": int(x.shape[0]), "cv_accuracy": round(cv_acc, 4), "per_axis_cv_accuracy": per_axis, "out": str(out_path)}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
