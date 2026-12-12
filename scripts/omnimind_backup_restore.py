#!/usr/bin/env python3
# SPDX-License-Identifier: CC-BY-NC-ND-4.0
"""Restore an OmniMind private backup run after verifying its manifest.

The backup layout is::

    <run>/manifest.json
    <run>/_RESTORATION_POINT.json      (status=valid after upload/verification)
    <run>/data/...                     (sanitized files; manifest paths use this prefix)

Every manifest entry may carry a ``restore_path`` (the path the file had in the
live runtime, e.g. ``integration-loop/state.sqlite``). Runs written before that
field existed are restored with the legacy layout (``data/`` prefix stripped).

This tool verifies the restoration point, the manifest hash, every file hash,
the safety of every restore path, and the absence of symlinks/unlisted files
before copying into a private, empty/nonexistent target. It never overwrites a
non-empty target. After copying it re-hashes every file and, when possible,
runs ``PRAGMA integrity_check`` on SQLite files and reads Parquet metadata.

Exit codes:
0 = restored/dry-run OK; 1 = verification/copy/integrity failure;
2 = usage/path error.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import sqlite3
import sys
import time
from collections.abc import Sequence
from pathlib import Path
from typing import Any

SCRIPTS = Path(__file__).resolve().parent
if str(SCRIPTS) not in sys.path:
    sys.path.insert(0, str(SCRIPTS))

from omnimind_backup_supervisor import (
    _list_runs as _supervisor_list_runs,
)
from omnimind_backup_supervisor import (
    _manifest_sha256 as _supervisor_manifest_sha256,
)
from omnimind_backup_supervisor import (
    _run_status as _supervisor_run_status,
)
from omnimind_backup_supervisor import (
    _write_json_private,
)
from path_safety import (
    UnsafePathError,
    safe_directory_path,
    temp_root,
)

RESTORE_PATH_MAX_LEN = 240
SQLITE_SUFFIXES = {".sqlite", ".sqlite3", ".db"}


class RestoreError(RuntimeError):
    pass


def _sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def _load_marker(run_dir: Path) -> dict[str, Any]:
    marker = run_dir / "_RESTORATION_POINT.json"
    if not marker.is_file():
        raise RestoreError(f"restoration point missing: {marker}")
    try:
        data = json.loads(marker.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise RestoreError(f"invalid restoration point {marker}: {exc}") from exc
    if data.get("status") != "valid":
        raise RestoreError(f"restoration point is not valid: {data.get('status')!r}")
    return data


def _entry_restore_rel(entry: dict[str, Any]) -> str:
    """Target-relative destination for a manifest entry, validated."""
    rel = entry.get("restore_path")
    if rel is None:
        backup_path = entry.get("path")
        if not isinstance(backup_path, str) or not backup_path.startswith("data/"):
            raise RestoreError(f"manifest path is not under data/: {backup_path!r}")
        rel = backup_path[len("data/"):]
    if not isinstance(rel, str) or not rel:
        raise RestoreError(f"invalid restore path: {rel!r}")
    if len(rel) > RESTORE_PATH_MAX_LEN:
        raise RestoreError(f"restore path too long: {rel[:80]}...")
    if rel.startswith("/") or "\\" in rel:
        raise RestoreError(f"unsafe restore path: {rel!r}")
    parts = Path(rel).parts
    if any(part in {"..", ""} for part in parts) or "." in parts:
        raise RestoreError(f"unsafe restore path: {rel!r}")
    return rel


def _verify_run(run_dir: Path) -> tuple[dict[str, Any], list[dict[str, Any]]]:
    run_dir = safe_directory_path(run_dir, None, must_exist=True)
    marker = _load_marker(run_dir)
    manifest_path = run_dir / "manifest.json"
    if not manifest_path.is_file():
        raise RestoreError("manifest.json missing")
    manifest_digest = _supervisor_manifest_sha256(run_dir)
    if marker.get("manifest_sha256") != manifest_digest:
        raise RestoreError("restoration point manifest hash mismatch")
    try:
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise RestoreError(f"invalid manifest: {exc}") from exc
    if manifest.get("schema") != "omnimind-backup-manifest-v1":
        raise RestoreError("unsupported manifest schema")
    entries = manifest.get("files")
    if not isinstance(entries, list):
        raise RestoreError("manifest files must be a list")

    manifest_paths: set[str] = set()
    restore_paths: set[str] = set()
    for entry in entries:
        rel = entry.get("path")
        if not isinstance(rel, str) or not rel.startswith("data/"):
            raise RestoreError(f"manifest path is not under data/: {rel!r}")
        if Path(rel).is_absolute() or ".." in Path(rel).parts:
            raise RestoreError(f"unsafe manifest path: {rel!r}")
        if rel in manifest_paths:
            raise RestoreError(f"duplicate manifest path: {rel}")
        manifest_paths.add(rel)
        source = run_dir / rel
        if source.is_symlink() or not source.is_file():
            raise RestoreError(f"manifest file missing or not regular: {rel}")
        if _sha256(source) != entry.get("sha256"):
            raise RestoreError(f"SHA-256 mismatch: {rel}")
        restore_rel = _entry_restore_rel(entry)
        if restore_rel in restore_paths:
            raise RestoreError(f"duplicate restore path: {restore_rel}")
        restore_paths.add(restore_rel)

    # Reject symlinks/unlisted files under data/ (tamper or partial backup).
    actual: set[str] = set()
    data_root = run_dir / "data"
    if not data_root.is_dir():
        raise RestoreError("data/ directory missing")
    for path in data_root.rglob("*"):
        if path.is_symlink():
            raise RestoreError(f"symlink in backup data tree: {path.relative_to(run_dir).as_posix()}")
        if not path.is_file():
            continue
        actual.add(path.relative_to(run_dir).as_posix())
    extra = sorted(actual - manifest_paths)
    missing = sorted(manifest_paths - actual)
    if extra:
        raise RestoreError(f"unlisted files in backup: {', '.join(extra[:10])}")
    if missing:
        raise RestoreError(f"manifest files missing from data/: {', '.join(missing[:10])}")
    return manifest, entries


def _validate_target(target: Path, *, dry_run: bool) -> Path:
    target = target.expanduser()
    if target.is_symlink():
        raise RestoreError(f"refusing symlink target: {target}")
    if target.exists():
        if not target.is_dir():
            raise RestoreError(f"target is not a directory: {target}")
        if any(target.iterdir()):
            raise RestoreError(f"target is not empty: {target}")
        st = target.stat()
        if st.st_uid != os.geteuid() or (st.st_mode & 0o077):
            raise RestoreError(f"target must be private 0700 and owned by the current user: {target}")
    else:
        if not target.parent.exists() or not target.parent.is_dir():
            raise RestoreError(f"target parent does not exist: {target.parent}")
    if not dry_run and target.exists():
        # Empty and private; remove so the staged tree can be moved cleanly.
        target.rmdir()
    return target


def _mkdir_private(path: Path) -> None:
    """Create *path* (and parents inside the staging tree) as private 0700."""
    missing: list[Path] = []
    current = path
    while not current.exists():
        missing.append(current)
        if current.parent == current:
            break
        current = current.parent
    for directory in reversed(missing):
        directory.mkdir(mode=0o700)
        os.chmod(directory, 0o700)


def _check_integrity(target: Path, entries: list[dict[str, Any]]) -> dict[str, Any]:
    """Post-restore integrity: SHA is checked by the caller; here SQL/Parquet.

    SQLite is opened with ``immutable=1``: the restored file is quiescent and
    has no separate WAL, and a plain read-only open would create ``-wal``/
    ``-shm`` sidecars inside the freshly restored tree. Any sidecar created
    anyway is removed (a restore target is fresh by construction and the
    backup never contains WAL/SHM files).
    """
    report: dict[str, Any] = {
        "sqlite_checked": 0,
        "sqlite_ok": 0,
        "sqlite_rows": 0,
        "parquet_checked": 0,
        "parquet_ok": 0,
        "parquet_rows": 0,
        "parquet_skipped_no_pyarrow": 0,
        "errors": [],
    }
    manifest_paths = {_entry_restore_rel(entry) for entry in entries}
    for entry in entries:
        rel = _entry_restore_rel(entry)
        path = target / rel
        mode = entry.get("mode")
        if mode == "sqlite" or (mode not in {"parquet"} and path.suffix.lower() in SQLITE_SUFFIXES):
            report["sqlite_checked"] += 1
            try:
                conn = sqlite3.connect(f"file:{path}?mode=ro&immutable=1", uri=True)
                try:
                    status = conn.execute("PRAGMA integrity_check").fetchone()
                    verdict = status[0] if status else "no result"
                    if verdict != "ok":
                        report["errors"].append(f"sqlite integrity_check failed: {rel}: {verdict}")
                        continue
                    tables = [
                        row[0]
                        for row in conn.execute(
                            "SELECT name FROM sqlite_master WHERE type='table' "
                            "AND name NOT LIKE 'sqlite_%'"
                        )
                    ]
                    for table in tables:
                        quoted = '"' + table.replace('"', '""') + '"'
                        try:
                            report["sqlite_rows"] += conn.execute(
                                f"SELECT COUNT(*) FROM {quoted}"
                            ).fetchone()[0]
                        except sqlite3.DatabaseError as exc:
                            report["errors"].append(f"sqlite count failed: {rel}:{table}: {exc}")
                finally:
                    conn.close()
                report["sqlite_ok"] += 1
            except sqlite3.DatabaseError as exc:
                report["errors"].append(f"sqlite open failed: {rel}: {exc}")
            finally:
                for suffix in ("-wal", "-shm", "-journal"):
                    sidecar = path.with_name(path.name + suffix)
                    side_rel = rel + suffix
                    if side_rel in manifest_paths:
                        continue
                    try:
                        sidecar.unlink()
                    except FileNotFoundError:
                        pass
                    except OSError:
                        pass
        elif mode == "parquet":
            try:
                import pyarrow.parquet as pq
            except ImportError:
                report["parquet_skipped_no_pyarrow"] += 1
                continue
            report["parquet_checked"] += 1
            try:
                meta = pq.ParquetFile(path).metadata
                report["parquet_rows"] += meta.num_rows
                report["parquet_ok"] += 1
            except Exception as exc:  # noqa: BLE001 - surface as integrity failure
                report["errors"].append(f"parquet read failed: {rel}: {exc}")
    return report


def _current_machine_id() -> str | None:
    """Best-effort local machine identity; None when unavailable."""
    for path in (Path("/etc/machine-id"), Path("/var/lib/dbus/machine-id")):
        try:
            value = path.read_text(encoding="utf-8").strip()
        except OSError:
            continue
        if value:
            return value
    return None


def _restore(
    run_dir: Path,
    target: Path | None,
    *,
    dry_run: bool,
    allow_foreign_machine: bool = False,
) -> dict[str, Any]:
    manifest, entries = _verify_run(run_dir)
    backup_machine = manifest.get("machine_id")
    current_machine = _current_machine_id()
    foreign_machine = bool(
        isinstance(backup_machine, str)
        and backup_machine
        and current_machine
        and backup_machine != current_machine
    )
    if foreign_machine and not allow_foreign_machine:
        raise RestoreError(
            "backup was created on another machine "
            f"({backup_machine[:12]}... != {current_machine[:12]}...); "
            "use --allow-foreign-machine only for an intentional migration"
        )
    common = {
        "machine_id": backup_machine,
        "current_machine_id": current_machine,
        "foreign_machine": foreign_machine,
    }
    if target is None:
        if not dry_run:
            raise RestoreError("--target is required to restore")
        return {
            "ok": True,
            "dry_run": True,
            "run_id": run_dir.name,
            "files": len(entries),
            "bytes": sum(int(entry.get("bytes", 0)) for entry in entries),
            "restore_files": len(entries),
            "layout": "restore_path" if manifest.get("restore_roots") is not None else "legacy",
            "restore_roots": manifest.get("restore_roots", []),
            "target": None,
            **common,
        }
    target = _validate_target(target, dry_run=dry_run)
    if dry_run:
        return {
            "ok": True,
            "dry_run": True,
            "run_id": run_dir.name,
            "files": len(entries),
            "bytes": sum(int(entry.get("bytes", 0)) for entry in entries),
            "restore_files": len(entries),
            "layout": "restore_path" if manifest.get("restore_roots") is not None else "legacy",
            "restore_roots": manifest.get("restore_roots", []),
            "target": str(target),
            **common,
        }

    staging = target.parent / f".restore-{run_dir.name}-{os.urandom(4).hex()}"
    staging.mkdir(mode=0o700)
    os.chmod(staging, 0o700)
    try:
        for entry in entries:
            src = run_dir / entry["path"]
            rel = _entry_restore_rel(entry)
            dst = staging / rel
            _mkdir_private(dst.parent)
            shutil.copyfile(src, dst)
            os.chmod(dst, 0o600)
            if _sha256(dst) != entry["sha256"]:
                raise RestoreError(f"staged SHA-256 mismatch: {rel}")
        # Move the staged tree into the now-absent target.
        os.mkdir(target, mode=0o700)
        os.chmod(target, 0o700)
        for child in staging.iterdir():
            shutil.move(str(child), str(target / child.name))
        # Final verification after the move: bytes + SQLite/Parquet integrity.
        for entry in entries:
            rel = _entry_restore_rel(entry)
            if _sha256(target / rel) != entry["sha256"]:
                raise RestoreError(f"post-restore SHA-256 mismatch: {rel}")
        integrity = _check_integrity(target, entries)
        if integrity["errors"]:
            raise RestoreError(
                "post-restore integrity failure: " + "; ".join(integrity["errors"][:5])
            )
        # Directory modes must stay private even if the process umask was loose.
        for path in [target, *target.rglob("*")]:
            if path.is_dir() and not path.is_symlink():
                os.chmod(path, 0o700)
        return {
            "ok": True,
            "dry_run": False,
            "run_id": run_dir.name,
            "files": len(entries),
            "bytes": sum(int(entry.get("bytes", 0)) for entry in entries),
            "restore_files": len(entries),
            "layout": "restore_path" if manifest.get("restore_roots") is not None else "legacy",
            "restore_roots": manifest.get("restore_roots", []),
            "target": str(target),
            "integrity": integrity,
            **common,
        }
    finally:
        shutil.rmtree(staging, ignore_errors=True)


def _write_report(target: Path, payload: dict[str, Any]) -> Path:
    report = dict(payload)
    report["schema"] = "omnimind-backup-restore-report-v1"
    report["finished_at"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    path = target / "_RESTORE_REPORT.json"
    _write_json_private(path, report)
    return path


def _list_runs(local_root: Path, gdrive_root: Path) -> list[dict[str, Any]]:
    out: list[dict[str, Any]] = []
    for label, root in (("local", local_root), ("gdrive", gdrive_root)):
        for run in _supervisor_list_runs(root):
            status = _supervisor_run_status(run)
            if status != "valid":
                continue
            try:
                manifest = json.loads((run / "manifest.json").read_text(encoding="utf-8"))
                counts = manifest.get("counts", {})
                digest = _supervisor_manifest_sha256(run)
            except (OSError, json.JSONDecodeError):
                continue
            out.append(
                {
                    "location": label,
                    "run_id": run.name,
                    "status": status,
                    "manifest_sha256": digest,
                    "counts": counts,
                    "restore_roots": manifest.get("restore_roots", []),
                    "created_at": manifest.get("created_at"),
                }
            )
    return out


def _latest_valid(
    local_root: Path,
    gdrive_root: Path,
    *,
    source: str,
) -> Path:
    """Newest valid run; the private GDrive is the authoritative source by default."""
    roots: tuple[tuple[str, Path], ...]
    if source == "local":
        roots = (("local", local_root),)
    elif source == "gdrive":
        roots = (("gdrive", gdrive_root),)
    else:
        # Never walk /content/drive recursively: _supervisor_list_runs only
        # reads the immediate children of the backup root.
        roots = (("gdrive", gdrive_root), ("local", local_root))
    for _label, root in roots:
        valid = [run for run in _supervisor_list_runs(root) if _supervisor_run_status(run) == "valid"]
        if valid:
            return valid[0]  # _list_runs sorts newest-first by run id
    raise RestoreError(f"no valid backup run found in {', '.join(str(r) for _l, r in roots)}")


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="Verify and restore an OmniMind backup run")
    parser.add_argument("--run-dir", type=Path, help="local run directory to restore")
    parser.add_argument("--run-id", type=str, help="run id to find in --local-root or --gdrive-root")
    parser.add_argument(
        "--latest",
        action="store_true",
        help="use the newest valid run (see --source) instead of --run-id",
    )
    parser.add_argument(
        "--source",
        choices=("auto", "local", "gdrive"),
        default="auto",
        help="where --latest looks; auto prefers the private gdrive root (default)",
    )
    parser.add_argument("--local-root", type=Path, default=temp_root() / "omnimind_backups")
    parser.add_argument(
        "--gdrive-root",
        type=Path,
        default=Path(
            os.environ.get(
                "OMNI_BACKUP_ROOT",
                str(temp_root() / "omnimind_backups"),
            )
        ),
    )
    parser.add_argument(
        "--allow-foreign-machine",
        action="store_true",
        help="allow restoring a run created on another machine (intentional migration)",
    )
    parser.add_argument(
        "--target",
        type=Path,
        help="empty/nonexistent private target directory (not required with --dry-run/--list)",
    )
    parser.add_argument("--dry-run", action="store_true", help="verify only; write nothing")
    parser.add_argument("--list", action="store_true", help="list valid runs and exit")
    return parser


def main(argv: Sequence[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    local_root = args.local_root.expanduser()
    gdrive_root = args.gdrive_root.expanduser()
    try:
        if args.list:
            runs = _list_runs(local_root, gdrive_root)
            print(json.dumps({"ok": True, "runs": runs}, ensure_ascii=False, indent=2))
            return 0
        if args.run_dir is not None:
            run_dir = safe_directory_path(args.run_dir, None, must_exist=True)
        elif args.run_id:
            candidates = [
                p
                for p in _supervisor_list_runs(local_root) + _supervisor_list_runs(gdrive_root)
                if p.name == args.run_id
            ]
            if not candidates:
                raise RestoreError(f"run not found: {args.run_id}")
            run_dir = candidates[0]
        elif args.latest:
            run_dir = _latest_valid(local_root, gdrive_root, source=args.source)
        else:
            raise RestoreError("--run-dir, --run-id, --latest, or --list is required")
        if args.target is None and not (args.dry_run or args.list):
            raise RestoreError("--target is required unless --list/--dry-run")
        if args.dry_run and args.target is not None:
            _validate_target(args.target.expanduser(), dry_run=True)
        result = _restore(
            run_dir,
            args.target,
            dry_run=args.dry_run,
            allow_foreign_machine=args.allow_foreign_machine,
        )
        if not args.dry_run:
            assert args.target is not None
            _write_report(args.target.expanduser(), result)
        print(json.dumps(result, ensure_ascii=False, indent=2))
        return 0
    except (RestoreError, UnsafePathError, OSError) as exc:
        print(f"ERROR: {type(exc).__name__}: {exc}", file=sys.stderr)
        return 1
    except sqlite3.DatabaseError as exc:
        print(f"ERROR: sqlite: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
