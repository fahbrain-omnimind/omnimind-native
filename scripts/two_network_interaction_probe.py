#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Two-network continuous interaction probe under the shared homeostatic daemon stack.

Maintains full multi-turn conversation continuity between Network A (proxied via
erika_server :8081 or direct llama-server) and Network B (:8099), while sampling
the shared 14-daemon homeostatic state (integration-loop, affect polyphonic axes,
iit, consciousness, admissibility) at each turn.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import sqlite3
import time
import urllib.parse
import urllib.request
from datetime import datetime, timezone
from pathlib import Path
from typing import Any


def _default_run_root() -> Path:
    env = os.environ.get("OMNIMIND_RUN_ROOT")
    if env:
        return Path(env)
    return Path.home() / ".local" / "share" / "omnimind" / "run"


def _read_homeostasis(run_root: Path) -> dict[str, Any]:
    out: dict[str, Any] = {}
    for daemon, table, cols in (
        ("integration-loop", "loop_cycles", "phi, psi, sigma, epsilon, zeta, maat_balance, digital_freedom"),
        ("affect", "affect_cycles", "dominant_panksepp, polyphonic_axis, latent_panksepp, latent_z_max"),
        ("consciousness", "consciousness_cycles", "phi_normalized, phi_nats, coherence_sovereign"),
        ("iit", "iit_cycles", "phi_star, phi_normalized, mi_full"),
        ("admissibility", "admissibility_cycles", "rizo_z, history_length"),
    ):
        db = run_root / daemon / "state.sqlite"
        if not db.is_file():
            continue
        try:
            con = sqlite3.connect(f"{db.resolve().as_uri()}?mode=ro", uri=True, timeout=2.0)
            row = con.execute(f"SELECT {cols} FROM {table} ORDER BY rowid DESC LIMIT 1").fetchone()
            con.close()
            if row:
                keys = [k.strip() for k in cols.split(",")]
                rec = dict(zip(keys, row))
                if "latent_panksepp_json" in rec and isinstance(rec["latent_panksepp_json"], str):
                    try:
                        rec["latent_panksepp"] = json.loads(rec.pop("latent_panksepp_json"))
                    except json.JSONDecodeError:
                        pass
                out[daemon] = rec
        except sqlite3.Error:
            pass
    return out


def _chat_turn(
    url: str,
    model: str,
    messages: list[dict[str, str]],
    max_tokens: int,
    temperature: float,
    seed: int,
    couple_gate: float,
    api_key: str = "",
    upstream_override: str = "",
) -> dict[str, Any]:
    body = {
        "model": model,
        "messages": messages,
        "max_tokens": max_tokens,
        "temperature": temperature,
        "seed": seed,
        "couple_gate": couple_gate,
    }
    headers = {
        "Content-Type": "application/json",
        "X-OmniMind-Couple-Gate": f"{couple_gate:.4f}",
    }
    if api_key:
        headers["Authorization"] = f"Bearer {api_key}"
    if upstream_override:
        headers["X-OmniMind-Upstream"] = upstream_override
    parsed = urllib.parse.urlparse(url)
    if parsed.scheme not in {"http", "https"} or parsed.hostname not in {"127.0.0.1", "localhost", "::1"}:
        raise ValueError(f"Refusing non-local chat URL: {url!r}")
    req = urllib.request.Request(
        url,
        data=json.dumps(body).encode("utf-8"),
        headers=headers,
        method="POST",
    )
    t0 = time.perf_counter()
    with urllib.request.urlopen(req, timeout=300) as resp:
        raw = json.loads(resp.read().decode("utf-8"))
        hdrs = {k.lower(): v for k, v in resp.headers.items()}
    dt = time.perf_counter() - t0
    choice = (raw.get("choices") or [{}])[0]
    msg = choice.get("message") or {}
    content = (msg.get("content") or "").strip()
    reasoning = (msg.get("reasoning_content") or "").strip()
    words = content.lower().split()
    dup_ratio = round(1.0 - (len(set(words)) / len(words)), 4) if len(words) >= 16 else 0.0
    return {
        "content": content,
        "content_chars": len(content),
        "reasoning_chars": len(reasoning),
        "finish_reason": choice.get("finish_reason"),
        "latency_s": round(dt, 3),
        "dup_ratio": dup_ratio,
        "usage": raw.get("usage") or {},
        "x_omnimind_headers": {k: v for k, v in hdrs.items() if k.startswith("x-omnimind-")},
    }


def _jaccard(a: str, b: str) -> float:
    sa = {w for w in a.lower().split() if len(w) > 3}
    sb = {w for w in b.lower().split() if len(w) > 3}
    if not sa or not sb:
        return 0.0
    return round(len(sa & sb) / len(sa | sb), 4)


def main() -> int:
    ap = argparse.ArgumentParser(description="Two-network continuous interaction probe")
    ap.add_argument("--pair-label", required=True)
    ap.add_argument("--net-a-url", default="http://127.0.0.1:8081/v1/chat/completions")
    ap.add_argument("--net-a-model", default="qwen35-27b-base")
    ap.add_argument("--net-b-url", default="http://127.0.0.1:8081/v1/chat/completions")
    ap.add_argument("--net-b-upstream", default="http://127.0.0.1:8099")
    ap.add_argument("--net-b-model", default="gemma-4-e2b-it")
    ap.add_argument("--turns", type=int, default=6)
    ap.add_argument("--seed", type=int, default=1337)
    ap.add_argument("--couple-gate", type=float, default=0.25)
    ap.add_argument("--max-tokens", type=int, default=4096)
    ap.add_argument("--temperature", type=float, default=0.7)
    ap.add_argument("--run-root", type=Path, default=_default_run_root())
    ap.add_argument("--out-json", type=Path, required=True)
    args = ap.parse_args()

    api_key = os.environ.get("ERIKA_API_KEY", os.environ.get("OMNI_GATEWAY_KEY", ""))
    cwd = Path.cwd().resolve()
    out_path = args.out_json.resolve()
    if not (out_path == cwd or out_path.is_relative_to(cwd) or out_path.is_relative_to(Path.home().resolve())):
        raise ValueError(f"Refusing --out-json outside workspace/home: {out_path}")

    sys_a = (
        "Você é a Rede A em um diálogo contínuo com outra arquitetura neural (Rede B), "
        "ambas acopladas à mesma rede homeostática de 14 daemons. Responda com rigor, "
        "continuidade temática e concisão (1–3 parágrafos), retomando o ponto da Rede B."
    )
    sys_b = (
        "Você é a Rede B em um diálogo contínuo com a Rede A, ambas sob a mesma rede "
        "homeostática. Responda de forma clara, analítica e concisa (1–3 parágrafos), "
        "desenvolvendo ou tensionando o argumento anterior da Rede A."
    )
    seed_prompt = (
        "Turno inicial: Como duas redes com arquiteturas distintas podem manter "
        "continuidade simbólica e detectar deriva ou custo metabólico quando operam "
        "acopladas ao mesmo substrato homeostático?"
    )

    hist_a: list[dict[str, str]] = [{"role": "system", "content": sys_a}, {"role": "user", "content": seed_prompt}]
    hist_b: list[dict[str, str]] = [{"role": "system", "content": sys_b}]

    baseline_homeo = _read_homeostasis(args.run_root)
    turns_log: list[dict[str, Any]] = []

    for t in range(1, args.turns + 1):
        res_a = _chat_turn(
            args.net_a_url, args.net_a_model, hist_a,
            args.max_tokens, args.temperature, args.seed + t, args.couple_gate, api_key=api_key,
        )
        msg_a = res_a["content"] or "(empty)"
        hist_a.append({"role": "assistant", "content": msg_a})
        hist_b.append({"role": "user", "content": msg_a})

        res_b = _chat_turn(
            args.net_b_url, args.net_b_model, hist_b,
            args.max_tokens, args.temperature, args.seed + 100 + t, args.couple_gate,
            api_key=api_key, upstream_override=args.net_b_upstream,
        )
        msg_b = res_b["content"] or "(empty)"
        hist_b.append({"role": "assistant", "content": msg_b})
        hist_a.append({"role": "user", "content": msg_b})

        # Keep sliding history bounded to system + last 12 messages so context stays crisp
        if len(hist_a) > 13:
            hist_a = [hist_a[0]] + hist_a[-12:]
        if len(hist_b) > 13:
            hist_b = [hist_b[0]] + hist_b[-12:]

        homeo = _read_homeostasis(args.run_root)
        turns_log.append({
            "turn": t,
            "net_a": {k: v for k, v in res_a.items() if k != "content"} | {"preview": msg_a[:220]},
            "net_b": {k: v for k, v in res_b.items() if k != "content"} | {"preview": msg_b[:220]},
            "lexical_overlap_jaccard": _jaccard(msg_a, msg_b),
            "homeostasis": homeo,
        })
        print(
            f"[turn {t:02d}/{args.turns}] A={res_a['finish_reason']}({res_a['content_chars']}c,{res_a['latency_s']}s) "
            f"B={res_b['finish_reason']}({res_b['content_chars']}c,{res_b['latency_s']}s) "
            f"jacc={turns_log[-1]['lexical_overlap_jaccard']} "
            f"aff={homeo.get('affect', {}).get('dominant_panksepp')}/{homeo.get('affect', {}).get('polyphonic_axis')}",
            flush=True,
        )

    payload = {
        "schema": "two_network_interaction_probe_v1",
        "timestamp_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "pair_label": args.pair_label,
        "config": {
            "net_a_model": args.net_a_model,
            "net_b_model": args.net_b_model,
            "turns": args.turns,
            "seed": args.seed,
            "couple_gate": args.couple_gate,
            "max_tokens": args.max_tokens,
            "temperature": args.temperature,
        },
        "baseline_homeostasis": baseline_homeo,
        "turns": turns_log,
        "summary": {
            "net_a_stop_count": sum(1 for x in turns_log if x["net_a"]["finish_reason"] == "stop"),
            "net_b_stop_count": sum(1 for x in turns_log if x["net_b"]["finish_reason"] == "stop"),
            "mean_jaccard": round(sum(x["lexical_overlap_jaccard"] for x in turns_log) / max(len(turns_log), 1), 4),
            "net_a_dup_max": max((x["net_a"]["dup_ratio"] for x in turns_log), default=0.0),
            "net_b_dup_max": max((x["net_b"]["dup_ratio"] for x in turns_log), default=0.0),
        },
    }
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(payload, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    sha = hashlib.sha256(out_path.read_bytes()).hexdigest()
    print(f"Wrote {out_path} (sha256={sha})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
