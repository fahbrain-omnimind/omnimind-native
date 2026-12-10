#!/usr/bin/env python3
"""Download a small, math-focused subset of the OmniMind Hugging Face repos.

Defaults intentionally avoid the 15 GB acervo tarballs:
- nano parquet: all small files (FAISS/chunks/syntheses);
- neuro-system-engineering-mathematics: files matching math/graph/processed
  keywords (~152 MB);
- omnimind-acervo-livros: only the SQLite manifest (catalog metadata).

Data is written outside the repo (default /tmp/data/avmm/hg-public). It is
local/private; never commit or publish it. Requires HF_TOKEN for private
repos. Exit 0 on success, 1 on API/network error, 2 usage/IO error.
"""
from __future__ import annotations

import argparse
import json
import os
import sys
import urllib.parse
import urllib.request
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

REPOS = {
    "fabricioslv/omnimind-neuro-nano-01-12-parquets": "all",
    "fabricioslv/neuro-system-engineering-mathematics": "math",
    "fabricioslv/omnimind-acervo-livros": "manifest",
}
MATH_KEYWORDS = (
    "math",
    "matematic",
    "calculus",
    "kreyszig",
    "kaplan",
    "graph_math",
    "graphs_rich",
    "manuscripts",
    "processed",
)


def _api(url: str, token: str) -> list | dict:
    req = urllib.request.Request(
        url,
        headers={"Authorization": f"Bearer {token}", "Accept": "application/json"},
    )
    with urllib.request.urlopen(req, timeout=120) as response:
        return json.loads(response.read().decode())


def _download(url: str, dest: Path, token: str) -> int:
    dest.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    if dest.exists() and dest.stat().st_size > 0:
        return dest.stat().st_size
    req = urllib.request.Request(
        url,
        headers={"Authorization": f"Bearer {token}"} if token else {},
    )
    with urllib.request.urlopen(req, timeout=600) as response, open(dest, "wb") as handle:
        while True:
            chunk = response.read(1024 * 1024)
            if not chunk:
                break
            handle.write(chunk)
    dest.chmod(0o600)
    return dest.stat().st_size


def _select(repo: str, mode: str, entries: list[dict]) -> list[dict]:
    files = [entry for entry in entries if entry.get("type") == "file"]
    if mode == "all":
        return files
    if mode == "manifest":
        return [entry for entry in files if entry.get("path") == "acervo_livros_manifest.sqlite"]
    if mode == "math":
        return [
            entry
            for entry in files
            if any(k in (entry.get("path") or "").lower() for k in MATH_KEYWORDS)
        ]
    raise ValueError(f"unknown mode: {mode}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=None)
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--token-env", default="HF_TOKEN")
    args = parser.parse_args(argv)

    token = os.environ.get(args.token_env, "").strip()
    if not token:
        print(f"ERRO: {args.token_env} ausente", file=sys.stderr)
        return 2
    out = args.out or (Path("/tmp/data/avmm/hg-public"))
    total = 0
    for repo, mode in REPOS.items():
        try:
            entries = _api(
                f"https://huggingface.co/api/datasets/{repo}/tree/main?recursive=true",
                token,
            )
            if not isinstance(entries, list):
                print(f"ERRO {repo}: resposta inesperada da API", file=sys.stderr)
                return 1
            selected = _select(repo, mode, entries)
        except Exception as exc:
            print(f"ERRO {repo}: {type(exc).__name__}: {exc}", file=sys.stderr)
            return 1
        print(f"\n{repo} ({mode}): {len(selected)} file(s)")
        for entry in selected:
            size = int(entry.get("size") or 0)
            total += size
            dest = out / repo / entry["path"]
            print(f"  {size:>12}  {entry['path']}")
            if not args.dry_run:
                try:
                    actual = _download(
                        f"https://huggingface.co/datasets/{repo}/resolve/main/{urllib.parse.quote(entry['path'], safe='/')}",
                        dest,
                        token,
                    )
                    print(f"           -> {actual}")
                except Exception as exc:
                    print(f"           ERRO: {type(exc).__name__}: {exc}", file=sys.stderr)
                    return 1
    print(f"\ntotal selecionado: {total} bytes ({total / 1e9:.2f} GB)")
    if args.dry_run:
        print("dry-run: nada foi baixado")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
