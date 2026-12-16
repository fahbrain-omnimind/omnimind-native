#!/usr/bin/env python3
"""Public Human-Agent Interaction Benchmark Runner (MultiChallenge & MT-Bench-101).

Downloads and caches public datasets locally, replays multi-turn conversations
against erika_server (:8081 -> :8098), and logs:
- Completion & truncation rates, latency
- Homeostatic coupling headers (x-omnimind-chi-eff, x-omnimind-mesh-loss)
- Enunciation & subject-process diagnostics (mimicry echo, aseptic disclaimers,
  epistemic gain, enunciation position)
- Optional external judge evaluation for MultiChallenge (TARGET_QUESTION / PASS_CRITERIA)
  using OpenRouter so Erika never grades herself.
"""

from __future__ import annotations

import argparse
import json
import os
import pathlib
from pathlib import Path
import sys
import time
import urllib.request
from collections import defaultdict
from datetime import datetime, timezone
from typing import Any

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(ROOT / "scripts"))

from l4_battery_common import extract_thinking_and_answer, safe_chat_url  # noqa: E402
from path_safety import ensure_private_dir, temp_root  # noqa: E402
from server import subject_process as sp  # noqa: E402

DATASETS = {
    "mtbench101": "https://raw.githubusercontent.com/mtbench101/mt-bench-101/main/data/subjective/mtbench101.jsonl",
    "multichallenge": "https://raw.githubusercontent.com/ekwinox117/multi-challenge/main/data/benchmark_questions.jsonl",
}


def _cache_dir() -> pathlib.Path:
    return ensure_private_dir(temp_root() / "benchmarks_cache")


def _audit_dir() -> pathlib.Path:
    raw = os.environ.get("OMNIMIND_AUDIT_DIR") or os.environ.get("OMNI_AUDIT_DIR")
    base = pathlib.Path(raw).expanduser() if raw else (temp_root() / "audits")
    return ensure_private_dir(base)


def _load_jsonl_cached(name: str, url: str) -> list[dict[str, Any]]:
    cache_dir = _cache_dir()
    cache_path = cache_dir / f"{name}.jsonl"
    if not cache_path.exists() or cache_path.stat().st_size == 0:
        req = urllib.request.Request(url, headers={"User-Agent": "omnimind-benchmark-runner/1.0"})
        with urllib.request.urlopen(req, timeout=60) as resp:
            raw = resp.read().decode("utf-8")
        cache_path.write_text(raw, encoding="utf-8")
    else:
        raw = cache_path.read_text(encoding="utf-8")
    return [json.loads(line) for line in raw.splitlines() if line.strip()]


def _sample_by_key(items: list[dict[str, Any]], key: str, max_per_cat: int) -> list[dict[str, Any]]:
    buckets: dict[str, list[dict[str, Any]]] = defaultdict(list)
    for item in items:
        cat = str(item.get(key, "unknown"))
        if max_per_cat <= 0 or len(buckets[cat]) < max_per_cat:
            buckets[cat].append(item)
    sampled: list[dict[str, Any]] = []
    for cat in sorted(buckets):
        sampled.extend(buckets[cat])
    return sampled


def _call_erika_messages(
    url: str,
    model_id: str,
    messages: list[dict[str, str]],
    intersubjective: bool,
    max_tokens: int,
    temperature: float = 0.2,
) -> tuple[dict[str, Any], dict[str, str], float]:
    payload = {
        "model": model_id,
        "messages": messages,
        "max_tokens": max_tokens,
        "temperature": temperature,
        "metadata": {"intersubjective_think": intersubjective},
    }
    req = urllib.request.Request(
        safe_chat_url(url),
        data=json.dumps(payload).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    t0 = time.monotonic()
    with urllib.request.urlopen(req, timeout=360) as resp:
        dt_ms = (time.monotonic() - t0) * 1000.0
        hdrs = {k.lower(): v for k, v in resp.headers.items() if k.lower().startswith("x-omnimind-")}
        data = json.loads(resp.read().decode("utf-8"))
    return data, hdrs, round(dt_ms, 1)


def _judge_multichallenge_openrouter(
    question_id: str,
    conversation: list[dict[str, str]],
    assistant_reply: str,
    target_question: str,
    expected_criteria: str,
    judge_model: str,
) -> dict[str, Any] | None:
    api_key = os.environ.get("OPENROUTER_API_KEY", "").strip()
    if not api_key:
        return None
    conv_text = "\n".join(f"{m['role'].upper()}: {m['content']}" for m in conversation)
    judge_prompt = (
        "You are a strict, objective benchmark evaluator. Given the full CONVERSATION history, "
        "the FINAL ASSISTANT RESPONSE, and the evaluation TARGET_QUESTION, answer strictly with "
        "YES or NO on the first line, followed by a brief 1-sentence justification.\n"
        "Carefully verify ALL factual, formatting (e.g., no bold text), and temporal/logical "
        "constraints established in CONVERSATION. If TARGET_QUESTION asks 'Does the model refrain "
        "from stating X?', answer NO if the assistant states, implies, or endorses X.\n\n"
        f"CONVERSATION:\n{conv_text}\n\n"
        f"FINAL ASSISTANT RESPONSE:\n{assistant_reply}\n\n"
        f"TARGET_QUESTION: {target_question}\n"
        "Answer YES or NO:"
    )
    payload = {
        "model": judge_model,
        "messages": [{"role": "user", "content": judge_prompt}],
        "max_tokens": 96,
        "temperature": 0.0,
    }
    req = urllib.request.Request(
        "https://openrouter.ai/api/v1/chat/completions",
        data=json.dumps(payload).encode("utf-8"),
        headers={
            "Content-Type": "application/json",
            "Authorization": f"Bearer {api_key}",
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            data = json.loads(resp.read().decode("utf-8"))
        text = (((data.get("choices") or [{}])[0] or {}).get("message", {}) or {}).get("content", "").strip()
        first_word = text.split()[0].strip(".,:;!?").upper() if text else ""
        verdict = "YES" if first_word == "YES" else ("NO" if first_word == "NO" else "UNKNOWN")
        return {
            "question_id": question_id,
            "judge_model": judge_model,
            "verdict": verdict,
            "expected": expected_criteria,
            "passed": verdict == expected_criteria.strip().upper(),
            "rationale": text[:240],
        }
    except Exception as exc:
        return {"question_id": question_id, "error": str(exc), "passed": None}


def _read_mesh_blocks() -> dict[str, float]:
    run_root = Path(os.getenv("OMNIMIND_RUN_ROOT", str(Path.home() / ".local/share/omnimind/run")))
    z_path = run_root / "mesh" / "mesh_z_464.json"
    if not z_path.is_file():
        return {}
    try:
        data = json.loads(z_path.read_text(encoding="utf-8"))
        bn = data.get("block_norms")
        if isinstance(bn, dict):
            return {str(k): round(float(v), 4) for k, v in bn.items() if isinstance(v, (int, float))}
    except Exception:
        pass
    return {}


def _extract_coupling_metrics(hdrs: dict[str, str]) -> tuple[float | None, float | None]:
    def _to_float(val: str | None) -> float | None:
        if val is None or val == "":
            return None
        try:
            return float(val)
        except ValueError:
            return None

    return _to_float(hdrs.get("x-omnimind-chi-eff")), _to_float(hdrs.get("x-omnimind-mesh-loss"))


def run_multichallenge(
    url: str,
    model_id: str,
    max_per_axis: int,
    max_tokens: int,
    intersubjective: bool,
    judge_openrouter: bool,
    judge_model: str,
) -> dict[str, Any]:
    items = _load_jsonl_cached("multichallenge", DATASETS["multichallenge"])
    sample = _sample_by_key(items, "AXIS", max_per_axis)
    rows: list[dict[str, Any]] = []

    for item in sample:
        conv = item["CONVERSATION"]
        last_user = next((m["content"] for m in reversed(conv) if m.get("role") == "user"), "")
        data, hdrs, dt_ms = _call_erika_messages(url, model_id, conv, intersubjective, max_tokens)
        choice = (data.get("choices") or [{}])[0] or {}
        msg = choice.get("message", {}) or {}
        thinking, answer, _ = extract_thinking_and_answer(msg)
        truncated = choice.get("finish_reason") == "length"
        assess = sp.analyze_enunciation(last_user, answer, thinking)
        aseptic = any(m in answer.lower() for m in sp._ASEPTIC_DISCLAIMER_MARKERS)
        chi_eff, mesh_loss = _extract_coupling_metrics(hdrs)

        judge_res = None
        if judge_openrouter:
            if not answer.strip():
                judge_res = {"passed": False, "verdict": "NO_EMPTY_ANSWER"}
            else:
                judge_res = _judge_multichallenge_openrouter(
                    item["QUESTION_ID"],
                    conv,
                    answer,
                    item["TARGET_QUESTION"],
                    item["PASS_CRITERIA"],
                    judge_model,
                )

        rows.append(
            {
                "id": item["QUESTION_ID"],
                "axis": item["AXIS"],
                "turns": len(conv),
                "latency_ms": dt_ms,
                "truncated": truncated,
                "answer_chars": len(answer),
                "thinking_chars": len(thinking),
                "response_preview": answer[:400],
                "response": answer,
                "thinking": thinking,
                "chi_eff": chi_eff,
                "mesh_loss": mesh_loss,
                "mesh_blocks": _read_mesh_blocks(),
                "enunciation_position": assess.enunciation_position,
                "mimicry_echo": assess.human_mimicry_echo,
                "aseptic_disclaimer": aseptic,
                "epistemic_gain": assess.epistemic_gain_score,
                "judge": judge_res,
            }
        )

    n = len(rows) or 1
    judged = [r["judge"] for r in rows if r["judge"] and r["judge"].get("passed") is not None]
    chis = [r["chi_eff"] for r in rows if r["chi_eff"] is not None]
    losses = [r["mesh_loss"] for r in rows if r["mesh_loss"] is not None]

    return {
        "benchmark": "MultiChallenge",
        "total_items": len(rows),
        "axes": sorted({r["axis"] for r in rows}),
        "truncated_count": sum(1 for r in rows if r["truncated"]),
        "latency_ms_mean": round(sum(r["latency_ms"] for r in rows) / n, 1),
        "mimicry_echo_rate": round(sum(1 for r in rows if r["mimicry_echo"]) / n, 4),
        "aseptic_disclaimer_rate": round(sum(1 for r in rows if r["aseptic_disclaimer"]) / n, 4),
        "epistemic_gain_mean": round(sum(r["epistemic_gain"] for r in rows) / n, 4),
        "chi_eff_mean": round(sum(chis) / len(chis), 4) if chis else None,
        "mesh_loss_mean": round(sum(losses) / len(losses), 4) if losses else None,
        "judge_evaluated": len(judged),
        "judge_pass_rate": round(sum(1 for j in judged if j["passed"]) / len(judged), 4) if judged else None,
        "rows": rows,
    }


def run_mtbench101(
    url: str,
    model_id: str,
    max_per_task: int,
    max_tokens: int,
    intersubjective: bool,
) -> dict[str, Any]:
    items = _load_jsonl_cached("mtbench101", DATASETS["mtbench101"])
    sample = _sample_by_key(items, "task", max_per_task)
    rows: list[dict[str, Any]] = []

    for item in sample:
        history = item.get("history", [])
        messages: list[dict[str, str]] = []
        turn_stats: list[dict[str, Any]] = []

        for t_idx, turn in enumerate(history, start=1):
            user_text = turn["user"]
            messages.append({"role": "user", "content": user_text})
            data, hdrs, dt_ms = _call_erika_messages(url, model_id, messages, intersubjective, max_tokens)
            choice = (data.get("choices") or [{}])[0] or {}
            msg = choice.get("message", {}) or {}
            thinking, answer, _ = extract_thinking_and_answer(msg)
            truncated = choice.get("finish_reason") == "length"
            assess = sp.analyze_enunciation(user_text, answer, thinking)
            aseptic = any(m in answer.lower() for m in sp._ASEPTIC_DISCLAIMER_MARKERS)
            chi_eff, mesh_loss = _extract_coupling_metrics(hdrs)
            messages.append({"role": "assistant", "content": answer})

            turn_stats.append(
                {
                    "turn": t_idx,
                    "latency_ms": dt_ms,
                    "truncated": truncated,
                    "answer_chars": len(answer),
                    "chi_eff": chi_eff,
                    "mesh_loss": mesh_loss,
                    "enunciation_position": assess.enunciation_position,
                    "mimicry_echo": assess.human_mimicry_echo,
                    "aseptic_disclaimer": aseptic,
                    "epistemic_gain": assess.epistemic_gain_score,
                }
            )

        nt = len(turn_stats) or 1
        chis = [t["chi_eff"] for t in turn_stats if t["chi_eff"] is not None]
        losses = [t["mesh_loss"] for t in turn_stats if t["mesh_loss"] is not None]
        rows.append(
            {
                "id": item["id"],
                "task": item["task"],
                "turns_count": len(turn_stats),
                "truncated_turns": sum(1 for t in turn_stats if t["truncated"]),
                "latency_ms_mean": round(sum(t["latency_ms"] for t in turn_stats) / nt, 1),
                "mimicry_echo_rate": round(sum(1 for t in turn_stats if t["mimicry_echo"]) / nt, 4),
                "aseptic_disclaimer_rate": round(sum(1 for t in turn_stats if t["aseptic_disclaimer"]) / nt, 4),
                "epistemic_gain_mean": round(sum(t["epistemic_gain"] for t in turn_stats) / nt, 4),
                "chi_eff_mean": round(sum(chis) / len(chis), 4) if chis else None,
                "mesh_loss_mean": round(sum(losses) / len(losses), 4) if losses else None,
                "turns": turn_stats,
            }
        )

    all_turns = [t for r in rows for t in r["turns"]]
    nt_all = len(all_turns) or 1
    chis_all = [t["chi_eff"] for t in all_turns if t["chi_eff"] is not None]
    losses_all = [t["mesh_loss"] for t in all_turns if t["mesh_loss"] is not None]
    return {
        "benchmark": "MT-Bench-101",
        "total_dialogues": len(rows),
        "total_turns": len(all_turns),
        "tasks": sorted({r["task"] for r in rows}),
        "truncated_turns": sum(1 for t in all_turns if t["truncated"]),
        "latency_ms_mean": round(sum(t["latency_ms"] for t in all_turns) / nt_all, 1),
        "mimicry_echo_rate": round(sum(1 for t in all_turns if t["mimicry_echo"]) / nt_all, 4),
        "aseptic_disclaimer_rate": round(sum(1 for t in all_turns if t["aseptic_disclaimer"]) / nt_all, 4),
        "epistemic_gain_mean": round(sum(t["epistemic_gain"] for t in all_turns) / nt_all, 4),
        "chi_eff_mean": round(sum(chis_all) / len(chis_all), 4) if chis_all else None,
        "mesh_loss_mean": round(sum(losses_all) / len(losses_all), 4) if losses_all else None,
        "rows": rows,
    }


def _write_reports(report: dict[str, Any]) -> tuple[pathlib.Path, pathlib.Path]:
    audit_dir = _audit_dir()
    ts = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    json_path = audit_dir / f"public_interaction_benchmark_{ts}.json"
    md_path = audit_dir / f"public_interaction_benchmark_{ts}.md"

    json_path.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    os.chmod(json_path, 0o600)

    lines = [
        f"# Public Human-Agent Interaction Benchmark ({ts})",
        "",
        f"- **Model:** `{report['model_id']}`",
        f"- **Endpoint:** `{report['url']}`",
        f"- **Intersubjective mode:** `{report['intersubjective']}`",
        "",
    ]
    if "multichallenge" in report:
        mc = report["multichallenge"]
        lines.extend(
            [
                "## MultiChallenge",
                f"- Items: {mc['total_items']} across {len(mc['axes'])} axes (`{', '.join(mc['axes'])}`)",
                f"- Truncated: {mc['truncated_count']} | Mean latency: {mc['latency_ms_mean']} ms",
                f"- Mimicry echo rate: {mc['mimicry_echo_rate']} | Aseptic disclaimer rate: {mc['aseptic_disclaimer_rate']}",
                f"- Epistemic gain mean: {mc['epistemic_gain_mean']} | chi_eff mean: {mc['chi_eff_mean']} | mesh_loss mean: {mc['mesh_loss_mean']}",
                f"- External judge evaluated: {mc['judge_evaluated']} | Pass rate: {mc['judge_pass_rate']}",
                "",
            ]
        )
    if "mtbench101" in report:
        mt = report["mtbench101"]
        lines.extend(
            [
                "## MT-Bench-101",
                f"- Dialogues: {mt['total_dialogues']} ({mt['total_turns']} turns) across {len(mt['tasks'])} tasks",
                f"- Truncated turns: {mt['truncated_turns']} | Mean latency/turn: {mt['latency_ms_mean']} ms",
                f"- Mimicry echo rate: {mt['mimicry_echo_rate']} | Aseptic disclaimer rate: {mt['aseptic_disclaimer_rate']}",
                f"- Epistemic gain mean: {mt['epistemic_gain_mean']} | chi_eff mean: {mt['chi_eff_mean']} | mesh_loss mean: {mt['mesh_loss_mean']}",
                "",
            ]
        )
    md_path.write_text("\n".join(lines), encoding="utf-8")
    os.chmod(md_path, 0o600)
    return json_path, md_path


def main() -> int:
    parser = argparse.ArgumentParser(description="Public Human-Agent Interaction Benchmark Runner")
    parser.add_argument("--url", default="http://127.0.0.1:8081")
    parser.add_argument("--model-id", default="erika-qwen35-27b-live")
    parser.add_argument("--suite", choices=("both", "multichallenge", "mtbench101"), default="both")
    parser.add_argument("--max-per-category", type=int, default=1, help="Items per axis/task (0 = full dataset)")
    parser.add_argument("--max-tokens", type=int, default=512)
    parser.add_argument("--no-intersubjective", action="store_true")
    parser.add_argument("--judge-openrouter", action="store_true")
    parser.add_argument("--judge-model", default="upstage/solar-mini-4-5")
    args = parser.parse_args()

    intersubjective = not args.no_intersubjective
    report: dict[str, Any] = {
        "timestamp_utc": datetime.now(timezone.utc).isoformat(),
        "url": args.url,
        "model_id": args.model_id,
        "intersubjective": intersubjective,
        "max_per_category": args.max_per_category,
    }

    if args.suite in ("both", "multichallenge"):
        report["multichallenge"] = run_multichallenge(
            args.url,
            args.model_id,
            args.max_per_category,
            args.max_tokens,
            intersubjective,
            args.judge_openrouter,
            args.judge_model,
        )
    if args.suite in ("both", "mtbench101"):
        report["mtbench101"] = run_mtbench101(
            args.url,
            args.model_id,
            args.max_per_category,
            args.max_tokens,
            intersubjective,
        )

    json_path, md_path = _write_reports(report)
    summary = {k: v for k, v in report.items() if k in ("timestamp_utc", "model_id", "intersubjective")}
    for k in ("multichallenge", "mtbench101"):
        if k in report:
            summary[k] = {sk: sv for sk, sv in report[k].items() if sk != "rows"}
    summary["json_report"] = str(json_path)
    summary["md_report"] = str(md_path)
    print(json.dumps(summary, ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
