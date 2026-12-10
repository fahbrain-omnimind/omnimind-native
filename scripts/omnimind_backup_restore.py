#!/usr/bin/env python3
# SPDX-License-Identifier: CC-BY-NC-ND-4.0
"""Restore an OmniMind private backup run after verifying its manifest.

The backup layout is:

    <run>/manifest.json
    <run>/_RESTORATION_POINT.json      (status=valid after upload/verification)
    <run>/data/...                     (sanitized files; manifest paths use this prefix)

This tool verifies the restoration point, the manifest hash, every file hash,
and the absence of symlinks/unlisted files before copying ``data/`` to an empty
target. It never overwrites an existing non-empty target. Exit codes:
0 = restored/dry-run OK; 1 = verification/copy failure; 2 = usage/path error.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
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
        rel = path.relative_to(run_dir).as_posix()
        actual.add(rel)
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


def _restore(
    run_dir: Path,
    target: Path,
    *,
    dry_run: bool,
) -> dict[str, Any]:
    _, entries = _verify_run(run_dir)
    target = _validate_target(target, dry_run=dry_run)
    if dry_run:
        return {
            "ok": True,
            "dry_run": True,
            "run_id": run_dir.name,
            "files": len(entries),
            "bytes": sum(int(entry.get("bytes", 0)) for entry in entries),
            "target": str(target),
        }

    staging = target.parent / f".restore-{run_dir.name}-{os.urandom(4).hex()}"
    staging.mkdir(mode=0o700)
    try:
        for entry in entries:
            src = run_dir / entry["path"]
            rel = entry["path"][len("data/"):]
            dst = staging / rel
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(src, dst)
            os.chmod(dst, 0o600)
            if _sha256(dst) != entry["sha256"]:
                raise RestoreError(f"staged SHA-256 mismatch: {rel}")
        # Move the staged tree into the now-absent target.
        os.mkdir(target, mode=0o700)
        for child in staging.iterdir():
            shutil.move(str(child), str(target / child.name))
        # Final verification after the move.
        for entry in entries:
            rel = entry["path"][len("data/"):]
            if _sha256(target / rel) != entry["sha256"]:
                raise RestoreError(f"post-restore SHA-256 mismatch: {rel}")
        return {
            "ok": True,
            "dry_run": False,
            "run_id": run_dir.name,
            "files": len(entries),
            "bytes": sum(int(entry.get("bytes", 0)) for entry in entries),
            "target": str(target),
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
                    "created_at": manifest.get("created_at"),
                }
            )
    return out


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="Verify and restore an OmniMind backup run")
    parser.add_argument("--run-dir", type=Path, help="local run directory to restore")
    parser.add_argument("--run-id", type=str, help="run id to find in --local-root or --gdrive-root")
    parser.add_argument("--local-root", type=Path, default=temp_root() / "omnimind_backups")
    parser.add_argument(
        "--gdrive-root",
        type=Path,
        default=Path("/content/drive/MyDrive/omnimind_native_backups"),
    )
    parser.add_argument("--target", type=Path, help="empty/nonexistent private target directory")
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
                p for p in _supervisor_list_runs(local_root) + _supervisor_list_runs(gdrive_root) if p.name == args.run_id
            ]
            if not candidates:
                # Fall back to scanning without requiring a valid marker.
                candidates = [
                    p for p in _supervisor_list_runs(local_root) + _supervisor_list_runs(gdrive_root) if p.name == args.run_id
                ]
            if not candidates:
                raise RestoreError(f"run not found: {args.run_id}")
            run_dir = candidates[0]
        else:
            raise RestoreError("--run-dir, --run-id, or --list is required")
        if args.target is None:
            raise RestoreError("--target is required unless --list/--dry-run display")
        target = args.target.expanduser()
        result = _restore(run_dir, target, dry_run=args.dry_run)
        if not args.dry_run:
            _write_report(target, result)
        print(json.dumps(result, ensure_ascii=False, indent=2))
        return 0
    except (RestoreError, UnsafePathError, OSError) as exc:
        print(f"ERROR: {type(exc).__name__}: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())