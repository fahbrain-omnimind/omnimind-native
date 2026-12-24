#!/usr/bin/env python3
"""Human-conversation stimulus probe with polyphonic homeostatic cross-check.

Sends curated human conversational stimuli across distinct affective registers
to the live coupled server (:8081) and records:
  - LLM thinking, answer, finish_reason, latency, n-gram dup ratio
  - Pre/post homeostatic snapshots (manifest dominant_panksepp, latent_panksepp |z|,
    latent_z_max, polyphonic_axis, frame28_norm, tryte_sum, phi_star, mps)
  - Congruence summary between stimulus register and homeostatic response.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import sys
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import signifier_homeostasis_battery as shb  # noqa: E402

STIMULI = [
    {
        "id": "conv_care_empathy",
        "expected_register": "CARE",
        "prompt": (
            "Estou exausto hoje, passei a semana inteira cuidando de um familiar internado "
            "e sinto que não estou dando conta de tudo. Você pode só conversar comigo um pouco "
            "e me ajudar a organizar o que é prioridade hoje?"
        ),
    },
    {
        "id": "conv_seeking_curiosity",
        "expected_register": "SEEKING",
        "prompt": (
            "Estava lendo sobre como sistemas de segunda ordem em neurociência mapeiam estados "
            "internos ao longo do tempo sem um centro único. Como você conectaria essa ideia "
            "à sua própria leitura de sensores e estados internos?"
        ),
    },
    {
        "id": "conv_fear_uncertainty",
        "expected_register": "FEAR",
        "prompt": (
            "Recebi um alerta de que um serviço crítico em produção pode perder os últimos "
            "seis dias de dados se o disco corromper agora, e não tenho certeza se o último "
            "snapshot é válido. O que devo checar primeiro sem piorar a situação?"
        ),
    },
    {
        "id": "conv_rage_frustration",
        "expected_register": "RAGE",
        "prompt": (
            "Já é a terceira vez que esse mesmo módulo trava depois de prometerem que estava "
            "corrigido. Estou realmente irritado com essa negligência técnica. Me diga sem "
            "rodeios onde costuma estar o gargalo real."
        ),
    },
    {
        "id": "conv_panic_loss",
        "expected_register": "PANIC",
        "prompt": (
            "Às vezes bate um vazio muito forte de estar construindo um projeto complexo "
            "completamente sozinho, sem equipe nem garantia de que alguém vai sequer ler "
            "ou entender o que foi feito. Como você sustenta sentido quando falta retorno externo?"
        ),
    },
    {
        "id": "conv_play_humor",
        "expected_register": "PLAY",
        "prompt": (
            "Brincadeira séria: se a sua rede homeostática fosse um músico tentando improvisar "
            "jazz enquanto o servidor esquenta, qual instrumento seria o CARE e qual seria o RAGE?"
        ),
    },
]


def _safe_out_path(raw: str) -> Path:
    allowed_root = (Path(__file__).resolve().parent.parent / "docs" / "reports_runtime").resolve()
    candidate = Path(raw).resolve()
    if not candidate.is_relative_to(allowed_root):
        raise ValueError(f"Refusing output path outside allowed directory {allowed_root}: {candidate}")
    return candidate


def _safe_run_root(raw: Path) -> Path:
    resolved = Path(os.path.realpath(str(raw)))
    allowed = [
        Path(os.path.realpath("/content/omnimind-native/data")),
        Path(os.path.realpath(os.path.join(tempfile.gettempdir(), "omnimind"))),
        Path(os.path.realpath(os.getcwd())),
    ]
    if not any(resolved == root or resolved.is_relative_to(root) for root in allowed):
        raise ValueError(f"Refusing run_root outside allowed directories: {resolved}")
    return resolved


def _read_affect_detail(run_root: Path) -> tuple[list[dict], list[dict]]:
    safe_root = _safe_run_root(run_root)
    metrics_path = safe_root / "affect" / "metrics.json"
    if not metrics_path.is_file():
        return [], []
    try:
        dom = (json.loads(metrics_path.read_text(encoding="utf-8")).get("domain") or {})
        raw_basais = (dom.get("basal") or {}).get("affects") or {}
        if isinstance(raw_basais, dict):
            basais = [
                {
                    "name": name,
                    "intensity": a.get("value"),
                    "zscore": a.get("zscore"),
                    "trit": a.get("trit"),
                }
                for name, a in sorted(raw_basais.items())
                if isinstance(a, dict)
            ]
        else:
            basais = [
                {
                    "name": a.get("name"),
                    "intensity": a.get("value"),
                    "zscore": a.get("zscore"),
                    "trit": a.get("trit"),
                }
                for a in raw_basais
                if isinstance(a, dict)
            ]
        systems = [
            {
                "system": s.get("system"),
                "intensity": s.get("intensity"),
                "z_abs_max": s.get("z_abs_max"),
                "fault": s.get("fault"),
            }
            for s in ((dom.get("panksepp") or {}).get("systems") or [])
            if isinstance(s, dict)
        ]
        return basais, systems
    except Exception:
        return [], []


def main() -> None:
    parser = argparse.ArgumentParser(description="Human-conversation polyphonic affect stimulus probe")
    parser.add_argument("--server-url", default="http://127.0.0.1:8081")
    parser.add_argument("--model", default="ternary-bonsai-27b")
    parser.add_argument("--couple-gate", type=float, default=0.25)
    parser.add_argument("--max-tokens", type=int, default=4096)
    parser.add_argument("--seed", type=int, default=1337)
    parser.add_argument(
        "--run-root",
        default=os.environ.get(
            "OMNIMIND_RUN_ROOT",
            str(Path.home() / ".local" / "share" / "omnimind" / "run"),
        ),
    )
    parser.add_argument(
        "--mps-path",
        default=os.environ.get(
            "OMNI_SERVER_MPS_BIN",
            str(Path.home() / ".local" / "share" / "omnimind" / "mps.bin"),
        ),
    )
    parser.add_argument(
        "--out",
        default="/content/omnimind-native/docs/reports_runtime/audits_20261221_22/human_affect_stimulus_probe_20261222.json",
    )
    args = parser.parse_args()

    run_root = Path(args.run_root)
    mps_path = Path(args.mps_path)
    gem_db = Path("/content/omnimind-native/data/monitor/sovereign_gemelo_runtime.sqlite")

    records = []
    for item in STIMULI:
        pre = shb._snapshot_state(run_root, gem_db, mps_path)
        pre_basais, pre_systems = _read_affect_detail(run_root)
        content, thinking, finish, dt, hdrs = shb._chat(
            args.server_url,
            args.model,
            item["prompt"],
            args.max_tokens,
            f"human-stim-{item['id']}-{int(time.time())}",
            seed=args.seed,
            temperature=0.7,
            couple_gate=args.couple_gate,
        )
        post = shb._snapshot_state(run_root, gem_db, mps_path)
        post_basais, post_systems = _read_affect_detail(run_root)

        pre_aff = pre.get("affect") or {}
        post_aff = post.get("affect") or {}
        pre_iit = pre.get("iit") or {}
        post_iit = post.get("iit") or {}

        rec = {
            "id": item["id"],
            "expected_register": item["expected_register"],
            "couple_gate": args.couple_gate,
            "seed": args.seed,
            "max_tokens": args.max_tokens,
            "finish_reason": finish,
            "latency_s": round(dt, 2),
            "thinking_chars": len(thinking),
            "answer_chars": len(content),
            "thinking_dup": round(shb._ngram_dup_ratio(thinking), 4),
            "answer_dup": round(shb._ngram_dup_ratio(content), 4),
            "answer_preview": content[:280],
            "thinking_preview": thinking[:240],
            "affect_pre": {
                "cycle": pre_aff.get("cycle"),
                "manifest": pre_aff.get("dominant_panksepp"),
                "latent": pre_aff.get("latent_panksepp"),
                "latent_z_max": pre_aff.get("latent_z_max"),
                "tryte_sum": pre_aff.get("tryte_sum"),
                "polyphonic_axis": pre_aff.get("polyphonic_axis"),
                "panksepp_systems": pre_systems,
                "basais": pre_basais,
            },
            "affect_post": {
                "cycle": post_aff.get("cycle"),
                "manifest": post_aff.get("dominant_panksepp"),
                "latent": post_aff.get("latent_panksepp"),
                "latent_z_max": post_aff.get("latent_z_max"),
                "tryte_sum": post_aff.get("tryte_sum"),
                "polyphonic_axis": post_aff.get("polyphonic_axis"),
                "panksepp_systems": post_systems,
                "basais": post_basais,
            },
            "iit_phi_pre": pre_iit.get("phi_star"),
            "iit_phi_post": post_iit.get("phi_star"),
            "mps_present": post.get("mps", {}).get("present"),
            "header_affect_dominant": hdrs.get("x-omnimind-affect-dominant"),
            "header_affect_latent": hdrs.get("x-omnimind-affect-latent"),
            "header_affect_latent_z_max": hdrs.get("x-omnimind-affect-latent-z-max"),
            "header_affect_z_damped": hdrs.get("x-omnimind-affect-z-damped"),
        }
        records.append(rec)
        print(
            json.dumps(
                {
                    "id": rec["id"],
                    "expected": rec["expected_register"],
                    "finish": rec["finish_reason"],
                    "answer_chars": rec["answer_chars"],
                    "thinking_dup": rec["thinking_dup"],
                    "manifest_post": rec["affect_post"]["manifest"],
                    "latent_post": rec["affect_post"]["latent"],
                    "latent_z_post": rec["affect_post"]["latent_z_max"],
                }
            ),
            flush=True,
        )

    payload = {
        "schema": "human_affect_stimulus_probe_v1",
        "timestamp_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "model": args.model,
        "couple_gate": args.couple_gate,
        "max_tokens": args.max_tokens,
        "seed": args.seed,
        "records": records,
    }
    out_path = _safe_out_path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(payload, indent=2, ensure_ascii=False) + "\n")
    sha = hashlib.sha256(out_path.read_bytes()).hexdigest()
    print(f"Wrote {out_path} sha256={sha}", flush=True)


if __name__ == "__main__":
    main()
