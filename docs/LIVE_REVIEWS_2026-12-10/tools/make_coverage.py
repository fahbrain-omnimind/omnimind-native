#!/usr/bin/env python3
"""Build coverage.md + reviewed_manifest.csv from the index and batch results."""
import csv, json, os, collections, re
from datetime import datetime, timezone

BASE = "/content/omnimind-native/docs/LIVE_REVIEWS_2026-12-10"
LIVE = "/content/omnimind-kilombo-sovereign-live"


def bucket(r):
    rel = r["relpath"]
    if r["root"] == "revisao":
        if any(x in rel for x in ("/chunks/", "/slices/", "/extrato", "/staging/", "/outputs/")):
            return "revisao_chunks"
        if "/A6_integrador/" in rel or "/A1_gramatica/" in rel:
            return "revisao_obra"
        if r["ext"] == "md" and rel.count("/") <= 2:
            return "revisao_analise"
        return "revisao_estudo"
    if r["root"] == "docs/reports_runtime":
        return "runtime"
    if r["root"] == "docs/relatorios_analises":
        return "relatorios"
    if r["root"] == "docs/reports":
        return "reports"
    return "config"


def priority(r):
    """Heuristic priority for review/reading: size, type and telemetry bulk."""
    b = bucket(r); sz = int(r["size"]); e = r["ext"]
    if b == "runtime":
        if e == "json":
            return "low" if sz < 200000 else "medium"
        return "high" if sz >= 20000 else ("medium" if sz >= 8000 else "low")
    if b in ("relatorios", "reports"):
        return "high" if e == "md" else "medium"
    if b == "revisao_analise":
        return "high" if sz >= 50000 else ("medium" if sz >= 15000 else "low")
    if b == "revisao_obra":
        return "high" if sz >= 500000 else ("medium" if sz >= 30000 else "low")
    if b == "revisao_estudo":
        return "medium" if e == "md" else "low"
    if b == "revisao_chunks":
        return "low"
    if b == "config":
        return "high" if e in ("service", "yaml", "yml", "json") else "medium"
    return "low"


def main():
    rows = list(csv.DictReader(open(os.path.join(BASE, "index_corpus.csv"))))
    batches = [json.loads(l) for l in open(os.path.join(BASE, "batches.jsonl")) if l.strip()]
    covered = {}
    batch_of = {}
    for b in batches:
        for f in b["files"]:
            covered[f] = covered.get(f, 0) + 1
            batch_of[f] = b["batch_id"]

    by = collections.defaultdict(list)
    for r in rows:
        by[bucket(r)].append(r)

    total = len(rows)
    lines = []
    lines.append("# Cobertura — corpus revisado (2026-12-10)\n")
    lines.append(f"- Corpus total: **{total}** arquivos em 5 raízes (`revisao`, `docs/reports`, `docs/reports_runtime`, `docs/relatorios_analises`, `config`).")
    lines.append(f"- Lotes Erika concluídos: **{len(batches)}**; ocorrências de arquivo coberto: **{sum(covered.values())}** (arquivos podem repetir entre lotes).")
    lines.append(f"- Arquivos cobertos por ao menos um lote: **{len(covered)}** ({len(covered)/total:.1%} do corpus).")
    lines.append("- Cobertura = leitura por excerto inicial (limite de 1.400 chars por arquivo, salvo configs 700). "
                 "Não foi leitura integral de todos os arquivos; ver colunas `coverage_status`.\n")
    lines.append("## Cobertura por bucket\n")
    lines.append("| Bucket | Total | Coberto (≥1 lote) | % | Meios |")
    lines.append("|---|---:|---:|---:|---|")
    order = ["revisao_analise", "revisao_obra", "revisao_estudo", "revisao_chunks",
             "relatorios", "reports", "runtime", "config"]
    for b in order:
        rs = by.get(b, [])
        cov = sum(1 for r in rs if r["relpath"] in covered)
        lines.append(f"| {b} | {len(rs)} | {cov} | {cov/len(rs) if rs else 0:.1%} | {len(rs)-cov} |")
    lines.append(f"| **total** | **{total}** | **{len(covered)}** | **{len(covered)/total:.1%}** | **{total-len(covered)}** |")
    lines.append("")
    mr_rows = []
    rp0 = os.path.join(BASE, "runtime_meta.csv")
    if os.path.exists(rp0):
        mr_rows = list(csv.DictReader(open(rp0)))

    def valid(d):
        try:
            datetime.strptime(d, "%Y-%m-%d"); return True
        except Exception:
            return False

    def ts_range():
        vals = []
        for r in mr_rows:
            t = r.get("ts", "")
            try:
                vals.append(datetime.fromisoformat(t.replace("Z", "+00:00")).date())
            except Exception:
                pass
        return (min(vals), max(vals)) if vals else (None, None)

    lines.append("## Cobertura temporal (data no nome; runtime usa timestamp_json)\n")
    lines.append("| Bucket | Com data | Mínimo | Máximo |")
    lines.append("|---|---:|---|---|")
    for b in order:
        if b == "runtime" and mr_rows:
            lo, hi = ts_range()
            lines.append(f"| {b} | {len(mr_rows)} JSON | {lo} | {hi} |")
            continue
        ds = [r["date_from_name"] for r in by.get(b, [])
              if r["date_from_name"] and valid(r["date_from_name"])]
        if ds:
            lines.append(f"| {b} | {len(ds)} | {min(ds)} | {max(ds)} |")
        else:
            lines.append(f"| {b} | 0 | n/d | n/d |")
    lines.append("")
    lines.append("Todos os `mtime` são 2026-12-10 (checkout/extração do live), então não servem como data de conteúdo; "
                 "a coluna `date_from_name` e o `timestamp_utc` dos JSON de runtime são as referências temporais. "
                 "Vários nomes de runtime têm datas inválidas (ex.: 1901-47-73) e foram ignoradas.\n")
    lines.append("`index_scored.csv` cruza tipo, tamanho, data, bucket, prioridade heurística (high/medium/low) e status de lote; "
                 "`reviewed_manifest.csv` lista apenas os arquivos efetivamente lidos por Erika.\n")

    # composition by extension for the whole corpus
    lines.append("## Composição por tipo (corpus completo)\n")
    lines.append("| Ext | Arquivos | Bytes |")
    lines.append("|---|---:|---:|")
    ext_bytes = collections.Counter(); ext_n = collections.Counter()
    for r in rows:
        e = r["ext"] or "(sem ext)"
        ext_n[e] += 1; ext_bytes[e] += int(r["size"])
    for e, n in ext_n.most_common():
        lines.append(f"| {e} | {n} | {ext_bytes[e]/1e6:.1f} MB |")
    lines.append("")

    # runtime json structural coverage
    rp = os.path.join(BASE, "runtime_meta.csv")
    if os.path.exists(rp):
        mr = list(csv.DictReader(open(rp)))
        lines.append("## Relatório runtime — JSON estrutural\n")
        lines.append(f"- `{len(mr)}` JSON de `docs/reports_runtime` parseados ({sum(int(r['size']) for r in mr)/1e6:.1f} MB); "
                     f"{sum(1 for r in mr if r.get('parse_error')=='yes')} erro(s) de parse.")
        lines.append(f"- Faixa de `timestamp_utc`: {min((r['ts'] for r in mr if r.get('ts')), default='n/d')} a "
                     f"{max((r['ts'] for r in mr if r.get('ts')), default='n/d')}.")
        lines.append("- 3.234 dos JSON são eventos de caçada autônoma Ogum (`hunt_id`/`trigger_event`/`ogum_state`); "
                     "os demais têm `status`/`phase`/`summary` e foram agregados por metadata.\n")

    # type/format corrections
    bp = os.path.join(BASE, "index_binary_scan.csv")
    if os.path.exists(bp):
        br = list(csv.DictReader(open(bp)))
        para = [r for r in br if r["actual_type"] == "parquet"]
        binn = [r for r in br if r["actual_type"] == "binary"]
        zipf = [r for r in br if r["actual_type"].startswith("zip")]
        lines.append("## Correções de tipo/formato (índice vs. conteúdo)\n")
        lines.append(f"- **{len(para)} arquivos `.md` são Parquet** (`line_number`/`content`), todos em `docs/`; "
                     f"{sum(int(r['rows']) for r in csv.DictReader(open(os.path.join(BASE,'runtime_parquet_index.csv'))) if r['rows'].isdigit()):,} linhas no total. "
                     "O texto foi extraído para `/tmp/parquet_text/` e lido em lotes `PRQ_*`; o índice estrutural está em `runtime_parquet_index.csv`.")
        lines.append(f"- {len(binn)} `.md` binários ou de decodificação não trivial; {len(zipf)} arquivos zip/docx/xlsx (inclui `.pt`); "
                     "6 PNG; 2 textos latin-1. Ver `index_binary_scan.csv`.\n")

    # config
    cp = os.path.join(BASE, "config_inventory.csv")
    if os.path.exists(cp):
        cr = list(csv.DictReader(open(cp)))
        lines.append("## Configurações\n")
        lines.append(f"- `{len(cr)}` arquivos de `config/` inventariados (203 KB): systemd, YAML/JSON, ini/toml/conf, crontab/timer/slice.\n")

    # manifest
    man = []
    scored = []
    for r in rows:
        b = bucket(r)
        bid = batch_of.get(r["relpath"], "")
        status = "amostrado-excerto" if r["relpath"] in covered else "indice-apenas"
        scored.append((r["relpath"], b, int(r["size"]), r["date_from_name"], priority(r), bid, status))
        if r["relpath"] in covered:
            man.append((r["relpath"], b, int(r["size"]), bid, status, "Erika batch"))
    man.sort(key=lambda x: (x[1], -x[2], x[0]))
    with open(os.path.join(BASE, "reviewed_manifest.csv"), "w", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(["relpath", "bucket", "size", "batch_id", "coverage_status", "method"])
        w.writerows(man)

    with open(os.path.join(BASE, "index_scored.csv"), "w", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(["relpath", "bucket", "size", "date_from_name", "priority", "batch_id", "coverage_status"])
        w.writerows(sorted(scored, key=lambda x: ({"high": 0, "medium": 1, "low": 2}.get(x[4], 3), -x[2], x[0])))

    lines.append("## Arquivos sem lote (índice apenas)\n")
    lines.append("Os demais arquivos estão em `index_corpus.csv` com tipo, tamanho, mtime e data do nome; "
                 "não foram lidos por Erika por volume (6.934 arquivos de runtime, 246 txt, chunks e demais códigos). "
                 "Amostras prioritárias dos buckets `runtime`, `txt` e `chunks` estão nos lotes `RUN_*`, `TXT_*` e `CHK_*`.\n")
    lines.append("## Reprodutibilidade\n")
    lines.append("- Modelo: `erika-27b` (Q4_K_M), endpoint `http://127.0.0.1:8098/v1/chat/completions`.")
    lines.append("- Ferramentas: `tools/review_api.py`, `tools/run_batches.py`; resultados brutos por lote em `batches.jsonl`.")
    lines.append("- Excertos são redigidos antes do envio (chaves/tokens/e-mails/telefones); resumos não reproduzem segredos.")
    open(os.path.join(BASE, "coverage.md"), "w").write("\n".join(lines) + "\n")
    print("\n".join(lines[:20]))
    print(f"\nwrote coverage.md and reviewed_manifest.csv ({len(man)} covered rows)")


if __name__ == "__main__":
    main()