# SPDX-License-Identifier: CC-BY-NC-ND-4.0
"""Cross-source search: public HF parquet + local docs/logs/DBs/archives.

Read-only by construction: HF queries are SELECTs over resolve URLs, local
files are read, SQLite is opened with mode=ro, archives are streamed.
"""
from __future__ import annotations

import json
import os
import time
from typing import Any, Sequence

from . import hf, local

PREFERENCE = (
    "dodecatiad",
    "evidence",
    "engines-port",
    "public-base",
    "neuro-bio",
)


def _default_repos(include_private: bool = False) -> list[str]:
    env = os.environ.get("OMNI_KNOWLEDGE_HF_REPOS")
    if env:
        return [p.strip() for p in env.split(",") if p.strip()]
    try:
        catalog = hf.catalog(
            author=hf.AUTHOR,
            include_private=include_private,
            limit=200,
        )
    except Exception:  # noqa: BLE001
        return []
    def key(item: dict[str, Any]) -> tuple[int, int]:
        idl = item["id"].lower()
        return (
            sum(1 for token in PREFERENCE if token in idl),
            -int(item.get("downloads") or 0),
        )
    items = sorted(catalog.get("datasets", []), key=key, reverse=True)
    return [item["id"] for item in items[:3]]


def _json_excerpt(row: dict[str, Any], limit: int = 700) -> str:
    try:
        text = json.dumps(row, ensure_ascii=False, default=str)
    except Exception:  # noqa: BLE001
        text = str(row)
    return text[:limit]


def _normalize_hf(hit: dict[str, Any], repo: str) -> dict[str, Any]:
    row = {k: v for k, v in hit.items() if not k.startswith("_")}
    excerpt = None
    for key in ("text", "content", "excerpt", "prompt", "answer", "question", "description"):
        value = hit.get(key)
        if isinstance(value, str):
            excerpt = value
            break
    if excerpt is None:
        excerpt = _json_excerpt(row)
    location = f"{repo}::{hit.get('_file') or '?'}"
    if hit.get("_row") is not None:
        location += f"#row {hit['_row']}"
    return {
        "source": "hf",
        "repo": repo,
        "location": location,
        "score": hit.get("_score"),
        "excerpt": (excerpt or "")[:700],
        "url": hit.get("url"),
        "file": hit.get("_file"),
        "row": hit.get("_row"),
        "row_data": row,
    }


def _dedupe(hits: Sequence[dict[str, Any]]) -> list[dict[str, Any]]:
    seen: set[tuple[str, str]] = set()
    out: list[dict[str, Any]] = []
    for hit in hits:
        key = (hit.get("source", ""), hit.get("location", ""))
        if key in seen:
            continue
        seen.add(key)
        out.append(hit)
    return out


def cross_search(
    query: str,
    repos: Sequence[str] | None = None,
    roots: Sequence[str] | None = None,
    archives: Sequence[str] | None = None,
    dbs: Sequence[str] | None = None,
    k_hf: int = 3,
    k_local: int = 5,
    include_private: bool = False,
) -> dict[str, Any]:
    started = time.time()
    terms = local._terms(query)
    if not terms:
        return {"error": "empty query terms", "hits": [], "terms": []}

    if repos is None:
        repos = _default_repos(include_private=include_private)
    repos = list(dict.fromkeys(repos))[:6]

    hf_results: list[dict[str, Any]] = []
    hf_hits: list[dict[str, Any]] = []
    for repo in repos:
        try:
            result = hf.search_dataset(repo, query, k=k_hf)
        except Exception as exc:  # noqa: BLE001
            result = {"repo": repo, "error": str(exc), "hits": []}
        hits = result.get("hits", [])
        hf_results.append(
            {
                "repo": repo,
                "error": result.get("error"),
                "hit_count": len(hits),
                "files_used": result.get("files_used"),
                "text_columns": result.get("text_columns"),
                "note": result.get("note"),
            }
        )
        for hit in hits:
            hf_hits.append(_normalize_hf(hit, repo))

    local_result = local.search_local(
        query,
        roots=roots,
        archives=archives,
        dbs=dbs,
        k=k_local,
    )
    hits = _dedupe(hf_hits + local_result.get("hits", []))
    hits.sort(key=lambda h: (-float(h.get("score") or 0), h.get("source", ""), h.get("location", "")))

    sources: dict[str, int] = {"hf": len(hf_hits)}
    for lane, info in (local_result.get("lanes") or {}).items():
        sources[lane] = int(info.get("hit_count") or 0)

    errors: list[dict[str, Any]] = list(local_result.get("errors", []))
    for result in hf_results:
        if result.get("error"):
            errors.append({"repo": result["repo"], "error": result["error"]})

    return {
        "query": query,
        "terms": terms,
        "repos": repos,
        "roots": local_result.get("roots"),
        "archives": local_result.get("archives"),
        "dbs": local_result.get("dbs"),
        "sources": sources,
        "lanes": {"hf": hf_results, **local_result.get("lanes", {})},
        "hits": hits,
        "hit_count": len(hits),
        "elapsed_s": round(time.time() - started, 2),
        "read_only": True,
        "errors": errors,
    }