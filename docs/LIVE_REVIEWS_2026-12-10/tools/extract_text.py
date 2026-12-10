#!/usr/bin/env python3
"""Regenerate /tmp intermediates: text from Parquet stores and DOCX books.

These are intermediate extractions (not deliverables). The review outputs contain
only summaries/metadata, never this raw text.
"""
import csv, os, zipfile, re, html
import pyarrow.parquet as pq

BASE = "/content/omnimind-native/docs/LIVE_REVIEWS_2026-12-10"
LIVE = "/content/omnimind-kilombo-sovereign-live"
PQ_OUT = "/tmp/parquet_text"
DOCX_OUT = "/tmp/docx_text"


def extract_parquet():
    os.makedirs(PQ_OUT, exist_ok=True)
    rows = [r for r in csv.DictReader(open(os.path.join(BASE, "index_binary_scan.csv")))
            if r["actual_type"] == "parquet"]
    n = 0
    for r in rows:
        p = os.path.join(LIVE, r["relpath"])
        try:
            content = pq.read_table(p, columns=["content"]).column("content").to_pylist()
            text = "\n".join("" if x is None else str(x) for x in content)
            out = os.path.join(PQ_OUT, os.path.basename(r["relpath"]).replace(".md", ".txt"))
            open(out, "w", encoding="utf-8").write(text)
            n += 1
        except Exception as e:
            print("parquet err", r["relpath"], e)
    print(f"parquet: {n}/{len(rows)}")


def extract_docx():
    os.makedirs(DOCX_OUT, exist_ok=True)
    rows = [r for r in csv.DictReader(open(os.path.join(BASE, "index_corpus.csv")))
            if r["ext"] == "docx"]
    n = 0
    for r in rows:
        p = os.path.join(LIVE, r["relpath"])
        try:
            with zipfile.ZipFile(p) as z:
                xml = z.read("word/document.xml").decode("utf-8", errors="ignore")
            xml = xml.replace("</w:p>", "\n")
            text = re.sub(r"<w:tab[^>]*/>", "\t", xml)
            text = re.sub(r"<w:br[^>]*/>", "\n", text)
            text = re.sub(r"<[^>]+>", "", text)
            text = html.unescape(text)
            out = os.path.join(DOCX_OUT, os.path.basename(r["relpath"]).replace(".docx", ".txt"))
            open(out, "w", encoding="utf-8").write(text)
            n += 1
        except Exception as e:
            print("docx err", r["relpath"], e)
    print(f"docx: {n}/{len(rows)}")


if __name__ == "__main__":
    extract_parquet()
    extract_docx()