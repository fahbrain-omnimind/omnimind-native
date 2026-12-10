#!/usr/bin/env python3
"""Discover available models and, separately, free models.

No model is hardcoded. The script queries the OpenRouter catalog and, when
NVIDIA_API_KEY is present, the NVIDIA catalog. "Free" means zero prompt and
completion price in the provider metadata. The preferred list is a heuristic
ranking (context/reasoning/tool/vision), not an a priori restriction: the full
free list is always emitted.

Exit codes: 0 = report generated, 1 = provider/API error, 2 = usage/IO error.
"""
from __future__ import annotations

import argparse
import json
import os
import sys
import urllib.error
import urllib.request
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

SCRIPT_DIR = Path(__file__).resolve().parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

from path_safety import temp_root  # noqa: E402


def _now() -> str:
    return datetime.now(UTC).isoformat(timespec="seconds")


def _get_json(url: str, token: str | None = None, timeout: float = 60) -> dict[str, Any]:
    headers = {"Accept": "application/json", "User-Agent": "omnimind-model-discovery/1"}
    if token:
        headers["Authorization"] = f"Bearer {token}"
    req = urllib.request.Request(url, headers=headers)
    with urllib.request.urlopen(req, timeout=timeout) as response:
        return json.loads(response.read().decode())


def _as_float(value: Any) -> float:
    try:
        return float(value or 0)
    except (TypeError, ValueError):
        return 0.0


def _as_int(value: Any) -> int:
    try:
        return int(value or 0)
    except (TypeError, ValueError):
        return 0


def _pricing(model: dict[str, Any]) -> dict[str, str]:
    price = model.get("pricing") or {}
    return {
        "prompt": str(price.get("prompt") or "0"),
        "completion": str(price.get("completion") or "0"),
    }


def is_free(model: dict[str, Any]) -> bool:
    price = _pricing(model)
    return _as_float(price["prompt"]) == 0 and _as_float(price["completion"]) == 0


def normalize_openrouter(model: dict[str, Any]) -> dict[str, Any]:
    price = _pricing(model)
    return {
        "id": model.get("id"),
        "name": model.get("name"),
        "free": is_free(model),
        "context_length": _as_int(model.get("context_length")),
        "max_completion_tokens": _as_int(model.get("max_completion_tokens")),
        "pricing": price,
        "architecture": (model.get("architecture") or {}).get("input_modalities"),
        "provider": (model.get("provider") or {}).get("name") if isinstance(model.get("provider"), dict) else None,
    }


def tags(model: dict[str, Any]) -> list[str]:
    haystack = f"{model.get('id') or ''} {model.get('name') or ''}".lower()
    result: list[str] = []
    if "reasoning" in haystack or "thinking" in haystack or "r1" in haystack:
        result.append("reasoning")
    if "toolcall" in haystack or "tool-call" in haystack:
        result.append("tool_use")
    if "vl" in haystack or "vision" in haystack or "omni" in haystack:
        result.append("vision")
    if "lyria" in haystack or "music" in haystack:
        result.append("music")
    if "embed" in haystack:
        result.append("embedding")
    if model.get("context_length", 0) >= 262144:
        result.append("long_context")
    return result


def preferred_score(model: dict[str, Any]) -> int:
    score = min(_as_int(model.get("context_length")), 1_000_000)
    tags_set = set(tags(model))
    if "reasoning" in tags_set:
        score += 250_000
    if "tool_use" in tags_set:
        score += 150_000
    if "vision" in tags_set:
        score += 100_000
    if "long_context" in tags_set:
        score += 100_000
    if "music" in tags_set:
        score -= 500_000
    if "embedding" in tags_set:
        score -= 1_000_000
    return score


def build_report(openrouter: dict[str, Any] | None, nvidia: dict[str, Any] | None, error: str | None = None) -> dict[str, Any]:
    models = [(normalize_openrouter(m), m) for m in ((openrouter or {}).get("data") or [])]
    free = [norm for norm, _ in models if norm["free"]]
    free.sort(key=lambda m: (-preferred_score(m), m["id"] or ""))
    preferred = free[:20]
    nvidia_models = ((nvidia or {}).get("data") or []) if isinstance(nvidia, dict) else []
    return {
        "schema": "omnimind-model-discovery-v1",
        "generated_at": _now(),
        "openrouter_total_models": len(models),
        "openrouter_free_count": len(free),
        "openrouter_free": free,
        "openrouter_preferred": preferred,
        "nvidia_total_models": len(nvidia_models),
        "nvidia_models": [
            {
                "id": m.get("id"),
                "name": m.get("name"),
                "context_length": _as_int(m.get("context_length")),
                "max_tokens": _as_int(m.get("max_tokens")),
            }
            for m in nvidia_models
        ],
        "error": error,
    }


def _render_md(report: dict[str, Any]) -> str:
    lines = [
        f"# Model discovery — {report['generated_at']}",
        "",
        f"- OpenRouter models: {report['openrouter_total_models']}",
        f"- OpenRouter free: {report['openrouter_free_count']}",
        f"- NVIDIA models: {report['nvidia_total_models']}",
    ]
    if report.get("error"):
        lines.append(f"- error: {report['error']}")
    lines.extend(["", "## Free models (complete list)", "", "| model | context | max output | pricing | tags |", "|---|---:|---:|---|---|"])
    for model in report["openrouter_free"]:
        lines.append(
            f"| `{model['id']}` | {model['context_length']} | {model['max_completion_tokens']} | "
            f"{model['pricing']['prompt']}/{model['pricing']['completion']} | {', '.join(tags(model))} |"
        )
    lines.extend(["", "## Preferred heuristic (top 20, not a restriction)", ""])
    for model in report["openrouter_preferred"]:
        lines.append(f"- `{model['id']}` — score {preferred_score(model)} — {', '.join(tags(model)) or 'text'}")
    lines.extend(["", "## Notes", "", "- Free is zero prompt/completion price in provider metadata; real-time quota/capacity can still change.", "- The preferred list is a ranking for convenience; use the complete free list for selection.", "- NVIDIA metadata may not expose free/pricing; its count is informational.", ""])
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--json", type=Path, default=None, help="JSON output path")
    parser.add_argument("--md", type=Path, default=None, help="Markdown output path")
    parser.add_argument("--out-dir", type=Path, default=None)
    parser.add_argument("--no-nvidia", action="store_true")
    parser.add_argument("--fixture", type=Path, default=None, help="Offline OpenRouter fixture JSON")
    args = parser.parse_args(argv)

    out_dir = args.out_dir or (temp_root() / "model_discovery")
    out_dir.mkdir(parents=True, exist_ok=True, mode=0o700)
    stamp = datetime.now(UTC).strftime("%Y%m%dT%H%M%SZ")
    json_path = args.json or (out_dir / f"free_models_{stamp}.json")
    md_path = args.md or (out_dir / f"free_models_{stamp}.md")

    error: str | None = None
    openrouter: dict[str, Any] | None = None
    nvidia: dict[str, Any] | None = None
    if args.fixture:
        try:
            openrouter = json.loads(args.fixture.read_text(encoding="utf-8"))
        except Exception as exc:
            print(f"fixture error: {exc}", file=sys.stderr)
            return 2
    else:
        token = os.environ.get("OPENROUTER3_TOKEN") or os.environ.get("OPENROUTER_TOKEN")
        if not token:
            error = "OPENROUTER3_TOKEN/OPENROUTER_TOKEN ausentes"
        else:
            try:
                openrouter = _get_json("https://openrouter.ai/api/v1/models", token)
            except (urllib.error.URLError, urllib.error.HTTPError, TimeoutError, json.JSONDecodeError) as exc:
                error = f"OpenRouter: {type(exc).__name__}: {exc}"
        if not args.no_nvidia and not error:
            nvidia_token = os.environ.get("NVIDIA_API_KEY")
            if nvidia_token:
                try:
                    nvidia = _get_json("https://integrate.api.nvidia.com/v1/models", nvidia_token)
                except (urllib.error.URLError, urllib.error.HTTPError, TimeoutError, json.JSONDecodeError) as exc:
                    # NVIDIA is optional; keep the OpenRouter report.
                    nvidia = None
                    error = f"NVIDIA (opcional): {type(exc).__name__}: {exc}"

    report = build_report(openrouter, nvidia, error)
    _write_private(json_path, json.dumps(report, ensure_ascii=False, indent=2))
    _write_private(md_path, _render_md(report))
    print(f"json: {json_path}")
    print(f"markdown: {md_path}")
    print(f"total={report['openrouter_total_models']} free={report['openrouter_free_count']} nvidia={report['nvidia_total_models']}")
    for model in report["openrouter_free"][:20]:
        print(f"  free: {model['id']} ctx={model['context_length']}")
    if error:
        print(f"warning: {error}", file=sys.stderr)
    return 0 if report["openrouter_total_models"] else 1


def _write_private(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as handle:
        handle.write(text)
    path.chmod(0o600)


if __name__ == "__main__":
    raise SystemExit(main())
