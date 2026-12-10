# SPDX-License-Identifier: CC-BY-NC-ND-4.0
"""Parquet search helper for public HF datasets and local files.

DuckDB reads Parquet over HTTPS with httpfs using HTTP range requests, so a
dataset is not downloaded locally. Local paths are read directly. All queries
are read-only SELECTs; this module never writes to the source.
"""
from __future__ import annotations

import re
from typing import Any, Sequence

import duckdb

READ_ONLY = re.compile(r"^\s*(SELECT|WITH|DESCRIBE|SHOW|SUMMARIZE)\b", re.I)
FORBIDDEN = re.compile(
    r"\b(INSERT|UPDATE|DELETE|DROP|ALTER|CREATE|TRUNCATE|ATTACH|INSTALL|LOAD|COPY|SET|PRAGMA)\b",
    re.I,
)
TERM_RE = re.compile(r"[0-9A-Za-z_À-ÿ]+", re.UNICODE)


def terms(query: str, max_terms: int = 5) -> list[str]:
    """Extract up to `max_terms` alphanumeric terms (length >= 3)."""
    out: list[str] = []
    for raw in TERM_RE.findall(query or ""):
        term = raw.lower()
        if len(term) < 3 or term in out:
            continue
        out.append(term)
        if len(out) >= max_terms:
            break
    return out


def _quote(value: str) -> str:
    return "'" + str(value).replace("'", "''") + "'"


def _uri_list(uris: Sequence[str]) -> str:
    return "[" + ", ".join(_quote(u) for u in uris) + "]"


def _is_http(uri: str) -> bool:
    return uri.startswith(("http://", "https://"))


def _escape_like(term: str) -> str:
    return (
        term.replace("\\", "\\\\")
        .replace("%", "\\%")
        .replace("_", "\\_")
    )


def _like(term: str) -> str:
    return f"%{_escape_like(term)}%"


like_pattern = _like


def _connect(remote: bool) -> duckdb.DuckDBPyConnection:
    con = duckdb.connect()
    if remote:
        con.execute("INSTALL httpfs; LOAD httpfs;")
    return con


def schema(uris: Sequence[str]) -> dict[str, Any]:
    """Return column names/types for the first Parquet file(s)."""
    clean = [u for u in uris if u]
    if not clean:
        return {"columns": [], "error": "no parquet files"}
    con = _connect(any(_is_http(u) for u in clean))
    try:
        try:
            desc = con.execute(
                f"DESCRIBE SELECT * FROM read_parquet({_uri_list(clean)}, union_by_name=true)"
            ).fetchall()
        except Exception:
            # Fallback for DuckDB builds without union_by_name on DESCRIBE.
            desc = con.execute(
                f"DESCRIBE SELECT * FROM read_parquet({_quote(clean[0])})"
            ).fetchall()
        return {"columns": [{"name": c[0], "type": c[1]} for c in desc]}
    except Exception as exc:  # noqa: BLE001
        return {"columns": [], "error": str(exc)}
    finally:
        con.close()


def _text_columns(types: dict[str, str], wanted: Sequence[str] | None) -> list[str]:
    if wanted:
        return [c for c in wanted if c in types]
    return [
        c
        for c, t in types.items()
        if any(token in t.upper() for token in ("VARCHAR", "STRING", "TEXT"))
    ][:4]


def _build_where(terms_: Sequence[str], columns: Sequence[str]) -> tuple[str, list[Any]]:
    conditions: list[str] = []
    params: list[Any] = []
    for term in terms_:
        for col in columns:
            conditions.append(f"COALESCE(CAST(\"{col}\" AS VARCHAR), '') LIKE ? ESCAPE '\\'")
            params.append(like_pattern(term))
    return "(" + " OR ".join(conditions) + ")", params


def _score_expr(
    terms_: Sequence[str], columns: Sequence[str]
) -> tuple[str, list[Any]]:
    scores: list[str] = []
    params: list[Any] = []
    for term in terms_:
        per_col: list[str] = []
        for col in columns:
            per_col.append(
                f"CASE WHEN COALESCE(CAST(\"{col}\" AS VARCHAR), '') LIKE ? ESCAPE '\\' THEN 1 ELSE 0 END"
            )
            params.append(like_pattern(term))
        scores.append("LEAST(1, " + " + ".join(per_col) + ")")
    return " + ".join(scores), params


def search_files(
    uris: Sequence[str],
    query: str,
    k: int = 5,
    text_cols: Sequence[str] | None = None,
) -> dict[str, Any]:
    """Search Parquet files (HTTP(S) or local) with a read-only SQL query.

    Returns hits with the row fields plus `_score`, `_file` (as reported by
    DuckDB; HTTP URLs for remote inputs) and `_row` (file_row_number).
    """
    clean = [u for u in uris if u]
    if not clean:
        raise ValueError("no parquet files")
    k = max(1, min(int(k), 200))
    terms_ = terms(query)
    if not terms_:
        raise ValueError("empty query terms")

    con = _connect(any(_is_http(u) for u in clean))
    try:
        try:
            desc = con.execute(
                f"DESCRIBE SELECT * FROM read_parquet({_uri_list(clean)}, union_by_name=true)"
            ).fetchall()
        except Exception:
            desc = con.execute(
                f"DESCRIBE SELECT * FROM read_parquet({_quote(clean[0])})"
            ).fetchall()
        types = {c[0]: c[1] for c in desc}
        chosen = _text_columns(types, text_cols)
        if not chosen:
            return {
                "error": f"no text columns; columns={list(types)[:20]}",
                "hits": [],
                "files_used": len(clean),
                "text_columns": [],
                "terms": terms_,
            }

        score_sql, score_params = _score_expr(terms_, chosen)
        where_sql, where_params = _build_where(terms_, chosen)
        params = score_params + where_params
        proj = ", ".join(f'"{c}"' for c in chosen)
        base = f"FROM read_parquet({_uri_list(clean)}, union_by_name=true"

        attempts = [
            (
                f"SELECT {score_sql} AS _score, {proj}, filename, file_row_number "
                f"{base}, filename=true, file_row_number=true) "
                f"WHERE {where_sql} ORDER BY _score DESC LIMIT {k}",
                True,
            ),
            (
                f"SELECT {score_sql} AS _score, {proj} {base}) "
                f"WHERE {where_sql} ORDER BY _score DESC LIMIT {k}",
                False,
            ),
        ]
        last_exc: Exception | None = None
        for sql, with_location in attempts:
            try:
                cur = con.execute(sql, params)
                cols = [d[0] for d in cur.description] if cur.description else []
                raw = cur.fetchall()
                hits: list[dict[str, Any]] = []
                for row in raw:
                    d = dict(zip(cols, row))
                    score = d.pop("_score", 0)
                    file_name = d.pop("filename", None)
                    row_number = d.pop("file_row_number", None)
                    url = file_name if isinstance(file_name, str) and _is_http(file_name) else None
                    hits.append(
                        {
                            **d,
                            "_score": score,
                            "_file": file_name,
                            "_row": row_number,
                            "url": url,
                        }
                    )
                return {
                    "files_used": len(clean),
                    "text_columns": chosen,
                    "terms": terms_,
                    "hits": hits,
                    "hit_count": len(hits),
                    "note": None if with_location else "filename/file_row_number unavailable",
                }
            except Exception as exc:  # noqa: BLE001
                last_exc = exc
                if with_location:
                    # Retry once without location columns (older DuckDB builds).
                    continue
                break
        raise RuntimeError(f"parquet query failed: {last_exc}") from last_exc
    finally:
        con.close()


def query_sql(
    uris: Sequence[str],
    sql: str,
    max_rows: int = 100,
    require_repo: str | None = None,
) -> dict[str, Any]:
    """Run a read-only SQL query over Parquet URIs (validation helpers only)."""
    clean = (sql or "").strip().rstrip(";")
    if not READ_ONLY.match(clean):
        raise ValueError("only SELECT/WITH/DESCRIBE/SHOW/SUMMARIZE queries are allowed")
    if FORBIDDEN.search(clean):
        raise ValueError("write/control statement blocked (read-only policy)")
    if require_repo:
        marker = f"huggingface.co/datasets/{require_repo}/resolve"
        if marker not in clean:
            raise ValueError(f"SQL must read via {marker}/...")
        other = set(
            re.findall(r"https?://huggingface\.co/datasets/[^\s'\")]+", clean)
        )
        allowed = {u for u in other if marker in u}
        if other and not allowed:
            raise ValueError("SQL may only read the target dataset")
    con = _connect(any(_is_http(u) for u in uris))
    try:
        cur = con.execute(clean)
        cols = [d[0] for d in cur.description] if cur.description else []
        rows = cur.fetchmany(max_rows)
        return {"columns": cols, "row_count": len(rows), "rows": [list(r) for r in rows]}
    finally:
        con.close()