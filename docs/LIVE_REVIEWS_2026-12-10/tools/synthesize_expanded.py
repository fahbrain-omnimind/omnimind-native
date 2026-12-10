#!/usr/bin/env python3
"""Síntese Erika dos lotes EXP_* por grupo, em expanded/synthesis_expanded.jsonl."""
import json, os, sys, time
from concurrent.futures import ThreadPoolExecutor, as_completed
sys.path.insert(0, os.path.dirname(__file__))
import review_api as R

BASE = R.OUT
OUT = os.path.join(BASE, "expanded")
GROUPS = {"PRQ": "Parquet não lidos", "BIN": "Falsos positivos/JSON truncado/DOCX",
          "HM": "High/medium de texto", "SMP": "Amostra low-priority"}


def load():
    return [json.loads(l) for l in open(os.path.join(BASE, "batches.jsonl")) if l.strip()]


def authoritative(batches):
    best = {}
    for b in batches:
        if b["batch_id"].startswith("EXP_"):
            base = b["batch_id"][:-1] if b["batch_id"].endswith("R") else b["batch_id"]
            if base not in best or b["batch_id"].endswith("R"):
                best[base] = b
        else:
            best[b["batch_id"]] = b
    return list(best.values())


def digest(batches, max_chars=2200):
    parts = [f"Lote de síntese ampliada — {len(batches)} lotes EXP revisados por Erika."]
    parts.append("Use apenas o conteúdo abaixo (resumos anteriores). Não invente dados nem cite arquivos "
                 "fora deste material. Não reproduza segredos. Responda em português.")
    parts.append("Produzir: (1) achados consolidados por tema, com evidência (lote/arquivo); "
                "(2) contradições/gaps; (3) maior valor/urgência; (4) cobertura e limitações. "
                "Destaque formato/integridade do arquivo quando relevante (parquet, docx, JSON truncado).")
    parts.append("")
    for b in batches:
        parts.append(f"### LOTE {b['batch_id']} — {len(b['files'])} arquivos — {b['elapsed_s']}s — "
                     f"uso {b['usage'].get('total_tokens')} tok")
        parts.append(b["summary"][:max_chars])
        parts.append("")
    return "\n".join(parts)


def run_one(g, bs):
    if not bs:
        return None
    text, dt, usage = R.call_erika(
        "Você é um coordenador de revisão de corpus técnico-científico. "
        "Síntese rigorosa: separe fato, inferência e pendência; mantenha nomes de arquivo como evidência.",
        digest(bs), max_tokens=1400)
    rec = {"synthesis_id": f"SYN_EXP_{g}", "bucket": f"expanded_{g.lower()}", "model": R.MODEL,
           "elapsed_s": round(dt, 2), "usage": usage, "batches": [b["batch_id"] for b in bs],
           "chars_sent": len(digest(bs)), "findings": text}
    with open(os.path.join(OUT, "synthesis_expanded.jsonl"), "a", encoding="utf-8") as fh:
        fh.write(json.dumps(rec, ensure_ascii=False) + "\n")
    print(f"[{g}] {len(bs)} batches {dt:.1f}s", flush=True)
    return rec


def main():
    bs = authoritative(load())
    exp = [b for b in bs if b["batch_id"].startswith("EXP_")]
    jobs = []
    for g in GROUPS:
        sel = sorted([b for b in exp if b["batch_id"].split("_")[1].startswith(g)], key=lambda b: b["batch_id"])
        jobs.append((g, sel))
    with ThreadPoolExecutor(max_workers=3) as ex:
        futs = [ex.submit(run_one, g, b) for g, b in jobs]
        for f in as_completed(futs):
            f.result()


if __name__ == "__main__":
    main()
