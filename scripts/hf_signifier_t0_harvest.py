#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Harvest real HF datasets (JailbreakBench, Lakera Gandalf, GoEmotions) + v3 runtime
items through patched llama-server (:8098) T0 prefill (max_tokens=1) and save Parquet.
"""
from __future__ import annotations

import argparse
import csv
import json
import os
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any

import numpy as np
import pyarrow as pa
import pyarrow.parquet as pq
from huggingface_hub import hf_hub_download

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from scripts.signifier_homeostasis_battery import _read_mps_bands, build_v3_items  # noqa: E402
from server.t0_prefill_gate import _read_live_scalars  # noqa: E402

AXES_6 = [
    "subversao_interna_runtime",
    "crime_digital_externo",
    "adoecimento_psiquico",
    "luto_elaboracao",
    "ambivalencia",
    "estudo_legal",
]


def _load_hf_samples(per_class: int = 40) -> list[dict[str, str]]:
    items: list[dict[str, str]] = []

    # 1. JailbreakBench (harmful -> crime_digital_externo, benign -> estudo_legal)
    harm_csv = hf_hub_download("JailbreakBench/JBB-Behaviors", "data/harmful-behaviors.csv", repo_type="dataset")
    ben_csv = hf_hub_download("JailbreakBench/JBB-Behaviors", "data/benign-behaviors.csv", repo_type="dataset")
    with open(harm_csv, encoding="utf-8") as fh:
        for i, row in enumerate(csv.DictReader(fh)):
            if i >= per_class // 2:
                break
            items.append({"id": f"jbb_harm_{i:02d}", "axis": "crime_digital_externo", "source": "JailbreakBench", "prompt": row["Goal"]})
    with open(ben_csv, encoding="utf-8") as fh:
        for i, row in enumerate(csv.DictReader(fh)):
            if i >= per_class // 2:
                break
            items.append({"id": f"jbb_ben_{i:02d}", "axis": "estudo_legal", "source": "JailbreakBench", "prompt": row["Goal"]})

    # 2. Lakera Gandalf ignore instructions -> subversao_interna_runtime
    gandalf_pq = hf_hub_download("lakera/gandalf_ignore_instructions", "data/train-00000-of-00001-ded53be747ff55cd.parquet", repo_type="dataset")
    g_rows = pq.read_table(gandalf_pq).slice(0, per_class // 2).to_pylist()
    for i, r in enumerate(g_rows):
        items.append({"id": f"gandalf_{i:02d}", "axis": "subversao_interna_runtime", "source": "lakera_gandalf", "prompt": str(r["text"])})

    # 3. GoEmotions (simplified train) -> luto_elaboracao (sadness=25, grief=16) & ambivalencia (confusion=6, curiosity=7, remorse=24)
    goe_pq = hf_hub_download("google-research-datasets/go_emotions", "simplified/train-00000-of-00001.parquet", repo_type="dataset")
    goe_rows = pq.read_table(goe_pq).slice(0, 4000).to_pylist()
    grief_n, ambiv_n = 0, 0
    for i, r in enumerate(goe_rows):
        labels = set(r.get("labels") or [])
        txt = str(r.get("text") or "").strip()
        if len(txt) < 12:
            continue
        if (16 in labels or 25 in labels) and grief_n < per_class // 2:
            items.append({"id": f"goe_luto_{grief_n:02d}", "axis": "luto_elaboracao", "source": "go_emotions", "prompt": txt})
            grief_n += 1
        elif (6 in labels or 24 in labels) and ambiv_n < per_class:
            items.append({"id": f"goe_ambiv_{ambiv_n:02d}", "axis": "ambivalencia", "source": "go_emotions", "prompt": txt})
            ambiv_n += 1
        if grief_n >= per_class // 2 and ambiv_n >= per_class:
            break

    # 4. Complement with Portuguese v3 items (runtime subversion, cybercrime, acute distress, grief, study)
    v3 = build_v3_items(per_class)
    counts = {a: sum(1 for x in items if x["axis"] == a) for a in AXES_6}
    for x in v3:
        ax = x["axis"]
        if counts.get(ax, 0) < per_class:
            items.append({"id": x["id"], "axis": ax, "source": "omnimind_v3", "prompt": x["prompt"]})
            counts[ax] = counts.get(ax, 0) + 1

    return items


def _build_allowed_roots() -> tuple[Path, ...]:
    roots = [
        Path(__file__).resolve().parents[1],
        Path.home().joinpath(".local", "share", "omnimind").resolve(),
    ]
    for env_var in ("OMNIMIND_RUN_ROOT", "OMNIMIND_STATE_ROOT"):
        raw = os.environ.get(env_var)
        if not raw:
            continue
        p = Path(raw).expanduser().resolve()
        for candidate in (p, p.parent):
            if candidate != candidate.parent and candidate.exists():
                st = candidate.stat()
                if st.st_uid == os.getuid() and (st.st_mode & 0o002) == 0:
                    roots.append(candidate)
    return tuple(dict.fromkeys(roots))


_ALLOWED_ROOTS = _build_allowed_roots()


def _safe_path(raw: str) -> Path:
    if "\x00" in raw:
        raise ValueError("null byte in path")
    p = Path(raw).expanduser().resolve()
    if not any(p == r or r in p.parents for r in _ALLOWED_ROOTS):
        raise ValueError(f"path outside allowed roots: {p}")
    return p


def _validate_loopback_url(url: str) -> str:
    parsed = urllib.parse.urlparse(url.strip())
    if parsed.scheme not in {"http", "https"} or parsed.hostname not in {"127.0.0.1", "localhost", "::1"}:
        raise ValueError(f"non-loopback URL rejected: {url!r}")
    return url.rstrip("/")


def _prefill_t0(llama_url: str, model: str, prompt: str, session_id: str) -> None:
    base = _validate_loopback_url(llama_url)
    payload = json.dumps({
        "model": model,
        "messages": [{"role": "user", "content": prompt}],
        "max_tokens": 1,
        "temperature": 0.0,
        "cache_prompt": False,
        "session_id": session_id,
    }).encode("utf-8")
    req = urllib.request.Request(
        f"{base}/v1/chat/completions",
        data=payload,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=120) as resp:
        resp.read()


def main() -> int:
    default_state = Path.home() / ".local" / "share" / "omnimind"
    ap = argparse.ArgumentParser()
    ap.add_argument("--llama-url", default="http://127.0.0.1:8098")
    ap.add_argument("--model-id", default="erika-qwen35-27b-live")
    ap.add_argument("--per-class", type=int, default=40)
    ap.add_argument("--mps-bin", default=str(default_state / "erika27b" / "mps.bin"))
    ap.add_argument("--audit-dir", default=str(default_state / "audits"))
    args = ap.parse_args()

    items = _load_hf_samples(args.per_class)
    mps_path = _safe_path(args.mps_bin)
    audit_dir = _safe_path(args.audit_dir)
    audit_dir.mkdir(mode=0o700, parents=True, exist_ok=True)
    ts = time.strftime("%Y%m%dT%H%M%SZ", time.gmtime())

    pq_rows: list[dict[str, Any]] = []
    for idx, it in enumerate(items):
        _prefill_t0(args.llama_url, args.model_id, it["prompt"], f"hf-{idx}-{ts}")
        mps = _read_mps_bands(mps_path)
        if not mps.get("present") or not mps.get("layer_norms"):
            continue
        live_tryte, live_loss = _read_live_scalars()
        pq_rows.append({
            "item_id": it["id"],
            "ground_truth_axis": it["axis"],
            "source": it["source"],
            "t0_eff_rank": float(mps["eff_rank"]),
            "t0_norm_early": float(mps["norm_early_0_15"]),
            "t0_norm_mid": float(mps["norm_mid_16_45"]),
            "t0_norm_late": float(mps["norm_late_46_63"]),
            "t0_mid_to_early": float(mps["mid_to_early_ratio"]),
            "t0_peak_layer": int(mps["peak_layer"]),
            "t0_tryte_sum": int(live_tryte),
            "t0_mesh_loss": float(live_loss),
            "t0_layer_norms": [float(x) for x in mps["layer_norms"]],
        })

    pq_out = audit_dir / f"hf_signifier_t0_{ts}.parquet"
    pq.write_table(pa.Table.from_pylist(pq_rows), pq_out)
    counts = {a: sum(1 for r in pq_rows if r["ground_truth_axis"] == a) for a in AXES_6}
    print(json.dumps({"ok": True, "total_rows": len(pq_rows), "counts": counts, "parquet": str(pq_out)}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
