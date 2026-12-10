#!/usr/bin/env python3
"""Read-only knowledge search/cross CLI for Erika.

Examples:
    python3 scripts/erika_knowledge_search.py --catalog
    python3 scripts/erika_knowledge_search.py --schema \
        --repo fabricioslv/omnimind-dodecatiad-v3-evidence
    python3 scripts/erika_knowledge_search.py -q "psi sigma repression" --mode local
    python3 scripts/erika_knowledge_search.py -q "dodeca phi" --mode cross --k 3

HF queries use DuckDB httpfs over https://huggingface.co/datasets/... (range
requests, no dataset download). Local queries read text/archives/SQLite/Parquet
with read-only handles. The command never writes to a source.
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from knowledge import cross as knowledge_cross  # noqa: E402
from knowledge import hf as knowledge_hf  # noqa: E402
from knowledge import local as knowledge_local  # noqa: E402


def _build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Read-only knowledge search/cross for Erika.",
    )
    parser.add_argument("-q", "--query", help="search query (terms of 3+ chars)")
    parser.add_argument(
        "--mode",
        choices=("hf", "local", "cross"),
        default="cross",
        help="hf: one dataset; local: roots/archives/DBs/Parquet; cross: both",
    )
    parser.add_argument(
        "-r",
        "--repo",
        action="append",
        default=None,
        help="HF dataset id (repeatable for cross; one for hf)",
    )
    parser.add_argument(
        "--k",
        type=int,
        default=5,
        help="max hits per lane/source (default: 5)",
    )
    parser.add_argument("--k-hf", type=int, default=None, help="cross: HF hits per repo")
    parser.add_argument("--k-local", type=int, default=None, help="cross: local hits per lane")
    parser.add_argument(
        "--roots",
        action="append",
        default=None,
        help="local roots (repeatable; default: curated OmniMind paths)",
    )
    parser.add_argument(
        "--archives",
        action="append",
        default=None,
        help="archive files (repeatable; default: /content and /tmp/omnimind globs)",
    )
    parser.add_argument(
        "--dbs",
        action="append",
        default=None,
        help="SQLite DBs (repeatable; default: runtime DBs)",
    )
    parser.add_argument("--max-files", type=int, default=20000, help="local text file cap")
    parser.add_argument("--max-bytes", type=int, default=2_000_000, help="per-file byte cap")
    parser.add_argument("--max-members", type=int, default=2000, help="archive member cap")
    parser.add_argument(
        "--max-parquet-files",
        type=int,
        default=20,
        help="local Parquet file cap",
    )
    parser.add_argument(
        "--include-private",
        action="store_true",
        help="include private HF datasets in catalog/cross discovery (token required)",
    )
    parser.add_argument("--catalog", action="store_true", help="list public HF datasets")
    parser.add_argument(
        "--schema",
        action="store_true",
        help="show Parquet schema for --repo [--file]",
    )
    parser.add_argument(
        "--format",
        choices=("json", "text"),
        default=None,
        help="output format (default: json, or text when stdout is a TTY)",
    )
    parser.add_argument(
        "--no-color",
        action="store_true",
        help="accepted for compatibility; output has no color",
    )
    return parser


def _print_text(payload: dict[str, Any]) -> None:
    if "error" in payload and "hits" not in payload:
        print(f"ERROR: {payload['error']}")
        return
    print(f"query: {payload.get('query', '')}")
    print(f"terms: {', '.join(payload.get('terms', [])) or '-'}")
    if payload.get("repos"):
        print(f"repos: {', '.join(payload['repos'])}")
    if payload.get("roots"):
        print(f"roots: {', '.join(payload['roots'])}")
    if payload.get("archives"):
        print(f"archives: {', '.join(payload['archives'])}")
    if payload.get("dbs"):
        print(f"dbs: {', '.join(payload['dbs'])}")
    if "sources" in payload:
        print("sources: " + ", ".join(f"{k}={v}" for k, v in payload["sources"].items()))
    hits = payload.get("hits", [])
    print(f"hits: {len(hits)}")
    for index, hit in enumerate(hits, 1):
        score = hit.get("score")
        score_text = f"{score:.3f}" if isinstance(score, (int, float)) else "-"
        print(f"[{index}] score={score_text} {hit.get('source')} {hit.get('location', '')}")
        excerpt = (hit.get("excerpt") or "").replace("\n", " ")
        if excerpt:
            print(f"    {excerpt[:700]}")
        if hit.get("url"):
            print(f"    url: {hit['url']}")
    if payload.get("errors"):
        print("errors:")
        for error in payload["errors"]:
            print(f"  - {error}")
    if payload.get("elapsed_s") is not None:
        print(f"elapsed_s: {payload['elapsed_s']}")


def main(argv: list[str] | None = None) -> int:
    parser = _build_parser()
    args = parser.parse_args(argv)

    if args.catalog and args.schema:
        parser.error("--catalog and --schema are mutually exclusive")
    if args.schema and not args.repo:
        parser.error("--schema requires --repo")
    if not args.catalog and not args.schema and not args.query:
        parser.error("--query is required (or use --catalog/--schema)")

    k_hf = args.k_hf if args.k_hf is not None else args.k
    k_local = args.k_local if args.k_local is not None else args.k

    try:
        if args.catalog:
            payload: dict[str, Any] = knowledge_hf.catalog(
                include_private=args.include_private,
                limit=200,
            )
        elif args.schema:
            payload = knowledge_hf.schema(
                repo=args.repo[0] if args.repo else "",
                revision="main",
            )
        elif args.mode == "hf":
            if not args.repo:
                parser.error("--mode hf requires --repo")
            if len(args.repo) > 1:
                parser.error("--mode hf accepts one --repo; use --mode cross for many")
            payload = knowledge_hf.search_dataset(
                args.repo[0],
                args.query or "",
                k=k_hf,
            )
        elif args.mode == "local":
            payload = knowledge_local.search_local(
                args.query or "",
                roots=args.roots,
                archives=args.archives,
                dbs=args.dbs,
                k=args.k,
                max_files=args.max_files,
                max_bytes=args.max_bytes,
                max_members=args.max_members,
                max_parquet_files=args.max_parquet_files,
            )
        else:
            payload = knowledge_cross.cross_search(
                args.query or "",
                repos=args.repo,
                roots=args.roots,
                archives=args.archives,
                dbs=args.dbs,
                k_hf=k_hf,
                k_local=k_local,
                include_private=args.include_private,
            )
    except Exception as exc:  # noqa: BLE001
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1

    if args.format is None:
        args.format = "text" if sys.stdout.isatty() else "json"
    if args.format == "text":
        _print_text(payload)
    else:
        print(json.dumps(payload, ensure_ascii=False, indent=2, default=str))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())