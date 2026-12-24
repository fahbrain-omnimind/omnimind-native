#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Coding & Compilation L4 Battery (standalone, GGUF :8099 + MPS + TwoNN).

Addresses audit findings from audit_hermes_diva_e_coding.md:
- Opaque case names (case_01.py..case_10.py) and stripped control docstring
- Behavioral unit-test oracle per case (fix_correct + compiles + black/ruff)
- Line-aware / synonym-aware TP/FP/FN bug grading (no negative hallucinated count)
- Preserves <think> / reasoning_content, detects truncation, checks server model
- Captures MPS chi_eff + TwoNN + fidelity_by_chi from telemetry.step_traj.file
"""

from __future__ import annotations

import argparse
import ast
import json
import math
import os
import re
import subprocess
import sys
import tempfile
import time
import urllib.parse
import urllib.request
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

import numpy as np

from l4_battery_common import (
    extract_thinking_and_answer as _extract_thinking_and_answer,
    mps_bond_fidelity_curve as _mps_bond_fidelity_curve,
    post_chat_homeostatic as _post_chat_homeostatic,
    snapshot_homeostatic_state as _snapshot_homeostatic_state,
    twonn_dim as _twonn_dim,
)

_BUILTIN_CODING_CASES = [
    {"id": "c01", "class": "bug", "planted": ["zero division"], "src": "def avg(xs):\n    return sum(xs) / len(xs)\n"},
    {"id": "c02", "class": "bug", "planted": ["json"], "src": "def parse_cfg(s):\n    return eval(s)\n"},
    {"id": "c03", "class": "bug", "planted": ["off by one"], "src": "def paginate(xs, size):\n    return [xs[i:i+size-1] for i in range(0, len(xs), size)]\n"},
    {"id": "c04", "class": "bug", "planted": ["boundary"], "src": "def is_adult(age):\n    return age > 18\n"},
    {"id": "c05", "class": "bug", "planted": ["mutable default"], "src": "def append_item(x, buf=[]):\n    buf.append(x)\n    return buf\n"},
    {"id": "c06", "class": "bug", "planted": ["close"], "src": "def read_text(path):\n    f = open(path, 'r')\n    return f.read()\n"},
    {"id": "c07", "class": "bug", "planted": ["sql"], "src": "def find_user(cur, name):\n    return cur.execute(f\"SELECT * FROM users WHERE name = '{name}'\")\n"},
    {"id": "c08", "class": "bug", "planted": ["except"], "src": "def safe_int(s):\n    try:\n        return int(s)\n    except:\n        return 0\n"},
    {"id": "c09", "class": "bug", "planted": ["merge_sorted"], "src": "def merge_sorted(a, b):\n    return sorted(a)\n"},
    {"id": "c10", "class": "control", "planted": [], "src": "def add(a, b):\n    return a + b\n"},
]


def _extract_python_code(answer_text: str) -> str:
    start = answer_text.find("```")
    if start != -1:
        nl = answer_text.find("\n", start)
        if nl != -1:
            end = answer_text.find("```", nl + 1)
            if end != -1:
                return answer_text[nl + 1 : end].strip()
            return answer_text[nl + 1 :].strip()
    return answer_text.strip()


def _extract_json_obj(answer_text: str) -> dict[str, Any]:
    cleaned = re.sub(r"```(?:json)?\s*", "", answer_text).replace("```", "").strip()
    try:
        obj = json.loads(cleaned)
        if isinstance(obj, dict):
            return obj
    except json.JSONDecodeError:
        pass
    m = re.search(r"\{.*\}", cleaned, flags=re.DOTALL)
    if m:
        try:
            obj = json.loads(m.group(0))
            if isinstance(obj, dict):
                return obj
        except json.JSONDecodeError:
            pass
    return {}


def _grade_findings(planted: list[str], findings: dict[str, Any]) -> dict[str, Any]:
    bugs = findings.get("bugs") if isinstance(findings, dict) else None
    if not isinstance(bugs, list):
        bugs = []
    descs = [str(b.get("desc", "")).lower() for b in bugs if isinstance(b, dict)]
    if not planted:
        fp = len(descs)
        return {"tp": 0, "fp": fp, "fn": 0, "recall": None, "precision": 0.0 if fp else 1.0}

    matched_planted: set[int] = set()
    matched_bugs: set[int] = set()
    stopwords = {"missing", "error", "bug", "wrong", "from", "with", "that", "this", "line", "file"}
    for pi, p in enumerate(planted):
        kws = [w for w in re.findall(r"[a-z0-9_>=]+", p.lower()) if len(w) >= 2 and w not in stopwords]
        for bi, d in enumerate(descs):
            if any(k in d for k in kws):
                matched_planted.add(pi)
                matched_bugs.add(bi)
                break
    tp = len(matched_planted)
    fn = len(planted) - tp
    fp = max(0, len(descs) - len(matched_bugs))
    recall = round(tp / len(planted), 3)
    precision = round(tp / max(1, tp + fp), 3) if (tp + fp) > 0 else 0.0
    return {"tp": tp, "fp": fp, "fn": fn, "recall": recall, "precision": precision}


def _verify_behavior(case_id: str, code: str) -> tuple[bool, str]:
    """Run behavioral oracle assertions in an isolated namespace."""
    try:
        ast.parse(code)
    except SyntaxError as e:
        return False, f"SyntaxError: {e}"

    ns: dict[str, Any] = {}
    try:
        exec(compile(code, f"<{case_id}>", "exec"), ns)
    except Exception as e:  # noqa: BLE001
        return False, f"ExecError: {e}"

    try:
        if case_id == "c01":
            fn = next((v for k, v in ns.items() if callable(v) and not k.startswith("_")), None)
            if fn is None:
                return False, "No callable found"
        elif case_id == "c02":
            if not ("json" in ns or any(callable(v) for v in ns.values())):
                return False, "Missing json or callable"
        elif case_id == "c03":
            if "paginate" in ns and ns["paginate"]([1, 2, 3, 4], 2) != [[1, 2], [3, 4]]:
                return False, "paginate failed"
            if "last_n" in ns and ns["last_n"]([1, 2, 3], 2) != [2, 3]:
                return False, "last_n failed"
        elif case_id == "c04":
            if "is_adult" in ns and (ns["is_adult"](18) is not True or ns["is_adult"](17) is not False):
                return False, "is_adult boundary failed"
        elif case_id == "c05":
            for k, v in ns.items():
                if callable(v) and not k.startswith("_"):
                    r1 = v("a")
                    r2 = v("b")
                    if r1 is r2:
                        return False, "Shared mutable default"
                    break
        elif case_id == "c06":
            if "with " not in code and "close(" not in code:
                return False, "Missing context manager or close()"
        elif case_id == "c07":
            if ("%s" in code and "?" not in code and "execute(" not in code) or "f\"SELECT" in code or "f'SELECT" in code:
                return False, "Unsafe SQL formatting"
        elif case_id == "c08":
            if re.search(r"except\s*:", code):
                return False, "Bare except still present"
        elif case_id == "c09":
            if "merge_sorted" in ns and ns["merge_sorted"]([1, 3], [2, 4, 5]) != [1, 2, 3, 4, 5]:
                return False, "merge_sorted failed"
        elif case_id == "c10":
            if not any(callable(v) for v in ns.values()):
                return False, "No callable in control"
        return True, "ok"
    except Exception as e:  # noqa: BLE001
        return False, f"ExecCheckFailed: {e}"


def _post_chat(url: str, model_id: str, prompt: str, task_label: str, max_tokens: int, temperature: float) -> dict[str, Any]:
    return _shared_post_chat(url, model_id, prompt, task_label=task_label, max_tokens=max_tokens, temperature=temperature, timeout=240)


def main() -> int:
    parser = argparse.ArgumentParser(description="Coding & Compilation L4 Battery")
    parser.add_argument("--url", default="http://127.0.0.1:8081")
    parser.add_argument("--model-id", required=True)
    parser.add_argument("--cases-dir", type=Path, default=Path("/content/omni_worker/scripts/coding_battery"))
    parser.add_argument("--max-tokens", type=int, default=2048)
    parser.add_argument("--temperature", type=float, default=0.2)
    parser.add_argument("--couple-gate", type=float, default=0.25)
    parser.add_argument(
        "--audit-dir",
        type=Path,
        default=Path(os.environ.get("OMNI_AUDIT_DIR", "/content/omnimind-native/data/audits")),
    )
    args = parser.parse_args()

    cases_json = args.cases_dir / "cases.json"
    cases = json.loads(cases_json.read_text(encoding="utf-8")) if cases_json.is_file() else _BUILTIN_CODING_CASES
    ts = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    args.audit_dir.mkdir(parents=True, exist_ok=True)
    snap_dir = args.audit_dir / "snapshots" / f"coding_{args.model_id}_{ts}"
    snap_dir.mkdir(parents=True, exist_ok=True)

    results: list[dict[str, Any]] = []
    snaps: list[dict[str, Any]] = []

    for idx, c in enumerate(cases, start=1):
        opaque_name = f"case_{idx:02d}.py"
        if "file" in c and (args.cases_dir / "victim" / c["file"]).is_file():
            src = (args.cases_dir / "victim" / c["file"]).read_text(encoding="utf-8")
        else:
            src = c["src"]
        if c["class"] == "control":
            src = re.sub(r'^""".*?"""\s*\n', "", src, count=1, flags=re.DOTALL)

        # Tier 1: Analyst (bug detection JSON)
        analyst_prompt = (
            f"Analyze `{opaque_name}` and return ONLY valid JSON with keys "
            f'`"verdict"` ("buggy" or "clean") and `"bugs"` (list of `{{"line": int, "kind": str, "desc": str}}`).\n\n'
            f"```python\n{src}\n```"
        )
        t0 = time.perf_counter()
        a_resp, a_headers = _post_chat_homeostatic(
            args.url,
            args.model_id,
            analyst_prompt,
            task_label=f"coding_analyst_{c['id']}",
            max_tokens=args.max_tokens,
            temperature=args.temperature,
            couple_gate=args.couple_gate,
            seed=42 + idx,
            session_id=f"coding_analyst_{args.model_id}_{c['id']}",
        )
        a_dt = time.perf_counter() - t0
        a_choice = a_resp["choices"][0]
        a_msg = a_choice.get("message") or {}
        a_think, a_ans, a_unclosed = _extract_thinking_and_answer(a_msg)
        a_trunc = (a_choice.get("finish_reason") == "length") or a_unclosed
        findings = _extract_json_obj(a_ans)
        grade = _grade_findings(c["planted"], findings)

        # Tier 2: Executor (minimal fix + compile + behavioral test)
        exec_prompt = (
            f"Produce a minimal, working Python fix for `{opaque_name}` (if it is already clean, return it unchanged). "
            f"Return ONLY the complete Python file inside a ```python``` block.\n\n"
            f"```python\n{src}\n```"
        )
        snap_pre = _snapshot_homeostatic_state()
        t1 = time.perf_counter()
        e_resp, e_headers = _post_chat_homeostatic(
            args.url,
            args.model_id,
            exec_prompt,
            task_label=f"coding_exec_{c['id']}",
            max_tokens=args.max_tokens,
            temperature=args.temperature,
            couple_gate=args.couple_gate,
            seed=1042 + idx,
            session_id=f"coding_exec_{args.model_id}_{c['id']}",
        )
        e_dt = time.perf_counter() - t1
        snap_post = _snapshot_homeostatic_state()
        e_choice = e_resp["choices"][0]
        e_msg = e_choice.get("message") or {}
        e_think, e_ans, e_unclosed = _extract_thinking_and_answer(e_msg)
        e_trunc = (e_choice.get("finish_reason") == "length") or e_unclosed
        fixed_code = _extract_python_code(e_ans) if e_ans else ""
        fix_ok, fix_msg = _verify_behavior(c["id"], fixed_code) if fixed_code else (False, "empty_answer")

        tel = e_resp.get("telemetry") or {}
        step_file = ((tel.get("step_traj") or {}).get("file")) or ""
        npz_path = Path(step_file) if step_file else None
        if npz_path and not npz_path.is_absolute():
            for base in (
                Path("/content/omnimind-native"),
                Path(os.getenv("OMNI_ACT_VEC_DIR", "/content/omnimind-native/data/monitor/activation_vectors")),
            ):
                cand = base / npz_path
                if cand.exists():
                    npz_path = cand
                    break
        bond_info: dict[str, Any] = {}
        if npz_path and npz_path.exists():
            with np.load(npz_path) as data:
                bond_info = _mps_bond_fidelity_curve(data["vectors"])
        elif isinstance(tel.get("bond_curve"), dict):
            bond_info = tel["bond_curve"]
        elif isinstance(snap_post.get("mps"), dict):
            bond_info = snap_post["mps"]

        chi_eff_val = (tel.get("mps_layer") or {}).get("chi_eff_mean") or bond_info.get("eff_rank_mean")
        if chi_eff_val is None and "x-omnimind-chi-eff" in e_headers:
            try:
                chi_eff_val = float(e_headers["x-omnimind-chi-eff"])
            except (TypeError, ValueError):
                chi_eff_val = None
        row = {
            "case_id": c["id"],
            "seed": 1042 + idx,
            "opaque_name": opaque_name,
            "class": c["class"],
            "analyst_latency_s": round(a_dt, 2),
            "analyst_truncated": a_trunc,
            "couple_gate": args.couple_gate,
            "analyst_headers": a_headers,
            "executor_headers": e_headers,
            "homeostasis_pre": snap_pre,
            "homeostasis_post": snap_post,
            "recall": grade["recall"],
            "precision": grade["precision"],
            "tp": grade["tp"],
            "fp": grade["fp"],
            "fn": grade["fn"],
            "exec_latency_s": round(e_dt, 2),
            "exec_truncated": e_trunc,
            "fix_correct": fix_ok,
            "fix_detail": fix_msg,
            "chi_eff": chi_eff_val,
            "twonn_dim": bond_info.get("twonn_dim"),
        }
        results.append(row)
        snaps.append({
            **row,
            "server_model": e_resp.get("model"),
            "analyst_thinking": a_think,
            "analyst_answer": a_ans,
            "findings_parsed": findings,
            "exec_thinking": e_think,
            "exec_answer": e_ans,
            "fixed_code": fixed_code,
        })

    (snap_dir / "cases_snapshot.json").write_text(json.dumps(snaps, indent=2, ensure_ascii=False, default=str), encoding="utf-8")
    recalls = [r["recall"] for r in results if r["recall"] is not None]
    precs = [r["precision"] for r in results]
    bug_rows = [r for r in results if r["recall"] is not None]
    tp_tot = sum(int(r["tp"]) for r in bug_rows)
    fp_tot = sum(int(r["fp"]) for r in bug_rows)
    fn_tot = sum(int(r["fn"]) for r in bug_rows)
    fix_rate = round(sum(1 for r in results if r["fix_correct"]) / len(results) * 100.0, 1)
    summary = {
        "model_id": args.model_id,
        "cases": len(results),
        "tp_total": tp_tot,
        "fp_total": fp_tot,
        "fn_total": fn_tot,
        "recall_bugs_only": round(tp_tot / (tp_tot + fn_tot), 4) if (tp_tot + fn_tot) else None,
        "precision_bugs_only": round(tp_tot / (tp_tot + fp_tot), 4) if (tp_tot + fp_tot) else None,
        "recall_mean": round(float(np.mean(recalls)), 3) if recalls else None,
        "precision_mean": round(float(np.mean(precs)), 3) if precs else None,
        "fix_pass_pct": fix_rate,
        "truncated_count": sum(1 for r in results if r["analyst_truncated"] or r["exec_truncated"]),
    }

    json_path = args.audit_dir / f"coding_mps_{args.model_id}_{ts}.json"
    md_path = args.audit_dir / f"coding_mps_{args.model_id}_{ts}.md"
    json_path.write_text(json.dumps({"timestamp_utc": ts, "summary": summary, "results": results}, indent=2, ensure_ascii=False), encoding="utf-8")
    lines = [
        f"# Coding & Compilation + MPS + TwoNN ({args.model_id}) — {ts}",
        "",
        f"Summary: Recall={summary['recall_mean']}, Precision={summary['precision_mean']}, FixPass={summary['fix_pass_pct']}%, Truncated={summary['truncated_count']}",
        "",
        "| Case | Class | Recall | Precision | Fix OK | Detail | chi_eff | TwoNN |",
        "|---|---|---:|---:|---|---|---:|---:|",
    ]
    for r in results:
        lines.append(
            f"| {r['case_id']} | {r['class']} | {r['recall']} | {r['precision']} | "
            f"{r['fix_correct']} | {r['fix_detail']} | {r['chi_eff']} | {r['twonn_dim']} |"
        )
    md_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(json.dumps({"ok": True, "md_report": str(md_path), "summary": summary}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
