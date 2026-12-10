#!/usr/bin/env python3
"""Export batch summaries to per-bucket markdown and a batch index CSV."""
import csv, json, os, collections

BASE = "/content/omnimind-native/docs/LIVE_REVIEWS_2026-12-10"
OUT = os.path.join(BASE, "summaries_by_bucket")
os.makedirs(OUT, exist_ok=True)

BUCKET = {
    "REL": "analises", "REP": "analises", "ANI": "analises",
    "EST": "estudos",
    "OBRA": "obras_agentes", "CHK": "obras_agentes",
    "RUN": "reports_runtime", "RNT": "reports_runtime", "PRQ": "reports_runtime",
    "CFG": "configs",
    "TXT": "txt", "HI": "obras_agentes",
}


def bucket_of(bid):
    p = bid.split("_")[0]
    return BUCKET.get(p, "pilotos")


def main():
    batches = [json.loads(l) for l in open(os.path.join(BASE, "batches.jsonl")) if l.strip()]
    index = []
    by = collections.defaultdict(list)
    for b in batches:
        b = dict(b)
        b["bucket"] = bucket_of(b["batch_id"])
        by[b["bucket"]].append(b)
        index.append({
            "batch_id": b["batch_id"], "bucket": b["bucket"], "model": b["model"],
            "files": len(b["files"]), "elapsed_s": b["elapsed_s"],
            "completion_tokens": b["usage"].get("completion_tokens", ""),
            "prompt_tokens": b["usage"].get("prompt_tokens", ""),
            "chars_sent": b["chars_sent"], "started_utc": b.get("started_utc", ""),
        })
    with open(os.path.join(BASE, "batches_index.csv"), "w", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=list(index[0].keys()))
        w.writeheader(); w.writerows(sorted(index, key=lambda x: x["batch_id"]))

    for bucket, bs in sorted(by.items()):
        bs.sort(key=lambda b: b["batch_id"])
        lines = [f"# Resumos por lote — {bucket}", "",
                 f"Lotes: {len(bs)} — arquivos: {sum(len(b['files']) for b in bs)}", ""]
        for b in bs:
            lines += [f"## {b['batch_id']}", "",
                      f"- Modelo: `{b['model']}` — tempo: {b['elapsed_s']}s — "
                      f"tokens: {b['usage'].get('prompt_tokens','')}/{b['usage'].get('completion_tokens','')}",
                      f"- Arquivos ({len(b['files'])}): " + "; ".join(f"`{x}`" for x in b["files"]),
                      "", b["summary"].strip(), ""]
        with open(os.path.join(OUT, f"{bucket}.md"), "w") as fh:
            fh.write("\n".join(lines))
        print(f"{bucket}: {len(bs)} batches, {sum(len(b['files']) for b in bs)} files")

    print("wrote batches_index.csv and summaries_by_bucket/")


if __name__ == "__main__":
    main()