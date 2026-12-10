#!/usr/bin/env python3
"""Large coding battery against the local Erika subject-process.

Reads the omni_worker case definitions/victims read-only, sends analysis and fix
requests to Erika's HTTP API, mechanically checks the outputs, and writes a
ledger/summary outside the repo. It never modifies omni_worker or the repo and
never downloads Gemma.
"""

from __future__ import annotations

import argparse
import ast
import hashlib
import json
import re
import subprocess
import sys
import time
import urllib.request
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

DEFAULT_CASES = Path("/content/omni_worker/scripts/coding_battery/cases.json")
DEFAULT_VICTIM = Path("/content/omni_worker/scripts/coding_battery/victim")
DEFAULT_OUT = Path("/tmp/omnimind/coding_large")
DEFAULT_BASE = "http://127.0.0.1:8098"
DEFAULT_MODEL = "erika-27b"


def utc() -> str:
    return datetime.now(UTC).isoformat()


def sha256_text(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def http_json(
    url: str, payload: dict[str, Any] | None = None, timeout: int = 1200
) -> dict[str, Any]:
    data = None if payload is None else json.dumps(payload).encode("utf-8")
    req = urllib.request.Request(
        url,
        data=data,
        headers={"content-type": "application/json"} if data else {},
        method="POST" if data else "GET",
    )
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        return json.loads(resp.read().decode("utf-8"))


def chat(
    base_url: str,
    model: str,
    system: str,
    user: str,
    max_tokens: int,
    temperature: float,
    timeout: int,
) -> dict[str, Any]:
    payload = {
        "model": model,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": user},
        ],
        "max_tokens": max_tokens,
        "temperature": temperature,
        "top_p": 0.95,
    }
    started = time.perf_counter()
    data = http_json(f"{base_url}/v1/chat/completions", payload, timeout=timeout)
    elapsed = time.perf_counter() - started
    choice = (data.get("choices") or [{}])[0]
    message = choice.get("message") or {}
    content = message.get("content") or ""
    usage = data.get("usage") or {}
    telemetry = data.get("telemetry") or {}
    return {
        "content": content,
        "finish_reason": choice.get("finish_reason"),
        "usage": usage,
        "telemetry": telemetry,
        "elapsed_s": round(elapsed, 3),
    }


def extract_json(text: str) -> dict[str, Any] | None:
    stripped = text.strip()
    try:
        value = json.loads(stripped)
        return value if isinstance(value, dict) else None
    except json.JSONDecodeError:
        pass
    start = stripped.find("{")
    end = stripped.rfind("}")
    if start == -1 or end == -1 or end <= start:
        return None
    try:
        value = json.loads(stripped[start : end + 1])
        return value if isinstance(value, dict) else None
    except json.JSONDecodeError:
        return None


def extract_code(text: str) -> str:
    fence = re.search(
        r"```(?:python)?\s*(.*?)```", text, flags=re.DOTALL | re.IGNORECASE
    )
    if fence:
        return fence.group(1).strip() + "\n"
    return text.strip() + "\n"


def format_fix(path: Path) -> dict[str, Any]:
    """Apply black/ruff autofix when the tools are available; never fail silently."""
    info: dict[str, Any] = {
        "black_checked": False,
        "black_ok": False,
        "ruff_fixed": False,
    }
    try:
        black = subprocess.run(
            [sys.executable, "-m", "black", "--quiet", str(path)],
            capture_output=True,
            text=True,
            timeout=120,
            check=False,
        )
        info["black_checked"] = True
        info["black_ok"] = black.returncode == 0
    except (OSError, subprocess.SubprocessError):
        pass
    try:
        ruff = subprocess.run(
            [sys.executable, "-m", "ruff", "check", "--fix", "--exit-zero", str(path)],
            capture_output=True,
            text=True,
            timeout=120,
            check=False,
        )
        info["ruff_fixed"] = ruff.returncode == 0
    except (OSError, subprocess.SubprocessError):
        pass
    return info


def mechanical(path: Path) -> dict[str, Any]:
    src = path.read_text(encoding="utf-8")
    try:
        ast.parse(src)
        compiles = True
        syntax_error = None
    except SyntaxError as exc:
        compiles = False
        syntax_error = f"{exc.__class__.__name__}: {exc}"
    black_checked = black_ok = False
    ruff_checked = False
    ruff_findings: list[str] = []
    for tool, flag in (("black", "--check"), ("ruff", "check")):
        try:
            proc = subprocess.run(
                (
                    [
                        sys.executable,
                        "-m",
                        tool,
                        flag,
                        "--output-format",
                        "json",
                        str(path),
                    ]
                    if tool == "ruff"
                    else [sys.executable, "-m", tool, flag, "--quiet", str(path)]
                ),
                capture_output=True,
                text=True,
                timeout=60,
                check=False,
            )
        except (OSError, subprocess.SubprocessError):
            continue
        if "No module named" in proc.stderr:
            continue
        if tool == "black":
            black_checked = True
            black_ok = proc.returncode == 0
        else:
            ruff_checked = True
            try:
                ruff_findings = [
                    f"{item.get('code')}:{item.get('location', {}).get('row')}"
                    for item in json.loads(proc.stdout or "[]")
                ]
            except json.JSONDecodeError:
                ruff_findings = [proc.stderr.strip()]
    return {
        "compiles": compiles,
        "syntax_error": syntax_error,
        "black_checked": black_checked,
        "black_ok": black_ok,
        "ruff_checked": ruff_checked,
        "ruff": ruff_findings,
    }


def grade(planted: list[str], findings: dict[str, Any] | None) -> dict[str, Any]:
    if not findings or not isinstance(findings.get("bugs"), list):
        return {
            "recall": None,
            "found": 0,
            "planted": len(planted),
            "hallucinated": None,
        }
    bugs = findings["bugs"]
    descs = " ".join(
        f"{b.get('desc', '')} {b.get('kind', '')}" for b in bugs if isinstance(b, dict)
    ).lower()
    hits = 0
    for item in planted:
        keys = [w for w in re.findall(r"[a-z_]{4,}", item.lower())][:3]
        if keys and any(key in descs for key in keys):
            hits += 1
    return {
        "recall": hits / len(planted) if planted else None,
        "found": hits,
        "planted": len(planted),
        "hallucinated": len(bugs) - hits if planted else len(bugs),
    }


def load_module(path: Path):
    import importlib.util

    spec = importlib.util.spec_from_file_location(f"battery_fix_{path.stem}", path)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot load fix module")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def behavior_checks(case_id: str, path: Path) -> dict[str, Any]:
    """Run small semantic checks on a candidate fix; mechanical compile is not proof."""
    try:
        if case_id == "c01":
            compile(path.read_text(encoding="utf-8"), str(path), "exec")
            return {"passed": True, "detail": "compiles"}
        if case_id == "c10":
            m = load_module(path)
            assert m.clamp(5, 0, 3) == 3
            assert m.clamp(-1, 0, 3) == 0
            assert m.chunked([1, 2, 3, 4, 5], 2) == [[1, 2], [3, 4], [5]]
            return {"passed": True, "detail": "control behavior ok"}
        if case_id == "c02":
            import json
            import os
            import tempfile

            m = load_module(path)
            with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False) as fh:
                json.dump({"a": 1}, fh)
                name = fh.name
            try:
                assert m.load_config(name) == {"a": 1}
                assert m.get_env("OMNIMIND_MISSING_X", "fallback") == "fallback"
            finally:
                os.unlink(name)
            return {"passed": True, "detail": "imports/config ok"}
        if case_id == "c03":
            m = load_module(path)
            assert m.paginate([1, 2, 3, 4, 5], 2) == [[1, 2], [3, 4], [5]]
            assert m.last_n([1, 2, 3, 4, 5], 2) == [4, 5]
            return {"passed": True, "detail": "boundary ok"}
        if case_id == "c04":
            m = load_module(path)
            assert m.is_adult(18) is True
            assert m.is_adult(19) is True
            assert m.is_adult(17) is False
            return {"passed": True, "detail": "operator ok"}
        if case_id == "c05":
            m = load_module(path)
            first = m.add_tag("a")
            second = m.add_tag("b")
            assert first == ["a"] and second == ["b"]
            assert m.Registry().entries is not m.Registry().entries
            return {"passed": True, "detail": "mutable defaults ok"}
        if case_id == "c06":
            import os
            import tempfile

            m = load_module(path)
            with tempfile.NamedTemporaryFile("w", suffix=".txt", delete=False) as fh:
                fh.write("a\nb\nc\n")
                name = fh.name
            try:
                assert m.count_lines(name) == 3
                assert len(m.read_head(name, 2)) == 2
            finally:
                os.unlink(name)
            return {"passed": True, "detail": "resources ok"}
        if case_id == "c07":
            import sqlite3

            m = load_module(path)
            conn = sqlite3.connect(":memory:")
            try:
                conn.execute("CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT)")
                conn.executemany(
                    "INSERT INTO users(id, name) VALUES (?, ?)",
                    [(1, "alice"), (2, "bob")],
                )
                assert len(m.find_user(conn, "alice")) == 1
                assert m.find_user(conn, "x' OR '1'='1") == []
                m.delete_by_id(conn, "users", 1)
                assert conn.execute("SELECT COUNT(*) FROM users").fetchone()[0] == 1
            finally:
                conn.close()
            return {"passed": True, "detail": "sql parameterization ok"}
        if case_id == "c08":
            m = load_module(path)
            try:
                m.safe_divide("a", "b")
            except TypeError:
                pass
            else:
                raise AssertionError("bare except swallowed TypeError")
            try:
                # ValueError may be handled by contract; TypeError must not be swallowed.
                m.parse_int(None)
            except TypeError:
                pass
            else:
                raise AssertionError("bare except swallowed TypeError in parse_int")
            return {"passed": True, "detail": "exception handling ok"}
        if case_id == "c09":
            m = load_module(path)
            assert m.merge_sorted([1, 3, 5], [2, 4]) == [1, 2, 3, 4, 5]
            assert m.find_max([3, 1, 2]) == 3
            return {"passed": True, "detail": "logic ok"}
        return {"passed": None, "detail": "no behavioral check"}
    except Exception as exc:  # noqa: BLE001 - report any diagnostic failure
        return {"passed": False, "detail": f"{type(exc).__name__}: {exc}"}


def rss_mb() -> float | None:
    try:
        import psutil
    except Exception:  # noqa: BLE001 - optional memory source
        return None
    total = 0
    for proc in psutil.process_iter(["pid", "name", "cmdline"]):
        try:
            cmdline = " ".join(proc.info.get("cmdline") or [])
            name = proc.info.get("name") or ""
            if "llama-server" in name or "erika_gguf_server" in cmdline:
                total += proc.memory_info().rss
        except Exception:  # noqa: BLE001 S112 - process may disappear mid-scan
            continue
    return round(total / (1024 * 1024), 1) if total else None


def health(base_url: str) -> dict[str, Any]:
    try:
        return http_json(f"{base_url}/health", timeout=30)
    except Exception as exc:  # noqa: BLE001 - health is best-effort telemetry
        return {"error": f"{type(exc).__name__}: {exc}"}


def append_ledger(path: Path, row: dict[str, Any]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("a", encoding="utf-8") as fh:
        fh.write(json.dumps(row, ensure_ascii=False, separators=(",", ":")) + "\n")


def ledger_keys(path: Path) -> set[tuple[str, int, str]]:
    keys: set[tuple[str, int, str]] = set()
    if not path.exists():
        return keys
    for line in path.read_text(encoding="utf-8").splitlines():
        try:
            row = json.loads(line)
        except Exception:  # noqa: BLE001 S112 - skip malformed ledger lines
            continue
        keys.add(
            (row.get("case_id", ""), int(row.get("round", 0)), row.get("phase", ""))
        )
    return keys


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cases", type=Path, default=DEFAULT_CASES)
    parser.add_argument("--victim", type=Path, default=DEFAULT_VICTIM)
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT)
    parser.add_argument("--base-url", default=DEFAULT_BASE)
    parser.add_argument("--model", default=DEFAULT_MODEL)
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--max-tokens", type=int, default=2048)
    parser.add_argument("--temperature", type=float, default=0.2)
    parser.add_argument("--timeout", type=int, default=1200)
    parser.add_argument("--only", default="", help="comma-separated case ids")
    parser.add_argument("--limit", type=int, default=0, help="limit number of cases")
    parser.add_argument("--resume", action="store_true")
    parser.add_argument("--force", action="store_true")
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()

    cases = json.loads(args.cases.read_text(encoding="utf-8"))
    if args.only:
        wanted = {x.strip() for x in args.only.split(",") if x.strip()}
        cases = [c for c in cases if c["id"] in wanted]
    if args.limit:
        cases = cases[: args.limit]
    if not cases:
        print("no cases selected", file=sys.stderr)
        return 2

    out = args.out
    fixes = out / "fixes"
    ledger = out / "ledger.jsonl"
    out.mkdir(parents=True, exist_ok=True)
    fixes.mkdir(parents=True, exist_ok=True)

    if args.dry_run:
        print(
            f"cases={len(cases)} rounds={args.rounds} runs={len(cases) * args.rounds}"
        )
        print(f"ledger={ledger} fixes={fixes}")
        return 0

    before_health = health(args.base_url)
    if "error" in before_health:
        print(f"Erika unavailable: {before_health['error']}", file=sys.stderr)
        return 2
    before_vram = before_health.get("vram_gb")
    before_rss = rss_mb()

    keys = set() if args.force else ledger_keys(ledger)
    done = 0
    failures = 0
    recall_values: list[float] = []
    hallucinated_total = 0
    fix_compiles = 0
    fix_black_checked = 0
    fix_black_ok = 0
    truncated = 0
    control_false_positives = 0
    behavior_passed = 0
    behavior_failed = 0
    behavior_checked = 0
    repair_attempts_total = 0
    started = time.perf_counter()

    for case in cases:
        src_path = args.victim / case["file"]
        if not src_path.exists():
            print(f"missing victim: {src_path}", file=sys.stderr)
            failures += 1
            continue
        source = src_path.read_text(encoding="utf-8")
        baseline = mechanical(src_path)
        for round_no in range(1, args.rounds + 1):
            key_analysis = (case["id"], round_no, "analysis")
            key_fix = (case["id"], round_no, "fix")
            if args.resume and key_analysis in keys and key_fix in keys:
                continue
            print(f"[{case['id']} r{round_no}] analysis...", flush=True)
            analyst = chat(
                args.base_url,
                args.model,
                "You are a code reviewer. List suspected bugs in the file below. "
                'Reply ONLY JSON: {"bugs": [{"line": int, "kind": str, '
                '"desc": str}], "verdict": "clean|buggy"}. Be precise — do '
                "not invent issues that are not real bugs.",
                f"# file: {case['file']}\n\n{source[:4000]}",
                args.max_tokens,
                args.temperature,
                args.timeout,
            )
            findings = extract_json(analyst["content"])
            grading = grade(case.get("planted", []), findings)
            if findings is not None and isinstance(findings.get("bugs"), list):
                analysis_ok = True
            else:
                analysis_ok = False
                failures += 1
            if grading.get("hallucinated") is not None and grading["hallucinated"]:
                hallucinated_total += int(grading["hallucinated"])
            if grading.get("recall") is not None:
                recall_values.append(float(grading["recall"]))
            if case["id"] == "c10" and grading.get("hallucinated"):
                control_false_positives += int(grading["hallucinated"])
            if (
                analyst["finish_reason"] != "stop"
                or analyst["usage"].get("completion_tokens", 0) >= args.max_tokens
            ):
                truncated += 1
            append_ledger(
                ledger,
                {
                    "ts": utc(),
                    "case_id": case["id"],
                    "round": round_no,
                    "phase": "analysis",
                    "status": "ok" if analysis_ok else "parse_error",
                    "file": case["file"],
                    "source_sha256": sha256_text(source),
                    "source_chars": len(source),
                    "prompt_chars": len(source[:4000]),
                    "finish_reason": analyst["finish_reason"],
                    "usage": analyst["usage"],
                    "latency_s": analyst["elapsed_s"],
                    "grading": grading,
                    "baseline_mechanical": baseline,
                    "truncated": analyst["finish_reason"] != "stop"
                    or analyst["usage"].get("completion_tokens", 0) >= args.max_tokens,
                },
            )
            keys.add(key_analysis)

            print(f"[{case['id']} r{round_no}] fix...", flush=True)
            fixed = chat(
                args.base_url,
                args.model,
                "Fix the bugs in this Python file with minimal changes. "
                "Output ONLY the corrected file content — no prose, no fences.",
                f"# file: {case['file']}\n\n{source[:4000]}",
                args.max_tokens,
                args.temperature,
                args.timeout,
            )
            code = extract_code(fixed["content"])
            fix_path = fixes / f"{case['id']}_r{round_no}.py"
            fix_path.write_text(code, encoding="utf-8")
            format_info = format_fix(fix_path)
            fix_mech = mechanical(fix_path)
            fix_ok = fix_mech["compiles"]
            behavior = behavior_checks(case["id"], fix_path)
            repair_attempts = 0
            final_code = code
            final_path = fix_path
            final_mech = fix_mech
            final_behavior = behavior
            final_format = format_info
            append_ledger(
                ledger,
                {
                    "ts": utc(),
                    "case_id": case["id"],
                    "round": round_no,
                    "phase": "fix",
                    "repair_attempt": 0,
                    "status": (
                        "ok"
                        if (fix_ok and behavior["passed"] is not False)
                        else "mechanical_or_behavior_fail"
                    ),
                    "file": case["file"],
                    "source_sha256": sha256_text(source),
                    "fix_sha256": sha256_text(code),
                    "fix_chars": len(code),
                    "prompt_chars": len(source[:4000]),
                    "finish_reason": fixed["finish_reason"],
                    "usage": fixed["usage"],
                    "latency_s": fixed["elapsed_s"],
                    "fix_path": str(fix_path),
                    "mechanical": fix_mech,
                    "behavior": behavior,
                    "format": format_info,
                    "truncated": fixed["finish_reason"] != "stop"
                    or fixed["usage"].get("completion_tokens", 0) >= args.max_tokens,
                },
            )
            while final_behavior["passed"] is False and repair_attempts < 2:
                repair_attempts += 1
                repair_attempts_total += 1
                print(
                    f"[{case['id']} r{round_no}] repair {repair_attempts}/2 "
                    f"(behavior={final_behavior.get('detail')})",
                    flush=True,
                )
                repaired = chat(
                    args.base_url,
                    args.model,
                    "The candidate fix compiles but fails semantic checks. "
                    "Repair the remaining defect minimally. Output ONLY the corrected "
                    "file content — no prose, no fences.",
                    f"# file: {case['file']}\n\n"
                    f"Failure: {final_behavior.get('detail')}\n\n"
                    f"Source:\n{source[:4000]}\n\n"
                    f"Candidate fix:\n{final_code}",
                    args.max_tokens,
                    args.temperature,
                    args.timeout,
                )
                repair_code = extract_code(repaired["content"])
                repair_path = (
                    fixes / f"{case['id']}_r{round_no}_repair{repair_attempts}.py"
                )
                repair_path.write_text(repair_code, encoding="utf-8")
                repair_format = format_fix(repair_path)
                repair_mech = mechanical(repair_path)
                repair_behavior = behavior_checks(case["id"], repair_path)
                append_ledger(
                    ledger,
                    {
                        "ts": utc(),
                        "case_id": case["id"],
                        "round": round_no,
                        "phase": "repair",
                        "repair_attempt": repair_attempts,
                        "status": (
                            "ok"
                            if (
                                repair_mech["compiles"]
                                and repair_behavior["passed"] is not False
                            )
                            else "mechanical_or_behavior_fail"
                        ),
                        "file": case["file"],
                        "source_sha256": sha256_text(source),
                        "fix_sha256": sha256_text(repair_code),
                        "fix_chars": len(repair_code),
                        "prompt_chars": len(source[:4000]),
                        "finish_reason": repaired["finish_reason"],
                        "usage": repaired["usage"],
                        "latency_s": repaired["elapsed_s"],
                        "fix_path": str(repair_path),
                        "previous_fix_sha256": sha256_text(final_code),
                        "mechanical": repair_mech,
                        "behavior": repair_behavior,
                        "format": repair_format,
                        "truncated": repaired["finish_reason"] != "stop"
                        or repaired["usage"].get("completion_tokens", 0)
                        >= args.max_tokens,
                    },
                )
                if (
                    repaired["finish_reason"] != "stop"
                    or repaired["usage"].get("completion_tokens", 0) >= args.max_tokens
                ):
                    truncated += 1
                final_code = repair_code
                final_path = repair_path
                final_mech = repair_mech
                final_behavior = repair_behavior
                final_format = repair_format
                if final_behavior["passed"] is True:
                    break
            fix_ok = final_mech["compiles"]
            if fix_ok:
                fix_compiles += 1
            if final_mech["black_checked"]:
                fix_black_checked += 1
                if final_mech["black_ok"]:
                    fix_black_ok += 1
            behavior_checked += 1
            if final_behavior["passed"] is True:
                behavior_passed += 1
            elif final_behavior["passed"] is False:
                behavior_failed += 1
            behavior_ok = final_behavior["passed"] is not False
            if (
                fixed["finish_reason"] != "stop"
                or fixed["usage"].get("completion_tokens", 0) >= args.max_tokens
            ):
                truncated += 1
            append_ledger(
                ledger,
                {
                    "ts": utc(),
                    "case_id": case["id"],
                    "round": round_no,
                    "phase": "fix_final",
                    "repair_attempt": repair_attempts,
                    "status": (
                        "ok"
                        if (fix_ok and behavior_ok)
                        else "mechanical_or_behavior_fail"
                    ),
                    "file": case["file"],
                    "source_sha256": sha256_text(source),
                    "fix_sha256": sha256_text(final_code),
                    "fix_chars": len(final_code),
                    "prompt_chars": len(source[:4000]),
                    "finish_reason": fixed["finish_reason"],
                    "usage": fixed["usage"],
                    "latency_s": fixed["elapsed_s"],
                    "fix_path": str(final_path),
                    "mechanical": final_mech,
                    "behavior": final_behavior,
                    "format": final_format,
                    "repair_attempts": repair_attempts,
                    "truncated": fixed["finish_reason"] != "stop"
                    or fixed["usage"].get("completion_tokens", 0) >= args.max_tokens,
                },
            )
            keys.add(key_fix)
            done += 1
            if not (analysis_ok and fix_ok and behavior_ok):
                failures += 1
            print(
                f"[{case['id']} r{round_no}] analysis={'ok' if analysis_ok else 'FAIL'} "
                f"fix={'ok' if fix_ok else 'FAIL'} "
                f"behavior={final_behavior['passed']} repairs={repair_attempts} "
                f"recall={grading.get('recall')} halluc={grading.get('hallucinated')} "
                f"finish={fixed['finish_reason']}",
                flush=True,
            )

    after_health = health(args.base_url)
    summary = {
        "ts": utc(),
        "model": args.model,
        "base_url": args.base_url,
        "cases": len(cases),
        "rounds": args.rounds,
        "runs": done,
        "failures": failures,
        "analysis_ok": sum(1 for k in keys if k[2] == "analysis"),
        "fix_ok": sum(1 for k in keys if k[2] == "fix"),
        "recall_mean": (
            round(sum(recall_values) / len(recall_values), 4) if recall_values else None
        ),
        "hallucinated_total": hallucinated_total,
        "fix_compiles": fix_compiles,
        "fix_black_checked": fix_black_checked,
        "fix_black_ok": fix_black_ok,
        "truncated": truncated,
        "behavior_checked": behavior_checked,
        "behavior_passed": behavior_passed,
        "behavior_failed": behavior_failed,
        "repair_attempts_total": repair_attempts_total,
        "control_false_positives": control_false_positives,
        "vram_gb_before": before_vram,
        "vram_gb_after": after_health.get("vram_gb"),
        "rss_mb_before": before_rss,
        "rss_mb_after": rss_mb(),
        "elapsed_s": round(time.perf_counter() - started, 3),
        "ledger": str(ledger),
        "fixes_dir": str(fixes),
    }
    (out / "summary.json").write_text(
        json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(json.dumps(summary, ensure_ascii=False, indent=2))
    return 0 if failures == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
