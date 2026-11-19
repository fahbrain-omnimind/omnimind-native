#!/usr/bin/env python3
"""
OmniMind HF Parquet + DuckDB + Ternary Vector Search MCP Server & CLI.
Scans all *.parquet files under /content/hf_data (or OMNIMIND_HF_DATA_DIR).

Usage:
  - As MCP stdio server: python3 omnimind_hf_mcp.py
  - As CLI:              python3 omnimind_hf_mcp.py --cli-list
                         python3 omnimind_hf_mcp.py --cli-search "neutrosophic" --limit 5
"""
import argparse
import glob
import json
import os
from pathlib import Path
from typing import Any

import duckdb
import numpy as np
import pyarrow.parquet as pq

try:
    import omnimind_native
    _HAS_NATIVE = True
except ImportError:
    _HAS_NATIVE = False

HF_DATA_DIR = Path(os.environ.get("OMNIMIND_HF_DATA_DIR", "/content/hf_data"))


def _list_parquets() -> list[dict[str, Any]]:
    files = sorted(glob.glob(str(HF_DATA_DIR / "**" / "*.parquet"), recursive=True))
    out = []
    for f in files:
        p = Path(f)
        out.append({
            "rel_path": str(p.relative_to(HF_DATA_DIR)),
            "abs_path": str(p),
            "size_mb": round(p.stat().st_size / (1024 * 1024), 2),
        })
    return out


def _duckdb_query(sql: str, limit: int = 20) -> list[dict[str, Any]]:
    con = duckdb.connect(database=":memory:")
    # Safety: allow read-only SELECT/WITH/DESCRIBE/SHOW only
    head = sql.strip().split(None, 1)[0].upper() if sql.strip() else ""
    if head not in {"SELECT", "WITH", "DESCRIBE", "SHOW", "PRAGMA"}:
        raise ValueError(f"Only read-only SQL allowed, got: {head}")
    cur = con.execute(sql)
    cols = [d[0] for d in cur.description] if cur.description else []
    rows = cur.fetchmany(limit)
    results = []
    for r in rows:
        item = {}
        for c, v in zip(cols, r):
            if isinstance(v, (list, np.ndarray)) and len(v) > 16:
                item[c] = f"<vector len={len(v)}>"
            else:
                item[c] = v
        results.append(item)
    con.close()
    return results


def _keyword_search(query: str, glob_pattern: str = "**/*.parquet", limit: int = 10) -> list[dict[str, Any]]:
    target = str(HF_DATA_DIR / glob_pattern)
    matched_files = sorted(glob.glob(target, recursive=True))
    if not matched_files:
        return []
    con = duckdb.connect(database=":memory:")
    hits: list[dict[str, Any]] = []
    q_lower = query.lower()
    for f in matched_files:
        if len(hits) >= limit:
            break
        try:
            schema = pq.read_schema(f)
            str_cols = [field.name for field in schema if str(field.type) in ("string", "large_string", "utf8")]
            if not str_cols:
                continue
            where = " OR ".join(f"lower(CAST(\"{c}\" AS VARCHAR)) LIKE ?" for c in str_cols)
            params = [f"%{q_lower}%"] * len(str_cols)
            sel_cols = ", ".join(f"\"{c}\"" for c in str_cols[:4])
            sql = f"SELECT {sel_cols} FROM read_parquet(?) WHERE {where} LIMIT ?"
            rows = con.execute(sql, [f, *params, limit - len(hits)]).fetchall()
            for r in rows:
                hits.append({
                    "file": str(Path(f).relative_to(HF_DATA_DIR)),
                    "fields": {c: (str(v)[:300] if v is not None else None) for c, v in zip(str_cols[:4], r)},
                })
        except Exception:
            continue
    con.close()
    return hits


def _vector_search(parquet_rel_path: str, query_vec: list[float], top_k: int = 5, prefilter_k: int = 100) -> list[dict[str, Any]]:
    p = HF_DATA_DIR / parquet_rel_path
    if not p.exists():
        raise FileNotFoundError(f"Parquet not found: {p}")
    tbl = pq.read_table(p)
    vec_col = next((c for c in ["vector", "embedding", "embeddings"] if c in tbl.column_names), None)
    if vec_col is None:
        raise ValueError(f"No vector/embedding column in {tbl.column_names}")

    vecs = np.vstack(tbl[vec_col].to_numpy(zero_copy_only=False)).astype(np.float32)
    n, dim = vecs.shape
    if len(query_vec) != dim:
        raise ValueError(f"Query dim {len(query_vec)} != corpus dim {dim}")

    q_np = np.asarray(query_vec, dtype=np.float32)
    if _HAS_NATIVE and n > 200:
        idx = omnimind_native.TernaryIndex(vecs.ravel().tolist(), dim, threshold=0.03)
        cands = [i for i, _ in idx.search(q_np.tolist(), min(prefilter_k, n))]
    else:
        cands = list(range(n))

    sub = vecs[cands]
    sims = (sub @ q_np) / ((np.linalg.norm(sub, axis=1) + 1e-12) * (np.linalg.norm(q_np) + 1e-12))
    order = np.argsort(-sims)[:top_k]

    meta_cols = [c for c in tbl.column_names if c != vec_col][:4]
    out = []
    for j in order:
        row_idx = int(cands[int(j)])
        meta = {c: str(tbl[c][row_idx].as_py())[:300] for c in meta_cols}
        out.append({"row": row_idx, "cosine": round(float(sims[int(j)]), 6), "meta": meta})
    return out


def run_mcp_server() -> None:
    from mcp.server.fastmcp import FastMCP

    mcp = FastMCP("omnimind-hf-search")

    @mcp.tool()
    def list_parquet_collections() -> list[dict[str, Any]]:
        """List all *.parquet datasets available under /content/hf_data."""
        return _list_parquets()

    @mcp.tool()
    def duckdb_sql_search(sql: str, limit: int = 20) -> list[dict[str, Any]]:
        """Run read-only DuckDB SQL over parquet files in /content/hf_data."""
        return _duckdb_query(sql, limit=limit)

    @mcp.tool()
    def keyword_search_parquets(query: str, glob_pattern: str = "**/*.parquet", limit: int = 10) -> list[dict[str, Any]]:
        """Case-insensitive keyword search across string columns of parquet files in /content/hf_data."""
        return _keyword_search(query, glob_pattern=glob_pattern, limit=limit)

    @mcp.tool()
    def vector_search_parquet(parquet_rel_path: str, query_vec: list[float], top_k: int = 5) -> list[dict[str, Any]]:
        """2-stage TernaryIndex + f32 cosine top-K vector search on a specific parquet file."""
        return _vector_search(parquet_rel_path, query_vec, top_k=top_k)

    mcp.run(transport="stdio")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="OmniMind HF Parquet MCP & CLI Search")
    parser.add_argument("--cli-list", action="store_true", help="List parquet files in hf_data")
    parser.add_argument("--cli-search", type=str, help="Keyword search across parquets")
    parser.add_argument("--cli-sql", type=str, help="Run read-only DuckDB SQL")
    parser.add_argument("--glob", type=str, default="**/*.parquet", help="Glob under hf_data")
    parser.add_argument("--limit", type=int, default=10)
    args = parser.parse_args()

    if args.cli_list:
        print(json.dumps(_list_parquets(), indent=2))
    elif args.cli_search:
        print(json.dumps(_keyword_search(args.cli_search, args.glob, args.limit), indent=2, ensure_ascii=False))
    elif args.cli_sql:
        print(json.dumps(_duckdb_query(args.cli_sql, args.limit), indent=2, default=str, ensure_ascii=False))
    else:
        run_mcp_server()
