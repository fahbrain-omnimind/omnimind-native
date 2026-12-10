#!/usr/bin/env python3
"""Resumable batch driver for the Omnimind live corpus review.

Batches are defined from index_corpus.csv; already-completed batch_ids are
skipped. Results append to batches.jsonl (summary + metadata). Failures append
to failures.jsonl and do not stop the run.

Usage:
  python3 run_batches.py --plan core
  python3 run_batches.py --plan obra --limit 4
"""
import argparse, csv, json, os, sys, time, threading
from concurrent.futures import ThreadPoolExecutor, as_completed
sys.path.insert(0, os.path.dirname(__file__))
import review_api as R

OUT = R.OUT
LIVE = R.LIVE


def load():
    return R.load_index()


def by_bucket(rows, bucket):
    def b(r):
        rel = r["relpath"]
        if r["root"] == "revisao":
            if any(x in rel for x in ("/chunks/", "/slices/", "/extrato", "/staging/", "/outputs/")):
                return "chunks"
            if "/A6_integrador/" in rel or "/A1_gramatica/" in rel:
                return "obra"
            if r["ext"] == "md" and rel.count("/") <= 2:
                return "analise"
            return "estudo"
        if r["root"] == "docs/reports_runtime":
            return "runtime"
        if r["root"] == "docs/relatorios_analises":
            return "relatorios"
        if r["root"] == "docs/reports":
            return "reports"
        return "config"
    return [r for r in rows if b(r) == bucket]


def md(rows, bucket=None):
    rs = rows if bucket is None else by_bucket(rows, bucket)
    return [r for r in rs if r["ext"] == "md"]


def chunks(rows):
    return [r for r in rows if r["root"] == "revisao" and
            any(x in r["relpath"] for x in ("/chunks/", "/slices/", "/extrato", "/staging/", "/outputs/"))]


def configs(rows):
    rs = [r for r in rows if r["root"] == "config"]
    extra = [r for r in rows if r["root"] == "revisao" and r["ext"] in
             ("py", "json", "service", "yaml", "yml", "ini", "toml", "conf", "sh", "sql", "properties")]
    return rs + extra


def txt(rows):
    rs = [r for r in rows if r["root"] in ("revisao", "docs/relatorios_analises", "docs/reports")
          and r["ext"] in ("txt", "log")]
    return rs


def done_ids():
    ids = set()
    p = os.path.join(OUT, "batches.jsonl")
    if os.path.exists(p):
        for line in open(p):
            try:
                ids.add(json.loads(line)["batch_id"])
            except Exception:
                pass
    return ids


def plan_core(rows):
    """Reports, relatorios, estudos (md), analise (top by size), runtime (top md)."""
    batches = []

    def add(bid, files, max_each=1400, note=""):
        batches.append((bid, files, max_each, note))

    # Relatorios/analises: all md, 12 per batch
    rs = sorted(md(rows, "relatorios"), key=lambda r: -int(r["size"]))
    for i in range(0, len(rs), 12):
        add(f"REL_{i//12+1:02d}", rs[i:i+12], note="relatorios_analises md")
    # reports: all md
    rs = sorted(md(rows, "reports"), key=lambda r: -int(r["size"]))
    for i in range(0, len(rs), 12):
        add(f"REP_{i//12+1:02d}", rs[i:i+12], note="docs/reports md")
    # estudos: all md
    rs = sorted(md(rows, "estudo"), key=lambda r: -int(r["size"]))
    for i in range(0, len(rs), 12):
        add(f"EST_{i//12+1:02d}", rs[i:i+12], note="revisao estudo md")
    # analise: top 96 by size (sample; coverage recorded)
    rs = sorted(md(rows, "analise"), key=lambda r: -int(r["size"]))[:96]
    for i in range(0, len(rs), 12):
        add(f"ANI_{i//12+1:02d}", rs[i:i+12], note="revisao analise md top96")
    # runtime: top 96 md by size
    rs = sorted(md(rows, "runtime"), key=lambda r: -int(r["size"]))[:96]
    for i in range(0, len(rs), 12):
        add(f"RUN_{i//12+1:02d}", rs[i:i+12], note="reports_runtime md top96")
    # configs: all config/ + revisao code/config files, 39 per batch
    rs = sorted(configs(rows), key=lambda r: -int(r["size"]))[:140]
    for i in range(0, len(rs), 39):
        add(f"CFG_{i//39+1:02d}", rs[i:i+39], max_each=700, note="config + revisao code/config")
    # txt: sample 36 largest across revisao/relatorios/reports
    rs = sorted(txt(rows), key=lambda r: -int(r["size"]))[:36]
    for i in range(0, len(rs), 12):
        add(f"TXT_{i//12+1:02d}", rs[i:i+12], note="txt/log sample")
    return batches


def plan_obra(rows):
    """Agent works: A1/A6 sections, book, tables, theories, etc. All md, 12 per batch."""
    bm = _binary_map()
    rs = [r for r in md(rows, "obra") if bm.get(r["relpath"], "text") in ("text", "json", "text-latin1", "utf16", "utf32")]
    rs = sorted(rs, key=lambda r: -int(r["size"]))
    batches = []
    for i in range(0, len(rs), 12):
        batches.append((f"OBRA_{i//12+1:02d}", rs[i:i+12], 1400, "revisao obra md"))
    # chunks: 138 md, sample top 60
    cs = sorted(chunks(rows), key=lambda r: -int(r["size"]))
    cs = [r for r in cs if r["ext"] == "md" and bm.get(r["relpath"], "text") in ("text", "json", "text-latin1", "utf16", "utf32")][:60]
    for i in range(0, len(cs), 12):
        batches.append((f"CHK_{i//12+1:02d}", cs[i:i+12], 1400, "revisao chunks/slices sample"))
    return batches


def _binary_map():
    p = os.path.join(OUT, "index_binary_scan.csv")
    if not os.path.exists(p):
        return {}
    return {r["relpath"]: r["actual_type"] for r in csv.DictReader(open(p))}


def plan_rnt(rows):
    """Runtime text-only md (exclude parquet/binary, which are structurally indexed)."""
    bm = _binary_map()
    rs = [r for r in md(rows, "runtime")
          if bm.get(r["relpath"], "text") in ("text", "json", "text-latin1", "utf16", "utf32")]
    rs = sorted(rs, key=lambda r: -int(r["size"]))[:96]
    batches = []
    for i in range(0, len(rs), 12):
        batches.append((f"RNT_{i//12+1:02d}", rs[i:i+12], 1400, "reports_runtime md text-only top96"))
    return batches


def plan_prq(rows):
    """Review text extracted from the 278 Parquet stores named .md (line_number/content)."""
    p = os.path.join(OUT, "runtime_parquet_index.csv")
    if not os.path.exists(p):
        return []
    pq_rows = list(csv.DictReader(open(p)))
    items = []
    for r in pq_rows:
        src = os.path.join("/tmp/parquet_text", os.path.basename(r["relpath"]).replace(".md", ".txt"))
        if not os.path.exists(src):
            continue
        items.append({
            "relpath": r["relpath"], "ext": "md(parquet->txt)", "size": int(r["size"]),
            "mtime": int(os.path.getmtime(src)), "date_from_name": "", "src": src,
            "rows": int(r.get("rows") or 0),
            "note": f"parquet {r.get('rows')} linhas; texto extraído de line_number/content",
        })
    items = sorted(items, key=lambda x: -x["rows"])[:96]
    batches = []
    for i in range(0, len(items), 12):
        batches.append((f"PRQ_{i//12+1:02d}", items[i:i+12], 1400, "reports_runtime parquet text-extracted top96"))
    return batches


def plan_high(rows):
    """Remaining high-priority files (6 DOCX books + 11 small configs), one batch."""
    p = os.path.join(OUT, "index_scored.csv")
    if not os.path.exists(p):
        return []
    sel = [r for r in csv.DictReader(open(p))
           if r.get("priority") == "high" and r.get("coverage_status") == "indice-apenas"]
    items = []
    for r in sel:
        src = None
        note = ""
        if r["relpath"].lower().endswith(".docx"):
            src = os.path.join("/tmp/docx_text", os.path.basename(r["relpath"]).replace(".docx", ".txt"))
            note = "docx; texto extraído de word/document.xml"
        if src and not os.path.exists(src):
            src = None
        items.append({
            "relpath": r["relpath"], "ext": "docx->txt" if src else r.get("ext", ""),
            "size": int(r["size"]),
            "mtime": int(os.path.getmtime(os.path.join(LIVE, r["relpath"]))) if os.path.exists(os.path.join(LIVE, r["relpath"])) else 0,
            "date_from_name": "",
            "src": src, "note": note,
        })
    return [("HI_01", items, 1400, "high-priority residual (docx + config)")] if items else []


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--plan", default="core", choices=["core", "obra", "rnt", "prq", "high"])
    ap.add_argument("--limit", type=int, default=0)
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--force", action="store_true")
    args = ap.parse_args()

    rows = load()
    batches = {"core": plan_core, "obra": plan_obra, "rnt": plan_rnt, "prq": plan_prq, "high": plan_high}[args.plan](rows)
    done = set() if args.force else done_ids()
    todo = [b for b in batches if b[0] not in done]
    if args.limit:
        todo = todo[:args.limit]
    print(f"plan={args.plan} batches={len(batches)} todo={len(todo)} workers={args.workers}", flush=True)

    lock = threading.Lock()
    failures = []

    def one(item):
        bid, files, max_each, note = item
        for attempt in (1, 2):
            try:
                R.run_batch(bid, files, max_each=max_each, note=note)
                return None
            except Exception as e:
                if attempt == 2:
                    with lock:
                        failures.append({"batch_id": bid, "error": repr(e), "files": len(files)})
                        with open(os.path.join(OUT, "failures.jsonl"), "a") as fh:
                            fh.write(json.dumps(failures[-1], ensure_ascii=False) + "\n")
                    return repr(e)
                time.sleep(3)
        return None

    with ThreadPoolExecutor(max_workers=args.workers) as ex:
        futs = [ex.submit(one, b) for b in todo]
        for i, f in enumerate(as_completed(futs), 1):
            err = f.result()
            if err:
                print(f"[{i}/{len(futs)}] ERROR {err}", flush=True)
            elif i % 5 == 0:
                print(f"progress {i}/{len(futs)}", flush=True)
    print(f"done={len(todo)-len(failures)} failures={len(failures)}", flush=True)


if __name__ == "__main__":
    main()