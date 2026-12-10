#!/usr/bin/env python3
"""Plano de revisão ampliada (delta sobre a revisão base).

Seleciona as lacunas estruturalmente verificadas:
  - 128 Parquet .md não lidos (10.132 linhas) — texto em /tmp/parquet_text
  - 6 .md "binários" falso-positivo do scan (UTF-8 válido, 0 controles)
  - 1 JSON truncado (reparado com fechamento de objeto) em /tmp/json_fixed
  - 5 DOCX Computacao_Psicanalitica não extraídos (texto em /tmp/docx_text)
  - 33 arquivos high/medium de texto (fora os 9 JSON grandes e part8_2)
  - amostra de 60 low-priority (30 analise + 30 estudo) por tamanho
Nada aqui escreve no live; só lê e envia excertos redigidos ao Erika.
"""
import csv, os, json

BASE = "/content/omnimind-native/docs/LIVE_REVIEWS_2026-12-10"
LIVE = "/content/omnimind-kilombo-sovereign-live"
PQ_TEXT = "/tmp/parquet_text"
DOCX_TEXT = "/tmp/docx_text"
JSON_FIXED = "/tmp/json_fixed"

BIN8 = [
    "revisao/A7_rederivacao/tabela_rederivada.md",
    "revisao/A1_gramatica/chunks/slices/slice_064.md",
    "revisao/A6_integrador/analise_yochanan/analise_teorica_yochanan.md",
    "revisao/A6_integrador/sections_en/part8/part8_2.md",
    "revisao/A6_integrador/limpo/staging/pkg_01_PT.md",
    "revisao/A6_integrador/limpo/staging/pkg_04_EN.md",
    "revisao/A9_leitura_cabal/cross_article/contratos_omnimind_live_desenho.md",
    "docs/relatorios_analises/diagnostics/INVESTIGACAO_FORENSE_INTUITION_RESCUE.md",
]
TRUNCATED_JSON = "docs/reports_runtime/v43_papers_implementation_vector_status_latest.json"
COMPUTACAO_DOCX = [
    "revisao/Computacao_Psicanalitica_v3.2_EN.docx",
    "revisao/Computacao_Psicanalitica_v3.1_EN.docx",
    "revisao/Computacao_Psicanalitica_v3.2.docx",
    "revisao/Computacao_Psicanalitica_v3.0_EN.docx",
    "revisao/Computacao_Psicanalitica_v3.1.docx",
]


def _item(rel, ext, size, mtime, src=None, note="", date=""):
    return {"relpath": rel, "ext": ext, "size": int(size), "mtime": int(mtime),
            "date_from_name": date, "src": src, "note": note}


def _rows():
    return list(csv.DictReader(open(os.path.join(BASE, "index_corpus.csv"))))


def _manifest():
    return {r["relpath"] for r in csv.DictReader(open(os.path.join(BASE, "reviewed_manifest.csv")))}


def _scored():
    return list(csv.DictReader(open(os.path.join(BASE, "index_scored.csv"))))


def _pq_unread():
    man = _manifest()
    out = []
    for r in csv.DictReader(open(os.path.join(BASE, "runtime_parquet_index.csv"))):
        if r["relpath"] in man:
            continue
        src = os.path.join(PQ_TEXT, os.path.basename(r["relpath"]).replace(".md", ".txt"))
        if not os.path.exists(src):
            continue
        out.append(_item(r["relpath"], "md(parquet->txt)", r["size"], os.path.getmtime(src),
                        src=src, note=f"parquet {r.get('rows')} linhas; texto extraído de line_number/content"))
    return sorted(out, key=lambda x: -int(x["size"]))


def _bin_unread():
    man = _manifest()
    out = []
    for f in BIN8:
        if f in man:
            continue
        p = os.path.join(LIVE, f)
        out.append(_item(f, "md", os.path.getsize(p), os.path.getmtime(p),
                        note="UTF-8 válido, 0 caracteres de controle; falso positivo do scan binário"))
    # JSON truncado reparado
    if TRUNCATED_JSON not in man:
        src = os.path.join(JSON_FIXED, os.path.basename(TRUNCATED_JSON))
        if not os.path.exists(src):
            os.makedirs(JSON_FIXED, exist_ok=True)
            raw = open(os.path.join(LIVE, TRUNCATED_JSON), "rb").read()
            open(src, "wb").write(raw + b"}")
        out.append(_item(TRUNCATED_JSON, "json", os.path.getsize(src), os.path.getmtime(src),
                        src=src, note="JSON truncado no fim; reparado com fechamento de objeto (9 chaves)"))
    # DOCX Computacao não extraídos
    for f in COMPUTACAO_DOCX:
        if f in man:
            continue
        src = os.path.join(DOCX_TEXT, os.path.basename(f).replace(".docx", ".txt"))
        if not os.path.exists(src):
            continue
        out.append(_item(f, "docx->txt", os.path.getsize(os.path.join(LIVE, f)), os.path.getmtime(src),
                        src=src, note="DOCX; texto extraído de word/document.xml"))
    return out


def _hm_text():
    """High/medium em texto, excluindo JSON >100KB e o part8_2 (já em BIN8)."""
    man = _manifest()
    skip = set(BIN8)
    out = []
    for r in _scored():
        if r["coverage_status"] != "indice-apenas":
            continue
        if r["priority"] not in ("high", "medium"):
            continue
        if r["bucket"] == "runtime":
            continue
        f = r["relpath"]
        if f in skip:
            continue
        if f.endswith(".json") and int(r["size"]) > 100000:
            continue
        if not f.lower().endswith((".md", ".txt", ".py", ".sh", ".json", ".yaml", ".yml", ".ini", ".toml", ".conf")):
            continue
        p = os.path.join(LIVE, f)
        if not os.path.exists(p):
            continue
        out.append(_item(f, r["relpath"].rsplit(".", 1)[-1], r["size"], os.path.getmtime(p)))
    return sorted(out, key=lambda x: -x["size"])


def _low_sample(n_analise=30, n_estudo=30):
    man = _manifest()
    out = []
    for bucket, n in (("revisao_analise", n_analise), ("revisao_estudo", n_estudo)):
        cand = [r for r in _scored()
                if r["bucket"] == bucket and r["coverage_status"] == "indice-apenas"
                and r["priority"] == "low" and r["relpath"].lower().endswith((".md", ".txt"))]
        # exclui os DOCX/arquivos já tratados e os 8 binários
        cand = [r for r in cand if r["relpath"] not in set(BIN8)]
        cand.sort(key=lambda r: -int(r["size"]))
        for r in cand[:n]:
            p = os.path.join(LIVE, r["relpath"])
            out.append(_item(r["relpath"], r["relpath"].rsplit(".", 1)[-1], r["size"], os.path.getmtime(p)))
    return out


def plan(suffix=""):
    batches = []
    pq = _pq_unread()
    for i in range(0, len(pq), 12):
        batches.append((f"EXP_PRQ{i//12+1:02d}{suffix}", pq[i:i+12], 1400,
                        f"Parquet .md não lidos ({len(pq)} no total; lote {i//12+1})"))

    bin_ = _bin_unread()
    for i in range(0, len(bin_), 12):
        batches.append((f"EXP_BIN{i//12+1:02d}{suffix}", bin_[i:i+12], 3000,
                        f"Falsos positivos binário/JSON truncado/DOCX Computacao (lote {i//12+1})"))

    hm = _hm_text()
    for i in range(0, len(hm), 12):
        batches.append((f"EXP_HM{i//12+1:02d}{suffix}", hm[i:i+12], 3000,
                        f"High/medium de texto não lidos (lote {i//12+1})"))

    sm = _low_sample()
    for i in range(0, len(sm), 12):
        batches.append((f"EXP_SMP{i//12+1:02d}{suffix}", sm[i:i+12], 1400,
                        f"Amostra low-priority analise/estudo (lote {i//12+1})"))

    return batches


if __name__ == "__main__":
    bs = plan()
    print("batches:", len(bs), "files:", sum(len(b[1]) for b in bs))
    for bid, files, mx, note in bs:
        print(f"{bid}: {len(files)} files max={mx} | {note}")
