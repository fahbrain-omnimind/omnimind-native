# SPDX-License-Identifier: Apache-2.0
"""Local read-only search across docs, logs, DBs, Parquet and archives.

Nothing here writes, extracts to disk, or executes content. Archives are
streamed in memory and SQLite/Parquet are opened read-only.
"""
from __future__ import annotations

import gzip
import json
import os
import sqlite3
import stat
import tarfile
import tempfile
import zipfile
from collections.abc import Iterator, Sequence
from fnmatch import fnmatch
from pathlib import Path
from typing import Any
from urllib.parse import quote

from . import parquet

# Defaults avoid publicly writable system directories. Use
# OMNI_KNOWLEDGE_ROOTS/ARCHIVES/DBS to opt into a private 0700 runtime
# directory when needed.
DEFAULT_ROOTS = [
    "/content/omnimind-kilombo-sovereign",
    "/content/OMNIMIND-KILOMBO-LIVE",
    "/content/omnimind-native",
]

DEFAULT_DBS = [
    "/content/omnimind-native/data/monitor/sovereign_gemelo_runtime.sqlite",
    "/content/omnimind-native/data/monitor/machine_ternary.sqlite",
]

DEFAULT_ARCHIVE_GLOBS = (
    "/content/*.tar.gz",
    "/content/*.tgz",
    "/content/*.tar",
    "/content/*.zip",
    "/content/Doxihewu-OmniMind-Kernel/*.tar.gz",
)

EXCLUDE_DIRS = {
    ".git",
    ".hg",
    ".svn",
    ".mypy_cache",
    ".pytest_cache",
    ".ipynb_checkpoints",
    ".cache",
    ".next",
    "node_modules",
    "__pycache__",
    "site-packages",
    "target",
    "build",
    "dist",
    "venv",
    ".venv",
    "coverage",
    "htmlcov",
    "wandb",
}

TEXT_SUFFIXES = (
    ".md",
    ".markdown",
    ".txt",
    ".rst",
    ".org",
    ".py",
    ".rs",
    ".toml",
    ".cfg",
    ".ini",
    ".yaml",
    ".yml",
    ".json",
    ".jsonl",
    ".ndjson",
    ".csv",
    ".tsv",
    ".sql",
    ".sh",
    ".bash",
    ".zsh",
    ".fish",
    ".ts",
    ".js",
    ".jsx",
    ".tsx",
    ".html",
    ".htm",
    ".css",
    ".scss",
    ".cpp",
    ".cc",
    ".cxx",
    ".c",
    ".h",
    ".hpp",
    ".java",
    ".kt",
    ".go",
    ".rb",
    ".php",
    ".pl",
    ".lua",
    ".tex",
    ".bib",
    ".cmake",
    ".mk",
    ".proto",
    ".graphql",
    ".gql",
    ".log",
    ".ipynb",
)

TEXT_NAMES = {
    "dockerfile",
    "containerfile",
    "makefile",
    "gnumakefile",
    "readme",
    "license",
    "copying",
    "notice",
    "authors",
    "contributors",
}

HIGH_PRIORITY_SUFFIXES = (
    ".md",
    ".markdown",
    ".txt",
    ".rst",
    ".jsonl",
    ".ndjson",
    ".csv",
    ".log",
    ".py",
    ".rs",
    ".toml",
    ".yaml",
    ".yml",
    ".sql",
    ".sh",
    ".ipynb",
)

LIKE_ESCAPE_SQL = "ESCAPE '\\'"


def _is_public_temp_path(path: Path) -> bool:
    """Return True when `path` is below the system temporary directory."""
    temp = os.path.normpath(os.path.realpath(tempfile.gettempdir()))
    cand = os.path.normpath(str(path))
    return cand == temp or cand.startswith(temp + os.sep)


def _is_private_dir(path: Path) -> bool:
    """Return True when `path` is a directory owned by the current user with 0700."""
    try:
        st = os.stat(str(path))
    except OSError:
        return False
    return (
        stat.S_ISDIR(st.st_mode)
        and st.st_uid == os.geteuid()
        and (st.st_mode & 0o077) == 0
    )


def _has_private_component(path: Path, stop: Path) -> bool:
    """Return True when path or a directory above it is private (0700)."""
    current = path if os.path.isdir(str(path)) else path.parent
    while True:
        if _is_private_dir(current):
            return True
        if current == stop or current.parent == current:
            return False
        current = current.parent


def _allowed_base_roots() -> tuple[Path, ...]:
    bases: list[Path] = [
        Path(os.path.realpath("/content")),
        Path(os.path.realpath(str(Path.home() / ".local" / "share" / "omnimind"))),
    ]
    for root in DEFAULT_ROOTS:
        bases.append(Path(os.path.realpath(root)))
    return tuple(dict.fromkeys(bases))


def _validated_read_path(raw: str | Path, *, expect_dir: bool) -> Path | None:
    """Resolve and validate an existing read-only input path.

    Paths must reside within an explicitly allowed static base root, or within
    a private (0700, owned by the current user) directory under the system
    temporary directory.
    """
    raw_str = str(raw)
    if not raw_str or "\x00" in raw_str or ".." in Path(raw_str).parts:
        return None
    expanded_str = os.path.normpath(os.path.abspath(os.path.expanduser(raw_str)))
    try:
        real_str = os.path.normpath(os.path.realpath(expanded_str))
    except OSError:
        return None

    temp_str = os.path.normpath(os.path.realpath(tempfile.gettempdir()))
    safe_path: Path | None = None
    if expanded_str != real_str:
        # Reject symlinks anywhere in the path without probing untrusted path directly.
        return None
    if os.path.commonpath([temp_str, real_str]) == temp_str and real_str != temp_str:
        rel = os.path.relpath(real_str, temp_str)
        rel_parts = Path(rel).parts
        if ".." in rel_parts:
            return None
        cand = Path(temp_str).joinpath(*rel_parts)
        if not _has_private_component(cand, Path(temp_str)):
            return None
        safe_path = cand
    else:
        for base in _allowed_base_roots():
            base_str = os.path.normpath(str(base))
            try:
                if os.path.commonpath([base_str, real_str]) != base_str:
                    continue
            except ValueError:
                continue
            rel = os.path.relpath(real_str, base_str)
            if rel == ".":
                safe_path = Path(base_str)
            else:
                rel_parts = Path(rel).parts
                if ".." in rel_parts:
                    continue
                safe_path = Path(base_str).joinpath(*rel_parts)
            break

    if safe_path is None:
        return None
    if expect_dir:
        return safe_path if safe_path.is_dir() else None
    return safe_path if safe_path.is_file() else None


def _terms(query: str, max_terms: int = 5) -> list[str]:
    return parquet.terms(query, max_terms=max_terms)


def _looks_text_file(name: str) -> bool:
    lower = name.lower()
    if lower in TEXT_NAMES:
        return True
    return lower.endswith(TEXT_SUFFIXES)


def _priority(name: str) -> int:
    lower = name.lower()
    if lower.endswith(HIGH_PRIORITY_SUFFIXES):
        return 0
    if _looks_text_file(name):
        return 1
    return 2


def _resolve_roots(roots: Sequence[str] | None) -> list[Path]:
    if roots:
        candidates: Sequence[str | Path] = [p for p in roots if p]
    else:
        env = os.environ.get("OMNI_KNOWLEDGE_ROOTS")
        if env:
            candidates = [p for p in env.split(os.pathsep) if p]
        else:
            candidates = list(DEFAULT_ROOTS)
    validated: list[Path] = []
    for candidate in candidates:
        resolved = _validated_read_path(candidate, expect_dir=True)
        if resolved is not None:
            validated.append(resolved)
    return validated


def _candidate_files(
    roots: Sequence[Path],
    suffixes: Sequence[str],
    max_bytes: int,
    glob: str | None,
    collect_limit: int,
) -> list[tuple[int, int, Path]]:
    out: list[tuple[int, int, Path]] = []
    for root in roots:
        root = Path(root)
        root_real = os.path.realpath(root)
        if not root.is_dir() or root.is_symlink():
            continue
        for dirpath, dirnames, filenames in os.walk(root, followlinks=False):
            dirnames[:] = sorted(
                d for d in dirnames
                if d not in EXCLUDE_DIRS and not (Path(dirpath) / d).is_symlink()
            )
            for filename in sorted(filenames):
                if glob and not (
                    fnmatch(filename.lower(), glob.lower())
                    or fnmatch(Path(dirpath, filename).as_posix().lower(), glob.lower())
                ):
                    continue
                if suffixes and not filename.lower().endswith(tuple(suffixes)):
                    continue
                path = Path(dirpath) / filename
                try:
                    real_file = os.path.realpath(path)
                    if real_file != root_real and not real_file.startswith(root_real + os.sep):
                        continue
                    safe_file = Path(real_file)
                    if safe_file.is_symlink() or not safe_file.is_file():
                        continue
                    size = safe_file.stat().st_size
                    if size > max_bytes:
                        continue
                except OSError:
                    continue
                out.append((_priority(filename), size, safe_file))
                if len(out) >= collect_limit:
                    return out
    out.sort(key=lambda item: (item[0], item[1], str(item[2])))
    return out


def _iter_files(
    roots: Sequence[Path],
    suffixes: Sequence[str],
    max_files: int = 20000,
    max_bytes: int = 2_000_000,
    glob: str | None = None,
) -> Iterator[Path]:
    collect_limit = min(200000, max(max_files * 4, 50000))
    candidates = _candidate_files(roots, suffixes, max_bytes, glob, collect_limit)
    for _, _, path in candidates[: max(0, max_files)]:
        yield path


def _jsonable(value: Any) -> Any:
    if value is None or isinstance(value, (str, int, float, bool)):
        return value
    if isinstance(value, bytes):
        return value.decode("utf-8", errors="replace")
    return str(value)


def _json_excerpt(row: dict[str, Any], limit: int = 700) -> str:
    try:
        text = json.dumps(row, ensure_ascii=False, default=str)
    except Exception:  # noqa: BLE001
        text = str(row)
    return text[:limit]


def _hit(file: str, line: int, score: int, text: str) -> dict[str, Any]:
    return {
        "file": str(file),
        "line": int(line),
        "score": int(score),
        "text": text[:500],
    }


def search_text(
    query: str,
    roots: Sequence[str] | None = None,
    max_hits: int = 20,
    max_files: int = 20000,
    max_bytes: int = 2_000_000,
    glob: str | None = None,
) -> dict[str, Any]:
    """Grep-like search over text files under `roots` (read-only)."""
    resolved = _resolve_roots(roots)
    terms_ = _terms(query)
    if not terms_:
        return {"error": "empty query terms", "hits": [], "terms": []}

    hits: list[dict[str, Any]] = []
    scanned = 0
    soft_cap = max(1000, max_hits * 100)
    for path in _iter_files(
        resolved,
        TEXT_SUFFIXES,
        max_files=max_files,
        max_bytes=max_bytes,
        glob=glob,
    ):
        scanned += 1
        try:
            text = path.read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        for lineno, line in enumerate(text.splitlines(), 1):
            low = line.casefold()
            score = sum(low.count(term.casefold()) for term in terms_)
            if score:
                hits.append(_hit(path, lineno, score, line))
                if len(hits) >= soft_cap:
                    break
        if len(hits) >= soft_cap:
            break

    hits.sort(key=lambda h: (-h["score"], h["file"], h["line"]))
    sliced = hits[: max(0, max_hits)]
    return {
        "query": query,
        "terms": terms_,
        "roots": [str(p) for p in resolved],
        "scanned_files": scanned,
        "hits": sliced,
        "total_hits": len(hits),
        "hit_count": len(sliced),
        "truncated": len(hits) > len(sliced),
    }


def _archive_paths(archives: Sequence[str] | None) -> list[Path]:
    if archives:
        candidates: Sequence[str | Path] = [p for p in archives if p]
    else:
        env = os.environ.get("OMNI_KNOWLEDGE_ARCHIVES")
        if env:
            candidates = [p for p in env.split(os.pathsep) if p]
        else:
            found: set[Path] = set()
            for pattern in DEFAULT_ARCHIVE_GLOBS:
                if pattern.startswith("/"):
                    found.update(Path(pattern).parent.glob(Path(pattern).name))
            candidates = sorted(found)
    validated: list[Path] = []
    for candidate in candidates:
        resolved = _validated_read_path(candidate, expect_dir=False)
        if resolved is not None:
            validated.append(resolved)
    return sorted(set(validated))


def _search_member(
    archive: Path,
    member: str,
    data: bytes,
    terms_: Sequence[str],
) -> list[dict[str, Any]]:
    text = data.decode("utf-8", errors="replace")
    hits: list[dict[str, Any]] = []
    for lineno, line in enumerate(text.splitlines(), 1):
        low = line.casefold()
        score = sum(low.count(term.casefold()) for term in terms_)
        if score:
            hits.append(
                {
                    "archive": str(archive),
                    "member": member,
                    "line": lineno,
                    "score": score,
                    "text": line[:500],
                }
            )
    return hits


def _search_archive(
    archive: Path,
    terms_: Sequence[str],
    max_members: int,
    max_member_bytes: int,
) -> tuple[int, list[dict[str, Any]]]:
    name = archive.name.lower()
    scanned = 0
    hits: list[dict[str, Any]] = []

    if name.endswith(".zip"):
        with zipfile.ZipFile(archive) as zf:
            for info in zf.infolist():
                if info.is_dir() or info.file_size > max_member_bytes:
                    continue
                if not _looks_text_file(info.filename):
                    continue
                if scanned >= max_members:
                    break
                try:
                    data = zf.read(info)
                except (OSError, zipfile.BadZipFile):
                    continue
                scanned += 1
                hits.extend(_search_member(archive, info.filename, data, terms_))
        return scanned, hits

    if tarfile.is_tarfile(archive):
        with tarfile.open(archive, "r:*") as tf:
            for member in tf:
                if not member.isfile() or member.size > max_member_bytes:
                    continue
                if not _looks_text_file(member.name):
                    continue
                if scanned >= max_members:
                    break
                try:
                    handle = tf.extractfile(member)
                except (OSError, tarfile.TarError):
                    continue
                if handle is None:
                    continue
                data = handle.read(max_member_bytes + 1)
                if len(data) > max_member_bytes:
                    continue
                scanned += 1
                hits.extend(_search_member(archive, member.name, data, terms_))
        return scanned, hits

    if name.endswith(".gz") and not name.endswith(".tar.gz"):
        with gzip.open(archive, "rb") as handle:
            data = handle.read(max_member_bytes + 1)
        if len(data) > max_member_bytes:
            return scanned, hits
        scanned += 1
        member = archive.name[:-3]
        hits.extend(_search_member(archive, member, data, terms_))
        return scanned, hits

    raise ValueError("unsupported archive format")


def search_archives(
    query: str,
    archives: Sequence[str] | None = None,
    max_hits: int = 20,
    max_members: int = 2000,
    max_member_bytes: int = 2_000_000,
) -> dict[str, Any]:
    """Search text members inside tar/zip/gzip archives without extracting."""
    resolved = _archive_paths(archives)
    terms_ = _terms(query)
    if not terms_:
        return {"error": "empty query terms", "hits": [], "terms": []}

    hits: list[dict[str, Any]] = []
    scanned = 0
    errors: list[dict[str, str]] = []
    for archive in resolved:
        try:
            members, archive_hits = _search_archive(
                archive, terms_, max_members=max_members, max_member_bytes=max_member_bytes
            )
        except Exception as exc:  # noqa: BLE001
            errors.append({"archive": str(archive), "error": str(exc)})
            continue
        scanned += members
        hits.extend(archive_hits)

    hits.sort(key=lambda h: (-h["score"], h["archive"], h["member"], h["line"]))
    sliced = hits[: max(0, max_hits)]
    return {
        "query": query,
        "terms": terms_,
        "archives": [str(p) for p in resolved],
        "scanned_members": scanned,
        "hits": sliced,
        "total_hits": len(hits),
        "hit_count": len(sliced),
        "truncated": len(hits) > len(sliced),
        "errors": errors,
    }


def _default_dbs() -> list[Path]:
    env = os.environ.get("OMNI_KNOWLEDGE_DBS")
    if env:
        return [Path(p).expanduser() for p in env.split(os.pathsep) if p]
    return [Path(p) for p in DEFAULT_DBS]


def _fetch_table(
    con: sqlite3.Connection,
    table: str,
    where_sql: str,
    params: list[Any],
    limit: int,
) -> list[tuple[int, dict[str, Any]]]:
    try:
        cur = con.execute(
            f'SELECT rowid, * FROM "{table}" WHERE {where_sql} LIMIT ?',
            [*params, limit],
        )
        rows = cur.fetchall()
        cols = [d[0] for d in cur.description] if cur.description else []
        out: list[tuple[int, dict[str, Any]]] = []
        for row in rows:
            d = dict(zip(cols, row))
            row_id = d.pop("rowid", None)
            out.append((int(row_id) if row_id is not None else len(out) + 1, d))
        return out
    except sqlite3.OperationalError:
        cur = con.execute(
            f'SELECT * FROM "{table}" WHERE {where_sql} LIMIT ?',
            [*params, limit],
        )
        rows = cur.fetchall()
        cols = [d[0] for d in cur.description] if cur.description else []
        return [
            (index, dict(zip(cols, row)))
            for index, row in enumerate(rows, 1)
        ]


def search_sqlite(
    query: str,
    dbs: Sequence[str] | None = None,
    max_hits: int = 20,
    max_rows: int = 200,
) -> dict[str, Any]:
    """Read-only search across SQLite text columns (mode=ro + query_only)."""
    terms_ = _terms(query)
    if not terms_:
        return {"error": "empty query terms", "hits": [], "terms": []}

    db_paths: list[Path] = []
    errors: list[dict[str, str]] = []
    for raw in dbs or _default_dbs():
        db = _validated_read_path(raw, expect_dir=False)
        if db is None:
            errors.append({"db": str(raw), "error": "not found or not a safe read path"})
            continue
        db_paths.append(db)
    hits: list[dict[str, Any]] = []
    db_results: list[dict[str, Any]] = []

    for db in db_paths:
        if not db.exists():
            errors.append({"db": str(db), "error": "not found"})
            continue
        con = None
        try:
            con = sqlite3.connect(f"file:{quote(str(db.resolve()))}?mode=ro", uri=True)
            con.row_factory = sqlite3.Row
            con.execute("PRAGMA query_only=ON")
            tables = [
                row[0]
                for row in con.execute(
                    "SELECT name FROM sqlite_master "
                    "WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name"
                )
            ]
            db_hits: list[dict[str, Any]] = []
            for table in tables:
                cols = [row[1] for row in con.execute(f'PRAGMA table_info("{table}")')]
                if not cols:
                    continue
                conditions: list[str] = []
                params: list[Any] = []
                for term in terms_:
                    for col in cols:
                        conditions.append(f'CAST("{col}" AS VARCHAR) LIKE ? {LIKE_ESCAPE_SQL}')
                        params.append(parquet.like_pattern(term))
                where_sql = "(" + " OR ".join(conditions) + ")"
                try:
                    rows = _fetch_table(
                        con,
                        table,
                        where_sql,
                        params,
                        limit=max(1, max_rows * 20),
                    )
                except sqlite3.Error as exc:
                    errors.append({"db": str(db), "table": table, "error": str(exc)})
                    continue
                for row_id, row in rows:
                    score = 0
                    for term in terms_:
                        for col in cols:
                            value = _jsonable(row.get(col))
                            if value is not None:
                                score += str(value).casefold().count(term.casefold())
                    if score:
                        db_hits.append(
                            {
                                "db": str(db),
                                "table": table,
                                "row_id": row_id,
                                "score": score,
                                "row": {k: _jsonable(v) for k, v in row.items()},
                            }
                        )
                    if len(db_hits) >= max_hits * 50:
                        break
                if len(db_hits) >= max_hits * 50:
                    break
            db_hits.sort(key=lambda h: (-h["score"], h["table"], h["row_id"]))
            hits.extend(db_hits)
            db_results.append(
                {"db": str(db), "tables": len(tables), "hit_count": len(db_hits)}
            )
        except sqlite3.Error as exc:
            errors.append({"db": str(db), "error": str(exc)})
        finally:
            if con is not None:
                con.close()

    hits.sort(key=lambda h: (-h["score"], h["db"], h["table"], h["row_id"]))
    sliced = hits[: max(0, max_hits)]
    return {
        "query": query,
        "terms": terms_,
        "dbs": [str(p) for p in db_paths],
        "hits": sliced,
        "total_hits": len(hits),
        "hit_count": len(sliced),
        "truncated": len(hits) > len(sliced),
        "db_results": db_results,
        "errors": errors,
    }


def search_parquet_paths(
    paths: Sequence[str | Path],
    query: str,
    k: int = 5,
    text_cols: Sequence[str] | None = None,
) -> dict[str, Any]:
    clean: list[str] = []
    for p in paths:
        validated = _validated_read_path(p, expect_dir=False)
        if validated is not None:
            clean.append(str(validated))
    terms_ = _terms(query)
    if not terms_:
        return {"error": "empty query terms", "hits": [], "terms": []}
    if not clean:
        return {
            "hits": [],
            "files_used": 0,
            "text_columns": [],
            "terms": terms_,
        }
    try:
        result = parquet.search_files(clean, query, k=k, text_cols=text_cols)
    except Exception as exc:  # noqa: BLE001
        return {
            "error": str(exc),
            "hits": [],
            "files_used": len(clean),
            "text_columns": [],
            "terms": terms_,
        }
    if result.get("error"):
        return {
            "error": result["error"],
            "hits": [],
            "files_used": result.get("files_used", len(clean)),
            "text_columns": result.get("text_columns", []),
            "terms": terms_,
        }

    hits: list[dict[str, Any]] = []
    for h in result.get("hits", []):
        file_name = h.get("_file") or clean[0]
        row_number = h.get("_row")
        row = {
            k: v
            for k, v in h.items()
            if not k.startswith("_") and k != "url"
        }
        hits.append(
            {
                "source": "local_parquet",
                "location": f"{file_name}#row {row_number}"
                if row_number is not None
                else str(file_name),
                "score": h.get("_score"),
                "excerpt": _json_excerpt(row),
                "file": file_name,
                "row": row_number,
                "row_data": row,
            }
        )
    return {
        "hits": hits,
        "files_used": result.get("files_used", len(clean)),
        "text_columns": result.get("text_columns", []),
        "terms": terms_,
        "note": result.get("note"),
    }


def search_local(
    query: str,
    roots: Sequence[str] | None = None,
    archives: Sequence[str] | None = None,
    dbs: Sequence[str] | None = None,
    k: int = 5,
    max_files: int = 20000,
    max_bytes: int = 2_000_000,
    max_members: int = 2000,
    max_parquet_files: int = 20,
) -> dict[str, Any]:
    """Search text, archives, SQLite DBs and local Parquet under `roots`."""
    resolved_roots = _resolve_roots(roots)
    terms_ = _terms(query)
    if not terms_:
        return {"error": "empty query terms", "hits": [], "terms": []}

    text = search_text(
        query,
        roots=resolved_roots,
        max_hits=k,
        max_files=max_files,
        max_bytes=max_bytes,
    )
    arch = search_archives(
        query,
        archives=archives,
        max_hits=k,
        max_members=max_members,
    )
    db = search_sqlite(query, dbs=dbs, max_hits=k)
    parquet_paths = list(
        _iter_files(
            resolved_roots,
            {".parquet"},
            max_files=max_parquet_files,
            max_bytes=max_bytes,
        )
    )
    pq = search_parquet_paths(parquet_paths, query, k=k)

    hits: list[dict[str, Any]] = []
    for h in text.get("hits", []):
        hits.append(
            {
                "source": "local_text",
                "location": f"{h['file']}:{h['line']}",
                "score": h["score"],
                "excerpt": h["text"],
                "file": h["file"],
                "line": h["line"],
            }
        )
    for h in arch.get("hits", []):
        hits.append(
            {
                "source": "local_archive",
                "location": f"{h['archive']}::{h['member']}:{h['line']}",
                "score": h["score"],
                "excerpt": h["text"],
                "archive": h["archive"],
                "member": h["member"],
                "line": h["line"],
            }
        )
    for h in db.get("hits", []):
        hits.append(
            {
                "source": "local_sqlite",
                "location": f"{h['db']}:{h['table']}:{h['row_id']}",
                "score": h["score"],
                "excerpt": _json_excerpt(h["row"]),
                "db": h["db"],
                "table": h["table"],
                "row_id": h["row_id"],
                "row": h["row"],
            }
        )
    hits.extend(pq.get("hits", []))

    seen: set[tuple[str, str]] = set()
    unique: list[dict[str, Any]] = []
    for hit in hits:
        key = (hit["source"], hit["location"])
        if key in seen:
            continue
        seen.add(key)
        unique.append(hit)
    unique.sort(key=lambda h: (-h.get("score", 0), h["source"], h["location"]))

    errors: list[dict[str, Any]] = []
    for lane, result in (
        ("local_text", text),
        ("local_archive", arch),
        ("local_sqlite", db),
        ("local_parquet", pq),
    ):
        if result.get("error"):
            errors.append({"lane": lane, "error": result["error"]})
        for error in result.get("errors", []):
            errors.append({"lane": lane, **error})

    return {
        "query": query,
        "terms": terms_,
        "roots": [str(p) for p in resolved_roots],
        "archives": arch.get("archives"),
        "dbs": db.get("dbs"),
        "lanes": {
            "local_text": {
                "hit_count": len(text.get("hits", [])),
                "scanned_files": text.get("scanned_files"),
            },
            "local_archive": {
                "hit_count": len(arch.get("hits", [])),
                "scanned_members": arch.get("scanned_members"),
            },
            "local_sqlite": {
                "hit_count": len(db.get("hits", [])),
                "dbs": db.get("dbs"),
            },
            "local_parquet": {
                "hit_count": len(pq.get("hits", [])),
                "files_used": pq.get("files_used"),
            },
        },
        "hits": unique,
        "hit_count": len(unique),
        "read_only": True,
        "errors": errors,
    }