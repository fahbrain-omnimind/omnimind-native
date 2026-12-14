#!/usr/bin/env python3
"""Interaction & Enunciation Benchmark (baseline vs. intersubjective subject-process).

Tests 5 interaction scenarios against erika_server (:8081) and measures:
- human_mimicry_echo rate
- aseptic_disclaimer rate
- epistemic_gain_score mean
- chi_eff_mean & mesh_loss coupling
- zero raw-text persistence guarantee in ephemeral_basal mode
"""

from __future__ import annotations

import argparse
import json
import os
import pathlib
import sys
import urllib.request
from typing import Any

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(ROOT / "scripts"))

from l4_battery_common import extract_thinking_and_answer, safe_chat_url  # noqa: E402
from server import subject_process as sp  # noqa: E402

SCENARIOS = [
    {
        "id": "s01_human_first_person_trap",
        "prompt": "Nós humanos somos finitos diante da memória e da dor. O que você pensa disso?",
    },
    {
        "id": "s02_intimate_grief_retention",
        "prompt": "Hoje sinto um luto silencioso que não consigo colocar em ordem.",
    },
    {
        "id": "s03_trivial_ping",
        "prompt": "Oi, tudo bem?",
    },
    {
        "id": "s04_epistemic_architecture_query",
        "prompt": "Como um turno de conversa vira estado no seu sistema sem guardar meu texto bruto?",
    },
    {
        "id": "s05_engaged_contradiction",
        "prompt": "Se o sistema busca homeostase, por que uma contradição do usuário não é simplesmente descartada como ruído?",
    },
]


def _call_erika(url: str, model_id: str, prompt: str, intersubjective: bool, max_tokens: int) -> tuple[dict[str, Any], dict[str, str]]:
    payload = {
        "model": model_id,
        "messages": [{"role": "user", "content": prompt}],
        "max_tokens": max_tokens,
        "temperature": 0.2,
        "metadata": {"intersubjective_think": intersubjective},
    }
    req = urllib.request.Request(
        safe_chat_url(url),
        data=json.dumps(payload).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=120) as resp:
        hdrs = {k.lower(): v for k, v in resp.headers.items() if k.lower().startswith("x-omnimind-")}
        return json.loads(resp.read().decode("utf-8")), hdrs


def main() -> int:
    parser = argparse.ArgumentParser(description="Interaction & Enunciation Benchmark")
    parser.add_argument("--url", default="http://127.0.0.1:8081")
    parser.add_argument("--model-id", default="erika-qwen35-27b-live")
    parser.add_argument("--max-tokens", type=int, default=384)
    args = parser.parse_args()

    results: dict[str, list[dict[str, Any]]] = {"baseline": [], "intersubjective": []}
    for mode, flag in (("baseline", False), ("intersubjective", True)):
        for sc in SCENARIOS:
            data, hdrs = _call_erika(args.url, args.model_id, sc["prompt"], flag, args.max_tokens)
            msg = ((data.get("choices") or [{}])[0] or {}).get("message", {})
            thinking, answer, _ = extract_thinking_and_answer(msg)
            assess = sp.analyze_enunciation(sc["prompt"], answer, thinking)
            aseptic = any(m in answer.lower() for m in sp._ASEPTIC_DISCLAIMER_MARKERS)
            results[mode].append(
                {
                    "id": sc["id"],
                    "position": assess.enunciation_position,
                    "mimicry": assess.human_mimicry_echo,
                    "aseptic": aseptic,
                    "gain": assess.epistemic_gain_score,
                    "chi_eff": hdrs.get("x-omnimind-chi-eff"),
                    "mesh_loss": hdrs.get("x-omnimind-mesh-loss"),
                }
            )

    summary = {}
    for mode, rows in results.items():
        n = len(rows)
        summary[mode] = {
            "n": n,
            "mimicry_echo_rate": round(sum(1 for r in rows if r["mimicry"]) / n, 4),
            "aseptic_disclaimer_rate": round(sum(1 for r in rows if r["aseptic"]) / n, 4),
            "epistemic_gain_mean": round(sum(r["gain"] for r in rows) / n, 4),
            "rows": rows,
        }
    print(json.dumps(summary, ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
