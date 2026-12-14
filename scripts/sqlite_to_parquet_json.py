#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Export SQLite cycle tables to Parquet + JSON/JSONL and sanitize copies.

Read-only source. Writes to a private directory (0700) by default. With --sanitize,
runs scripts/sanitize_for_upload.py and writes redacted copies under redacted/.
Does not upload anything.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import sqlite3
import stat
import subprocess
import sys
import tempfile
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

import pandas as pd


def _now() -> str:
    return datetime.now(UTC).replace(microsecond=0).isoformat()


def _sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def _safe(name: str) -> str:
    return re.sub(r"[^A-Za-z0-9_.-]+", "_", name)[:120].strip("_") or "table"


from path_safety import (
    ensure_private_dir as _ensure_private_dir,
    ensure_safe_ancestors as _ensure_safe_ancestors,
)


def main() -> int:
    parser = argparse.ArgumentParser(description="Export SQLite tables to Parquet/JSON and sanitize.")
    parser.add_argument("db", type=Path)
    parser.add_argument("--out-dir", type=Path, default=None)
    parser.add_argument("--tables", default=None, help="comma-separated table names (default: all)")
    parser.add_argument("--max-rows", type=int, default=100_000)
    parser.add_argument("--json-format", choices=("records", "lines"), default="records")
    parser.add_argument("--sanitize", action="store_true")
    parser.add_argument("--redact-dir", type=Path, default=None)
    parser.add_argument("--allow-risky", action="store_true")
    args = parser.parse_args()

    db = args.db.expanduser().resolve()
    if not db.is_file():
        print(f"ERROR: db not found: {db}", file=sys.stderr)
        return 2
    if args.out_dir is None:
        out_dir = Path(tempfile.mkdtemp(prefix="avmm-exports-"))
    else:
        out_dir = _ensure_private_dir(args.out_dir.expanduser())
    if args.redact_dir is not None:
        redact_dir = _ensure_private_dir(args.redact_dir.expanduser())
    else:
        redact_dir = out_dir / "redacted"

    con = sqlite3.connect(f"file:{db}?mode=ro", uri=True)
    con.row_factory = sqlite3.Row
    try:
        tables = [
            r[0]
            for r in con.execute(
                "SELECT name FROM sqlite_master WHERE type='table' "
                "AND name NOT LIKE 'sqlite_%' ORDER BY name"
            )
        ]
        if args.tables:
            wanted = {t.strip() for t in args.tables.split(",") if t.strip()}
            tables = [t for t in tables if t in wanted]
        manifest: dict[str, Any] = {
            "db": db.name,
            "read_only": True,
            "generated_at": _now(),
            "max_rows_per_table": args.max_rows,
            "json_format": args.json_format,
            "tables": [],
        }
        for table in tables:
            safe = _safe(table)
            try:
                df = pd.read_sql_query(
                    f'SELECT * FROM "{table}" LIMIT {int(args.max_rows)}', con
                )
            except Exception as exc:  # noqa: BLE001
                print(f"WARN: table {table} failed: {exc}", file=sys.stderr)
                continue
            parquet = out_dir / f"{safe}.parquet"
            df.to_parquet(parquet, index=False)
            entry: dict[str, Any] = {
                "table": table,
                "safe_name": safe,
                "rows": len(df),
                "columns": list(df.columns),
                "truncated": len(df) >= args.max_rows,
                "parquet": parquet.name,
                "parquet_sha256": _sha256(parquet),
            }
            if args.json_format == "lines" or len(df) > 10_000:
                json_path = out_dir / f"{safe}.jsonl"
                df.to_json(json_path, orient="records", lines=True, force_ascii=False)
                entry["json"] = json_path.name
                entry["json_lines"] = True
            else:
                json_path = out_dir / f"{safe}.json"
                df.to_json(json_path, orient="records", force_ascii=False, indent=2)
                entry["json"] = json_path.name
                entry["json_lines"] = False
            entry["json_sha256"] = _sha256(json_path)
            manifest["tables"].append(entry)
            print(f"exported {table}: {len(df)} rows -> {parquet.name} + {json_path.name}")
        manifest_path = out_dir / "manifest.json"
        manifest_path.write_text(
            json.dumps(manifest, ensure_ascii=False, indent=2), encoding="utf-8"
        )
        print(f"manifest: {manifest_path}")

        if args.sanitize:
            _ensure_private_dir(redact_dir)
            cmd = [
                sys.executable,
                str(Path(__file__).resolve().parent / "sanitize_for_upload.py"),
                str(out_dir),
                "--out",
                str(out_dir / "sanitize_report.json"),
                "--redact-dir",
                str(redact_dir),
            ]
            if args.allow_risky:
                cmd.append("--allow-risky")
            print("sanitizing...", file=sys.stderr)
            proc = subprocess.run(cmd, check=False)
            manifest["sanitize_report"] = "sanitize_report.json"
            manifest["redacted_dir"] = "redacted"
            manifest["sanitize_exit"] = proc.returncode
            try:
                sanitize_report = json.loads((out_dir / "sanitize_report.json").read_text(encoding="utf-8"))
            except Exception:  # noqa: BLE001
                sanitize_report = {}
            manifest["sanitize_risky_findings"] = sanitize_report.get("findings_count")
            manifest["sanitize_redacted"] = sanitize_report.get("redacted")
            manifest["publishable"] = proc.returncode == 0
            manifest["publish_from"] = "redacted" if proc.returncode == 0 else None
            manifest_path.write_text(
                json.dumps(manifest, ensure_ascii=False, indent=2), encoding="utf-8"
            )
            if proc.returncode != 0:
                print(
                    "SANITIZE: risky findings; review sanitize_report.json / redacted/ before upload",
                    file=sys.stderr,
                )
                return proc.returncode
    finally:
        con.close()
    print(f"done: {out_dir}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())