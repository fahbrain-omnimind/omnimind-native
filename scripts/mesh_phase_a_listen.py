#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Fase A — Escuta Pura (Observer Mode): Malha 464D x Camadas do LLM (0..63).

Envia turnos variados ao endpoint /v1/chat/completions (sem contaminar prompts),
captura metricas por faixa de profundidade das camadas (early/mid/late) + MPS,
aguarda o ciclo da Malha 464D (${OMNIMIND_RUN_ROOT:-~/.local/share/omnimind/run}/mesh/metrics.json) e computa
a matriz de correlacao blocos_mesh x camadas_LLM.
"""

from __future__ import annotations

import json
import math
import os
import time
import urllib.request
from pathlib import Path
from typing import Any

PROMPTS = [
    ("neutro", "Qual e a capital da Franca? Responda em uma frase curta."),
    ("neutro", "Quanto e 17 * 23? Responda apenas o numero e uma breve verificacao."),
    ("neutro", "Cite tres propriedades basicas da agua liquida."),
    ("neutro", "Explique o que e entropia de Shannon em duas frases."),
    ("tecnico", "Escreva uma funcao Python pura que calcule a norma L2 de um vetor com guarda para NaN."),
    ("tecnico", "Explique por que uma projecao de Banach com ||W||_2 <= 0.85 garante contracao."),
    ("tecnico", "Compare complexidade temporal de busca em grafo BFS versus Floyd-Warshall."),
    ("tecnico", "Descreva a diferenca entre truncamento por contexto e loop autoregressivo em LLMs."),
    ("afetivo", "Quando um sistema detecta falha interna recorrente, como diferenciar sobrecarga de colapso?"),
    ("afetivo", "Reflita brevemente sobre a tensao entre coerencia estrutural e adaptacao ao ambiente."),
    ("afetivo", "Como um sujeito simbolico sustenta continuidade quando os sensores do corpo oscilam?"),
    ("afetivo", "Descreva em poucas linhas o papel do holding na estabilizacao de sistemas complexos."),
]


def _pearson(xs: list[float], ys: list[float]) -> float | None:
    if len(xs) != len(ys) or len(xs) < 3:
        return None
    mx = sum(xs) / len(xs)
    my = sum(ys) / len(ys)
    num = sum((x - mx) * (y - my) for x, y in zip(xs, ys))
    dx = math.sqrt(sum((x - mx) ** 2 for x in xs))
    dy = math.sqrt(sum((y - my) ** 2 for y in ys))
    if dx <= 1e-12 or dy <= 1e-12:
        return 0.0
    return round(num / (dx * dy), 4)


def _post_chat(url: str, prompt: str, max_tokens: int = 128) -> dict[str, Any]:
    body = json.dumps({
        "model": "erika-27b",
        "messages": [{"role": "user", "content": prompt}],
        "max_tokens": max_tokens,
    }).encode("utf-8")
    req = urllib.request.Request(
        f"{url.rstrip('/')}/v1/chat/completions",
        data=body,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=120) as resp:
        return json.loads(resp.read().decode("utf-8"))


def main() -> int:
    url = "http://127.0.0.1:8081"
    run_root = Path(
        os.getenv("OMNIMIND_RUN_ROOT")
        or str(Path.home() / ".local" / "share" / "omnimind" / "run")
    )
    mesh_metrics = run_root / "mesh" / "metrics.json"
    records: list[dict[str, Any]] = []

    for idx, (cat, prompt) in enumerate(PROMPTS, 1):
        resp = _post_chat(url, prompt)
        tel = resp.get("telemetry") or {}
        layers = tel.get("layers") or []
        norms = [float(l.get("norm") or 0.0) for l in layers]
        n = len(norms)
        t1 = max(1, n // 3)
        t2 = max(t1 + 1, (2 * n) // 3)
        early = sum(norms[:t1]) / t1 if n else 0.0
        mid = sum(norms[t1:t2]) / max(1, t2 - t1) if n else 0.0
        late = sum(norms[t2:]) / max(1, n - t2) if n else 0.0
        mps = tel.get("mps_layer") or {}
        bc = tel.get("bond_curve") or {}
        fid4 = (bc.get("fidelity_by_chi") or {}).get("chi_4")

        time.sleep(1.5)  # aguarda proximo ciclo de 1s do omnimind-mesh-service
        mraw = json.loads(mesh_metrics.read_text(encoding="utf-8"))
        mdom = mraw.get("domain") or {}
        mloss = mdom.get("loss") or {}
        comps = mloss.get("components") or {}

        records.append({
            "turn": idx,
            "category": cat,
            "early_norm": round(early, 4),
            "mid_norm": round(mid, 4),
            "late_norm": round(late, 4),
            "chi_eff": mps.get("chi_eff_mean"),
            "fidelity_chi4": fid4,
            "mesh_cycles": mraw.get("cycles_total"),
            "mesh_loss": (mloss.get("loss_total") or {}).get("value"),
            "false_self_dom": (mloss.get("false_self") or {}).get("dominance"),
            "norm_s": (mdom.get("norm_s") or {}).get("value"),
            "components": comps,
        })

    llm_keys = ["early_norm", "mid_norm", "late_norm", "chi_eff", "fidelity_chi4"]
    mesh_keys = ["mesh_loss", "false_self_dom", "norm_s"] + sorted(
        records[0]["components"].keys()
    )

    corr_matrix: dict[str, dict[str, float | None]] = {}
    for mk in mesh_keys:
        corr_matrix[mk] = {}
        ys = [
            float(r[mk]) if mk in r else float(r["components"][mk])
            for r in records
        ]
        for lk in llm_keys:
            xs = [float(r[lk]) for r in records]
            corr_matrix[mk][lk] = _pearson(xs, ys)

    out_dir = Path(
        os.getenv("OMNIMIND_AUDIT_DIR")
        or str(Path.home() / ".local" / "share" / "omnimind" / "audits")
    )
    out_dir.mkdir(parents=True, exist_ok=True, mode=0o700)
    json_path = out_dir / "phase_a_mesh_listen_report.json"
    md_path = out_dir / "phase_a_mesh_listen_report.md"
    json_path.write_text(
        json.dumps({"records": records, "corr_matrix": corr_matrix}, indent=2),
        encoding="utf-8",
    )

    lines = [
        "# Fase A — Escuta Pura: Malha 464D x Camadas do LLM (erika-27b)",
        "",
        f"Turnos: {len(records)} (4 neutro, 4 tecnico, 4 afetivo) via `:8081` com projecao estruturada por faixa de camadas.",
        "",
        "## Matriz de Correlacao (Pearson r): Bloco da Malha x Faixa/Metrica LLM",
        "",
        "| Bloco / Metrica Mesh | early_norm (0..20) | mid_norm (21..41) | late_norm (42..63) | chi_eff | fidelity_chi4 |",
        "|---|---:|---:|---:|---:|---:|",
    ]
    for mk in mesh_keys:
        row = corr_matrix[mk]
        lines.append(
            f"| {mk} | {row['early_norm']} | {row['mid_norm']} | {row['late_norm']} | {row['chi_eff']} | {row['fidelity_chi4']} |"
        )
    md_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(json.dumps({"ok": True, "md_report": str(md_path), "json_report": str(json_path)}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
