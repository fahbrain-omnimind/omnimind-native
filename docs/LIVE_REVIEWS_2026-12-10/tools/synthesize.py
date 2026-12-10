#!/usr/bin/env python3
"""Synthesize per-bucket findings from completed batch summaries with Erika."""
import json, os, sys, time
from concurrent.futures import ThreadPoolExecutor, as_completed
sys.path.insert(0, os.path.dirname(__file__))
import review_api as R

BASE = R.OUT
BUCKET_PREFIX = {
    "analises": ("REL", "REP", "ANI"),
    "estudos": ("EST",),
    "obras_agentes": ("OBRA", "CHK", "HI"),
    "reports_runtime": ("RUN", "RNT", "PRQ"),
    "configs": ("CFG",),
    "txt": ("TXT",),
}


def load_done():
    out = {}
    p = os.path.join(BASE, "batches.jsonl")
    if os.path.exists(p):
        for l in open(p):
            if l.strip():
                b = json.loads(l)
                out[b["batch_id"]] = b
    return out


def digest(batches, max_chars=2200):
    parts = [f"Lote de síntese — {len(batches)} lotes já revisados por Erika."]
    parts.append("Use apenas o conteúdo abaixo (resumos anteriores). Não invente dados nem cite arquivos fora deste material. "
                 "Não reproduza segredos/credenciais. Responda em português.")
    parts.append("Produzir: (1) achados consolidados por tema, com evidência (lote/arquivo quando útil); "
                "(2) contradições, inconsistentes e gaps; (3) itens de maior valor/urgência; "
                "(4) cobertura e limitações (quantos lotes/arquivos, o que ficou só no índice).")
    parts.append("")
    for b in batches:
        parts.append(f"### LOTE {b['batch_id']} — {len(b['files'])} arquivos — {b['elapsed_s']}s — uso {b['usage'].get('total_tokens')} tok")
        parts.append(b["summary"][:max_chars])
        parts.append("")
    return "\n".join(parts)


def run_one(name, batches):
    if not batches:
        return None
    user = digest(batches)
    system = ("Você é um coordenador de revisão de corpus técnico-científico. "
              "Síntese rigorosa: separe fato, inferência e pendência; priorize alto valor; "
              "mantenha nomes de arquivos quando forem evidência.")
    text, dt, usage = R.call_erika(system, user, max_tokens=1400)
    rec = {"synthesis_id": f"SYN_{name.upper()}", "bucket": name, "model": R.MODEL,
           "elapsed_s": round(dt, 2), "usage": usage, "batches": [b["batch_id"] for b in batches],
           "chars_sent": len(user), "findings": text}
    with open(os.path.join(BASE, "synthesis.jsonl"), "a") as fh:
        fh.write(json.dumps(rec, ensure_ascii=False) + "\n")
    print(f"[{name}] {len(batches)} batches {dt:.1f}s usage={usage.get('total_tokens')}", flush=True)
    return rec


def main():
    done = load_done()
    jobs = []
    for bucket, prefixes in BUCKET_PREFIX.items():
        bs = [b for b in done.values() if b["batch_id"].split("_")[0] in prefixes]
        bs.sort(key=lambda b: b["batch_id"])
        jobs.append((bucket, bs))
    with ThreadPoolExecutor(max_workers=3) as ex:
        futs = [ex.submit(run_one, n, b) for n, b in jobs]
        for f in as_completed(futs):
            f.result()


if __name__ == "__main__":
    main()