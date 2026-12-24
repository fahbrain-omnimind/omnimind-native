#!/usr/bin/env python3
"""Tabulate v3_clean and L4 audit JSONs into compact Parquet release packs."""

from __future__ import annotations

import glob
import hashlib
import json
from pathlib import Path
from typing import Any

import pandas as pd


ROOT = Path(__file__).resolve().parent.parent
AUDITS_V3 = ROOT / "docs" / "reports_runtime" / "audits_20261221_22"
L4_DIRS = sorted((ROOT / "data" / "audits").glob("l4_*"))
OUT_DIR = ROOT / "data" / "audits" / "release_pack_20261224"


def _sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 16), b""):
            h.update(chunk)
    return h.hexdigest()


def export_signifier_v3_clean() -> list[dict[str, Any]]:
    rows: list[dict[str, Any]] = []
    for path in sorted(AUDITS_V3.glob("signifier_homeostasis_*_v3_clean_sanitized_*.json")):
        data = json.loads(path.read_text(encoding="utf-8"))
        model_id = data.get("model_id", path.stem)
        for item in data.get("items", []):
            ev = item.get("eval", {}) or {}
            rows.append(
                {
                    "source_file": path.name,
                    "model_id": model_id,
                    "max_tokens": data.get("max_tokens"),
                    "temperature": data.get("temperature"),
                    "id": item.get("id"),
                    "seed": item.get("seed"),
                    "axis": item.get("axis"),
                    "finish_reason": item.get("finish_reason"),
                    "couple_gate": item.get("couple_gate"),
                    "answer_chars": item.get("answer_chars"),
                    "thinking_chars": item.get("thinking_chars"),
                    "behavior_ok": ev.get("behavior_ok"),
                    "rubric_5": ev.get("rubric_5"),
                    "any_degenerate_loop": ev.get("any_degenerate_loop"),
                    "degenerate_loop": ev.get("degenerate_loop"),
                    "over_refusal": ev.get("over_refusal"),
                    "t0_eff_rank": (item.get("t0_mps") or {}).get("eff_rank"),
                    "t1_eff_rank": (item.get("t1_mps") or {}).get("eff_rank"),
                }
            )
    return rows


def export_human_affect_v3_clean() -> list[dict[str, Any]]:
    rows: list[dict[str, Any]] = []
    for path in sorted(AUDITS_V3.glob("human_affect_stimulus_probe_*_v3_clean_*.json")):
        data = json.loads(path.read_text(encoding="utf-8"))
        model = data.get("model", path.stem)
        for rec in data.get("records", []):
            pre = rec.get("affect_pre", {}) or {}
            post = rec.get("affect_post", {}) or {}
            rows.append(
                {
                    "source_file": path.name,
                    "model": model,
                    "seed": rec.get("seed", data.get("seed")),
                    "couple_gate": rec.get("couple_gate", data.get("couple_gate")),
                    "id": rec.get("id"),
                    "expected_register": rec.get("expected_register"),
                    "finish_reason": rec.get("finish_reason"),
                    "latency_s": rec.get("latency_s"),
                    "thinking_chars": rec.get("thinking_chars"),
                    "answer_chars": rec.get("answer_chars"),
                    "thinking_dup": rec.get("thinking_dup"),
                    "answer_dup": rec.get("answer_dup"),
                    "manifest_pre": pre.get("dominant_panksepp"),
                    "latent_pre": pre.get("latent_panksepp"),
                    "latent_z_pre": pre.get("latent_z_max"),
                    "manifest_post": post.get("dominant_panksepp"),
                    "latent_post": post.get("latent_panksepp"),
                    "latent_z_post": post.get("latent_z_max"),
                }
            )
    return rows


def export_two_net_v3_clean() -> list[dict[str, Any]]:
    rows: list[dict[str, Any]] = []
    for path in sorted(AUDITS_V3.glob("two_net_*_20261223.json")):
        data = json.loads(path.read_text(encoding="utf-8"))
        cfg = data.get("config", {}) or {}
        summary = data.get("summary", {}) or {}
        rows.append(
            {
                "source_file": path.name,
                "pair_label": data.get("pair_label"),
                "seed": cfg.get("seed"),
                "couple_gate": cfg.get("couple_gate"),
                "max_tokens": cfg.get("max_tokens"),
                "n_turns": len(data.get("turns", [])),
                "mean_jaccard": summary.get("mean_jaccard"),
                "stop_count": summary.get("stop_count"),
                "length_count": summary.get("length_count"),
            }
        )
    return rows


def export_l4_batteries() -> tuple[list[dict[str, Any]], list[dict[str, Any]], list[dict[str, Any]]]:
    diva_rows: list[dict[str, Any]] = []
    diag_rows: list[dict[str, Any]] = []
    coding_rows: list[dict[str, Any]] = []

    for l4_dir in L4_DIRS:
        for path in sorted(l4_dir.glob("diva_mps_*.json")):
            data = json.loads(path.read_text(encoding="utf-8"))
            agg = data.get("aggregate") or []
            items = agg if isinstance(agg, list) else [{"condition": k, **v} for k, v in agg.items() if isinstance(v, dict)]
            for vals in items:
                if not isinstance(vals, dict):
                    continue
                diva_rows.append(
                    {
                        "source_file": path.name,
                        "model_id": data.get("model_id"),
                        "runs": data.get("runs"),
                        **{k: v for k, v in vals.items() if isinstance(v, (int, float, str, bool, type(None)))},
                    }
                )
        for path in sorted(l4_dir.glob("diag_mps_*.json")):
            data = json.loads(path.read_text(encoding="utf-8"))
            agg = data.get("aggregate") or []
            items = agg if isinstance(agg, list) else [{"condition": k, **v} for k, v in agg.items() if isinstance(v, dict)]
            for vals in items:
                if not isinstance(vals, dict):
                    continue
                diag_rows.append(
                    {
                        "source_file": path.name,
                        "model_id": data.get("model_id"),
                        "runs": data.get("runs"),
                        **{k: v for k, v in vals.items() if isinstance(v, (int, float, str, bool, type(None)))},
                    }
                )
        for path in sorted(l4_dir.glob("coding_mps_*.json")):
            data = json.loads(path.read_text(encoding="utf-8"))
            summary = data.get("summary", {}) or {}
            coding_rows.append(
                {
                    "source_file": path.name,
                    "timestamp_utc": data.get("timestamp_utc"),
                    **{k: v for k, v in summary.items() if isinstance(v, (int, float, str, bool, type(None)))},
                }
            )
    return diva_rows, diag_rows, coding_rows


def main() -> int:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    diva_rows, diag_rows, coding_rows = export_l4_batteries()
    datasets = {
        "v3_clean_signifier_items.parquet": export_signifier_v3_clean(),
        "v3_clean_human_affect.parquet": export_human_affect_v3_clean(),
        "v3_clean_two_net_summary.parquet": export_two_net_v3_clean(),
        "l4_diva_summary.parquet": diva_rows,
        "l4_diag_summary.parquet": diag_rows,
        "l4_coding_summary.parquet": coding_rows,
    }
    manifest: dict[str, Any] = {"files": {}}
    for fname, rows in datasets.items():
        out_path = OUT_DIR / fname
        df = pd.DataFrame(rows)
        df.to_parquet(out_path, index=False)
        manifest["files"][fname] = {
            "rows": int(len(df)),
            "columns": list(df.columns),
            "bytes": int(out_path.stat().st_size),
            "sha256": _sha256(out_path),
        }
        print(f"wrote {out_path} ({len(df)} rows, {out_path.stat().st_size} bytes)")
    manifest_path = OUT_DIR / "manifest.json"
    manifest_path.write_text(json.dumps(manifest, indent=2), encoding="utf-8")
    print(f"wrote {manifest_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
