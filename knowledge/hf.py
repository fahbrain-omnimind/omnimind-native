# SPDX-License-Identifier: Apache-2.0
"""Public HuggingFace parquet search via DuckDB httpfs (zero local downloads)."""
from __future__ import annotations

import os
from collections.abc import Sequence
from typing import Any

from huggingface_hub import HfApi

from . import hf_auth, parquet

AUTHOR = os.environ.get("OMNI_KNOWLEDGE_AUTHOR", "fabricioslv")
READ_ONLY = parquet.READ_ONLY
FORBIDDEN = parquet.FORBIDDEN
terms = parquet.terms


def _api() -> HfApi:
    # HF_TOKEN/HUGGING_FACE_HUB_TOKEN first, then a 0600 cache token. The
    # token is never printed, logged, or included in returned JSON.
    return HfApi(token=hf_auth.resolve_hf_token())


def catalog(
    author: str = AUTHOR,
    search: str | None = None,
    include_private: bool = False,
    limit: int = 100,
) -> dict[str, Any]:
    api = _api()
    ds = list(api.list_datasets(author=author, limit=1000))
    if search:
        s = search.lower()
        ds = [d for d in ds if s in d.id.lower()]
    items = [
        {
            "id": d.id,
            "private": bool(d.private),
            "downloads": int(getattr(d, "downloads", 0) or 0),
            "last_modified": str(getattr(d, "lastModified", "") or ""),
        }
        for d in ds
        if include_private or not d.private
    ]
    items.sort(key=lambda x: x["id"])
    return {
        "author": author,
        "total": len(items),
        "datasets": items[: max(0, limit)],
        "truncated": len(items) > max(0, limit),
    }


def _parquet_files(repo: str, revision: str = "main", limit: int = 50) -> list[str]:
    api = _api()
    files = api.list_repo_files(repo, repo_type="dataset", revision=revision)
    return [f for f in files if f.lower().endswith(".parquet")][: max(0, limit)]


def _uri(repo: str, path: str, revision: str = "main") -> str:
    return f"https://huggingface.co/datasets/{repo}/resolve/{revision}/{path.lstrip('/')}"


def schema(
    repo: str,
    file: str | None = None,
    revision: str = "main",
) -> dict[str, Any]:
    files = _parquet_files(repo, revision, limit=1) if file is None else [file]
    if not files:
        return {"repo": repo, "revision": revision, "error": "no parquet files found"}
    uris = [_uri(repo, f, revision) for f in files]
    info = parquet.schema(uris)
    if info.get("error"):
        return {
            "repo": repo,
            "revision": revision,
            "file": files[0],
            "error": info["error"],
        }
    return {
        "repo": repo,
        "revision": revision,
        "file": files[0],
        "columns": info["columns"],
    }


def search_dataset(
    repo: str,
    query: str,
    k: int = 5,
    revision: str = "main",
    files: Sequence[str] | None = None,
    text_cols: Sequence[str] | None = None,
) -> dict[str, Any]:
    files = list(files or _parquet_files(repo, revision, limit=20))
    if not files:
        return {"repo": repo, "revision": revision, "error": "no parquet files found", "hits": []}
    uris = [_uri(repo, f, revision) for f in files]
    try:
        result = parquet.search_files(uris, query, k=k, text_cols=text_cols)
    except Exception as exc:  # noqa: BLE001
        result = {"error": str(exc), "hits": []}
    if result.get("error") and len(uris) > 1:
        # Heterogeneous HF repos (e.g. omnimind-crossdomain-parquets) may contain
        # empty-schema or differing-schema parquets; fall back to per-file queries.
        agg_hits: list[dict[str, Any]] = []
        used_files: list[str] = []
        text_columns: list[str] = []
        last_err: str | None = None
        for uri in uris:
            try:
                sub = parquet.search_files([uri], query, k=k, text_cols=text_cols)
            except Exception as exc:  # noqa: BLE001
                last_err = str(exc)
                continue
            if sub.get("error"):
                last_err = str(sub["error"])
                continue
            used_files.extend(sub.get("files") or [uri])
            for col in sub.get("text_columns") or []:
                if col not in text_columns:
                    text_columns.append(col)
            agg_hits.extend(sub.get("hits") or [])
        if used_files or agg_hits:
            agg_hits.sort(key=lambda h: float(h.get("score") or 0.0), reverse=True)
            result = {
                "hits": agg_hits[: max(0, k)],
                "files": used_files,
                "text_columns": text_columns,
                "note": f"partial_per_file_fallback (skipped_error: {last_err})" if last_err else "per_file_fallback",
            }
    if result.get("error"):
        return {
            "repo": repo,
            "revision": revision,
            "error": result["error"],
            "hits": [],
        }

    marker = f"/resolve/{revision}/"
    base = f"https://huggingface.co/datasets/{repo}/resolve/{revision}/"
    hits: list[dict[str, Any]] = []
    for h in result.get("hits", []):
        file_name = h.get("_file")
        rel = None
        if isinstance(file_name, str):
            rel = file_name.split(marker, 1)[1] if marker in file_name else file_name
        hit = {k: v for k, v in h.items() if k not in {"_file", "_row", "url"}}
        hit["_file"] = rel
        hit["_row"] = h.get("_row")
        hit["_score"] = h.get("_score")
        hit["url"] = f"{base}{rel.lstrip('/')}" if rel else base
        hits.append(hit)

    return {
        "repo": repo,
        "revision": revision,
        "files_used": result.get("files_used", len(uris)),
        "text_columns": result.get("text_columns", []),
        "terms": result.get("terms", []),
        "hits": hits,
        "hit_count": len(hits),
        "note": result.get("note"),
    }


def query_dataset(
    repo: str,
    sql: str,
    max_rows: int = 100,
    revision: str = "main",
) -> dict[str, Any]:
    # The SQL must contain the target dataset's resolve URL; other HF dataset
    # URLs are rejected so a single call cannot fan out to other repos.
    uris = [_uri(repo, "__probe__", revision)]
    try:
        return parquet.query_sql(
            uris,
            sql,
            max_rows=max_rows,
            require_repo=repo,
        )
    except Exception as exc:  # noqa: BLE001
        return {"repo": repo, "error": str(exc)}