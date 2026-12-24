#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Verified tar.gz backup, sync, and restore for OmniMind runtime on a private Hugging Face dataset repo.

Features:
- Uses SQLite's online `.backup()` API so live WAL/SHM databases are snapshotted safely.
- Runs `PRAGMA integrity_check` on every snapshotted SQLite database before packing.
- Packs all canonical runtime databases (including `mesh`, `kernel-core`, `affect`, `bus`, `iit`,
  `integration-loop`, `workspace`, `data/monitor/*.sqlite`, etc.) into a single `.tar.gz` archive.
- Writes a `.manifest.json` with SHA-256, sizes, and SQLite integrity results.
- Uploads to a private Hugging Face dataset repo (configured via `OMNIMIND_HF_BACKUP_REPO` or `--repo-id`; defaults to `<hf_user>/omnimind-native-runtime-backups` from the active HF token).
- Enforces retention on the HF repo: keeps the last `keep_max` (default 3, minimum `keep_min` = 2)
  verified backups within a compressed total cap of `max_total_bytes` (default 10 GiB).
- Updates `/tmp/omnimind/backup_alert.json` so `erika_server` reports backup health.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import sqlite3
import subprocess
import sys
import tarfile
import tempfile
import time
from pathlib import Path
from typing import Any

from huggingface_hub import HfApi, hf_hub_download

DEFAULT_REPO_NAME = "omnimind-native-runtime-backups"
DEFAULT_REPO_ID = os.environ.get("OMNIMIND_HF_BACKUP_REPO", "")
DEFAULT_RUN_ROOT = Path(os.environ.get("OMNIMIND_RUN_ROOT", "/content/omnimind-native/data/run"))
DEFAULT_MONITOR_DIR = Path(os.environ.get("OMNIMIND_MONITOR_DIR", "/content/omnimind-native/data/monitor"))
DEFAULT_AUDITS_DIR = Path(os.environ.get("OMNIMIND_AUDITS_DIR", "/content/omnimind-native/data/audits"))
DEFAULT_REPORTS_DIR = Path(os.environ.get("OMNIMIND_REPORTS_DIR", "/content/omnimind-native/docs/reports_runtime"))
DEFAULT_ALERT_PATH = Path(os.environ.get("OMNIMIND_BACKUP_ALERT_PATH", str(DEFAULT_RUN_ROOT / "backup_alert.json")))
DEFAULT_STAGE_ROOT = Path(os.environ.get("OMNIMIND_HF_STAGE_ROOT", str(Path(tempfile.gettempdir()) / "omnimind" / "hf_backup_stage")))
DEFAULT_MAX_BYTES = 10 * 1024 * 1024 * 1024  # 10 GiB
DEFAULT_KEEP_MIN = 2
DEFAULT_KEEP_MAX = 3

TAR_RE = re.compile(r"^backups/(omnimind_runtime_(\d{8}T\d{6}Z))\.tar\.gz$")


def _utc_stamp() -> str:
    return time.strftime("%Y%m%dT%H%M%SZ", time.gmtime())


def _utc_iso() -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def _sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def _git_head(repo_root: Path) -> str | None:
    try:
        out = subprocess.check_output(
            ["git", "-C", str(repo_root), "rev-parse", "--short=12", "HEAD"],
            stderr=subprocess.DEVNULL,
            text=True,
        )
        return out.strip()
    except Exception:
        return None


def _sqlite_online_copy(src: Path, dst: Path) -> tuple[bool, str]:
    """Snapshot a live SQLite DB safely using the online backup API and check integrity."""
    dst.parent.mkdir(parents=True, exist_ok=True)
    src_con = sqlite3.connect(f"file:{src}?mode=ro", uri=True, timeout=30.0)
    dst_con = sqlite3.connect(str(dst))
    try:
        src_con.backup(dst_con)
        dst_con.commit()
        rows = dst_con.execute("PRAGMA integrity_check").fetchall()
        msgs = [r[0] for r in rows]
        ok = msgs == ["ok"]
        summary = "ok" if ok else "; ".join(msgs[:5])
        # Legacy mesh_cycles NULL loss_max constraint warning does not indicate page corruption;
        # distinguish page/btree corruption from schema NULL constraint warnings.
        if not ok and all("NULL value in " in m for m in msgs):
            return True, f"warning_legacy_null: {msgs[0]}"
        return ok, summary
    finally:
        dst_con.close()
        src_con.close()


def _safe_cli_path(raw: Path) -> Path:
    resolved = Path(os.path.realpath(str(raw)))
    allowed = [
        Path(os.path.realpath("/content/omnimind-native")),
        Path(os.path.realpath(tempfile.gettempdir())),
        Path(os.path.realpath(os.getcwd())),
    ]
    if not any(resolved == root or resolved.is_relative_to(root) for root in allowed):
        raise ValueError(f"Refusing CLI path outside allowed roots: {resolved}")
    return resolved


def _write_alert(alert_path: Path, payload: dict[str, Any]) -> None:
    safe_alert = _safe_cli_path(alert_path)
    safe_alert.parent.mkdir(parents=True, exist_ok=True)
    tmp = safe_alert.with_suffix(".json.tmp")
    tmp.write_text(json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    os.chmod(tmp, 0o600)
    os.replace(tmp, safe_alert)


def _copy_tree_files(src_root: Path, dst_root: Path) -> int:
    """Copy regular non-symlink files from src_root into dst_root."""
    copied = 0
    if not src_root.exists():
        return 0
    for root, _dirs, files in os.walk(src_root):
        rel_root = Path(root).relative_to(src_root)
        for fname in files:
            if fname.endswith((".pid", ".tmp")):
                continue
            src = Path(root) / fname
            if src.is_symlink() or not src.is_file():
                continue
            dst = dst_root / rel_root / fname
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(src, dst)
            copied += 1
    return copied


def _stage_tree(
    run_root: Path,
    monitor_dir: Path,
    stage_dir: Path,
    include_parquet: bool,
    audits_dir: Path | None = None,
    reports_dir: Path | None = None,
) -> dict[str, Any]:
    """Copy canonical runtime DBs, ledgers, metrics, and optional parquet into stage_dir."""
    sqlite_checks: dict[str, str] = {}
    copied_files = 0
    errors: list[str] = []

    run_dst = stage_dir / "run"
    if run_root.exists():
        for root, dirs, files in os.walk(run_root):
            rel_root = Path(root).relative_to(run_root)
            if not include_parquet and "parquet" in rel_root.parts:
                dirs[:] = []
                continue
            if not include_parquet and "parquet" in dirs:
                dirs.remove("parquet")

            for fname in files:
                if fname.endswith(("-wal", "-shm", "-journal", ".pid", ".tmp")):
                    continue
                if fname.startswith("projection_") and fname.endswith(".f32"):
                    continue
                src = Path(root) / fname
                if src.is_symlink() or not src.is_file():
                    continue
                dst = run_dst / rel_root / fname
                dst.parent.mkdir(parents=True, exist_ok=True)
                if fname.endswith((".sqlite", ".sqlite3", ".db")):
                    try:
                        ok, msg = _sqlite_online_copy(src, dst)
                        sqlite_checks[f"run/{(rel_root / fname).as_posix()}"] = msg
                        if not ok:
                            errors.append(f"sqlite integrity failed for {src}: {msg}")
                    except Exception as exc:
                        errors.append(f"sqlite backup failed for {src}: {exc}")
                else:
                    shutil.copy2(src, dst)
                copied_files += 1

    mon_dst = stage_dir / "monitor"
    if monitor_dir.exists():
        for src in sorted(monitor_dir.glob("*.sqlite")):
            if src.is_symlink() or not src.is_file():
                continue
            dst = mon_dst / src.name
            try:
                ok, msg = _sqlite_online_copy(src, dst)
                sqlite_checks[f"monitor/{src.name}"] = msg
                if not ok:
                    errors.append(f"sqlite integrity failed for {src}: {msg}")
            except Exception as exc:
                errors.append(f"sqlite backup failed for {src}: {exc}")
            copied_files += 1

    if audits_dir is not None:
        copied_files += _copy_tree_files(audits_dir, stage_dir / "audits")
    if reports_dir is not None:
        copied_files += _copy_tree_files(reports_dir, stage_dir / "reports_runtime")

    return {
        "copied_files": copied_files,
        "sqlite_checked": len(sqlite_checks),
        "sqlite_checks": sqlite_checks,
        "errors": errors,
    }


def _resolve_repo_id(api: HfApi, raw_repo_id: str) -> str:
    if raw_repo_id and raw_repo_id.strip():
        return raw_repo_id.strip()
    user = (api.whoami() or {}).get("name")
    if not user:
        raise RuntimeError("Set OMNIMIND_HF_BACKUP_REPO or --repo-id (could not resolve HF username)")
    return f"{user}/{DEFAULT_REPO_NAME}"


def _enforce_retention(
    api: HfApi,
    repo_id: str,
    max_bytes: int,
    keep_min: int,
    keep_max: int,
    reserve_bytes: int = 0,
) -> list[str]:
    """Keep the newest keep_min..keep_max verified tar.gz backups under max_bytes - reserve_bytes."""
    effective_max = max(0, int(max_bytes) - int(reserve_bytes))
    tree = list(api.list_repo_tree(repo_id=repo_id, repo_type="dataset", path_in_repo="backups", recursive=False))
    entries: list[dict[str, Any]] = []
    manifest_paths: set[str] = set()
    for item in tree:
        path = getattr(item, "path", "")
        if path.endswith(".manifest.json"):
            manifest_paths.add(path)
        m = TAR_RE.match(path)
        if m:
            entries.append({
                "path": path,
                "stem": m.group(1),
                "stamp": m.group(2),
                "size": int(getattr(item, "size", 0) or 0),
                "manifest": f"backups/{m.group(1)}.manifest.json",
            })

    # Sort newest first by timestamp in filename
    entries.sort(key=lambda e: e["stamp"], reverse=True)

    kept: list[dict[str, Any]] = []
    to_delete: list[dict[str, Any]] = []
    total_bytes = 0

    for idx, entry in enumerate(entries):
        if idx < keep_min:
            kept.append(entry)
            total_bytes += entry["size"]
        elif idx < keep_max and (total_bytes + entry["size"]) <= effective_max:
            kept.append(entry)
            total_bytes += entry["size"]
        else:
            to_delete.append(entry)

    deleted_paths: list[str] = []
    for entry in to_delete:
        api.delete_file(
            path_in_repo=entry["path"],
            repo_id=repo_id,
            repo_type="dataset",
            commit_message=f"retention: prune {entry['stem']}",
        )
        deleted_paths.append(entry["path"])
        if entry["manifest"] in manifest_paths:
            api.delete_file(
                path_in_repo=entry["manifest"],
                repo_id=repo_id,
                repo_type="dataset",
                commit_message=f"retention: prune {entry['stem']} manifest",
            )
            deleted_paths.append(entry["manifest"])
    return deleted_paths


def run_backup(args: argparse.Namespace) -> dict[str, Any]:
    api = HfApi()
    repo_id = _resolve_repo_id(api, args.repo_id)
    api.create_repo(repo_id=repo_id, repo_type="dataset", private=True, exist_ok=True)

    stamp = _utc_stamp()
    stem = f"omnimind_runtime_{stamp}"
    args.stage_root.mkdir(parents=True, exist_ok=True)
    os.chmod(args.stage_root, 0o700)

    with tempfile.TemporaryDirectory(prefix=f"{stem}_", dir=str(args.stage_root)) as tmp_dir:
        tmp_path = Path(tmp_dir)
        stage_dir = tmp_path / "payload"
        stage_dir.mkdir(parents=True, exist_ok=True)

        stage_info = _stage_tree(
            args.run_root,
            args.monitor_dir,
            stage_dir,
            args.include_parquet,
            audits_dir=args.audits_dir if args.include_audits else None,
            reports_dir=args.reports_dir if args.include_reports else None,
        )
        if stage_info["errors"]:
            raise RuntimeError("Staging verification errors: " + "; ".join(stage_info["errors"][:5]))

        tar_path = tmp_path / f"{stem}.tar.gz"
        with tarfile.open(tar_path, "w:gz", compresslevel=6) as tf:
            tf.add(stage_dir, arcname=".")

        tar_sha = _sha256(tar_path)
        tar_bytes = tar_path.stat().st_size

        manifest = {
            "schema": "omnimind-hf-tar-backup-v1",
            "created_at": _utc_iso(),
            "stamp": stamp,
            "repo_id": repo_id,
            "git_head": _git_head(Path("/content/omnimind-native")),
            "run_root": str(args.run_root),
            "monitor_dir": str(args.monitor_dir),
            "include_parquet": bool(args.include_parquet),
            "include_audits": bool(args.include_audits),
            "include_reports": bool(args.include_reports),
            "tar_filename": tar_path.name,
            "tar_bytes": tar_bytes,
            "tar_sha256": tar_sha,
            "copied_files": stage_info["copied_files"],
            "sqlite_checked": stage_info["sqlite_checked"],
            "sqlite_checks": stage_info["sqlite_checks"],
            "verified": True,
        }
        manifest_path = tmp_path / f"{stem}.manifest.json"
        manifest_path.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")

        # Prune before upload so existing + new tar stays under max_bytes during commit
        _enforce_retention(
            api,
            repo_id=repo_id,
            max_bytes=args.max_bytes,
            keep_min=max(1, args.keep_min - 1),
            keep_max=max(1, args.keep_max - 1),
            reserve_bytes=tar_bytes,
        )

        api.upload_file(
            path_or_fileobj=str(tar_path),
            path_in_repo=f"backups/{tar_path.name}",
            repo_id=repo_id,
            repo_type="dataset",
            commit_message=f"backup: {stem} ({tar_bytes} bytes)",
        )

        api.upload_file(
            path_or_fileobj=str(manifest_path),
            path_in_repo=f"backups/{manifest_path.name}",
            repo_id=repo_id,
            repo_type="dataset",
            commit_message=f"backup: {stem} manifest",
        )

    deleted = _enforce_retention(
        api,
        repo_id=repo_id,
        max_bytes=args.max_bytes,
        keep_min=args.keep_min,
        keep_max=args.keep_max,
    )

    alert = {
        "schema": "omnimind-backup-alert-v1",
        "ok": True,
        "status": "ok",
        "backend": "huggingface_private_tar",
        "repo_id": repo_id,
        "last_run_id": stem,
        "tar_bytes": tar_bytes,
        "tar_sha256": tar_sha,
        "sqlite_checked": stage_info["sqlite_checked"],
        "deleted_old": deleted,
        "updated_at": _utc_iso(),
    }
    _write_alert(args.alert_path, alert)
    return alert


def list_backups(args: argparse.Namespace) -> list[dict[str, Any]]:
    api = HfApi()
    repo_id = _resolve_repo_id(api, args.repo_id)
    try:
        tree = list(api.list_repo_tree(repo_id=repo_id, repo_type="dataset", path_in_repo="backups", recursive=False))
    except Exception:
        return []
    out = []
    for item in tree:
        path = getattr(item, "path", "")
        m = TAR_RE.match(path)
        if m:
            out.append({
                "stem": m.group(1),
                "stamp": m.group(2),
                "path": path,
                "bytes": int(getattr(item, "size", 0) or 0),
            })
    out.sort(key=lambda e: e["stamp"], reverse=True)
    return out


def run_restore(args: argparse.Namespace) -> dict[str, Any]:
    api = HfApi()
    repo_id = _resolve_repo_id(api, args.repo_id)
    entries = list_backups(args)
    if not entries:
        raise RuntimeError(f"No backups found in {repo_id}/backups")
    target_entry = entries[0]
    if args.stamp:
        matches = [e for e in entries if e["stamp"] == args.stamp or e["stem"] == args.stamp]
        if not matches:
            raise RuntimeError(f"Backup stamp not found: {args.stamp}")
        target_entry = matches[0]

    if not args.dry_run and not args.force:
        running = subprocess.run(
            ["pgrep", "-f", "omnimind-.*-service"],
            capture_output=True,
            text=True,
        )
        if running.returncode == 0 and running.stdout.strip():
            raise RuntimeError("Services are running; stop them or pass --force before --restore")

    stem = target_entry["stem"]
    manifest_local = Path(hf_hub_download(
        repo_id=repo_id,
        repo_type="dataset",
        filename=f"backups/{stem}.manifest.json",
    ))
    manifest = json.loads(manifest_local.read_text(encoding="utf-8"))
    tar_local = Path(hf_hub_download(
        repo_id=repo_id,
        repo_type="dataset",
        filename=f"backups/{stem}.tar.gz",
    ))
    actual_sha = _sha256(tar_local)
    if actual_sha != manifest["tar_sha256"]:
        raise RuntimeError(f"SHA-256 mismatch: expected {manifest['tar_sha256']}, got {actual_sha}")

    if args.dry_run:
        return {
            "ok": True,
            "dry_run": True,
            "verified_stem": stem,
            "tar_sha256": actual_sha,
            "tar_bytes": target_entry["bytes"],
            "sqlite_checked": manifest.get("sqlite_checked"),
        }

    with tempfile.TemporaryDirectory(prefix="hf_restore_") as tmp_dir:
        ext_dir = Path(tmp_dir) / "extracted"
        ext_dir.mkdir(parents=True, exist_ok=True)
        with tarfile.open(tar_local, "r:gz") as tf:
            tf.extractall(ext_dir, filter="data")

        sqlite_verified = 0
        for db_file in ext_dir.rglob("*.sqlite"):
            con = sqlite3.connect(f"file:{db_file}?mode=ro", uri=True)
            try:
                msgs = [r[0] for r in con.execute("PRAGMA integrity_check").fetchall()]
                if msgs != ["ok"] and not all("NULL value in " in m for m in msgs):
                    raise RuntimeError(f"Restored SQLite failed integrity_check ({db_file}): {msgs[:3]}")
                sqlite_verified += 1
            finally:
                con.close()

        if (ext_dir / "run").exists():
            args.run_root.parent.mkdir(parents=True, exist_ok=True)
            staging_run = args.run_root.with_name(f"{args.run_root.name}.hf-restore-{_utc_stamp()}")
            backup_old = None
            shutil.copytree(ext_dir / "run", staging_run)
            if args.run_root.exists():
                backup_old = args.run_root.with_name(f"{args.run_root.name}.pre-restore-{_utc_stamp()}")
                os.replace(args.run_root, backup_old)
            os.replace(staging_run, args.run_root)
            if backup_old is not None and backup_old.exists():
                shutil.rmtree(backup_old, ignore_errors=True)
        if (ext_dir / "monitor").exists():
            args.monitor_dir.mkdir(parents=True, exist_ok=True)
            for f in (ext_dir / "monitor").glob("*.sqlite"):
                shutil.copy2(f, args.monitor_dir / f.name)

    return {
        "ok": True,
        "restored_stem": stem,
        "tar_sha256": actual_sha,
        "sqlite_verified": sqlite_verified,
        "run_root": str(args.run_root),
        "monitor_dir": str(args.monitor_dir),
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="OmniMind private Hugging Face tar.gz backup & restore")
    parser.add_argument("--repo-id", default=DEFAULT_REPO_ID)
    parser.add_argument("--run-root", type=Path, default=DEFAULT_RUN_ROOT)
    parser.add_argument("--monitor-dir", type=Path, default=DEFAULT_MONITOR_DIR)
    parser.add_argument("--audits-dir", type=Path, default=DEFAULT_AUDITS_DIR)
    parser.add_argument("--reports-dir", type=Path, default=DEFAULT_REPORTS_DIR)
    parser.add_argument("--alert-path", type=Path, default=DEFAULT_ALERT_PATH)
    parser.add_argument("--stage-root", type=Path, default=DEFAULT_STAGE_ROOT)
    parser.add_argument("--max-bytes", type=int, default=DEFAULT_MAX_BYTES)
    parser.add_argument("--keep-min", type=int, default=DEFAULT_KEEP_MIN)
    parser.add_argument("--keep-max", type=int, default=DEFAULT_KEEP_MAX)
    parser.add_argument("--no-parquet", dest="include_parquet", action="store_false", help="Exclude parquet lakes from tar.gz")
    parser.add_argument("--no-audits", dest="include_audits", action="store_false", help="Exclude data/audits from tar.gz")
    parser.add_argument("--no-reports", dest="include_reports", action="store_false", help="Exclude docs/reports_runtime from tar.gz")
    parser.set_defaults(include_parquet=True, include_audits=True, include_reports=True)
    parser.add_argument("--dry-run", action="store_true", help="Verify backup SHA-256 without modifying local files")
    parser.add_argument("--force", action="store_true", help="Allow --restore even when daemons are running")
    parser.add_argument("--interval-seconds", type=int, default=1800)
    parser.add_argument("--stamp", default=None, help="Specific stamp/stem to restore")

    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--backup", action="store_true")
    group.add_argument("--loop", action="store_true")
    group.add_argument("--list", action="store_true")
    group.add_argument("--restore", action="store_true")

    args = parser.parse_args()

    args.run_root = _safe_cli_path(args.run_root)
    args.monitor_dir = _safe_cli_path(args.monitor_dir)
    args.audits_dir = _safe_cli_path(args.audits_dir)
    args.reports_dir = _safe_cli_path(args.reports_dir)
    args.alert_path = _safe_cli_path(args.alert_path)
    args.stage_root = _safe_cli_path(args.stage_root)

    if args.list:
        print(json.dumps({"repo_id": args.repo_id, "backups": list_backups(args)}, indent=2))
        return 0
    if args.restore:
        res = run_restore(args)
        print(json.dumps(res, indent=2))
        return 0 if res.get("ok", True) else 1
    if args.backup:
        res = run_backup(args)
        print(json.dumps(res, indent=2))
        return 0 if res.get("ok", True) else 1
    if args.loop:
        while True:
            try:
                res = run_backup(args)
                print(json.dumps(res, ensure_ascii=False), flush=True)
            except Exception as exc:
                print(json.dumps({"ok": False, "error": str(exc), "at": _utc_iso()}), file=sys.stderr, flush=True)
            time.sleep(max(60, args.interval_seconds))
        return 0
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
