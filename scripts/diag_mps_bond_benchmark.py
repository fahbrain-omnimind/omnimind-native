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
    spec = importlib.util.spec_from_file_location("v10_battery", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def _build_prompt(mod, task: str) -> str:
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


def _twonn_dim(vecs: np.ndarray) -> float | None:
    """TwoNN intrinsic dimension estimator (Facco et al. 2017) over layer trajectory."""
    x = vecs.astype(np.float64)
    finite_mask = np.isfinite(x).all(axis=1)
    x = x[finite_mask]
    if x.shape[0] < 4:
        return None
    diffs = x[:, None, :] - x[None, :, :]
    dists = np.linalg.norm(diffs, axis=-1)
    np.fill_diagonal(dists, np.inf)
    sorted_d = np.sort(dists, axis=1)
    r1 = sorted_d[:, 0]
    r2 = sorted_d[:, 1]
    mask = np.isfinite(r1) & np.isfinite(r2) & (r1 > 1e-12) & (r2 >= r1)
    if int(mask.sum()) < 3:
        return None
    mus = r2[mask] / r1[mask]
    log_mus = np.log(mus)
    s = float(np.sum(log_mus))
    if s <= 1e-12:
        return None
    return round(float(len(log_mus) / s), 4)


def _mps_bond_fidelity_curve(vecs: np.ndarray, chis: tuple[int, ...] = (1, 2, 4, 8, 16, 32)) -> dict[str, Any]:
    n_layers, d_dim = vecs.shape
    d1 = math.isqrt(d_dim)
    while d1 > 1 and (d_dim % d1) != 0:
        d1 -= 1
    d2 = d_dim // max(1, d1)
    hub_idxs = sorted({0, n_layers // 4, n_layers // 2, (3 * n_layers) // 4, n_layers - 1})

    curve: dict[str, list[float]] = {f"chi_{c}": [] for c in chis}
    eff_ranks: list[float] = []
    for idx in hub_idxs:
        mat = vecs[idx].astype(np.float32).reshape(d1, d2)
        s = np.linalg.svd(mat, compute_uv=False)
        p = s ** 2
        total = float(p.sum())
        if total <= 1e-12:
            continue
        p_norm = p / total
        p_pos = p_norm[p_norm > 1e-12]
        eff_ranks.append(float(math.exp(-(p_pos * np.log(p_pos)).sum())))
        for c in chis:
            k = min(c, len(p))
            curve[f"chi_{c}"].append(float(p[:k].sum() / total))

    return {
        "n_layers": int(n_layers),
        "hidden_dim": int(d_dim),
        "matrix_shape": [int(d1), int(d2)],
        "eff_rank_mean": round(float(np.mean(eff_ranks)), 4) if eff_ranks else None,
        "twonn_dim": _twonn_dim(vecs),
        "fidelity_by_chi": {
            k: round(float(np.mean(v)), 6) if v else None for k, v in curve.items()
        },
    }


def _extract_thinking_and_answer(msg: dict[str, Any]) -> tuple[str, str, bool]:
    """Preserve <think>/reasoning_content intact while isolating final answer text."""
    raw_content = msg.get("content") or ""
    reasoning = msg.get("reasoning_content") or ""
    unclosed_think = False

    think_blocks = re.findall(r"<think>(.*?)</think>", raw_content, flags=re.DOTALL | re.IGNORECASE)
    if think_blocks:
        inline_think = "\n\n".join(b.strip() for b in think_blocks if b.strip())
        thinking = f"{reasoning}\n\n{inline_think}".strip() if reasoning else inline_think
        answer = re.sub(r"<think>.*?</think>", "", raw_content, flags=re.DOTALL | re.IGNORECASE).strip()
    elif "<think>" in raw_content.lower():
        unclosed_think = True
        idx = raw_content.lower().find("<think>")
        inline_think = raw_content[idx + len("<think>"):].strip()
        thinking = f"{reasoning}\n\n{inline_think}".strip() if reasoning else inline_think
        answer = raw_content[:idx].strip()
    else:
        thinking = reasoning.strip()
        answer = raw_content.strip()

    return thinking, answer, unclosed_think


def _safe_chat_url(url: str) -> str:
    parsed = urllib.parse.urlparse(url)
    if parsed.scheme not in ("http", "https") or parsed.hostname not in ("127.0.0.1", "localhost", "::1"):
        raise ValueError(f"Refusing non-local chat URL: {url}")
    base_path = parsed.path.rstrip("/")
    return f"{parsed.scheme}://{parsed.netloc}{base_path}/v1/chat/completions"


def _post_chat(url: str, model_id: str, prompt: str, max_tokens: int = 4096, temperature: float = 0.2) -> dict[str, Any]:
    body = json.dumps({
        "model": model_id,
        "messages": [{"role": "user", "content": prompt}],
        "max_tokens": max_tokens,
        "temperature": temperature,
    }).encode("utf-8")
    req = urllib.request.Request(
        _safe_chat_url(url),
        data=body,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=300) as resp:
        return json.loads(resp.read().decode("utf-8"))


def main() -> int:
    parser = argparse.ArgumentParser(description="Psicodiagnostico-V + MPS Bond Dimension Benchmark")
    parser.add_argument("--url", default="http://127.0.0.1:8098")
    parser.add_argument("--model-id", default="erika-27b")
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--max-tokens", type=int, default=4096)
    parser.add_argument("--temperature", type=float, default=0.2)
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
        default=Path(os.environ.get("OMNI_AUDIT_DIR", str(Path(tempfile.gettempdir()) / "omnimind" / "audits"))),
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
            before_files = set(args.act_dir.glob("*.npz"))
            prompt = _build_prompt(mod, task)
            t0 = time.perf_counter()
            resp = _post_chat(
                args.url,
                args.model_id,
                prompt,
                max_tokens=args.max_tokens,
                temperature=args.temperature,
            )
            dt = time.perf_counter() - t0

            choice = resp["choices"][0]
            msg = choice.get("message") or {}
            finish_reason = choice.get("finish_reason")
            usage = resp.get("usage") or {}
            thinking, answer_text, unclosed_think = _extract_thinking_and_answer(msg)
            truncated = (finish_reason == "length") or unclosed_think

            scorer = getattr(mod, scorer_name)
            score = scorer(answer_text if answer_text else (msg.get("content") or ""))
            after_files = sorted(set(args.act_dir.glob("*.npz")) - before_files, key=lambda p: p.stat().st_mtime)
            npz_path = after_files[-1] if after_files else None

            bond_info: dict[str, Any] = {}
            if npz_path is not None:
                with np.load(npz_path) as data:
                    bond_info = _mps_bond_fidelity_curve(data["vectors"])

            tel = resp.get("telemetry") or {}
            entry = {
                "run": run_idx,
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
                "telemetry_mps": tel.get("mps_layer"),
                "telemetry_motor": tel.get("motor_layer"),
                "bond_curve": bond_info,
                "npz_file": str(npz_path) if npz_path else None,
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
            })

        snap_path = snap_dir / f"run_{run_idx:02d}.json"
        snap_path.write_text(json.dumps(run_snapshots, indent=2, ensure_ascii=False, default=str), encoding="utf-8")
        os.chmod(snap_path, 0o600)
        all_runs.extend(run_results)

    # Aggregate across runs per task
    agg_by_task: list[dict[str, Any]] = []
    for task in TASKS:
        rows = [r for r in all_runs if r["task"] == task]
        scores = [float(r["score"].get("score", 0.0)) for r in rows]
        chis = [float((r["telemetry_mps"] or {}).get("chi_eff_mean")) for r in rows if (r["telemetry_mps"] or {}).get("chi_eff_mean") is not None]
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
