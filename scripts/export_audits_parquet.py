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
L4_V2_DIRS = sorted((ROOT / "data" / "audits").glob("l4_*_v2*"))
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


def _chi_eff_stats_for_group(results: list[dict[str, Any]], key: str, val: Any) -> tuple[float | None, float | None]:
    vals = []
    for r in results:
        if r.get(key) != val:
            continue
        ce = r.get("chi_eff")
        if ce is None:
            ce = (r.get("bond_curve") or {}).get("eff_rank_mean")
        if ce is not None:
            vals.append(float(ce))
    if not vals:
        return None, None
    mean = sum(vals) / len(vals)
    var = sum((x - mean) ** 2 for x in vals) / len(vals)
    return round(mean, 4), round(var ** 0.5, 4)


def export_l4_batteries() -> tuple[list[dict[str, Any]], list[dict[str, Any]], list[dict[str, Any]]]:
    diva_rows: list[dict[str, Any]] = []
    diag_rows: list[dict[str, Any]] = []
    coding_rows: list[dict[str, Any]] = []

    for l4_dir in L4_DIRS:
        for path in sorted(l4_dir.glob("diva_mps_*.json")):
            data = json.loads(path.read_text(encoding="utf-8"))
            results = data.get("results") or []
            agg = data.get("aggregate") or []
            items = agg if isinstance(agg, list) else [{"condition": k, **v} for k, v in agg.items() if isinstance(v, dict)]
            for vals in items:
                if not isinstance(vals, dict):
                    continue
                row = {
                    "source_file": path.name,
                    "model_id": data.get("model_id"),
                    "runs": data.get("runs"),
                    **{k: v for k, v in vals.items() if isinstance(v, (int, float, str, bool, type(None)))},
                }
                if row.get("chi_eff_mean") is None:
                    cm, cs = _chi_eff_stats_for_group(results, "condition", row.get("condition"))
                    row["chi_eff_mean"] = cm
                    row["chi_eff_std"] = cs
                diva_rows.append(row)
        for path in sorted(l4_dir.glob("diag_mps_*.json")):
            data = json.loads(path.read_text(encoding="utf-8"))
            results = data.get("results") or []
            agg = data.get("aggregate") or []
            items = agg if isinstance(agg, list) else [{"condition": k, **v} for k, v in agg.items() if isinstance(v, dict)]
            for vals in items:
                if not isinstance(vals, dict):
                    continue
                row = {
                    "source_file": path.name,
                    "model_id": data.get("model_id"),
                    "runs": data.get("runs"),
                    **{k: v for k, v in vals.items() if isinstance(v, (int, float, str, bool, type(None)))},
                }
                if row.get("chi_eff_mean") is None:
                    cm, cs = _chi_eff_stats_for_group(results, "task", row.get("task"))
                    row["chi_eff_mean"] = cm
                    row["chi_eff_std"] = cs
                diag_rows.append(row)
        for path in sorted(l4_dir.glob("coding_mps_*.json")):
            data = json.loads(path.read_text(encoding="utf-8"))
            summary = data.get("summary", {}) or {}
            results = data.get("results") or []
            bug_rows = [r for r in results if r.get("recall") is not None]
            tp_tot = sum(int(r.get("tp", 0)) for r in bug_rows)
            fp_tot = sum(int(r.get("fp", 0)) for r in bug_rows)
            fn_tot = sum(int(r.get("fn", 0)) for r in bug_rows)
            row = {
                "source_file": path.name,
                "timestamp_utc": data.get("timestamp_utc"),
                **{k: v for k, v in summary.items() if isinstance(v, (int, float, str, bool, type(None)))},
            }
            if row.get("tp_total") is None and bug_rows:
                row["tp_total"] = tp_tot
                row["fp_total"] = fp_tot
                row["fn_total"] = fn_tot
                row["recall_bugs_only"] = round(tp_tot / (tp_tot + fn_tot), 4) if (tp_tot + fn_tot) else None
                row["precision_bugs_only"] = round(tp_tot / (tp_tot + fp_tot), 4) if (tp_tot + fp_tot) else None
            coding_rows.append(row)
    return diva_rows, diag_rows, coding_rows


def export_l4_v2_homeostasis_mesh() -> list[dict[str, Any]]:
    rows: list[dict[str, Any]] = []
    for l4_dir in L4_V2_DIRS:
        for kind, pat in [("diva", "diva_mps_*.json"), ("diag", "diag_mps_*.json")]:
            for path in sorted(l4_dir.glob(pat)):
                data = json.loads(path.read_text(encoding="utf-8"))
                model_id = data.get("model_id")
                for r in data.get("results", []):
                    pre = r.get("homeostasis_pre") or {}
                    post = r.get("homeostasis_post") or {}
                    mp_pre = pre.get("mesh_psycho") or {}
                    mp_post = post.get("mesh_psycho") or {}
                    km_pre = pre.get("kuramoto_metastable") or {}
                    km_post = post.get("kuramoto_metastable") or {}
                    sep_post = post.get("septenary_rsi") or {}
                    aff_pre = pre.get("affect") or {}
                    aff_post = post.get("affect") or {}
                    iit_post = post.get("iit") or {}
                    bus_pre = pre.get("bus") or {}
                    bus_post = post.get("bus") or {}
                    lam_post = km_post.get("lambda_resonance")
                    lam_val = lam_post.get("value") if isinstance(lam_post, dict) else lam_post
                    phi_post = km_post.get("phi")
                    phi_val = phi_post.get("value") if isinstance(phi_post, dict) else phi_post
                    rows.append(
                        {
                            "battery": kind,
                            "model_id": model_id,
                            "run": r.get("run"),
                            "seed": r.get("seed"),
                            "item": r.get("condition") or r.get("task"),
                            "chi_eff": r.get("chi_eff"),
                            "twonn_dim": (r.get("bond_curve") or {}).get("twonn_dim"),
                            "chi4_fidelity": ((r.get("bond_curve") or {}).get("fidelity_by_chi") or {}).get("chi_4"),
                            "score": (r.get("score") or {}).get("score") if isinstance(r.get("score"), dict) else None,
                            "mesh_cycle_pre": mp_pre.get("cycle"),
                            "mesh_cycle_post": mp_post.get("cycle"),
                            "false_self_pre": mp_pre.get("false_self_dominance"),
                            "false_self_post": mp_post.get("false_self_dominance"),
                            "mesh_loss_post": mp_post.get("loss_total"),
                            "kuramoto_lambda_post": lam_val,
                            "loop_phi_post": phi_val,
                            "septenary_action_post": sep_post.get("action"),
                            "rsi_entropy_post": sep_post.get("rsi_entropy_bits"),
                            "affect_manifest_pre": aff_pre.get("dominant_panksepp"),
                            "affect_latent_pre": aff_pre.get("latent_panksepp"),
                            "affect_z_pre": aff_pre.get("latent_z_max"),
                            "affect_manifest_post": aff_post.get("dominant_panksepp"),
                            "affect_latent_post": aff_post.get("latent_panksepp"),
                            "affect_z_post": aff_post.get("latent_z_max"),
                            "iit_phi_star_post": iit_post.get("phi_star"),
                            "bus_events_pre": bus_pre.get("events"),
                            "bus_events_post": bus_post.get("events"),
                        }
                    )
    return rows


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
        "l4_v2_homeostasis_mesh.parquet": export_l4_v2_homeostasis_mesh(),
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
