#!/usr/bin/env python3
"""Analyze active and archived Erika NPZ vectors without modifying them.

The NPZ files contain per-layer last-token hidden vectors (shape
[n_layers, hidden_dim], typically float16). This script computes cheap,
per-layer spectral/participation metrics for every active and archived file,
writes one JSONL record per file, and a summary JSON. It never rewrites the
NPZ and never stores raw vectors in the output.

Use it after the 30-minute backup/telemetry loop so archived NPZ are
re-analyzed against the system model, not only the last 64 active files.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import sys
import tempfile
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

import numpy as np


def _utcnow() -> str:
    return datetime.now(UTC).isoformat(timespec="seconds")


def _sha256(path: Path, chunk: int = 1024 * 1024) -> str:
    h = hashlib.sha256()
    with path.open("rb") as handle:
        while True:
            block = handle.read(chunk)
            if not block:
                break
            h.update(block)
    return h.hexdigest()


def _scalar(value: Any) -> Any:
    if isinstance(value, np.ndarray) and value.shape == ():
        value = value.item()
    if isinstance(value, bytes):
        return value.decode("utf-8", errors="replace")
    return value


def _load_npz(path: Path) -> tuple[np.ndarray, dict[str, Any]]:
    with np.load(path, allow_pickle=False) as archive:
        vectors = archive["vectors"]
        meta = {
            key: _scalar(archive[key])
            for key in archive.files
            if key in {"model", "ts", "task"}
        }
    return np.asarray(vectors), meta


def _participation_ratio(vec: np.ndarray) -> float:
    values = np.asarray(vec, dtype=np.float64) ** 2
    denom = float((values * values).sum())
    if denom <= 0.0:
        return 1.0
    return float(values.sum() ** 2 / denom)


def _factor_sites(dim: int) -> list[int]:
    odd = dim
    twos = 0
    while odd % 2 == 0 and odd > 1:
        odd //= 2
        twos += 1
    if odd > 1 and twos <= 10:
        return [odd] + [2] * twos
    if odd == 1:
        return [2] * twos
    count = min(10, 8)
    base, rem = divmod(dim, count)
    return [base + (1 if i < rem else 0) for i in range(count)]


def _bond_dims(vec: np.ndarray) -> list[int]:
    """Schmidt rank per MPS cut; local array, no persistent state."""
    dim = int(vec.size)
    sites = _factor_sites(dim)
    tensor = vec.reshape(sites)
    ranks: list[int] = []
    left = tensor.reshape(sites[0], -1)
    for cut in range(len(sites) - 1):
        singular = np.linalg.svd(left, compute_uv=False)
        ranks.append(int((singular > singular[0] * 1e-3).sum()) if singular.size else 1)
        if cut < len(sites) - 2:
            product = int(np.prod(sites[: cut + 2]))
            left = tensor.reshape(product, -1)
    return ranks


def _layer_metrics(vec: np.ndarray) -> dict[str, Any]:
    values = np.asarray(vec, dtype=np.float64)
    norm = float(np.linalg.norm(values))
    ipr = _participation_ratio(values)
    normalized = values / (norm + 1e-12)
    try:
        bond_max = max(_bond_dims(normalized)) if normalized.size else 1
    except np.linalg.LinAlgError:
        bond_max = None
    return {
        "norm": round(norm, 6),
        "ipr": round(ipr, 6),
        "bond_dim_max": bond_max,
    }


def _collect(active_dir: Path, archive_dir: Path, limit: int | None) -> list[dict[str, str]]:
    entries: list[tuple[str, Path]] = []
    if active_dir.is_dir():
        entries.extend(("active", p) for p in sorted(active_dir.glob("*.npz")))
    if archive_dir.is_dir():
        entries.extend(("archive", p) for p in sorted(archive_dir.glob("*.npz")))
    if limit is not None:
        entries = entries[:limit]
    return [{"source": source, "path": str(path)} for source, path in entries]


def _atomic_write_json(path: Path, payload: dict[str, Any]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    fd, tmp = tempfile.mkstemp(prefix=f".{path.name}.", dir=path.parent)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as handle:
            json.dump(payload, handle, ensure_ascii=False, indent=2, sort_keys=True)
            handle.write("\n")
        os.chmod(tmp, 0o600)
        os.replace(tmp, path)
    except Exception:
        try:
            os.unlink(tmp)
        except OSError:
            pass
        raise


def analyze(active_dir: Path, archive_dir: Path, out_dir: Path, limit: int | None) -> dict[str, Any]:
    entries = _collect(active_dir, archive_dir, limit)
    out_dir.mkdir(parents=True, exist_ok=True, mode=0o700)
    jsonl_path = out_dir / "npz_archive_analysis.jsonl"
    summary_path = out_dir / "npz_archive_summary.json"

    records: list[dict[str, Any]] = []
    errors: list[dict[str, str]] = []
    for entry in entries:
        path = Path(entry["path"])
        try:
            vectors, meta = _load_npz(path)
            if vectors.ndim != 2:
                raise ValueError(f"vectors must be 2-D, got {vectors.shape}")
            layers = [_layer_metrics(vectors[i]) for i in range(vectors.shape[0])]
            norms = [layer["norm"] for layer in layers]
            iprs = [layer["ipr"] for layer in layers]
            bonds = [layer["bond_dim_max"] for layer in layers if layer["bond_dim_max"] is not None]
            record = {
                "schema": "omnimind-npz-archive-analysis-v1",
                "analyzed_at": _utcnow(),
                "source": entry["source"],
                "path": str(path),
                "model": meta.get("model"),
                "npz_ts": meta.get("ts"),
                "task": meta.get("task"),
                "shape": list(vectors.shape),
                "dtype": str(vectors.dtype),
                "size_bytes": path.stat().st_size,
                "sha256": _sha256(path),
                "metrics": {
                    "n_layers": int(vectors.shape[0]),
                    "hidden_dim": int(vectors.shape[1]),
                    "norm_mean": round(float(np.mean(norms)), 6) if norms else None,
                    "ipr_mean": round(float(np.mean(iprs)), 6) if iprs else None,
                    "bond_dim_max_mean": round(float(np.mean(bonds)), 3) if bonds else None,
                    "layers": layers,
                },
            }
            records.append(record)
        except Exception as exc:  # noqa: BLE001
            errors.append({"path": str(path), "error": f"{type(exc).__name__}: {exc}"})

    with jsonl_path.open("w", encoding="utf-8") as handle:
        for record in records:
            handle.write(json.dumps(record, ensure_ascii=False, sort_keys=True) + "\n")
    os.chmod(jsonl_path, 0o600)

    models: dict[str, int] = {}
    for record in records:
        key = str(record.get("model") or "unknown")
        models[key] = models.get(key, 0) + 1
    summary = {
        "schema": "omnimind-npz-archive-summary-v1",
        "generated_at": _utcnow(),
        "counts": {
            "active": sum(1 for r in records if r["source"] == "active"),
            "archive": sum(1 for r in records if r["source"] == "archive"),
            "total": len(records),
            "errors": len(errors),
        },
        "models": models,
        "aggregate": {
            "norm_mean": round(
                float(np.mean([r["metrics"]["norm_mean"] for r in records if r["metrics"]["norm_mean"] is not None])),
                6,
            ) if records and any(r["metrics"]["norm_mean"] is not None for r in records) else None,
            "ipr_mean": round(
                float(np.mean([r["metrics"]["ipr_mean"] for r in records if r["metrics"]["ipr_mean"] is not None])),
                6,
            ) if records and any(r["metrics"]["ipr_mean"] is not None for r in records) else None,
        },
        "errors": errors,
        "outputs": {"jsonl": str(jsonl_path), "summary": str(summary_path)},
    }
    _atomic_write_json(summary_path, summary)
    return summary


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--active-dir", type=Path, default=Path("/tmp/omnimind/erika27b_90k/vectors"))
    parser.add_argument("--archive-dir", type=Path, default=Path("/tmp/omnimind/erika27b_90k/archive_npz/activation_vectors"))
    parser.add_argument("--out-dir", type=Path, default=Path("/tmp/omnimind/npz_analysis"))
    parser.add_argument("--limit", type=int, default=None)
    parser.add_argument("--strict", action="store_true", help="exit 1 if any file failed")
    args = parser.parse_args(argv)

    if not args.active_dir.is_dir() and not args.archive_dir.is_dir():
        print(f"ERRO: nenhum diretório de NPZ encontrado: {args.active_dir} / {args.archive_dir}", file=sys.stderr)
        return 2
    summary = analyze(args.active_dir, args.archive_dir, args.out_dir, args.limit)
    print(
        "NPZ analysis: "
        f"active={summary['counts']['active']} archive={summary['counts']['archive']} "
        f"total={summary['counts']['total']} errors={summary['counts']['errors']}"
    )
    if args.strict and summary["counts"]["errors"]:
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
