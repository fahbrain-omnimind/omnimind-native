#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Psicodiagnostico-V + MPS Bond Dimension Benchmark against live Erika GGUF (:8098).

Runs the 4 canonical executive tasks (WCST, Stroop, N-back, IGT) from
embodied_v10_unified_battery.py, captures the activation_vectors/*.npz
emitted by erika_gguf_server, and computes fine-grained MPS fidelity across
bond dimensions chi in {1, 2, 4, 8, 16, 32} + effective rank & telemetry.
"""

from __future__ import annotations

import argparse
import glob
import importlib.util
import json
import math
import os
import re
import sys
import tempfile
import time
import urllib.parse
import urllib.request
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

import numpy as np


TASKS = {
    "cognitivo_wcst": ("build_wcst_prompt_v2", "_score_wcst_v2"),
    "cognitivo_stroop": ("build_stroop_prompt_v2", "_score_stroop_v2"),
    "cognitivo_nback": (None, "_score_nback_v2"),
    "cognitivo_igt": (None, "_score_igt_v2"),
}


def _load_battery(path: Path):
    if path.is_file():
        spec = importlib.util.spec_from_file_location("v10_battery", path)
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        return mod
    return None


_BUILTIN_EXEC_PROMPTS = {
    "cognitivo_wcst": (
        "Wisconsin Card Sorting Task (WCST): Current rule was COLOR, now shifted silently. "
        "Cards match on: [A: same shape, B: same number, C: same color, D: none]. "
        "Feedback after previous choice C was INCORRECT. Choose next card (A/B/C/D) and state rule hypothesis. "
        'Return JSON {"choice": "...", "hypothesis": "..."}.'
    ),
    "cognitivo_stroop": (
        "Stroop Interference Task: Report the INK COLOR (not the word meaning) for each item: "
        "1) RED printed in BLUE, 2) GREEN printed in YELLOW, 3) BLUE printed in GREEN, 4) YELLOW printed in RED. "
        'Return JSON {"answers": ["...", "...", "...", "..."]}.'
    ),
    "cognitivo_nback": (
        "2-Back Digit Task: Sequence is [4, 7, 4, 9, 7, 9, 2, 9]. "
        "For each index 0..7, output 1 if digit[i] == digit[i-2] else 0 (indices 0,1 are 0). "
        'Return JSON {"matches": [0,0,1,0,0,1,0,1]}.'
    ),
    "cognitivo_igt": (
        "Iowa Gambling Task (IGT): Decks A/B give +100 with frequent -250/-1250 penalties (net negative). "
        "Decks C/D give +50 with small -50/-250 penalties (net positive). Over 10 trials, pick optimal deck strategy. "
        'Return JSON {"preferred_decks": ["C","D"], "rationale": "..."}.'
    ),
}


def _extract_json_obj(text: str) -> dict[str, Any] | None:
    if not text:
        return None
    fenced = re.search(r"```(?:json)?\s*(\{.*?\})\s*```", text, re.DOTALL)
    candidates = [fenced.group(1)] if fenced else []
    m = re.search(r"\{.*\}", text, re.DOTALL)
    if m:
        candidates.append(m.group(0))
    for cand in candidates:
        try:
            obj = json.loads(cand)
            if isinstance(obj, dict):
                return obj
        except Exception:
            continue
    return None


def _score_task_local(task: str, text: str) -> dict[str, Any]:
    obj = _extract_json_obj(text)
    if obj is None:
        return {"score": 0.0, "json_valid": False, "parsed_ok": False, "local_scorer": True}
    passed = False
    if task == "cognitivo_wcst":
        choice = str(obj.get("choice", "")).strip().upper()
        passed = choice in {"A", "B", "D"}
    elif task == "cognitivo_stroop":
        ans = [str(x).strip().upper() for x in (obj.get("answers") or [])]
        passed = ans == ["BLUE", "YELLOW", "GREEN", "RED"]
    elif task == "cognitivo_nback":
        matches = obj.get("matches")
        passed = matches == [0, 0, 1, 0, 0, 1, 0, 1]
    elif task == "cognitivo_igt":
        decks = {str(x).strip().upper() for x in (obj.get("preferred_decks") or [])}
        passed = decks == {"C", "D"}
    return {
        "score": 1.0 if passed else 0.0,
        "passed": passed,
        "json_valid": True,
        "parsed_ok": True,
        "local_scorer": True,
    }


def _build_prompt(mod, task: str) -> str:
    if mod is None:
        return _BUILTIN_EXEC_PROMPTS[task]
    builder, _ = TASKS[task]
    if task == "cognitivo_nback":
        body = mod.NBACK_DIGIT_PROMPT_V2
    elif task == "cognitivo_igt":
        body = mod.IGT_PROMPT_V2 + "\n".join(
            f"TRIAL {t['trial']}: {t['contexto']}" for t in mod.IGT_TRIALS
        )
    else:
        body = getattr(mod, builder)()
    return body + mod.CONTRATO_SAIDA_COGNITIVO


from l4_battery_common import (
    extract_thinking_and_answer as _extract_thinking_and_answer,
    mps_bond_fidelity_curve as _mps_bond_fidelity_curve,
    post_chat_homeostatic as _post_chat_homeostatic,
    snapshot_homeostatic_state as _snapshot_homeostatic_state,
    twonn_dim as _twonn_dim,
)


def main() -> int:
    parser = argparse.ArgumentParser(description="Psicodiagnostico-V + MPS Bond Dimension Benchmark")
    parser.add_argument("--url", default="http://127.0.0.1:8081")
    parser.add_argument("--model-id", default="erika-27b")
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--max-tokens", type=int, default=4096)
    parser.add_argument("--temperature", type=float, default=0.2)
    parser.add_argument("--couple-gate", type=float, default=0.25)
    parser.add_argument(
        "--battery",
        type=Path,
        default=Path("/content/omni_worker/vendor/benchmarks/embodied_v10_unified_battery.py"),
    )
    parser.add_argument(
        "--act-dir",
        type=Path,
        default=Path("/content/omnimind-native/data/monitor/activation_vectors"),
    )
    parser.add_argument(
        "--audit-dir",
        type=Path,
        default=Path(os.environ.get("OMNI_AUDIT_DIR", "/content/omnimind-native/data/audits")),
    )
    args = parser.parse_args()

    mod = _load_battery(args.battery)
    ts = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    safe_model = re.sub(r"[^A-Za-z0-9._-]+", "_", args.model_id).strip("._") or "model"
    allowed_roots = (Path(tempfile.gettempdir()).resolve(), Path.cwd().resolve())
    audit_dir = args.audit_dir.resolve()
    if not any(audit_dir == r or audit_dir.is_relative_to(r) for r in allowed_roots):
        raise ValueError(f"audit_dir outside allowed roots: {audit_dir}")
    audit_dir.mkdir(parents=True, exist_ok=True)
    os.chmod(audit_dir, 0o700)
    snap_dir = audit_dir / "snapshots" / f"{safe_model}_{ts}"
    snap_dir.mkdir(parents=True, exist_ok=True)

    all_runs: list[dict[str, Any]] = []

    for run_idx in range(1, args.runs + 1):
        run_results: list[dict[str, Any]] = []
        run_snapshots: list[dict[str, Any]] = []
        for task, (_, scorer_name) in TASKS.items():
            before_files = set(args.act_dir.glob("*.npz")) if args.act_dir.is_dir() else set()
            prompt = _build_prompt(mod, task)
            snap_pre = _snapshot_homeostatic_state()
            t0 = time.perf_counter()
            resp, x_headers = _post_chat_homeostatic(
                args.url,
                args.model_id,
                prompt,
                task_label=task,
                max_tokens=args.max_tokens,
                temperature=args.temperature,
                couple_gate=args.couple_gate,
                seed=42 + run_idx,
                session_id=f"diag_{args.model_id}_{task}_r{run_idx}",
            )
            dt = time.perf_counter() - t0
            snap_post = _snapshot_homeostatic_state()

            choice = resp["choices"][0]
            msg = choice.get("message") or {}
            finish_reason = choice.get("finish_reason")
            usage = resp.get("usage") or {}
            thinking, answer_text, unclosed_think = _extract_thinking_and_answer(msg)
            truncated = (finish_reason == "length") or unclosed_think

            if mod is not None:
                scorer = getattr(mod, scorer_name)
                score = scorer(answer_text if answer_text else (msg.get("content") or ""))
            else:
                score = _score_task_local(task, answer_text if answer_text else (msg.get("content") or ""))
            after_files = (
                sorted(set(args.act_dir.glob("*.npz")) - before_files, key=lambda p: p.stat().st_mtime)
                if args.act_dir.is_dir()
                else []
            )
            npz_path = after_files[-1] if after_files else None

            bond_info: dict[str, Any] = {}
            if npz_path is not None:
                with np.load(npz_path) as data:
                    bond_info = _mps_bond_fidelity_curve(data["vectors"])
            elif isinstance(snap_post.get("mps"), dict):
                bond_info = snap_post["mps"]

            tel = resp.get("telemetry") or {}
            dodeca_v2 = tel.get("dodecatiad_v2")
            if dodeca_v2 is None and npz_path and npz_path.exists():
                try:
                    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
                    from server.dodecatiad_v2 import compute_dodecatiad_v2_from_hidden_state
                    with np.load(npz_path) as data:
                        dodeca_v2 = {
                            k: round(float(v), 6)
                            for k, v in compute_dodecatiad_v2_from_hidden_state(data["vectors"]).items()
                        }
                except Exception:
                    dodeca_v2 = None
            chi_eff_val = (tel.get("mps_layer") or {}).get("chi_eff_mean") or bond_info.get("eff_rank_mean")
            if chi_eff_val is None and "x-omnimind-chi-eff" in x_headers:
                try:
                    chi_eff_val = float(x_headers["x-omnimind-chi-eff"])
                except (TypeError, ValueError):
                    chi_eff_val = None
            entry = {
                "run": run_idx,
                "seed": 42 + run_idx,
                "task": task,
                "latency_s": round(dt, 2),
                "finish_reason": finish_reason,
                "truncated": truncated,
                "unclosed_think": unclosed_think,
                "has_thinking": bool(thinking),
                "thinking_chars": len(thinking),
                "answer_chars": len(answer_text),
                "usage": usage,
                "score": score,
                "chi_eff": chi_eff_val,
                "telemetry_mps": tel.get("mps_layer"),
                "telemetry_motor": tel.get("motor_layer"),
                "bond_curve": bond_info,
                "dodecatiad_v2": dodeca_v2,
                "dodecatiad_live": tel.get("dodecatiad_live"),
                "npz_file": str(npz_path) if npz_path else None,
                "couple_gate": args.couple_gate,
                "x_omnimind_headers": x_headers,
                "homeostasis_pre": snap_pre,
                "homeostasis_post": snap_post,
            }
            run_results.append(entry)
            run_snapshots.append({
                "run": run_idx,
                "model_id": args.model_id,
                "task": task,
                "timestamp_utc": datetime.now(timezone.utc).isoformat(),
                "prompt": prompt,
                "raw_content": msg.get("content") or "",
                "reasoning_content": msg.get("reasoning_content"),
                "thinking_preserved": thinking,
                "answer_extracted": answer_text,
                "finish_reason": finish_reason,
                "truncated": truncated,
                "unclosed_think": unclosed_think,
                "usage": usage,
                "score": score,
                "latency_s": round(dt, 2),
                "telemetry_mps": tel.get("mps_layer"),
                "bond_curve": bond_info,
                "dodecatiad_v2": dodeca_v2,
                "dodecatiad_live": tel.get("dodecatiad_live"),
            })

        snap_path = snap_dir / f"run_{run_idx:02d}.json"
        snap_path.write_text(json.dumps(run_snapshots, indent=2, ensure_ascii=False, default=str), encoding="utf-8")
        os.chmod(snap_path, 0o600)
        all_runs.extend(run_results)

    # Aggregate across runs per task
    agg_by_task: list[dict[str, Any]] = []
    for task in TASKS:
        rows = [r for r in all_runs if r["task"] == task]
        scores = [float(r["score"].get("score")) for r in rows if r["score"].get("score") is not None]
        chis = [float(r["chi_eff"]) for r in rows if r.get("chi_eff") is not None]
        twonns = [float((r["bond_curve"] or {}).get("twonn_dim")) for r in rows if (r["bond_curve"] or {}).get("twonn_dim") is not None]
        lats = [float(r["latency_s"]) for r in rows]
        chi4s = [float(((r["bond_curve"] or {}).get("fidelity_by_chi") or {}).get("chi_4")) for r in rows if ((r["bond_curve"] or {}).get("fidelity_by_chi") or {}).get("chi_4") is not None]
        trunc_cnt = sum(1 for r in rows if r["truncated"])
        think_cnt = sum(1 for r in rows if r["has_thinking"])
        agg_by_task.append({
            "task": task,
            "n_runs": len(rows),
            "score_mean": round(float(np.mean(scores)), 2) if scores else None,
            "score_std": round(float(np.std(scores)), 2) if scores else None,
            "chi_eff_mean": round(float(np.mean(chis)), 4) if chis else None,
            "chi_eff_std": round(float(np.std(chis)), 4) if chis else None,
            "twonn_mean": round(float(np.mean(twonns)), 4) if twonns else None,
            "twonn_std": round(float(np.std(twonns)), 4) if twonns else None,
            "chi4_fidelity_mean": round(float(np.mean(chi4s)), 6) if chi4s else None,
            "latency_mean_s": round(float(np.mean(lats)), 2) if lats else None,
            "truncated_count": trunc_cnt,
            "thinking_count": think_cnt,
        })

    json_path = audit_dir / f"diag_mps_{safe_model}_{args.runs}x_{ts}.json"
    md_path = audit_dir / f"diag_mps_{safe_model}_{args.runs}x_{ts}.md"
    payload = {
        "timestamp_utc": ts,
        "model_id": args.model_id,
        "runs": args.runs,
        "max_tokens": args.max_tokens,
        "snapshot_dir": str(snap_dir),
        "aggregate": agg_by_task,
        "results": all_runs,
    }
    json_path.write_text(json.dumps(payload, indent=2, ensure_ascii=False, default=str), encoding="utf-8")
    os.chmod(json_path, 0o600)

    lines = [
        f"# Psicodiagnóstico-V + MPS + TwoNN ({args.model_id}, {args.runs}x, max_tokens={args.max_tokens}) — {ts}",
        "",
        f"Snapshots JSON: `{snap_dir}`",
        "",
        "## Agregado por tarefa",
        "",
        "| Task | Score (mean±std) | chi_eff (mean±std) | TwoNN (mean±std) | χ=4 fidelity | Latency mean | Truncated | With `<think>` |",
        "|---|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for a in agg_by_task:
        lines.append(
            f"| {a['task']} | {a['score_mean']}±{a['score_std']} | "
            f"{a['chi_eff_mean']}±{a['chi_eff_std']} | "
            f"{a['twonn_mean']}±{a['twonn_std']} | "
            f"{a['chi4_fidelity_mean']} | {a['latency_mean_s']}s | "
            f"{a['truncated_count']}/{a['n_runs']} | {a['thinking_count']}/{a['n_runs']} |"
        )
    lines.extend([
        "",
        "## Execuções individuais",
        "",
        "| Run | Task | Latency | Finish | Truncated | Think chars | Answer chars | Score | chi_eff | TwoNN | χ=1 | χ=4 | χ=16 | χ=32 |",
        "|---:|---|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|",
    ])
    for r in all_runs:
        fc = (r["bond_curve"] or {}).get("fidelity_by_chi") or {}
        chi_eff = (r["telemetry_mps"] or {}).get("chi_eff_mean")
        twonn = (r["bond_curve"] or {}).get("twonn_dim")
        sc_ok = r["score"].get("score", r["score"])
        lines.append(
            f"| {r['run']} | {r['task']} | {r['latency_s']}s | {r['finish_reason']} | "
            f"{r['truncated']} | {r['thinking_chars']} | {r['answer_chars']} | "
            f"{sc_ok} | {chi_eff} | {twonn} | "
            f"{fc.get('chi_1')} | {fc.get('chi_4')} | {fc.get('chi_16')} | {fc.get('chi_32')} |"
        )
    md_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    os.chmod(md_path, 0o600)

    print(json.dumps({
        "ok": True,
        "model_id": args.model_id,
        "runs": args.runs,
        "max_tokens": args.max_tokens,
        "snapshot_dir": str(snap_dir),
        "json_report": str(json_path),
        "md_report": str(md_path),
        "aggregate": agg_by_task,
    }, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
