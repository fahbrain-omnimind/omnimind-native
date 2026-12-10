#!/usr/bin/env python3
# SPDX-License-Identifier: CC-BY-NC-ND-4.0
"""Dry-run (default) / explicit apply purge planner for ephemeral data.

Default is dry-run: nothing is deleted. Apply requires an explicit retention
window and a backup directory; every delete is backed up and hash-verified
before removal. Central modules, cycle databases, audit/review metadata,
backups and executed records/metadata are preserved by default. Raw log
payloads and cache/temp files are retention-based candidates; derived data is
preserved unless --prune-derived is given.

This helper is not wired into the Rust daemon yet; it is the safe dry-run
reference implementation. The daemon must keep this policy (metadata-first,
no central/executed purge without backup and approval).
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import stat
import sys
import tempfile
from collections.abc import Iterable
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

SCHEMA = "avmm-purge-plan-v1"


def _default_roots() -> tuple[Path, Path]:
    """Return the default ephemeral roots under the system temp directory.

    The temp base is resolved by the standard library (honoring TMPDIR) instead
    of hard-coding a world-writable path. Outputs and backups below it are
    always placed in private 0700 directories created by :func:`_ensure_private_dir`.
    """
    base = Path(tempfile.gettempdir())
    return base / "omnimind", base / "data"


DEFAULT_ROOTS = _default_roots()
DEFAULT_EXCLUDE_DIRS = {".git", ".hg", ".svn"}

CYCLE_SUFFIXES = {".sqlite", ".sqlite3", ".db"}
ARCHIVE_SUFFIXES = {".tar", ".tar.gz", ".tgz", ".zip", ".gz"}
CENTRAL_DIRS = {
    "omnimind-native",
    "OMNIMIND-KILOMBO-LIVE",
    "omni_worker",
    "Doxihewu-OmniMind-Kernel",
    "omnimind-kilombo-sovereign",
    "omnimind-kilombo-sovereign-verified",
}
AUDIT_NAMES = {"findings.md", "manifest.json", "sanitize_report.json"}
METADATA_RE = re.compile(
    r"(audit|exec|manifest|summary|metadata|report|findings|state)", re.IGNORECASE
)


def _now() -> str:
    return datetime.now(UTC).replace(microsecond=0).isoformat()


def _sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def _ensure_safe_ancestors(path: Path) -> None:
    """Refuse paths below a non-sticky group/world-writable directory.

    A 0700 target only protects its contents if its parent cannot be used to
    rename/replace it. System temp directories normally have the sticky bit,
    which prevents other users from moving entries they do not own.
    """
    current = path.parent
    while True:
        if current.is_symlink():
            raise ValueError(f"refusing symlink parent directory: {current}")
        if current.exists():
            st = current.stat()
            if not stat.S_ISDIR(st.st_mode):
                raise ValueError(f"not a directory: {current}")
            if (st.st_mode & 0o022) and not (st.st_mode & stat.S_ISVTX):
                raise ValueError(
                    "parent directory is group/world-writable without sticky bit: "
                    f"{current}"
                )
            if current.parent == current:
                return
            current = current.parent
        else:
            if current.parent == current:
                return
            current = current.parent


def _ensure_private_dir(path: Path, *, create: bool = True) -> Path:
    """Return *path* as a private (0700) directory, or fail closed.

    Existing directories must be owned by the current user and must be private
    (no group/other permissions). Missing directories (and missing ancestors)
    are created with mode 0700 explicitly, never relying on the process umask.
    Symlinks are rejected so a shared parent cannot redirect writes.
    """
    path = path.expanduser()
    if path.is_symlink():
        raise ValueError(f"refusing symlink directory: {path}")
    _ensure_safe_ancestors(path)

    if path.exists():
        st = path.stat()
        if not stat.S_ISDIR(st.st_mode):
            raise ValueError(f"not a directory: {path}")
        if st.st_uid != os.geteuid():
            raise ValueError(f"directory not owned by current user: {path}")
        if st.st_mode & 0o077:
            raise ValueError(f"directory is not private (group/other permissions): {path}")
        return path

    if not create:
        raise FileNotFoundError(path)

    missing: list[Path] = []
    current = path
    while True:
        if current.is_symlink():
            raise ValueError(f"refusing symlink directory: {current}")
        if current.exists():
            break
        missing.append(current)
        if current.parent == current:
            break
        current = current.parent

    for directory in reversed(missing):
        try:
            directory.mkdir(mode=0o700)
        except FileExistsError:
            # Another process may have won the race; validate what exists now.
            pass
        if directory.is_symlink() or not directory.is_dir():
            raise ValueError(f"not a directory: {directory}")
        os.chmod(directory, 0o700)

    st = path.lstat()
    if not stat.S_ISDIR(st.st_mode):
        raise ValueError(f"not a directory: {path}")
    if st.st_uid != os.geteuid():
        raise ValueError(f"directory not owned by current user: {path}")
    if st.st_mode & 0o077:
        raise ValueError(f"directory is not private (group/other permissions): {path}")
    return path


def _safe_output_path(path: Path) -> Path:
    """Validate *path* for writing and return a symlink-free, private-parent path."""
    path = path.expanduser()
    if path.is_symlink():
        raise ValueError(f"refusing symlink output path: {path}")
    parent = path.parent.resolve()
    _ensure_private_dir(parent)
    candidate = parent / path.name
    if candidate.is_symlink():
        raise ValueError(f"refusing symlink output path: {candidate}")
    if candidate.exists() and candidate.is_dir():
        raise ValueError(f"output path is a directory: {candidate}")
    return candidate


def _rel(path: Path, root: Path) -> str:
    try:
        return path.relative_to(root).as_posix()
    except ValueError:
        return path.name


def classify(
    path: Path, root: Path, prune_derived: bool
) -> tuple[str, str]:
    """Return (category, reason). Preserves are the default for unknowns."""
    s = path.as_posix().lower()
    rel = _rel(path, root).lower()
    parts = Path(rel).parts
    parent = path.parent.name.lower()
    name = path.name.lower()

    if "/content/" in s or any(p in CENTRAL_DIRS for p in (x.lower() for x in path.parts)):
        return "central", "central/module/repo preserved"
    if path.suffix.lower() in CYCLE_SUFFIXES:
        return "cycle_db", "cycle database preserved (export first)"
    if any(p in {"audits", "reviews", "erika_review"} for p in parts) or name in AUDIT_NAMES:
        return "audit_metadata", "audit/review metadata preserved"
    if any(p in {"backups", "backup"} for p in parts) or (
        path.suffix.lower() in ARCHIVE_SUFFIXES
        and any(tok in rel for tok in ("backup", "archive"))
    ):
        return "backup", "backup/archive preserved"
    if any(p in {"executions", "runs", "execution"} for p in parts) or name.startswith(
        ("exec_", "execution_")
    ):
        return "executed", "executed data/metadata preserved"
    if parent in {"logs", "log"}:
        if METADATA_RE.search(name) or path.suffix.lower() in {".jsonl", ".json", ".md"}:
            return "executed", "log metadata/summary preserved"
        return "log_payload", "raw log payload (retention)"
    if any(p in {"cache", "tmp", "temp", "cached", "extractions", "downloads"} for p in parts):
        return "cache_temp", "cache/temp ephemeral (retention)"
    if any(p in {"vectors", "derivatives", "generated"} for p in parts):
        if prune_derived:
            return "derived_pruned", "derived data opted for retention pruning"
        return "derived", "derived data preserved by default (product?)"
    return "unknown", "unknown data preserved by default"


def iter_files(
    roots: list[Path], exclude_dirs: set[str], exclude_paths: set[Path]
) -> Iterable[tuple[Path, str]]:
    for root in roots:
        for dirpath, dirnames, filenames in os.walk(root, followlinks=False):
            dirnames[:] = sorted(d for d in dirnames if d not in exclude_dirs)
            for filename in sorted(filenames):
                path = Path(dirpath) / filename
                if path in exclude_paths:
                    continue
                if path.is_symlink():
                    yield path, "symlink"
                    continue
                try:
                    if not path.is_file():
                        continue
                except OSError:
                    continue
                yield path, "file"


def _age_days(path: Path, now: float) -> float:
    try:
        return max(0.0, (now - path.stat().st_mtime) / 86400.0)
    except OSError:
        return 0.0


def build_plan(
    roots: list[Path],
    retention_days: float,
    retention_source: str,
    prune_derived: bool,
    apply: bool,
    mode: str,
    max_items: int,
    max_bytes: int,
    backup_root: Path | None,
    exclude_dirs: set[str],
    exclude_paths: set[Path],
) -> dict[str, Any]:
    now = datetime.now(UTC).timestamp()
    items: list[dict[str, Any]] = []
    redacted: list[dict[str, Any]] = []
    counts = {
        "scanned": 0,
        "kept": 0,
        "planned_delete": 0,
        "deleted": 0,
        "quarantined": 0,
        "errors": 0,
        "symlinks_skipped": 0,
    }
    totals = {"scanned_bytes": 0, "delete_bytes": 0, "deleted_bytes": 0}
    truncated = False
    if backup_root is None:
        backup_root_resolved = None
    elif apply:
        backup_root_resolved = _ensure_private_dir(backup_root).resolve()
    else:
        backup_root_resolved = backup_root.resolve()
        if backup_root_resolved.exists():
            _ensure_private_dir(backup_root_resolved)

    for path, kind in iter_files(roots, exclude_dirs, exclude_paths):
        counts["scanned"] += 1
        try:
            size = path.stat().st_size
            mtime = path.stat().st_mtime
        except OSError as exc:
            counts["errors"] += 1
            items.append(
                {
                    "path": str(path),
                    "root": str(path.anchor),
                    "category": "unknown",
                    "reason": f"stat_failed: {exc}",
                    "action": "keep",
                    "size": None,
                    "mtime_epoch": None,
                    "sha256": None,
                }
            )
            continue

        totals["scanned_bytes"] += size
        if kind == "symlink":
            counts["symlinks_skipped"] += 1
            items.append(
                {
                    "path": str(path),
                    "root": str(path.anchor),
                    "category": "symlink",
                    "reason": "symlink skipped (not followed)",
                    "action": "keep",
                    "size": size,
                    "mtime_epoch": mtime,
                    "sha256": None,
                }
            )
            continue

        root_for_path = _nearest_root(path, roots)
        category, reason = classify(path, root_for_path, prune_derived)
        age_days = _age_days(path, now)
        deletable = category in {"cache_temp", "log_payload"} or (
            category == "derived_pruned"
        )
        old = age_days > retention_days
        action = "keep"
        if deletable and old and not truncated:
            if totals["delete_bytes"] + size > max_bytes or counts["planned_delete"] >= max_items:
                truncated = True
                reason = f"{reason}; limit reached (max_items/max_bytes)"
            else:
                action = "quarantine" if apply and mode == "quarantine" else "delete"
                counts["planned_delete"] += 1
                totals["delete_bytes"] += size

        item = {
            "path": str(path),
            "root": str(root_for_path),
            "category": category,
            "reason": reason,
            "action": action,
            "size": size,
            "mtime_epoch": mtime,
            "age_days": round(age_days, 6),
            "sha256": None,
        }
        if action in {"delete", "quarantine"}:
            digest, ok = _sha256_optional(path)
            item["sha256"] = digest
            item["sha256_computed"] = ok

        if apply and action in {"delete", "quarantine"} and backup_root_resolved is not None:
            rel = _rel(path, root_for_path)
            target = backup_root_resolved / ("quarantine" if action == "quarantine" else "files") / rel
            try:
                target.parent.mkdir(parents=True, exist_ok=True)
                if target.exists():
                    stem, suffix = target.stem, target.suffix
                    target = target.with_name(f"{stem}.{datetime.now(UTC).strftime('%Y%m%dT%H%M%SZ')}{suffix}")
                if action == "delete":
                    shutil.copy2(path, target)
                    src_hash = _sha256(path)
                    dst_hash = _sha256(target)
                    if src_hash != dst_hash:
                        raise RuntimeError("backup hash mismatch")
                    path.unlink()
                    item["action"] = "deleted"
                    item["backup"] = str(target)
                    counts["deleted"] += 1
                    totals["deleted_bytes"] += size
                else:
                    shutil.move(str(path), str(target))
                    item["action"] = "quarantined"
                    item["backup"] = str(target)
                    counts["quarantined"] += 1
                    totals["deleted_bytes"] += size
            except Exception as exc:  # noqa: BLE001
                item["action"] = "keep"
                item["error"] = f"apply_failed: {exc}"
                counts["errors"] += 1
                if action == "quarantine" and target.exists() and not path.exists():
                    # Move was attempted but a later step failed; keep the
                    # quarantined copy and report it as preserved.
                    item["backup"] = str(target)

        items.append(item)
        redacted.append(
            {
                "root": root_for_path.name,
                "path": _rel(path, root_for_path),
                "category": category,
                "action": item["action"],
                "size": size,
                "mtime_epoch": mtime,
                "sha256": item.get("sha256"),
                "reason": reason,
            }
        )

    # Remove empty prune directories after apply (never roots).
    if apply:
        root_set = {r.resolve() for r in roots}
        prune_parents = {
            p.parent
            for p in (Path(i["path"]) for i in items)
            if p.parent.name.lower() in {"cache", "tmp", "temp", "extractions", "downloads"}
            and p.parent.resolve() not in root_set
        }
        for directory in sorted(prune_parents, key=lambda p: len(p.parts), reverse=True):
            try:
                if directory.is_dir() and not any(directory.iterdir()):
                    directory.rmdir()
            except OSError:
                pass

    counts["kept"] = sum(1 for i in items if i["action"] == "keep")
    return {
        "schema": SCHEMA,
        "generated_at": _now(),
        "dry_run": not apply,
        "roots": [str(r) for r in roots],
        "policy": {
            "retention_days": retention_days,
            "retention_source": retention_source,
            "mode": mode,
            "prune_derived": prune_derived,
            "preserved_categories": [
                "central",
                "cycle_db",
                "audit_metadata",
                "backup",
                "executed",
                "derived",
                "unknown",
                "symlink",
            ],
            "retention_candidates": ["cache_temp", "log_payload", "derived_pruned"],
        },
        "limits": {"max_items": max_items, "max_bytes": max_bytes},
        "backup_dir": str(backup_root_resolved) if backup_root_resolved else None,
        "counts": counts,
        "totals_bytes": totals,
        "truncated": truncated,
        "items": items,
        "actions_redacted": redacted,
    }


def _nearest_root(path: Path, roots: list[Path]) -> Path:
    best = roots[0]
    best_len = -1
    for root in roots:
        try:
            path.relative_to(root)
        except ValueError:
            continue
        if len(root.parts) > best_len:
            best = root
            best_len = len(root.parts)
    return best


def _sha256_optional(path: Path) -> tuple[str | None, bool]:
    try:
        return _sha256(path), True
    except OSError:
        return None, False


def main() -> int:
    parser = argparse.ArgumentParser(description="Plan/apply a safe purge of ephemeral data.")
    parser.add_argument("--root", action="append", type=Path, default=None)
    parser.add_argument("--retention-days", type=float, default=None)
    parser.add_argument("--apply", action="store_true")
    parser.add_argument("--backup-dir", type=Path, default=None)
    parser.add_argument("--mode", choices=("delete", "quarantine"), default="delete")
    parser.add_argument("--prune-derived", action="store_true")
    parser.add_argument("--max-items", type=int, default=1000)
    parser.add_argument("--max-bytes", type=int, default=2 * 1024 ** 3)
    parser.add_argument("--exclude-dir", action="append", default=None)
    parser.add_argument("--out", type=Path, default=None)
    parser.add_argument("--public-report", action="store_true")
    args = parser.parse_args()

    roots = args.root or [Path(p) for p in DEFAULT_ROOTS]
    valid_roots: list[Path] = []
    for raw in roots:
        if raw.is_symlink():
            print(f"ERROR: root must not be a symlink: {raw}", file=sys.stderr)
            return 2
        root = raw.expanduser().resolve()
        if not root.is_dir():
            print(f"WARN: root not a directory: {root}", file=sys.stderr)
            continue
        if root in {Path("/"), Path("/home"), Path("/root"), Path("/usr"), Path("/etc"), Path("/var")}:
            print(f"ERROR: refusing unsafe root: {root}", file=sys.stderr)
            return 2
        valid_roots.append(root)
    if not valid_roots:
        print("ERROR: no valid roots", file=sys.stderr)
        return 2

    retention = args.retention_days
    retention_source = "explicit" if retention is not None else "default"
    if retention is None:
        retention = 7.0
    if args.apply and args.retention_days is None:
        parser.error("--retention-days is required with --apply")

    exclude_dirs = set(DEFAULT_EXCLUDE_DIRS)
    if args.exclude_dir:
        exclude_dirs.update(args.exclude_dir)
    backup_root = args.backup_dir
    if args.apply:
        if backup_root is None:
            backup_root = Path(tempfile.mkdtemp(prefix="avmm-purge-backups-"))
        else:
            backup_root = _ensure_private_dir(backup_root.expanduser())
    else:
        backup_root = None

    exclude_paths = set()
    if backup_root is not None:
        exclude_paths.add(backup_root)

    plan = build_plan(
        valid_roots,
        retention,
        retention_source,
        args.prune_derived,
        args.apply,
        args.mode,
        args.max_items,
        args.max_bytes,
        backup_root,
        exclude_dirs,
        exclude_paths,
    )

    if args.out is None:
        out = (
            Path(tempfile.mkdtemp(prefix="avmm-purgel-plan-"))
            / f"purge-plan-{_now().replace(':', '').replace('-', '')}.json"
        )
    else:
        out = _safe_output_path(args.out)
    out.write_text(json.dumps(plan, ensure_ascii=False, indent=2), encoding="utf-8")
    redacted_path = out.with_suffix(".redacted.json")
    redacted_path.write_text(
        json.dumps(
            {
                "schema": SCHEMA,
                "generated_at": plan["generated_at"],
                "dry_run": plan["dry_run"],
                "counts": plan["counts"],
                "totals_bytes": plan["totals_bytes"],
                "truncated": plan["truncated"],
                "actions": plan["actions_redacted"],
            },
            ensure_ascii=False,
            indent=2,
        ),
        encoding="utf-8",
    )

    if args.public_report:
        # Re-run the secret/path sanitizer on the public-safe projection.
        try:
            import importlib.util

            script = Path(__file__).resolve().parent / "sanitize_for_upload.py"
            spec = importlib.util.spec_from_file_location("sanitize_for_upload", script)
            if spec is None or spec.loader is None:
                print("ERROR: unable to load sanitize_for_upload.py", file=sys.stderr)
                return 2
            san = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(san)
            text = redacted_path.read_text(encoding="utf-8")
            findings = san.scan_text(text, [])
            if findings:
                print(f"SANITIZE: {len(findings)} findings in public report; refusing", file=sys.stderr)
                return 2
        except Exception as exc:  # noqa: BLE001
            print(f"WARN: public report sanitizer skipped: {exc}", file=sys.stderr)

    print(
        json.dumps(
            {
                "ok": True,
                "dry_run": plan["dry_run"],
                "out": str(out),
                "redacted_out": str(redacted_path),
                "counts": plan["counts"],
                "totals_bytes": plan["totals_bytes"],
                "truncated": plan["truncated"],
                "backup_dir": plan["backup_dir"],
            },
            ensure_ascii=False,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())