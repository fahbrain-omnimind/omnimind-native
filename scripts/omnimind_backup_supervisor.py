#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Automatic private backup supervisor for OmniMind runtime data.

Runs every 30 minutes (configurable) and creates a verified, sanitized,
restorable backup of reports, private SQLite/parquet/npz banks, and runtime
JSON. Text/Parquet/SQLite content is redacted for tokens, IPs, internal paths,
and optional PIDs before it leaves the machine. A local run is always kept;
it becomes a full restoration point only after the private GDrive mount
receives it and its SHA-256 manifest verifies.

Retention keeps at most the two newest *valid* backups (local and remote
independently). Invalid, partial, or local-only runs are reported and kept
for recovery; they are not counted as valid restoration points. The default
is fail-closed: if upload is enabled and GDrive is unavailable/unwritable,
the run exits non-zero instead of claiming success.

Configuration is a JSON file (see
``config/backup_supervisor.example.json``). The real per-user config should
be private (0600) and may live outside the repository; it lists the private
DBs/reports to include and the GDrive destination.

IMPORTANT (Colab / container VMs without systemd PID 1):
  ``omnimind-backup-supervisor.timer`` does NOT fire in container runtimes.
  You MUST run this script continuously in background with ``--loop``
  (e.g. ``omnimind_backup_supervisor.py --config /tmp/omnimind/backup_supervisor.json --loop``).
  If the GDrive folder is a shared Drive shortcut, point ``gdrive_root`` and
  ``allow_read_roots`` to the canonical ``/content/drive/.shortcut-targets-by-id/<ID>/...``
  path rather than the ``MyDrive`` symlink (``path_safety`` rejects symlinks).

Exit codes:
  0 = success (or inventory/dry-run with no blocking errors)
  1 = backup/validation/upload/sensitive-data refusal
  2 = configuration/infrastructure error (bad config, missing GDrive, etc.)
  3 = another supervisor instance holds the lock
"""
from __future__ import annotations

import argparse
import fcntl
import glob
import hashlib
import json
import os
import re
import shutil
import sqlite3
import subprocess
import sys
import time
from collections.abc import Iterable, Sequence
from dataclasses import dataclass, field
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from path_safety import (
    DATA_ROOT,
    DEFAULT_READ_ROOTS,
    UnsafePathError,
    atomic_write_binary,
    ensure_private_dir,
    safe_directory_path,
    safe_input_path,
    temp_root,
)
from sanitize_for_upload import make_redactor, scan_parquet, scan_text

SCHEMA = "omnimind-backup-supervisor-v1"
MANIFEST_SCHEMA = "omnimind-backup-manifest-v1"
RESTORATION_SCHEMA = "omnimind-backup-restoration-v1"
RUN_ID_RE = re.compile(r"^\d{8}T\d{6}Z-[0-9a-f]{8}$")
DEFAULT_LOCAL_ROOT = temp_root() / "omnimind_backups"
# Nunca fixar um caminho privado da VM no código público. O root de backup
# (GDrive, NAS ou disco local) vem de OMNI_BACKUP_ROOT; sem ele, usa o diretório
# temporário privado do processo.
DEFAULT_GDRIVE_ROOT = Path(os.environ.get("OMNI_BACKUP_ROOT", str(DEFAULT_LOCAL_ROOT)))
DEFAULT_INTERVAL_S = 1800
MAX_KEEP = 2
TEXT_SUFFIXES = {
    ".json", ".jsonl", ".ndjson", ".md", ".markdown", ".txt", ".rst", ".yaml",
    ".yml", ".csv", ".tsv", ".toml", ".ini", ".cfg", ".conf", ".sql", ".sh",
    ".bash", ".zsh", ".py", ".rs", ".ts", ".js", ".tsx", ".jsx", ".html",
    ".css", ".cpp", ".cc", ".cxx", ".c", ".h", ".hpp", ".java", ".kt", ".go",
    ".rb", ".php", ".pl", ".lua", ".tex", ".bib", ".cmake", ".mk", ".proto",
}
SQLITE_SUFFIXES = {".sqlite", ".sqlite3", ".db"}
PARQUET_SUFFIXES = {".parquet"}
BINARY_SUFFIXES = {".npz", ".npy", ".bin", ".gguf", ".safetensors", ".so", ".o", ".a"}
EXCLUDE_DEFAULTS = (
    "*.tmp", "**/*.tmp", "*.tmp.*", "**/*.tmp.*", "*.part", "*.swp", "*~", ".git/**", "**/.git/**", "target/**",
    "**/target/**", "node_modules/**", "**/node_modules/**", "__pycache__/**",
    "**/__pycache__/**", ".venv/**", "**/.venv/**", "venv/**", "**/venv/**",
    "*.log", "**/*.log", "*token*", "**/*token*", "*secret*", "**/*secret*",
    "*.key", "**/*.key", "*.pem", "**/*.pem", "*.p12", "**/*.p12",
    # SQLite WAL/SHM/journal are transient writer state, never a restoration
    # point: the SQLite backup API already folds committed WAL pages into the
    # consistent snapshot. Copying them separately would be a torn snapshot.
    "*.sqlite-wal", "**/*.sqlite-wal", "*.sqlite-shm", "**/*.sqlite-shm",
    "*.sqlite-journal", "**/*.sqlite-journal",
    "*.db-wal", "**/*.db-wal", "*.db-shm", "**/*.db-shm",
    "*.db-journal", "**/*.db-journal",
)
RESTORE_PATH_MAX_LEN = 240


class BackupError(RuntimeError):
    """A backup could not be completed safely."""


@dataclass
class SourceSpec:
    name: str
    paths: list[str]
    mode: str = "auto"
    sanitize: bool | None = None
    required: bool = True
    recursive: bool = True
    exclude: list[str] = field(default_factory=list)
    note: str = ""
    # When set, files are stored under ``data/<name>/<path relative to tree_root>``
    # and the manifest records a ``restore_path`` (``restore_root`` + relative
    # path) so a restore can rebuild the runtime layout instead of a flat copy.
    tree_root: str | None = None
    restore_root: str | None = None


@dataclass
class FileResult:
    path: str  # relative to the backup root, always POSIX
    source: str
    mode: str
    action: str
    bytes: int
    sha256: str
    source_sha256: str | None = None
    redacted: bool = False
    scanned: bool = False
    findings: int = 0
    skipped: bool = False
    note: str = ""
    # Destination path relative to the restore target (None = legacy layout:
    # the backup path minus the ``data/`` prefix).
    restore_path: str | None = None


@dataclass
class PlannedFile:
    src: Path
    spec: SourceSpec
    index: int = 0


@dataclass
class Plan:
    sources: list[SourceSpec]
    files: list[PlannedFile] = field(default_factory=list)
    candidates: list[dict[str, Any]] = field(default_factory=list)
    missing: list[dict[str, Any]] = field(default_factory=list)
    errors: list[str] = field(default_factory=list)
    warnings: list[str] = field(default_factory=list)
    auto_included: list[str] = field(default_factory=list)


# ---------------------------------------------------------------------------
# Configuration and path helpers
# ---------------------------------------------------------------------------

def _load_json(path: Path) -> dict[str, Any]:
    try:
        raw = path.read_text(encoding="utf-8")
    except OSError as exc:
        raise BackupError(f"cannot read config {path}: {exc}") from exc
    try:
        data = json.loads(raw)
    except json.JSONDecodeError as exc:
        raise BackupError(f"invalid config JSON {path}: {exc}") from exc
    if not isinstance(data, dict):
        raise BackupError("config root must be a JSON object")
    return data


def _config_from(data: dict[str, Any], config_path: Path) -> dict[str, Any]:
    if data.get("schema") != SCHEMA:
        raise BackupError(f"config schema must be {SCHEMA!r}")
    interval = int(data.get("interval_seconds", DEFAULT_INTERVAL_S))
    if interval <= 0:
        raise BackupError("interval_seconds must be > 0")
    keep = int(data.get("retention_valid", MAX_KEEP))
    if keep < 1 or keep > MAX_KEEP:
        raise BackupError(f"retention_valid must be 1..{MAX_KEEP}")
    local_root = Path(data.get("local_backup_root", DEFAULT_LOCAL_ROOT)).expanduser()
    upload = bool(data.get("upload", True))
    gdrive_raw = data.get("gdrive_root")
    if upload and not gdrive_raw:
        raise BackupError("upload=true requires gdrive_root")
    gdrive_root = Path(gdrive_raw).expanduser() if gdrive_raw else None
    sources_raw = data.get("sources")
    if not isinstance(sources_raw, list) or not sources_raw:
        raise BackupError("config.sources must be a non-empty array")
    sources: list[SourceSpec] = []
    for index, item in enumerate(sources_raw):
        if not isinstance(item, dict):
            raise BackupError(f"sources[{index}] must be an object")
        paths = item.get("paths")
        if not isinstance(paths, list) or not paths or not all(isinstance(p, str) for p in paths):
            raise BackupError(f"sources[{index}].paths must be a non-empty string array")
        mode = str(item.get("mode", "auto")).lower()
        if mode not in {"auto", "text", "sqlite", "parquet", "npz", "binary"}:
            raise BackupError(f"sources[{index}].mode invalid: {mode!r}")
        sanitize = item.get("sanitize")
        if sanitize is not None and not isinstance(sanitize, bool):
            raise BackupError(f"sources[{index}].sanitize must be boolean")
        exclude = item.get("exclude", [])
        if not isinstance(exclude, list) or not all(isinstance(p, str) for p in exclude):
            raise BackupError(f"sources[{index}].exclude must be a string array")
        tree_root = item.get("tree_root")
        restore_root = item.get("restore_root")
        if (tree_root is None) != (restore_root is None):
            raise BackupError(
                f"sources[{index}]: tree_root and restore_root must be set together"
            )
        if tree_root is not None:
            if not isinstance(tree_root, str) or not tree_root.strip():
                raise BackupError(f"sources[{index}].tree_root must be a non-empty string")
            if not isinstance(restore_root, str):
                raise BackupError(f"sources[{index}].restore_root must be a string")
            if restore_root.startswith("/") or "\\" in restore_root:
                raise BackupError(
                    f"sources[{index}].restore_root must be a relative POSIX path"
                )
            if ".." in Path(restore_root).parts:
                raise BackupError(f"sources[{index}].restore_root must not contain '..'")
            restore_root = restore_root.strip("/")
        sources.append(
            SourceSpec(
                name=str(item.get("name") or f"source_{index}"),
                paths=paths,
                mode=mode,
                sanitize=sanitize,
                required=bool(item.get("required", True)),
                recursive=bool(item.get("recursive", True)),
                exclude=exclude,
                note=str(item.get("note", "")),
                tree_root=tree_root,
                restore_root=restore_root,
            )
        )
    allow_read = data.get("allow_read_roots", [])
    if not isinstance(allow_read, list) or not all(isinstance(p, str) for p in allow_read):
        raise BackupError("allow_read_roots must be a string array")
    inventory_roots = data.get("inventory_roots", [])
    if not isinstance(inventory_roots, list) or not all(isinstance(p, str) for p in inventory_roots):
        raise BackupError("inventory_roots must be a string array")
    include_patterns = data.get("include_patterns", ["*.sqlite", "*.sqlite3", "*.db", "*.json", "*.jsonl", "*.md", "*.txt", "*.parquet", "*.npz", "*.csv"])
    if not isinstance(include_patterns, list) or not all(isinstance(p, str) for p in include_patterns):
        raise BackupError("include_patterns must be a string array")
    auto_include = bool(data.get("auto_include_candidates", True))
    allow_unredacted_binary = bool(data.get("allow_unredacted_binary", False))
    allow_missing_sources = bool(data.get("allow_missing_sources", False))
    allow_parquet_copy_without_pyarrow = bool(
        data.get("allow_parquet_copy_without_pyarrow", False)
    )
    try:
        max_file_bytes = int(data.get("max_file_bytes", 256 * 1024 * 1024))
    except (TypeError, ValueError) as exc:
        raise BackupError("max_file_bytes must be an integer") from exc
    if max_file_bytes <= 0:
        raise BackupError("max_file_bytes must be > 0")
    return {
        "schema": SCHEMA,
        "interval_seconds": interval,
        "retention_valid": keep,
        "local_backup_root": local_root,
        "upload": upload,
        "gdrive_root": gdrive_root,
        "sources": sources,
        "allow_read_roots": [Path(p).expanduser() for p in allow_read],
        "inventory_roots": [Path(p).expanduser() for p in inventory_roots],
        "include_patterns": include_patterns,
        "auto_include_candidates": auto_include,
        "allow_unredacted_binary": allow_unredacted_binary,
        "allow_missing_sources": allow_missing_sources,
        "allow_parquet_copy_without_pyarrow": allow_parquet_copy_without_pyarrow,
        "tar_bundle": bool(data.get("tar_bundle", False)),
        "max_file_bytes": max_file_bytes,
        "config_path": config_path,
        "config_sha256": _sha256_file(config_path),
    }


def _sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def _machine_id() -> str | None:
    """Stable machine identity for cross-machine restore refusal."""
    for path in (Path("/etc/machine-id"), Path("/var/lib/dbus/machine-id")):
        try:
            value = path.read_text(encoding="utf-8").strip()
        except OSError:
            continue
        if value:
            return value
    return None


def _read_roots(config: dict[str, Any]) -> tuple[Path, ...]:
    roots = [
        Path.cwd(),
        temp_root(),
        DATA_ROOT,
        Path("/content/drive/MyDrive"),
        Path("/proc/omnimind"),
        *DEFAULT_READ_ROOTS,
        *config["allow_read_roots"],
    ]
    # Deduplicate while preserving order.
    out: list[Path] = []
    for root in roots:
        try:
            resolved = root.expanduser().resolve()
        except OSError:
            continue
        if resolved not in out:
            out.append(resolved)
    return tuple(out)


def _resolve_source_path(raw: str, roots: tuple[Path, ...]) -> Path:
    path = Path(raw).expanduser()
    try:
        return safe_input_path(path, roots, must_exist=False)
    except UnsafePathError as exc:
        raise BackupError(f"source path rejected ({path}): {exc}") from exc


# ---------------------------------------------------------------------------
# Plan/inventory
# ---------------------------------------------------------------------------

def _excluded(path: Path, root: Path, patterns: Iterable[str]) -> bool:
    try:
        relative = path.relative_to(root).as_posix()
    except ValueError:
        relative = path.as_posix()
    import fnmatch

    return any(fnmatch.fnmatch(relative, pattern) or fnmatch.fnmatch(path.name, pattern) for pattern in patterns)


def _expand_one(
    raw: str,
    spec: SourceSpec,
    roots: tuple[Path, ...],
    patterns: tuple[str, ...],
) -> tuple[list[Path], list[dict[str, Any]]]:
    try:
        resolved = _resolve_source_path(raw, roots)
    except BackupError as exc:
        return [], [{"source": spec.name, "path": raw, "reason": str(exc)}]
    if not resolved.exists():
        return [], [{"source": spec.name, "path": raw, "reason": "not found"}]
    if resolved.is_symlink():
        return [], [{"source": spec.name, "path": raw, "reason": "symlink source not followed"}]
    if resolved.is_file():
        return [resolved], []
    if not resolved.is_dir():
        return [], [{"source": spec.name, "path": raw, "reason": "not a file/directory"}]
    if not spec.recursive:
        candidates = [
            p
            for p in resolved.iterdir()
            if p.is_file() and not p.is_symlink() and not _excluded(p, resolved, patterns)
        ]
    else:
        candidates = []
        for path in resolved.rglob("*"):
            if path.is_symlink() or not path.is_file():
                continue
            if _excluded(path, resolved, patterns):
                continue
            candidates.append(path)
    return sorted(set(candidates), key=lambda p: p.as_posix()), []


def _expand_source(
    spec: SourceSpec,
    roots: tuple[Path, ...],
) -> tuple[list[Path], list[dict[str, Any]]]:
    files: list[Path] = []
    missing: list[dict[str, Any]] = []
    patterns = (*EXCLUDE_DEFAULTS, *spec.exclude)
    for raw in spec.paths:
        if any(char in raw for char in "*?["):
            matches = sorted(glob.glob(str(Path(raw).expanduser()), recursive=True))
            if not matches:
                missing.append(
                    {"source": spec.name, "path": raw, "reason": "glob matched nothing"}
                )
                continue
            for match in matches:
                found, missed = _expand_one(match, spec, roots, patterns)
                files.extend(found)
                missing.extend(missed)
            continue
        found, missed = _expand_one(raw, spec, roots, patterns)
        files.extend(found)
        missing.extend(missed)
    # Deduplicate while preserving deterministic order.
    unique_missing: dict[tuple[str, str, str], dict[str, Any]] = {}
    for item in missing:
        unique_missing[(item["source"], item["path"], item["reason"])] = item
    return sorted(set(files), key=lambda p: p.as_posix()), list(unique_missing.values())


def _head(path: Path, count: int) -> bytes:
    try:
        with path.open("rb") as fh:
            return fh.read(count)
    except OSError:
        return b""


def _looks_text(path: Path) -> bool:
    chunk = _head(path, 8192)
    if not chunk or b"\x00" in chunk:
        return False
    try:
        chunk.decode("utf-8")
    except UnicodeDecodeError:
        return False
    return True


def _mode_for(path: Path, requested: str) -> str:
    if requested != "auto":
        return requested
    suffix = path.suffix.lower()
    # Do not trust the extension alone: a .sqlite/.parquet file can be text or
    # another format. Probe the magic bytes and fall back to text/binary.
    if suffix in SQLITE_SUFFIXES:
        if _head(path, 16).startswith(b"SQLite format 3\x00"):
            return "sqlite"
        return "text" if _looks_text(path) else "binary"
    if suffix in PARQUET_SUFFIXES:
        if _head(path, 4) == b"PAR1":
            return "parquet"
        return "text" if _looks_text(path) else "binary"
    if suffix == ".npz":
        return "npz"
    if suffix in TEXT_SUFFIXES or (
        (path.name.lower() == ".lake_summary" or ".log." in path.name.lower())
        and _looks_text(path)
    ):
        return "text"
    return "binary"


def _inventory(
    config: dict[str, Any],
    plan: Plan,
    roots: tuple[Path, ...],
    covered: set[Path] | None = None,
) -> None:
    if covered is None:
        covered = {item.src.resolve() for item in plan.files}
    for raw_root in config["inventory_roots"]:
        root = Path(raw_root).expanduser()
        try:
            resolved_root = safe_directory_path(root, roots, must_exist=True)
        except (OSError, UnsafePathError):
            plan.warnings.append(f"inventory root unavailable: {raw_root}")
            continue
        if not resolved_root.is_dir():
            plan.warnings.append(f"inventory root is not a directory: {raw_root}")
            continue
        for path in resolved_root.rglob("*"):
            if path.is_symlink() or not path.is_file():
                continue
            if _excluded(path, resolved_root, EXCLUDE_DEFAULTS):
                continue
            if not any(fnmatch_match(path.name, pattern) for pattern in config["include_patterns"]):
                continue
            resolved = path.resolve()
            if resolved in covered:
                continue
            rel = resolved.relative_to(resolved_root).as_posix()
            plan.candidates.append(
                {
                    "path": rel,
                    "root_id": hashlib.sha256(str(resolved_root).encode()).hexdigest()[:12],
                    # Internal path used only to auto-include; stripped before
                    # it is written to the manifest/report.
                    "_absolute": str(resolved),
                    "mode": _mode_for(path, "auto"),
                    "bytes": path.stat().st_size,
                }
            )
    # Deterministic, bounded output.
    plan.candidates.sort(key=lambda item: item["path"])
    if len(plan.candidates) > 500:
        plan.warnings.append("inventory candidates truncated to 500 for reporting")
        plan.candidates = plan.candidates[:500]


def fnmatch_match(name: str, pattern: str) -> bool:
    import fnmatch

    return fnmatch.fnmatch(name, pattern)


def _public_candidates(candidates: Iterable[dict[str, Any]]) -> list[dict[str, Any]]:
    """Public, path-safe inventory entries (no absolute roots/internal paths)."""
    return [
        {
            "path": item.get("path", ""),
            "mode": item.get("mode", "auto"),
            "bytes": item.get("bytes", 0),
            **({"root_id": item["root_id"]} if "root_id" in item else {}),
        }
        for item in candidates
        if item.get("path")
    ]


def _auto_specs(
    config: dict[str, Any],
    plan: Plan,
    covered: set[Path],
) -> list[SourceSpec]:
    if not config["auto_include_candidates"]:
        return []
    added: list[SourceSpec] = []
    for candidate in plan.candidates:
        absolute = candidate.get("_absolute")
        if not absolute:
            continue
        path = Path(absolute)
        if path.resolve() in covered:
            continue
        added.append(
            SourceSpec(
                name=f"candidate:{candidate['path']}",
                paths=[absolute],
                mode=_mode_for(path, "auto"),
                sanitize=True,
                required=False,
                recursive=False,
            )
        )
        plan.auto_included.append(candidate["path"])
    return added


# ---------------------------------------------------------------------------
# Redaction/copy primitives
# ---------------------------------------------------------------------------

def _redact_text(text: str, redactor) -> str:
    return redactor(text)


def _scan_text_file(path: Path, redactor) -> list[dict[str, Any]]:
    try:
        text = path.read_text(encoding="utf-8", errors="replace")
    except OSError as exc:
        raise BackupError(f"cannot read {path}: {exc}") from exc
    return scan_text(text)


def _atomic_write(dst: Path, data: bytes, mode: int = 0o600) -> None:
    # dst is already inside the private staging directory.
    atomic_write_binary(dst, data, roots=(dst.parent,), mode=mode)


def _copy_binary(src: Path, dst: Path, redactor, allow_unredacted: bool) -> FileResult:
    findings: list[dict[str, Any]] = []
    # NPZ/NPY store Unicode arrays as UTF-16/UTF-32, so a raw UTF-8 scan can
    # miss tokens. Scan the common encodings with a small overlap.
    carry = b""
    with src.open("rb") as fh:
        while True:
            chunk = fh.read(1024 * 1024)
            if not chunk:
                break
            buffer = carry + chunk
            findings.extend(scan_text(buffer.decode("utf-8", errors="ignore")))
            # NPZ/NPY and other binaries can store Unicode as UTF-16/32 with
            # an arbitrary byte alignment; scan all four offsets.
            for offset in range(4):
                aligned = buffer[offset:]
                for encoding in ("utf-16-le", "utf-16-be", "utf-32-le", "utf-32-be"):
                    findings.extend(scan_text(aligned.decode(encoding, errors="ignore")))
            carry = buffer[-64:]
            if len(findings) > 500:
                break
    if findings and not allow_unredacted:
        raise BackupError(
            f"sensitive token/IP/path found in binary source and unredacted binaries "
            f"are not allowed: {src} ({len(findings)} finding(s))"
        )
    shutil.copyfile(src, dst)
    dst.chmod(0o600)
    return FileResult(
        path=dst.name,
        source="",
        mode="binary",
        action="copied_binary_scanned" if not findings else "copied_binary_unredacted",
        bytes=dst.stat().st_size,
        sha256=_sha256_file(dst),
        redacted=False,
        scanned=True,
        findings=len(findings),
    )


def _redact_sqlite(src: Path, dst: Path, redactor, pids: Sequence[int]) -> FileResult:
    try:
        source_uri = src.as_uri() + "?mode=ro"
        source = sqlite3.connect(source_uri, uri=True, timeout=30)
        destination = sqlite3.connect(dst)
    except sqlite3.DatabaseError as exc:
        raise BackupError(f"cannot open SQLite source {src}: {exc}") from exc
    try:
        source.backup(destination)
        _redact_sqlite_connection(destination, redactor)
        destination.commit()
        _verify_sqlite_redacted(destination, redactor)
    except Exception:
        destination.close()
        source.close()
        raise
    destination.close()
    source.close()
    return FileResult(
        path=dst.name,
        source="",
        mode="sqlite",
        action="redacted_sqlite",
        bytes=dst.stat().st_size,
        sha256=_sha256_file(dst),
        source_sha256=_sha256_file(src),
        redacted=True,
        scanned=True,
    )


def _quote_ident(name: str) -> str:
    return '"' + name.replace('"', '""') + '"'


def _redact_sqlite_connection(conn: sqlite3.Connection, redactor) -> None:
    cur = conn.cursor()
    tables = [
        row[0]
        for row in cur.execute(
            "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'"
        )
    ]
    for table in tables:
        info = cur.execute(f"PRAGMA table_info({_quote_ident(table)})").fetchall()
        text_cols = [
            row[1]
            for row in info
            if row[1] and row[2] and any(tok in row[2].upper() for tok in ("TEXT", "CHAR", "CLOB"))
        ]
        if not text_cols:
            continue
        pk_cols = [row[1] for row in info if row[5]]
        for column in text_cols:
            if pk_cols:
                select_cols = pk_cols + [column]
                sql = (
                    f"SELECT {', '.join(_quote_ident(c) for c in select_cols)} "
                    f"FROM {_quote_ident(table)}"
                )
                rows = cur.execute(sql).fetchall()
                key_indices = list(range(len(pk_cols)))
                value_index = len(pk_cols)
                where = " AND ".join(f"{_quote_ident(c)}=?" for c in pk_cols)
            else:
                rows = cur.execute(
                    f"SELECT rowid, {_quote_ident(column)} FROM {_quote_ident(table)}"
                ).fetchall()
                key_indices = [0]
                value_index = 1
                where = "rowid=?"
            for row in rows:
                value = row[value_index]
                if not isinstance(value, str):
                    continue
                redacted = redactor(value)
                if redacted == value:
                    continue
                key = tuple(row[i] for i in key_indices)
                params = [redacted, *key]
                cur.execute(
                    f"UPDATE {_quote_ident(table)} SET {_quote_ident(column)}=? WHERE {where}",
                    params,
                )


def _verify_sqlite_redacted(conn: sqlite3.Connection, redactor) -> None:
    cur = conn.cursor()
    tables = [
        row[0]
        for row in cur.execute(
            "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'"
        )
    ]
    findings: list[dict[str, Any]] = []
    for table in tables:
        info = cur.execute(f"PRAGMA table_info({_quote_ident(table)})").fetchall()
        text_cols = [
            row[1]
            for row in info
            if row[1] and row[2] and any(tok in row[2].upper() for tok in ("TEXT", "CHAR", "CLOB"))
        ]
        for column in text_cols:
            for (value,) in cur.execute(
                f"SELECT {_quote_ident(column)} FROM {_quote_ident(table)}"
            ):
                if isinstance(value, str):
                    findings.extend(scan_text(value))
    if findings:
        raise BackupError(
            f"SQLite redaction verification found {len(findings)} sensitive value(s)"
        )


def _redact_parquet(
    src: Path,
    dst: Path,
    redactor,
    *,
    allow_copy_without_pyarrow: bool = False,
) -> FileResult:
    try:
        import pyarrow as pa
        import pyarrow.parquet as pq
    except ImportError as exc:
        if not allow_copy_without_pyarrow:
            raise BackupError(
                "pyarrow is required for parquet column redaction; install "
                "pyarrow or set allow_parquet_copy_without_pyarrow=true to copy "
                f"parquet bytes without column redaction ({exc})"
            ) from exc
        # Explicit operator opt-in: copy the bytes, scan them, and label the
        # weaker guarantee in the manifest instead of pretending it was redacted.
        result = _copy_binary(src, dst, redactor, allow_unredacted=True)
        result.mode = "parquet"
        result.action = "copied_parquet_no_column_redaction"
        result.note = "pyarrow unavailable; parquet copied byte-scanned without column redaction"
        return result
    last_error: Exception | None = None
    table = None
    for _attempt in range(3):
        try:
            table = pq.read_table(src)
            break
        except Exception as exc:  # noqa: BLE001 - live writer may be replacing a part
            last_error = exc
            time.sleep(0.2)
    if table is None:
        raise BackupError(f"cannot read parquet {src}: {last_error}")
    try:
        for index, name in enumerate(table.column_names):
            field = table.schema.field(name)
            if pa.types.is_string(field.type) or pa.types.is_large_string(field.type):
                values = [
                    redactor(value) if isinstance(value, str) else value
                    for value in table.column(name).to_pylist()
                ]
                table = table.set_column(index, name, pa.array(values, type=field.type))
        pq.write_table(table, dst)
    except BackupError:
        raise
    except Exception as exc:
        raise BackupError(f"cannot redact parquet {src}: {exc}") from exc
    findings = scan_parquet(dst)
    if findings:
        raise BackupError(
            f"parquet redaction verification found {len(findings)} sensitive value(s)"
        )
    return FileResult(
        path=dst.name,
        source="",
        mode="parquet",
        action="redacted_parquet",
        bytes=dst.stat().st_size,
        sha256=_sha256_file(dst),
        source_sha256=_sha256_file(src),
        redacted=True,
        scanned=True,
    )


def _scan_binary_bytes(data: bytes) -> list[dict[str, Any]]:
    findings = list(scan_text(data.decode("utf-8", errors="ignore")))
    for offset in range(4):
        chunk = data[offset:]
        for encoding in ("utf-16-le", "utf-16-be", "utf-32-le", "utf-32-be"):
            findings.extend(scan_text(chunk.decode(encoding, errors="ignore")))
    return findings


def _redact_npz(src: Path, dst: Path, redactor) -> FileResult:
    """Redact U/S string members in-place (same dtype/length), copy numerics.

    Object arrays and non-.npy members with sensitive values fail closed
    (manual review) instead of being silently copied.
    """
    try:
        import io
        import zipfile

        import numpy as np
    except ImportError as exc:  # pragma: no cover - numpy is available in the repo env
        raise BackupError(f"numpy/zipfile required for NPZ redaction: {exc}") from exc

    def redact_fixed(value: str) -> str:
        redacted = redactor(value)
        if redacted == value:
            return value
        if len(redacted) >= len(value):
            return redacted[: len(value)]
        return redacted + "X" * (len(value) - len(redacted))

    try:
        with zipfile.ZipFile(src) as zin, zipfile.ZipFile(dst, "w") as zout:
            for info in zin.infolist():
                data = zin.read(info.filename)
                if info.filename.endswith(".npy"):
                    try:
                        arr = np.load(io.BytesIO(data), allow_pickle=False)
                    except Exception:  # noqa: BLE001 - opaque .npy fallback
                        findings = _scan_binary_bytes(data)
                        if findings:
                            raise BackupError(
                                f"NPZ opaque/non-npy member {info.filename} contains "
                                f"sensitive data ({len(findings)} finding(s)); manual review required"
                            )
                        zout.writestr(info, data)
                        continue
                    if arr.dtype.kind == "O":
                        raise BackupError(
                            f"NPZ object array in {info.filename} needs manual review"
                        )
                    if arr.dtype.kind in {"U", "S"}:
                        flat = arr.reshape(-1)
                        if arr.dtype.kind == "U":
                            values = [redact_fixed(str(x)) for x in flat]
                        else:
                            values = [
                                redact_fixed(x.decode("utf-8", errors="ignore"))
                                for x in flat
                            ]
                        new_arr = np.array(values, dtype=arr.dtype).reshape(arr.shape)
                        buf = io.BytesIO()
                        np.save(buf, new_arr, allow_pickle=False)
                        data = buf.getvalue()
                else:
                    findings = _scan_binary_bytes(data)
                    if findings:
                        raise BackupError(
                            f"NPZ non-npy member {info.filename} contains sensitive data "
                            f"({len(findings)} finding(s)); manual review required"
                        )
                zout.writestr(info, data)
    except BackupError:
        raise
    except Exception as exc:
        raise BackupError(f"cannot redact NPZ {src}: {exc}") from exc

    _verify_npz_redacted(src, dst)
    return FileResult(
        path=dst.name,
        source="",
        mode="npz",
        action="redacted_npz",
        bytes=dst.stat().st_size,
        sha256=_sha256_file(dst),
        source_sha256=_sha256_file(src),
        redacted=True,
        scanned=True,
    )


def _verify_npz_redacted(src: Path, dst: Path) -> None:
    try:
        import io
        import zipfile

        import numpy as np
    except ImportError as exc:
        raise BackupError(f"numpy/zipfile required for NPZ verification: {exc}") from exc
    try:
        with zipfile.ZipFile(src) as zin, zipfile.ZipFile(dst) as zout:
            if set(zin.namelist()) != set(zout.namelist()):
                raise BackupError("NPZ member list changed during redaction")
            for name in zin.namelist():
                src_data = zin.read(name)
                dst_data = zout.read(name)
                if not name.endswith(".npy"):
                    if src_data != dst_data:
                        raise BackupError(f"NPZ non-npy member changed: {name}")
                    continue
                src_arr = np.load(io.BytesIO(src_data), allow_pickle=False)
                dst_arr = np.load(io.BytesIO(dst_data), allow_pickle=False)
                if src_arr.dtype != dst_arr.dtype or src_arr.shape != dst_arr.shape:
                    raise BackupError(f"NPZ array dtype/shape changed: {name}")
                if src_arr.dtype.kind == "O":
                    raise BackupError(f"NPZ object array cannot be verified: {name}")
                if src_arr.dtype.kind in {"U", "S"}:
                    for value in dst_arr.reshape(-1):
                        text = (
                            str(value)
                            if src_arr.dtype.kind == "U"
                            else value.decode("utf-8", errors="ignore")
                        )
                        if scan_text(text):
                            raise BackupError(f"NPZ redaction verification failed: {name}")
                elif not np.array_equal(src_arr, dst_arr):
                    raise BackupError(f"NPZ numeric array changed: {name}")
    except BackupError:
        raise
    except Exception as exc:
        raise BackupError(f"cannot verify NPZ redaction {dst}: {exc}") from exc


def _process_file(
    src: Path,
    dst: Path,
    *,
    source_name: str,
    mode: str,
    sanitize: bool,
    redactor,
    allow_unredacted_binary: bool,
    allow_parquet_copy_without_pyarrow: bool = False,
) -> FileResult:
    if mode == "sqlite":
        result = _redact_sqlite(src, dst, redactor, [])
        result.source = source_name
        return result
    if mode == "parquet":
        result = _redact_parquet(
            src,
            dst,
            redactor,
            allow_copy_without_pyarrow=allow_parquet_copy_without_pyarrow,
        )
        result.source = source_name
        return result
    if mode == "npz":
        result = _redact_npz(src, dst, redactor)
        result.source = source_name
        return result
    if mode == "text":
        try:
            text = src.read_text(encoding="utf-8")
        except UnicodeDecodeError:
            # Not UTF-8 despite the suffix: treat as a binary and scan it.
            result = _copy_binary(src, dst, redactor, allow_unredacted_binary)
            result.source = source_name
            return result
        except OSError as exc:
            raise BackupError(f"cannot read text source {src}: {exc}") from exc
        findings = scan_text(text)
        redacted = _redact_text(text, redactor)
        if findings and not sanitize:
            # A text source explicitly opted out of redaction is refused for
            # upload; local-only handling is done by the caller.
            raise BackupError(
                f"sensitive value in text source and sanitize=false: {src} "
                f"({len(findings)} finding(s))"
            )
        _atomic_write(dst, redacted.encode("utf-8"), mode=0o600)
        return FileResult(
            path=dst.name,
            source=source_name,
            mode="text",
            action="redacted_text" if findings else "copied_clean_text",
            bytes=dst.stat().st_size,
            sha256=_sha256_file(dst),
            source_sha256=_sha256_file(src),
            redacted=bool(findings),
            scanned=True,
            findings=len(findings),
        )
    # binary
    result = _copy_binary(src, dst, redactor, allow_unredacted_binary)
    result.source = source_name
    return result


# ---------------------------------------------------------------------------
# Manifest/restoration point
# ---------------------------------------------------------------------------

def _build_manifest(
    *,
    run_id: str,
    created_at: str,
    config: dict[str, Any],
    files: list[FileResult],
    candidates: list[dict[str, Any]],
    missing: list[dict[str, Any]],
    errors: list[str],
    warnings: list[str],
    upload_enabled: bool,
) -> dict[str, Any]:
    entry_list: list[dict[str, Any]] = []
    for item in sorted(files, key=lambda entry: entry.path):
        entry: dict[str, Any] = {
            "path": item.path,
            "source": item.source,
            "mode": item.mode,
            "action": item.action,
            "bytes": item.bytes,
            "sha256": item.sha256,
            "source_sha256": item.source_sha256,
            "redacted": item.redacted,
            "scanned": item.scanned,
            "findings": item.findings,
            "skipped": item.skipped,
        }
        if item.restore_path:
            entry["restore_path"] = item.restore_path
        if item.note:
            entry["note"] = item.note
        entry_list.append(entry)
    return {
        "schema": MANIFEST_SCHEMA,
        "run_id": run_id,
        "created_at": created_at,
        "host": os.uname().nodename,
        "machine_id": _machine_id(),
        "config_sha256": config["config_sha256"],
        "retention_valid": config["retention_valid"],
        "upload_enabled": upload_enabled,
        "counts": {
            "files": len(files),
            "bytes": sum(item.bytes for item in files),
            "candidates": len(candidates),
            "missing": len(missing),
            "errors": len(errors),
            "restore_files": len(files),
        },
        "restore_roots": sorted(
            {spec.restore_root for spec in config["sources"] if spec.restore_root is not None}
        ),
        "sources": sorted({item.source for item in files if item.source}),
        "files": entry_list,
        "inventory_candidates": _public_candidates(candidates),
        "missing": missing,
        "errors": errors,
        "warnings": warnings,
    }


def _write_json_private(path: Path, payload: dict[str, Any]) -> None:
    text = json.dumps(payload, ensure_ascii=False, indent=2, sort_keys=True, default=str) + "\n"
    # The manifest/restoration point may include hostnames and relative paths;
    # still run the same text redactor and redact absolute internal paths
    # (pytest/temp paths included) before writing.
    from sanitize_for_upload import make_redactor

    safe = make_redactor()(text)
    safe = re.sub(
        r"(?<![\w:./])/(?:tmp|content|home|root)/[^\s\"'<>]*",
        "<REDACTED:PATH>",
        safe,
    )
    atomic_write_binary(path, safe.encode("utf-8"), roots=(path.parent,), mode=0o600)


def _write_restoration_point(run_dir: Path, *, status: str, upload_enabled: bool, remote: str | None, manifest_sha256: str | None, note: str = "") -> None:
    payload = {
        "schema": RESTORATION_SCHEMA,
        "run_id": run_dir.name,
        "status": status,  # building | local_only | valid
        "upload_enabled": upload_enabled,
        "remote": remote,
        "manifest_sha256": manifest_sha256,
        "updated_at": datetime.now(UTC).replace(microsecond=0).isoformat(),
        "note": note,
    }
    _write_json_private(run_dir / "_RESTORATION_POINT.json", payload)


def _manifest_sha256(run_dir: Path) -> str | None:
    manifest = run_dir / "manifest.json"
    if not manifest.is_file():
        return None
    return _sha256_file(manifest)


# ---------------------------------------------------------------------------
# Upload/verification/retention
# ---------------------------------------------------------------------------

def _verify_tree(local: Path, remote: Path) -> None:
    local_files = {p.relative_to(local).as_posix(): p for p in local.rglob("*") if p.is_file()}
    remote_files = {p.relative_to(remote).as_posix(): p for p in remote.rglob("*") if p.is_file()}
    missing = sorted(set(local_files) - set(remote_files))
    extra = sorted(set(remote_files) - set(local_files))
    if missing:
        raise BackupError(f"remote upload is missing files: {', '.join(missing[:10])}")
    if extra:
        raise BackupError(f"remote upload has unexpected files: {', '.join(extra[:10])}")
    for rel, local_path in local_files.items():
        if _sha256_file(local_path) != _sha256_file(remote_files[rel]):
            raise BackupError(f"remote SHA-256 mismatch: {rel}")


def _remote_upload(local_run: Path, gdrive_root: Path, run_id: str) -> Path:
    ensure_private_dir(gdrive_root)
    remote_tmp = gdrive_root / f".tmp-{run_id}"
    remote_final = gdrive_root / run_id
    if remote_tmp.exists() or remote_final.exists():
        raise BackupError(f"remote target already exists: {remote_final}")
    try:
        shutil.copytree(local_run, remote_tmp)
        _verify_tree(local_run, remote_tmp)
        os.replace(remote_tmp, remote_final)
    except Exception:
        shutil.rmtree(remote_tmp, ignore_errors=True)
        raise
    return remote_final


def _list_runs(root: Path) -> list[Path]:
    if not root.is_dir():
        return []
    runs: list[Path] = []
    for child in root.iterdir():
        if not child.is_dir() or not RUN_ID_RE.match(child.name):
            continue
        if (child / "manifest.json").is_file():
            runs.append(child)
    return sorted(runs, key=lambda p: p.name, reverse=True)


def _run_status(run_dir: Path) -> str:
    marker = run_dir / "_RESTORATION_POINT.json"
    if not marker.is_file():
        return "building"
    try:
        status = json.loads(marker.read_text(encoding="utf-8")).get("status")
    except (OSError, json.JSONDecodeError):
        return "invalid"
    return str(status) if status in {"building", "local_only", "valid"} else "invalid"


def _prune_root(root: Path, keep: int, *, dry_run: bool) -> list[str]:
    """Keep the newest *keep* valid runs; older valid runs are removed.

    Invalid/local_only/building runs are never deleted automatically.
    """
    removed: list[str] = []
    runs = _list_runs(root)
    valid = [run for run in runs if _run_status(run) == "valid"]
    if len(valid) <= keep:
        return removed
    for old in valid[keep:]:
        if dry_run:
            removed.append(old.name)
            continue
        try:
            shutil.rmtree(old)
            removed.append(old.name)
        except OSError as exc:
            raise BackupError(f"cannot prune old backup {old}: {exc}") from exc
    return removed


# ---------------------------------------------------------------------------
# Backup execution
# ---------------------------------------------------------------------------

def _tree_relative(spec: SourceSpec, src: Path) -> str | None:
    """POSIX path of *src* relative to ``spec.tree_root`` (None for flat specs)."""
    if spec.tree_root is None:
        return None
    root = Path(spec.tree_root).expanduser().resolve()
    try:
        relative = src.resolve().relative_to(root)
    except ValueError as exc:
        raise BackupError(f"source outside tree_root {root}: {src}") from exc
    rel_posix = relative.as_posix()
    if not rel_posix or rel_posix in {".", ""} or ".." in relative.parts:
        raise BackupError(f"unsafe relative path under tree_root: {rel_posix!r}")
    return rel_posix


def _restore_path_for(spec: SourceSpec, rel_posix: str) -> str:
    """Target-relative restore path: ``restore_root`` + tree-relative path."""
    prefix = (spec.restore_root or "").strip("/")
    out = f"{prefix}/{rel_posix}" if prefix else rel_posix
    if len(out) > RESTORE_PATH_MAX_LEN:
        raise BackupError(f"restore_path too long ({len(out)}): {out[:80]}...")
    if out.startswith("/") or "\\" in out or ".." in Path(out).parts:
        raise BackupError(f"unsafe restore_path: {out!r}")
    return out


def _load_sanitized_cache(cache_root: Path) -> dict[str, dict[str, Any]]:
    idx_path = cache_root / "index.json"
    if not idx_path.is_file():
        return {}
    try:
        data = json.loads(idx_path.read_text(encoding="utf-8"))
        return data if isinstance(data, dict) else {}
    except (OSError, ValueError):
        return {}


def _save_sanitized_cache(cache_root: Path, index: dict[str, dict[str, Any]]) -> None:
    cache_root.mkdir(mode=0o700, parents=True, exist_ok=True)
    os.chmod(cache_root, 0o700)
    _atomic_write(
        cache_root / "index.json",
        json.dumps(index, separators=(",", ":")).encode("utf-8"),
        mode=0o600,
    )


def _process_planned(
    config: dict[str, Any],
    planned: list[PlannedFile],
    staging: Path,
    *,
    allow_unredacted_binary: bool,
) -> tuple[list[FileResult], list[str], list[str]]:
    redactor = make_redactor()
    results: list[FileResult] = []
    errors: list[str] = []
    warnings: list[str] = []
    restore_seen: dict[str, str] = {}
    cache_enabled = bool(config.get("incremental_cache", True))
    cache_root = Path(config["local_backup_root"]) / ".sanitized_cache"
    cache_files_dir = cache_root / "files"
    cache_index = _load_sanitized_cache(cache_root) if cache_enabled else {}
    cache_dirty = False
    for index, item in enumerate(planned):
        safe_name = re.sub(r"[^A-Za-z0-9._-]+", "_", item.src.name)[:120] or "file"
        try:
            tree_rel = _tree_relative(item.spec, item.src)
        except BackupError as exc:
            errors.append(f"{item.spec.name}: {exc}")
            continue
        restore_path: str | None = None
        if tree_rel is not None:
            try:
                restore_path = _restore_path_for(item.spec, tree_rel)
            except BackupError as exc:
                errors.append(f"{item.spec.name}: {exc}")
                continue
            if restore_path in restore_seen:
                errors.append(
                    "restore_path collision: "
                    f"{restore_path!r} from {item.spec.name} and {restore_seen[restore_path]}"
                )
                continue
            restore_seen[restore_path] = item.spec.name
            dst = staging / "data" / item.spec.name / tree_rel
            dst.parent.mkdir(parents=True, exist_ok=True)
        else:
            destination_dir = staging / "data" / item.spec.name
            destination_dir.mkdir(parents=True, exist_ok=True)
            dst = destination_dir / f"{index:06d}_{safe_name}"
        mode = _mode_for(item.src, item.spec.mode)
        sanitize = (
            item.spec.sanitize
            if item.spec.sanitize is not None
            else mode in {"text", "sqlite", "parquet"}
        )
        try:
            st = item.src.stat()
            size = st.st_size
            mtime_ns = st.st_mtime_ns
        except OSError as exc:
            message = f"{item.spec.name}:{item.src}: {type(exc).__name__}: {exc}"
            if item.spec.required:
                errors.append(message)
            else:
                warnings.append("fonte opcional desapareceu durante o backup: " + message)
            continue
        if size > config["max_file_bytes"]:
            message = (
                f"{item.spec.name}:{item.src}: file too large "
                f"({size} > {config['max_file_bytes']} bytes)"
            )
            if item.spec.required:
                errors.append(message)
            else:
                warnings.append("fonte opcional ignorada: " + message)
            continue
        try:
            result = None
            ckey = f"{item.spec.name}:{item.src}"
            if cache_enabled and mode != "sqlite":
                ce = cache_index.get(ckey)
                if (
                    isinstance(ce, dict)
                    and ce.get("size") == size
                    and ce.get("mtime_ns") == mtime_ns
                    and ce.get("mode") == mode
                    and ce.get("sanitize") == sanitize
                ):
                    cached_file = cache_files_dir / str(ce.get("cache_name", ""))
                    if cached_file.is_file() and _sha256_file(cached_file) == ce.get("sha256"):
                        _atomic_write(dst, cached_file.read_bytes(), mode=0o600)
                        base_action = str(ce.get("action", "copied"))
                        result = FileResult(
                            path=dst.name,
                            source=item.spec.name,
                            mode=mode,
                            action=base_action if base_action.startswith("cached_") else f"cached_{base_action}",
                            bytes=int(ce["bytes"]),
                            sha256=str(ce["sha256"]),
                            source_sha256=str(ce["source_sha256"]),
                            redacted=bool(ce["redacted"]),
                            scanned=bool(ce["scanned"]),
                            findings=int(ce["findings"]),
                        )
            if result is None:
                result = _process_file(
                    item.src,
                    dst,
                    source_name=item.spec.name,
                    mode=mode,
                    sanitize=sanitize,
                    redactor=redactor,
                    allow_unredacted_binary=allow_unredacted_binary,
                    allow_parquet_copy_without_pyarrow=config.get(
                        "allow_parquet_copy_without_pyarrow", False
                    ),
                )
                if cache_enabled and mode != "sqlite" and dst.is_file():
                    cache_files_dir.mkdir(mode=0o700, parents=True, exist_ok=True)
                    cname = f"{result.sha256}.bin"
                    cfile = cache_files_dir / cname
                    if not cfile.is_file():
                        _atomic_write(cfile, dst.read_bytes(), mode=0o600)
                    cache_index[ckey] = {
                        "size": size,
                        "mtime_ns": mtime_ns,
                        "mode": mode,
                        "sanitize": sanitize,
                        "cache_name": cname,
                        "action": result.action,
                        "bytes": result.bytes,
                        "sha256": result.sha256,
                        "source_sha256": result.source_sha256,
                        "redacted": result.redacted,
                        "scanned": result.scanned,
                        "findings": result.findings,
                    }
                    cache_dirty = True
        except (FileNotFoundError, OSError) as exc:
            # Fontes de runtime (ex.: vetores de ativação) podem ser rotacionadas
            # enquanto o backup corre. Fonte opcional que desapareceu é warning,
            # não motivo para invalidar o run inteiro.
            message = f"{item.spec.name}:{item.src}: {type(exc).__name__}: {exc}"
            if item.spec.required:
                errors.append(message)
            else:
                warnings.append("fonte opcional desapareceu durante o backup: " + message)
            continue
        except Exception as exc:  # noqa: BLE001 - fail closed, never silently skip
            # A source that cannot be safely copied must not silently
            # disappear; record it and fail the run.
            errors.append(f"{item.spec.name}:{item.src}: {type(exc).__name__}: {exc}")
            continue
        result.path = dst.relative_to(staging).as_posix()
        result.restore_path = restore_path
        results.append(result)
    if cache_enabled and cache_dirty:
        _save_sanitized_cache(cache_root, cache_index)
    return results, errors, warnings


def build_plan(config: dict[str, Any], *, inventory_only: bool = False) -> Plan:
    roots = _read_roots(config)
    plan = Plan(sources=list(config["sources"]))
    if inventory_only:
        _inventory(config, plan, roots)
        return plan

    planned: list[PlannedFile] = []
    seen: set[Path] = set()
    for spec in plan.sources:
        files, missing = _expand_source(spec, roots)
        if missing:
            plan.missing.extend(missing)
        if missing and spec.required and not config["allow_missing_sources"]:
            plan.errors.append(f"{spec.name}: missing source path(s): " + ", ".join(m["path"] for m in missing))
        for src in files:
            resolved = src.resolve()
            if resolved in seen:
                continue
            seen.add(resolved)
            planned.append(PlannedFile(src, spec))

    _inventory(config, plan, roots, covered=set(seen))
    if config["auto_include_candidates"]:
        auto = _auto_specs(config, plan, seen)
        for spec in auto:
            files, missing = _expand_source(spec, roots)
            if missing:
                plan.missing.extend(missing)
            for src in files:
                resolved = src.resolve()
                if resolved in seen:
                    continue
                seen.add(resolved)
                planned.append(PlannedFile(src, spec))

    plan.files = planned
    if not plan.files and not plan.errors:
        plan.errors.append("no files matched the configured sources")
    return plan


def _write_failure_report(
    local_root: Path,
    run_id: str,
    config: dict[str, Any],
    plan: Plan,
    *,
    upload: bool,
    note: str,
) -> None:
    reports_dir = local_root / "reports"
    reports_dir.mkdir(mode=0o700, exist_ok=True)
    os.chmod(reports_dir, 0o700)
    report = {
        "schema": "omnimind-backup-report-v1",
        "run_id": run_id,
        "created_at": datetime.now(UTC).replace(microsecond=0).isoformat(),
        "status": "failed",
        "note": note,
        "upload_enabled": upload,
        "remote": None,
        "counts": {
            "files": 0,
            "bytes": 0,
            "candidates": len(plan.candidates),
            "missing": len(plan.missing),
            "errors": len(plan.errors),
        },
        "errors": plan.errors,
        "warnings": plan.warnings,
        "missing": plan.missing,
        "inventory_candidates": _public_candidates(plan.candidates),
    }
    _write_json_private(reports_dir / f"{run_id}-FAILED.json", report)


def _write_local_only_report(
    local_root: Path,
    run_id: str,
    config: dict[str, Any],
    plan: Plan,
    manifest: dict[str, Any],
    *,
    upload: bool,
    note: str,
) -> None:
    reports_dir = local_root / "reports"
    reports_dir.mkdir(mode=0o700, exist_ok=True)
    os.chmod(reports_dir, 0o700)
    report = {
        "schema": "omnimind-backup-report-v1",
        "run_id": run_id,
        "created_at": manifest.get("created_at"),
        "status": "local_only",
        "note": note,
        "upload_enabled": upload,
        "remote": None,
        "manifest_sha256": _manifest_sha256(local_root / run_id),
        "counts": manifest.get("counts"),
        "errors": [note],
        "warnings": plan.warnings,
        "missing": plan.missing,
        "inventory_candidates": _public_candidates(plan.candidates),
    }
    _write_json_private(reports_dir / f"{run_id}-LOCAL_ONLY.json", report)


def _pack_run_tar_bundle(run_dir: Path, run_id: str) -> Path:
    """Compress run_dir/data locally into a single .tar.gz before FUSE upload."""
    data_dir = run_dir / "data"
    tar_path = run_dir / f"{run_id}.tar.gz"
    use_pigz = shutil.which("pigz") is not None
    cmd = (
        ["tar", "-I", "pigz -p 4 -1", "-cf", str(tar_path), "-C", str(run_dir), "data"]
        if use_pigz
        else ["tar", "-czf", str(tar_path), "-C", str(run_dir), "data"]
    )
    subprocess.run(cmd, check=True)
    os.chmod(tar_path, 0o600)
    shutil.rmtree(data_dir, ignore_errors=True)
    return tar_path


def _upload_run(
    run_dir: Path,
    gdrive_root: Path,
    run_id: str,
    manifest_digest: str,
) -> str:
    gdrive_root = ensure_private_dir(gdrive_root)
    remote = _remote_upload(run_dir, gdrive_root, run_id)
    _verify_tree(run_dir, remote)
    _write_restoration_point(
        run_dir,
        status="valid",
        upload_enabled=True,
        remote=remote.name,
        manifest_sha256=manifest_digest,
        note="uploaded and verified",
    )
    _write_json_private(
        remote / "_RESTORATION_POINT.json",
        {
            "schema": RESTORATION_SCHEMA,
            "run_id": run_id,
            "status": "valid",
            "upload_enabled": True,
            "remote": run_id,
            "manifest_sha256": manifest_digest,
            "updated_at": datetime.now(UTC).replace(microsecond=0).isoformat(),
            "note": "uploaded and verified",
        },
    )
    return remote.name


def _plan_summary(plan: Plan) -> list[dict[str, Any]]:
    """Per-source coverage for dry-run/inventory evidence."""
    by_spec: dict[str, dict[str, Any]] = {}
    for item in plan.files:
        entry = by_spec.setdefault(
            item.spec.name,
            {
                "name": item.spec.name,
                "mode": item.spec.mode,
                "tree": item.spec.tree_root is not None,
                "restore_root": item.spec.restore_root,
                "files": 0,
                "bytes": 0,
                "sqlite": 0,
                "parquet": 0,
            },
        )
        entry["files"] += 1
        try:
            entry["bytes"] += item.src.stat().st_size
        except OSError:
            pass
        mode = _mode_for(item.src, item.spec.mode)
        if mode == "sqlite":
            entry["sqlite"] += 1
        elif mode == "parquet":
            entry["parquet"] += 1
    return [by_spec[name] for name in sorted(by_spec)]


def _restore_samples(plan: Plan, limit: int = 12) -> list[str]:
    samples: list[str] = []
    for item in plan.files:
        if item.spec.tree_root is None:
            continue
        try:
            rel = _tree_relative(item.spec, item.src)
            if rel is None:
                continue
            samples.append(_restore_path_for(item.spec, rel))
        except BackupError:
            continue
        if len(samples) >= limit:
            break
    return samples


def execute(config: dict[str, Any], *, dry_run: bool = False, upload_override: bool | None = None) -> int:
    upload = config["upload"] if upload_override is None else upload_override
    if upload and config["gdrive_root"] is None:
        print("ERROR: upload enabled without gdrive_root", file=sys.stderr)
        return 2
    if dry_run:
        plan = build_plan(config)
        print(
            json.dumps(
                {
                    "ok": not plan.errors,
                    "files": len(plan.files),
                    "restore_files": len(plan.files),
                    "specs": _plan_summary(plan),
                    "restore_samples": _restore_samples(plan),
                    "candidates": _public_candidates(plan.candidates),
                    "missing": plan.missing,
                    "errors": plan.errors,
                    "warnings": plan.warnings,
                },
                ensure_ascii=False,
                indent=2,
                default=str,
            )
        )
        return 0 if not plan.errors else 1

    local_root = ensure_private_dir(config["local_backup_root"])
    lock_path = local_root / ".supervisor.lock"
    lock_fd = os.open(lock_path, os.O_RDWR | os.O_CREAT, 0o600)
    try:
        try:
            fcntl.flock(lock_fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            print("ERROR: another backup supervisor holds the lock", file=sys.stderr)
            return 3
        run_id = datetime.now(UTC).strftime("%Y%m%dT%H%M%SZ") + "-" + os.urandom(4).hex()
        run_dir = local_root / run_id
        os.mkdir(run_dir, mode=0o700)
        os.chmod(run_dir, 0o700)
        staging = local_root / f".staging-{run_id}"
        os.mkdir(staging, mode=0o700)
        os.chmod(staging, 0o700)
        try:
            plan = build_plan(config)
            if plan.errors:
                _write_failure_report(
                    local_root, run_id, config, plan, upload=upload,
                    note="plan errors; no backup created",
                )
                shutil.rmtree(run_dir, ignore_errors=True)
                print("ERROR: backup plan errors: " + "; ".join(plan.errors[:5]), file=sys.stderr)
                return 1

            results, errors, warnings = _process_planned(
                config,
                plan.files,
                staging,
                allow_unredacted_binary=config["allow_unredacted_binary"],
            )
            if warnings:
                plan.warnings.extend(warnings)
            if any("unredacted" in result.action for result in results):
                plan.warnings.append(
                    "unredacted/sensitive binary content included only via explicit override"
                )
            if any(
                result.action == "copied_parquet_no_column_redaction" for result in results
            ):
                plan.warnings.append(
                    "pyarrow unavailable: parquet copied byte-scanned without column redaction"
                )
            if errors:
                plan.errors.extend(errors)
                _write_failure_report(
                    local_root, run_id, config, plan, upload=upload,
                    note="processing errors; no backup created: " + "; ".join(errors[:5]),
                )
                shutil.rmtree(run_dir, ignore_errors=True)
                print("ERROR: backup processing errors: " + "; ".join(errors[:5]), file=sys.stderr)
                return 1
            if not results:
                _write_failure_report(
                    local_root, run_id, config, plan, upload=upload,
                    note="no files processed",
                )
                shutil.rmtree(run_dir, ignore_errors=True)
                print("ERROR: no files processed", file=sys.stderr)
                return 1

            # Move staged data into the run directory (same filesystem).
            shutil.copytree(staging / "data", run_dir / "data")
            for path in (run_dir / "data").rglob("*"):
                if path.is_file():
                    os.chmod(path, 0o600)

            manifest = _build_manifest(
                run_id=run_id,
                created_at=datetime.now(UTC).replace(microsecond=0).isoformat(),
                config=config,
                files=results,
                candidates=plan.candidates,
                missing=plan.missing,
                errors=plan.errors,
                warnings=plan.warnings,
                upload_enabled=upload,
            )
            _write_json_private(run_dir / "manifest.json", manifest)
            manifest_digest = _manifest_sha256(run_dir)
            assert manifest_digest is not None
            remote_name: str | None = None
            gdrive_root: Path | None = None
            if upload:
                if config["gdrive_root"] is None:
                    raise BackupError("gdrive_root is not configured")
                try:
                    gdrive_root = ensure_private_dir(Path(config["gdrive_root"]))
                    _write_restoration_point(
                        run_dir,
                        status="building",
                        upload_enabled=True,
                        remote=None,
                        manifest_sha256=manifest_digest,
                        note="upload pending",
                    )
                    if config.get("tar_bundle", False):
                        _pack_run_tar_bundle(run_dir, run_id)
                    remote_name = _upload_run(
                        run_dir, gdrive_root, run_id, manifest_digest
                    )
                except Exception as exc:  # noqa: BLE001 - fail closed, keep local copy
                    note = f"upload failed; local copy kept: {type(exc).__name__}: {exc}"
                    _write_restoration_point(
                        run_dir,
                        status="local_only",
                        upload_enabled=True,
                        remote=None,
                        manifest_sha256=manifest_digest,
                        note=note,
                    )
                    _write_local_only_report(
                        local_root, run_id, config, plan, manifest,
                        upload=True, note=note,
                    )
                    print("ERROR: " + note, file=sys.stderr)
                    return 1
            else:
                _write_restoration_point(
                    run_dir,
                    status="valid",
                    upload_enabled=False,
                    remote=None,
                    manifest_sha256=manifest_digest,
                    note="local-only valid backup",
                )

            removed_local = _prune_root(local_root, config["retention_valid"], dry_run=False)
            removed_remote = (
                _prune_root(gdrive_root, config["retention_valid"], dry_run=False)
                if upload
                else []
            )
            report = {
                "schema": "omnimind-backup-report-v1",
                "run_id": run_id,
                "created_at": manifest["created_at"],
                "status": "valid",
                "upload_enabled": upload,
                "remote": remote_name,
                "counts": manifest["counts"],
                "restore_roots": manifest.get("restore_roots", []),
                "errors": plan.errors,
                "warnings": plan.warnings,
                "missing": plan.missing,
                "inventory_candidates": _public_candidates(plan.candidates),
                "removed_local": removed_local,
                "removed_remote": removed_remote,
            }
            reports_dir = local_root / "reports"
            reports_dir.mkdir(mode=0o700, exist_ok=True)
            os.chmod(reports_dir, 0o700)
            _write_json_private(reports_dir / f"{run_id}.json", report)
            print(
                json.dumps(
                    {
                        "ok": True,
                        "run_id": run_id,
                        "status": "valid",
                        "files": len(results),
                        "restore_files": manifest["counts"]["restore_files"],
                        "bytes": manifest["counts"]["bytes"],
                        "candidates": len(plan.candidates),
                        "remote": remote_name,
                        "removed_local": removed_local,
                        "removed_remote": removed_remote,
                    },
                    ensure_ascii=False,
                    default=str,
                )
            )
            return 0
        finally:
            shutil.rmtree(staging, ignore_errors=True)
    finally:
        os.close(lock_fd)


def _emit_backup_alert(ok: bool, detail: str) -> None:
    """Write backup_alert.json and publish to bus.sqlite so failures are never silent."""
    run_root = Path(os.environ.get("OMNIMIND_RUN_ROOT", str(Path.home() / ".local" / "share" / "omnimind" / "run")))
    try:
        run_root.mkdir(parents=True, exist_ok=True)
        alert_path = run_root / "backup_alert.json"
        payload = {
            "ts": time.time(),
            "ok": ok,
            "detail": detail[:2000],
        }
        _atomic_write(alert_path, (json.dumps(payload, ensure_ascii=False, indent=2) + "\n").encode("utf-8"), mode=0o600)
        bus_db = run_root / "bus" / "bus.sqlite"
        if bus_db.is_file():
            import sqlite3
            conn = sqlite3.connect(str(bus_db), timeout=2.0)
            try:
                conn.execute(
                    "INSERT INTO bus_events (ts, topic, origin, kind, payload_json) VALUES (?, ?, ?, ?, ?)",
                    (time.time(), "backup.alert", "backup_supervisor", "ok" if ok else "error", json.dumps(payload, ensure_ascii=False)),
                )
                conn.commit()
            finally:
                conn.close()
    except Exception:
        pass


def loop(config: dict[str, Any], *, interval: int | None = None) -> int:
    wait = interval or int(config["interval_seconds"])
    print(
        json.dumps(
            {
                "ok": True,
                "mode": "loop",
                "interval_seconds": wait,
                "local_backup_root": str(config["local_backup_root"]),
                "gdrive_root": str(config["gdrive_root"]) if config["gdrive_root"] else None,
            }
        )
    )
    while True:
        started = time.time()
        code = execute(config)
        if code != 0:
            # A failed run must not stop the supervisor; alert loudly and retry next tick.
            print(f"BACKUP_RUN_FAILED code={code}", file=sys.stderr)
            _emit_backup_alert(False, f"backup loop run failed with exit code {code}")
        else:
            _emit_backup_alert(True, "backup loop run succeeded")
        elapsed = time.time() - started
        time.sleep(max(0, wait - elapsed))


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="OmniMind private backup supervisor")
    parser.add_argument(
        "--config",
        type=Path,
        default=Path(os.getenv("OMNI_BACKUP_CONFIG", "config/backup_supervisor.json")),
        help="backup configuration JSON (0600 recommended)",
    )
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--once", action="store_true", help="run one backup and exit (default)")
    mode.add_argument("--loop", action="store_true", help="run continuously every interval_seconds")
    parser.add_argument("--interval", type=int, default=None, help="override loop interval seconds")
    parser.add_argument("--dry-run", action="store_true", help="plan only; write/upload nothing")
    parser.add_argument("--inventory", action="store_true", help="list coverage candidates and exit")
    parser.add_argument("--no-upload", action="store_true", help="local-only backup (no GDrive)")
    parser.add_argument("--allow-unredacted-binary", action="store_true", help="allow binaries with sensitive findings")
    parser.add_argument("--allow-missing-sources", action="store_true", help="do not fail when a configured source is missing")
    parser.add_argument("--keep", type=int, default=None, help="override valid retention (1..2)")
    parser.add_argument("--verbose", action="store_true")
    return parser


def main(argv: Sequence[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    config_path = args.config.expanduser()
    try:
        data = _load_json(config_path)
        config = _config_from(data, config_path)
        if args.keep is not None:
            if args.keep < 1 or args.keep > MAX_KEEP:
                print(f"ERROR: --keep must be 1..{MAX_KEEP}", file=sys.stderr)
                return 2
            config["retention_valid"] = args.keep
        if args.no_upload:
            config["upload"] = False
            config["gdrive_root"] = None
        if args.allow_unredacted_binary:
            config["allow_unredacted_binary"] = True
        if args.allow_missing_sources:
            config["allow_missing_sources"] = True
        if args.verbose:
            print(
                json.dumps(
                    {
                        "config": str(config_path),
                        "config_sha256": config["config_sha256"],
                        "local_backup_root": str(config["local_backup_root"]),
                        "gdrive_root": str(config["gdrive_root"]) if config["gdrive_root"] else None,
                        "upload": config["upload"],
                        "retention_valid": config["retention_valid"],
                        "interval_seconds": config["interval_seconds"],
                    },
                    ensure_ascii=False,
                    indent=2,
                )
            )
        if args.inventory:
            plan = build_plan(config, inventory_only=True)
            print(
                json.dumps(
                    {
                        "ok": not plan.errors,
                        "sources": [
                            {"name": s.name, "paths": s.paths, "mode": s.mode}
                            for s in config["sources"]
                        ],
                        "candidates": _public_candidates(plan.candidates),
                        "missing": plan.missing,
                        "errors": plan.errors,
                        "warnings": plan.warnings,
                    },
                    ensure_ascii=False,
                    indent=2,
                    default=str,
                )
            )
            return 0 if not plan.errors else 1
        if args.loop:
            return loop(config, interval=args.interval)
        return execute(config, dry_run=args.dry_run, upload_override=False if args.no_upload else None)
    except BackupError as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 2
    except UnsafePathError as exc:
        print(f"ERROR: unsafe path/config: {exc}", file=sys.stderr)
        return 2
    except OSError as exc:
        print(f"ERROR: {type(exc).__name__}: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())