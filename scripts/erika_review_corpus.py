#!/usr/bin/env python3
"""Revisão de código/literatura pela Erika (modelo local, contexto ~90k).

Lê arquivos texto, corta em chunks e envia ao servidor Erika (:8098) com um
prompt de revisão técnica/epistemológica. Grava JSONL + Markdown por fonte.
Não usa Qdrant; não importa dados do i5; é só leitura e escrita local.

Uso:
  scripts/erika_review_corpus.py --out /content/erika_review/batch1 \
      --max-chunks 12 --chunk-chars 100000 ARQUIVO_OU_DIR [...]
"""
from __future__ import annotations

import argparse
import fnmatch
import json
import os
import sys
import time
import urllib.request
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

from path_safety import (  # noqa: E402
    DEFAULT_READ_ROOTS,
    DEFAULT_WRITE_ROOTS,
    UnsafePathError,
    read_regular_text,
    safe_input_path,
    safe_output_path,
    safe_directory_path,
)

API = os.environ.get("ERIKA_REVIEW_URL", "http://127.0.0.1:8098/v1/chat/completions")
MODEL = os.environ.get("ERIKA_REVIEW_MODEL", "erika-27b")
REVIEW_WRITE_ROOTS = (*DEFAULT_READ_ROOTS, *DEFAULT_WRITE_ROOTS)
SYSTEM = (
    "Você é a revisora técnica e literária do OmniMind. Leia o trecho com "
    "atenção e produza uma revisão útil: (1) fatos/claims e a evidência "
    "presente; (2) erros de linguagem, terminologia e tradução; (3) "
    "incoerências com o runtime nativo (Rust, SQLite+Parquet, Dodecatíade lê "
    "a máquina, sem Qdrant, sem baseline do i5); (4) correções concretas. "
    "Não invente dados; se algo não estiver no texto, escreva NÃO LOCALIZADO. "
    "Responda em português, em até 600 palavras."
)
EXTS = {".md", ".txt", ".rs", ".py", ".toml", ".yaml", ".yml", ".json", ".sql"}


def files_from(paths: list[str]) -> list[Path]:
    out: list[Path] = []
    for p in paths:
        path = Path(p)
        if path.is_dir():
            # S8707: só entra o que resolve dentro das raízes permitidas
            # (cwd, /tmp, /tmp/data, /proc/omnimind); caminho forjado é
            # recusado em vez de lido.
            try:
                safe = safe_directory_path(path)
            except UnsafePathError as exc:
                print(f"SKIP {p}: {exc}", file=sys.stderr)
                continue
            for f in sorted(safe.rglob("*")):
                if f.is_file() and f.suffix.lower() in EXTS:
                    out.append(f)
        elif path.is_file():
            # S8707: valida contra raízes permitidas antes de qualquer acesso.
            try:
                out.append(safe_input_path(path))
            except (UnsafePathError, FileNotFoundError) as exc:
                print(f"SKIP {p}: {exc}", file=sys.stderr)
    return out


def chunks(text: str, size: int) -> list[str]:
    if len(text) <= size:
        return [text]
    parts = []
    start = 0
    while start < len(text):
        end = min(len(text), start + size)
        parts.append(text[start:end])
        start = end - 2000 if end < len(text) else end
    return parts


def ask(source: str, idx: int, total: int, text: str, timeout: int) -> str:
    user = f"Fonte: {source} (chunk {idx}/{total})\n\n{text}"
    payload = {
        "model": MODEL,
        "messages": [
            {"role": "system", "content": SYSTEM},
            {"role": "user", "content": user},
        ],
        "max_tokens": 700,
        "temperature": 0.2,
    }
    req = urllib.request.Request(
        API,
        data=json.dumps(payload).encode(),
        headers={"Content-Type": "application/json"},
    )
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        data = json.loads(resp.read().decode())
    return (data.get("choices") or [{}])[0].get("message", {}).get("content") or ""


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--max-chunks", type=int, default=0)
    ap.add_argument("--skip-chunks", type=int, default=0)
    ap.add_argument("--chunk-chars", type=int, default=100_000)
    ap.add_argument("--timeout", type=int, default=600)
    ap.add_argument(
        "--exclude",
        action="append",
        default=[],
        help="glob ou substring de caminho a ignorar (repetível)",
    )
    ap.add_argument(
        "--max-file-bytes",
        type=int,
        default=0,
        help="ignora arquivos maiores que este tamanho (0 = sem limite)",
    )
    ap.add_argument("paths", nargs="+")
    args = ap.parse_args()

    outdir = Path(args.out)
    # S8707: destino validado contra raízes permitidas antes de abrir/escrever.
    try:
        outdir = safe_output_path(outdir)
    except UnsafePathError as exc:
        print(f"erro: --out fora das raízes permitidas ou inseguro: {exc}", file=sys.stderr)
        return 2
    outdir.mkdir(parents=True, exist_ok=True)
    jsonl = outdir / "reviews.jsonl"
    md = outdir / "reviews.md"
    # S8707: criamos o diretório de saída já validado (safe_output_path criou
    # o pai com 0700 ou aceitou o existente).
    files = files_from(args.paths)
    if args.exclude:
        files = [
            f
            for f in files
            if not any(
                fnmatch.fnmatch(str(f), pat) or pat in str(f)
                for pat in args.exclude
            )
        ]
    if args.max_file_bytes > 0:
        kept: list[Path] = []
        for f in files:
            try:
                size = f.stat().st_size
            except OSError as exc:
                print(f"SKIP {f}: {exc}", file=sys.stderr)
                continue
            if size > args.max_file_bytes:
                print(
                    f"SKIP {f}: {size} bytes > max-file-bytes "
                    f"{args.max_file_bytes}",
                    file=sys.stderr,
                )
                continue
            kept.append(f)
        files = kept
    if not files:
        print("nenhum arquivo de texto encontrado", file=sys.stderr)
        return 2

    done = 0
    skipped = 0
    # S8707: os JSONL/Markdown de saída já foram validados como diretório
    # (safe_output_path) acima; o append usa o caminho resolvido.
    with jsonl.open("a", encoding="utf-8") as jf, md.open("a", encoding="utf-8") as mf:
        for f in files:
            try:
                text = read_regular_text(f, REVIEW_WRITE_ROOTS)
            except (UnsafePathError, OSError) as exc:
                print(f"SKIP {f}: {exc}", file=sys.stderr)
                continue
            parts = chunks(text, args.chunk_chars)
            for i, part in enumerate(parts, 1):
                if skipped < args.skip_chunks:
                    skipped += 1
                    continue
                if args.max_chunks and done >= args.max_chunks:
                    print(f"limite de {args.max_chunks} chunks atingido")
                    return 0
                t0 = time.time()
                try:
                    review = ask(str(f), i, len(parts), part, args.timeout)
                except Exception as exc:  # noqa: BLE001
                    print(f"ERROR {f} chunk {i}: {exc}", file=sys.stderr)
                    continue
                rec = {
                    "source": str(f),
                    "chunk": i,
                    "chunks": len(parts),
                    "chars": len(part),
                    "elapsed_s": round(time.time() - t0, 2),
                    "review": review,
                }
                jf.write(json.dumps(rec, ensure_ascii=False) + "\n")
                jf.flush()
                mf.write(f"\n## {f} — chunk {i}/{len(parts)}\n\n{review}\n")
                mf.flush()
                done += 1
                print(f"[{done}] {f} chunk {i}/{len(parts)} ({len(part)} chars, {rec['elapsed_s']}s)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())