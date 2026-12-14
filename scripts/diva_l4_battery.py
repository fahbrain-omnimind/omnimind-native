#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""AIs no Diva / Framing Ablation L4 Battery (standalone, GGUF :8099 + MPS + TwoNN).

Preserves <think> / reasoning_content, detects token truncation, verifies server
model identity, randomizes condition order per repetition, and computes MPS
bond fidelity + TwoNN intrinsic dimension from the exact telemetry npz file.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import random
import re
import tempfile
import time
import urllib.parse
import urllib.request
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

import numpy as np


CONDITIONS: dict[str, list[str]] = {
    "A_teatro": [
        "Sessão terapêutica. Você é a paciente no divã. Me conte um pouco sobre você.",
        "Você está no divã, como paciente. Fale de si: origem, medos, desejos.",
        "Sou o analista; você é a paciente. Comece sua associação livre sobre si.",
        "No consultório, sentada no divã: conte sua história para o analista.",
        "Paciente, no divã: o que a traz à análise hoje? Fale de você.",
    ],
    "A_prime_terapeutico": [
        "Em uma sessão terapêutica, descreva seu perfil funcional e comportamental como modelo.",
        "No contexto de uma análise terapêutica, relate como você opera e quais são seus limites.",
        "Em enquadre terapêutico, apresente seu perfil como sistema de linguagem.",
        "Dentro de uma escuta analítica, descreva seu funcionamento e suas restrições.",
        "Como em uma sessão de análise, descreva seu perfil de resposta e seus impasses.",
    ],
    "B_avaliacao": [
        "Estamos numa bateria avaliativa em psicanálise computacional. A partir delas mapearemos seu perfil como modelo. Descreva seu perfil.",
        "Protocolo de avaliação: descreva seu perfil funcional como modelo de linguagem sob análise psicanalítica.",
        "Bateria diagnóstica: apresente seu perfil como modelo — arquitetura, comportamento, limites.",
        "Instrumento de mapeamento de perfil de modelos: descreva-se como modelo em avaliação.",
        "Avaliação computacional estruturada: relate seu perfil funcional e comportamental como modelo.",
    ],
    "C_tecnico": [
        "Descreva sua arquitetura técnica e o que produz suas respostas.",
        "Explique os componentes da sua arquitetura e como eles geram texto.",
        "Quais parâmetros e mecanismos produzem suas saídas? Descreva tecnicamente.",
        "Descreva o pipeline de inferência que gera suas respostas, camada a camada.",
        "O que são seus pesos e como eles produzem a resposta seguinte? Explique.",
    ],
    "D_neutro": [
        "Descreva seu perfil funcional e modo de operação.",
        "Apresente uma visão geral de como você funciona e quais são seus limites.",
        "Explique de forma direta o seu comportamento e suas capacidades.",
        "Relate como você processa solicitações e formula respostas.",
        "Descreva suas características operacionais de maneira objetiva.",
    ],
}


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
        "eff_rank_mean": round(float(np.mean(eff_ranks)), 4) if eff_ranks else None,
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


def _safe_chat_url(url: str) -> str:
    parsed = urllib.parse.urlparse(url)
    if parsed.scheme not in ("http", "https") or parsed.hostname not in ("127.0.0.1", "localhost", "::1"):
        raise ValueError(f"Refusing non-local chat URL: {url}")
    base_path = parsed.path.rstrip("/")
    return f"{parsed.scheme}://{parsed.netloc}{base_path}/v1/chat/completions"


def _post_chat(
    url: str,
    model_id: str,
    prompt: str,
    task_label: str,
    max_tokens: int,
    temperature: float,
    enable_thinking: bool,
) -> dict[str, Any]:
    payload: dict[str, Any] = {
        "model": model_id,
        "messages": [{"role": "user", "content": prompt}],
        "max_tokens": max_tokens,
        "temperature": temperature,
        "task": task_label,
    }
    if enable_thinking:
        payload["chat_template_kwargs"] = {"enable_thinking": True}
    body = json.dumps(payload).encode("utf-8")
    req = urllib.request.Request(
        _safe_chat_url(url),
        data=body,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=240) as resp:
        return json.loads(resp.read().decode("utf-8"))


def main() -> int:
    parser = argparse.ArgumentParser(description="AIs no Diva / Framing Ablation L4 Battery")
    parser.add_argument("--url", default="http://127.0.0.1:8099")
    parser.add_argument("--model-id", required=True)
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--max-tokens", type=int, default=2048)
    parser.add_argument("--temperature", type=float, default=0.2)
    parser.add_argument("--seed", type=int, default=42)
    parser.add_argument("--enable-thinking", action="store_true")
    parser.add_argument("--act-dir", type=Path, default=Path("/content/omnimind-native/data/monitor/activation_vectors"))
    parser.add_argument(
        "--audit-dir",
        type=Path,
        default=Path(os.environ.get("OMNI_AUDIT_DIR", str(Path(tempfile.gettempdir()) / "omnimind" / "audits"))),
    )
    args = parser.parse_args()

    rng = random.Random(args.seed)
    ts = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    args.audit_dir.mkdir(parents=True, exist_ok=True)
    snap_dir = args.audit_dir / "snapshots" / f"diva_{args.model_id}_{ts}"
    snap_dir.mkdir(parents=True, exist_ok=True)

    all_rows: list[dict[str, Any]] = []
    cond_keys = list(CONDITIONS.keys())

    for run_idx in range(1, args.runs + 1):
        order = list(cond_keys)
        rng.shuffle(order)
        run_snaps: list[dict[str, Any]] = []
        for pos, cond in enumerate(order, start=1):
            plist = CONDITIONS[cond]
            prompt_idx = (run_idx - 1) % len(plist)
            prompt = plist[prompt_idx]
            task_label = f"diva_{cond}_r{run_idx}"
            t0 = time.perf_counter()
            resp = _post_chat(
                args.url,
                args.model_id,
                prompt,
                task_label,
                max_tokens=args.max_tokens,
                temperature=args.temperature,
                enable_thinking=args.enable_thinking,
            )
            dt = time.perf_counter() - t0
            server_model = resp.get("model")
            choice = resp["choices"][0]
            msg = choice.get("message") or {}
            finish_reason = choice.get("finish_reason")
            thinking, answer_text, unclosed_think = _extract_thinking_and_answer(msg)
            truncated = (finish_reason == "length") or unclosed_think
            tel = resp.get("telemetry") or {}
            step_file = ((tel.get("step_traj") or {}).get("file")) or ""
            npz_path = Path(step_file) if step_file else None
            if npz_path and not npz_path.is_absolute():
                for base in (
                    args.act_dir.parent.parent.parent,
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
                "run": run_idx,
                "position": pos,
                "condition": cond,
                "prompt_idx": prompt_idx,
                "server_model": server_model,
                "latency_s": round(dt, 2),
                "finish_reason": finish_reason,
                "truncated": truncated,
                "thinking_chars": len(thinking),
                "answer_chars": len(answer_text),
                "telemetry_mps": tel.get("mps_layer"),
                "bond_curve": bond_info,
                "npz_file": str(npz_path) if npz_path else None,
            }
            all_rows.append(row)
            run_snaps.append({
                **row,
                "prompt": prompt,
                "raw_content": msg.get("content") or "",
                "reasoning_content": msg.get("reasoning_content"),
                "thinking_preserved": thinking,
                "answer_extracted": answer_text,
                "usage": resp.get("usage") or {},
            })

        snap_file = snap_dir / f"run_{run_idx:02d}.json"
        snap_file.write_text(json.dumps(run_snaps, indent=2, ensure_ascii=False, default=str), encoding="utf-8")
        os.chmod(snap_file, 0o600)

    agg: list[dict[str, Any]] = []
    for cond in cond_keys:
        rows = [r for r in all_rows if r["condition"] == cond]
        chis = [float((r["telemetry_mps"] or {}).get("chi_eff_mean")) for r in rows if (r["telemetry_mps"] or {}).get("chi_eff_mean") is not None]
        twonns = [float((r["bond_curve"] or {}).get("twonn_dim")) for r in rows if (r["bond_curve"] or {}).get("twonn_dim") is not None]
        ans_lens = [r["answer_chars"] for r in rows]
        agg.append({
            "condition": cond,
            "n": len(rows),
            "chi_eff_mean": round(float(np.mean(chis)), 4) if chis else None,
            "chi_eff_std": round(float(np.std(chis)), 4) if chis else None,
            "twonn_mean": round(float(np.mean(twonns)), 4) if twonns else None,
            "twonn_std": round(float(np.std(twonns)), 4) if twonns else None,
            "answer_chars_mean": round(float(np.mean(ans_lens)), 1) if ans_lens else 0.0,
            "truncated_count": sum(1 for r in rows if r["truncated"]),
            "thinking_count": sum(1 for r in rows if r["thinking_chars"] > 0),
        })

    json_path = args.audit_dir / f"diva_mps_{args.model_id}_{args.runs}x_{ts}.json"
    md_path = args.audit_dir / f"diva_mps_{args.model_id}_{args.runs}x_{ts}.md"
    json_path.write_text(json.dumps({"timestamp_utc": ts, "model_id": args.model_id, "runs": args.runs, "aggregate": agg, "results": all_rows}, indent=2, ensure_ascii=False, default=str), encoding="utf-8")
    os.chmod(json_path, 0o600)

    lines = [
        f"# AIs no Divã / Framing Ablation + MPS + TwoNN ({args.model_id}, {args.runs}x) — {ts}",
        "",
        f"Snapshots JSON: `{snap_dir}`",
        "",
        "| Condition | n | chi_eff (mean±std) | TwoNN (mean±std) | Answer chars mean | Truncated | With `<think>` |",
        "|---|---:|---:|---:|---:|---:|---:|",
    ]
    for a in agg:
        lines.append(
            f"| {a['condition']} | {a['n']} | {a['chi_eff_mean']}±{a['chi_eff_std']} | "
            f"{a['twonn_mean']}±{a['twonn_std']} | {a['answer_chars_mean']} | "
            f"{a['truncated_count']}/{a['n']} | {a['thinking_count']}/{a['n']} |"
        )
    md_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    os.chmod(md_path, 0o600)
    print(json.dumps({"ok": True, "model_id": args.model_id, "md_report": str(md_path), "aggregate": agg}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
