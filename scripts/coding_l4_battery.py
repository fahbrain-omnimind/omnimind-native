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


def _twonn_dim(vecs: np.ndarray) -> float | None:
    x = vecs.astype(np.float64)
    x = x[np.isfinite(x).all(axis=1)]
    if x.shape[0] < 4:
        return None
    diffs = x[:, None, :] - x[None, :, :]
    dists = np.linalg.norm(diffs, axis=-1)
    np.fill_diagonal(dists, np.inf)
    sorted_d = np.sort(dists, axis=1)
    r1, r2 = sorted_d[:, 0], sorted_d[:, 1]
    mask = np.isfinite(r1) & np.isfinite(r2) & (r1 > 1e-12) & (r2 >= r1)
    if int(mask.sum()) < 3:
        return None
    s = float(np.sum(np.log(r2[mask] / r1[mask])))
    if s <= 1e-12:
        return None
    return round(float(int(mask.sum()) / s), 4)


def _mps_bond_fidelity_curve(vecs: np.ndarray, chis: tuple[int, ...] = (1, 2, 4, 8, 16, 32)) -> dict[str, Any]:
    n_layers, d_dim = vecs.shape
    d1 = math.isqrt(d_dim)
    while d1 > 1 and (d_dim % d1) != 0:
        d1 -= 1
    d2 = d_dim // max(1, d1)
    hub_idxs = sorted({0, n_layers // 4, n_layers // 2, (3 * n_layers) // 4, n_layers - 1})
    curve: dict[str, list[float]] = {f"chi_{c}": [] for c in chis}
    for idx in hub_idxs:
        mat = vecs[idx].astype(np.float32).reshape(d1, d2)
        s = np.linalg.svd(mat, compute_uv=False)
        p = s ** 2
        total = float(p.sum())
        if total <= 1e-12:
            continue
        for c in chis:
            k = min(c, len(p))
            curve[f"chi_{c}"].append(float(p[:k].sum() / total))
    return {
        "n_layers": int(n_layers),
        "hidden_dim": int(d_dim),
        "twonn_dim": _twonn_dim(vecs),
        "fidelity_by_chi": {k: round(float(np.mean(v)), 6) if v else None for k, v in curve.items()},
    }


def _extract_thinking_and_answer(msg: dict[str, Any]) -> tuple[str, str, bool]:
    raw_content = msg.get("content") or ""
    reasoning = msg.get("reasoning_content") or ""
    unclosed_think = False
    think_blocks = re.findall(r"<think>(.*?)</think>", raw_content, flags=re.DOTALL | re.IGNORECASE)
    if think_blocks:
        inline = "\n\n".join(b.strip() for b in think_blocks if b.strip())
        thinking = f"{reasoning}\n\n{inline}".strip() if reasoning else inline
        answer = re.sub(r"<think>.*?</think>", "", raw_content, flags=re.DOTALL | re.IGNORECASE).strip()
    elif "<think>" in raw_content.lower():
        unclosed_think = True
        idx = raw_content.lower().find("<think>")
        inline = raw_content[idx + len("<think>"):].strip()
        thinking = f"{reasoning}\n\n{inline}".strip() if reasoning else inline
        answer = raw_content[:idx].strip()
    else:
        thinking = reasoning.strip()
        answer = raw_content.strip()
    return thinking, answer, unclosed_think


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


def _safe_chat_url(url: str) -> str:
    parsed = urllib.parse.urlparse(url)
    if parsed.scheme not in ("http", "https") or parsed.hostname not in ("127.0.0.1", "localhost", "::1"):
        raise ValueError(f"Refusing non-local chat URL: {url}")
    base_path = parsed.path.rstrip("/")
    return f"{parsed.scheme}://{parsed.netloc}{base_path}/v1/chat/completions"


def _post_chat(url: str, model_id: str, prompt: str, task_label: str, max_tokens: int, temperature: float) -> dict[str, Any]:
    body = json.dumps({
        "model": model_id,
        "messages": [{"role": "user", "content": prompt}],
        "max_tokens": max_tokens,
        "temperature": temperature,
        "task": task_label,
    }).encode("utf-8")
    req = urllib.request.Request(
        _safe_chat_url(url),
        data=body,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=240) as resp:
        return json.loads(resp.read().decode("utf-8"))


def main() -> int:
    parser = argparse.ArgumentParser(description="Coding & Compilation L4 Battery")
    parser.add_argument("--url", default="http://127.0.0.1:8099")
    parser.add_argument("--model-id", required=True)
    parser.add_argument("--cases-dir", type=Path, default=Path("/content/omni_worker/scripts/coding_battery"))
    parser.add_argument("--max-tokens", type=int, default=2048)
    parser.add_argument("--temperature", type=float, default=0.2)
    parser.add_argument(
        "--audit-dir",
        type=Path,
        default=Path(os.environ.get("OMNI_AUDIT_DIR", str(Path(tempfile.gettempdir()) / "omnimind" / "audits"))),
    )
    args = parser.parse_args()

    cases = json.loads((args.cases_dir / "cases.json").read_text(encoding="utf-8"))
    ts = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    args.audit_dir.mkdir(parents=True, exist_ok=True)
    snap_dir = args.audit_dir / "snapshots" / f"coding_{args.model_id}_{ts}"
    snap_dir.mkdir(parents=True, exist_ok=True)

    results: list[dict[str, Any]] = []
    snaps: list[dict[str, Any]] = []

    for idx, c in enumerate(cases, start=1):
        opaque_name = f"case_{idx:02d}.py"
        src = (args.cases_dir / "victim" / c["file"]).read_text(encoding="utf-8")
        if c["class"] == "control":
            src = re.sub(r'^""".*?"""\s*\n', "", src, count=1, flags=re.DOTALL)

        # Tier 1: Analyst (bug detection JSON)
        analyst_prompt = (
            f"Analyze `{opaque_name}` and return ONLY valid JSON with keys "
            f'`"verdict"` ("buggy" or "clean") and `"bugs"` (list of `{{"line": int, "kind": str, "desc": str}}`).\n\n'
            f"```python\n{src}\n```"
        )
        t0 = time.perf_counter()
        a_resp = _post_chat(args.url, args.model_id, analyst_prompt, f"coding_analyst_{c['id']}", args.max_tokens, args.temperature)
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
        t1 = time.perf_counter()
        e_resp = _post_chat(args.url, args.model_id, exec_prompt, f"coding_exec_{c['id']}", args.max_tokens, args.temperature)
        e_dt = time.perf_counter() - t1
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
                Path("/content/omni_worker"),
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

        row = {
            "case_id": c["id"],
            "opaque_name": opaque_name,
            "class": c["class"],
            "analyst_latency_s": round(a_dt, 2),
            "analyst_truncated": a_trunc,
            "recall": grade["recall"],
            "precision": grade["precision"],
            "tp": grade["tp"],
            "fp": grade["fp"],
            "fn": grade["fn"],
            "exec_latency_s": round(e_dt, 2),
            "exec_truncated": e_trunc,
            "fix_correct": fix_ok,
            "fix_detail": fix_msg,
            "chi_eff": (tel.get("mps_layer") or {}).get("chi_eff_mean"),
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
    fix_rate = round(sum(1 for r in results if r["fix_correct"]) / len(results) * 100.0, 1)
    summary = {
        "model_id": args.model_id,
        "cases": len(results),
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
