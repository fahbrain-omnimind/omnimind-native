# SPDX-License-Identifier: CC-BY-NC-ND-4.0
"""Tests for the AVMM purge planner (fixtures only; no real data deletion)."""
from __future__ import annotations

import importlib.util
import json
import os
import subprocess
import sys
import time
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
PURGE = ROOT / "scripts" / "avmm_purge_plan.py"


def _load(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


purge = _load("avmm_purge_plan", PURGE)


def make_tree(root: Path) -> None:
    old = time.time() - 10 * 86400
    files = {
        "cache/old.txt": "old cache\n",
        "cache/new.txt": "new cache\n",
        "tmp/old.log": "old raw log\n",
        "logs/old_raw.log": "old raw log\n",
        "logs/old_audit.json": '{"event": "keep"}\n',
        "cycles/cycles.sqlite": "sqlite-ish\n",
        "audits/audit.json": '{"ok": true}\n',
        "executions/run.json": '{"run": 1}\n',
        "backups/backup.tar.gz": "archive\n",
        "vectors/product.bin": "product\n",
        "content/module.py": "# central\n",
    }
    for rel, text in files.items():
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        os.utime(path, (old, old))
    (root / "cache/new.txt").write_text("new cache\n", encoding="utf-8")
    os.utime(root / "cache/new.txt", (time.time(), time.time()))
    (root / "logs/old_audit.json").write_text('{"event": "keep"}\n', encoding="utf-8")
    os.symlink(root / "cache/new.txt", root / "link.txt")


def test_classify_policy() -> None:
    root = Path("purge-root")
    cases = {
        Path("/content/omnimind-native/src/lib.rs"): "central",
        Path(root / "cycles/x.sqlite"): "cycle_db",
        Path(root / "audits/audit.json"): "audit_metadata",
        Path(root / "executions/run.json"): "executed",
        Path(root / "logs/raw.log"): "log_payload",
        Path(root / "logs/audit.json"): "executed",
        Path(root / "cache/old.bin"): "cache_temp",
        Path(root / "vectors/p.bin"): "derived",
    }
    for path, expected in cases.items():
        category, _ = purge.classify(path, root, prune_derived=False)
        assert category == expected, (path, category)
    category, _ = purge.classify(Path(root / "vectors/p.bin"), root, prune_derived=True)
    assert category == "derived_pruned"


def test_dry_run_no_deletion(tmp_path: Path) -> None:
    root = tmp_path / "root"
    make_tree(root)
    plan = purge.build_plan(
        [root],
        retention_days=1.0,
        retention_source="test",
        prune_derived=False,
        apply=False,
        mode="delete",
        max_items=1000,
        max_bytes=10**9,
        backup_root=None,
        exclude_dirs=set(purge.DEFAULT_EXCLUDE_DIRS),
        exclude_paths=set(),
    )
    by_path = {p["path"]: p for p in plan["items"]}
    assert by_path[str(root / "cache/old.txt")]["action"] == "delete"
    assert by_path[str(root / "tmp/old.log")]["action"] == "delete"
    assert by_path[str(root / "logs/old_raw.log")]["action"] == "delete"
    for rel in (
        "cache/new.txt",
        "logs/old_audit.json",
        "cycles/cycles.sqlite",
        "audits/audit.json",
        "executions/run.json",
        "backups/backup.tar.gz",
        "vectors/product.bin",
        "content/module.py",
        "link.txt",
    ):
        assert by_path[str(root / rel)]["action"] == "keep", rel
    assert plan["dry_run"] is True
    assert (root / "cache/old.txt").exists()
    assert plan["counts"]["planned_delete"] == 3


def test_apply_backup_and_preserve(tmp_path: Path) -> None:
    root = tmp_path / "root"
    make_tree(root)
    backup = tmp_path / "backup"
    plan_path = tmp_path / "plan.json"
    proc = subprocess.run(
        [
            sys.executable,
            str(PURGE),
            "--root",
            str(root),
            "--retention-days",
            "0.001",
            "--apply",
            "--backup-dir",
            str(backup),
            "--out",
            str(plan_path),
        ],
        capture_output=True,
        text=True,
        check=False,
    )
    assert proc.returncode == 0, proc.stderr
    plan = json.loads(plan_path.read_text(encoding="utf-8"))
    assert plan["dry_run"] is False
    assert plan["counts"]["errors"] == 0
    assert plan["counts"]["deleted"] >= 3
    assert not (root / "cache/old.txt").exists()
    assert not (root / "tmp/old.log").exists()
    assert not (root / "logs/old_raw.log").exists()
    for rel in (
        "cache/new.txt",
        "logs/old_audit.json",
        "cycles/cycles.sqlite",
        "audits/audit.json",
        "executions/run.json",
        "backups/backup.tar.gz",
        "vectors/product.bin",
        "content/module.py",
    ):
        assert (root / rel).exists(), rel
    for rel, text in (
        ("cache/old.txt", "old cache\n"),
        ("tmp/old.log", "old raw log\n"),
        ("logs/old_raw.log", "old raw log\n"),
    ):
        backup_file = backup / "files" / rel
        assert backup_file.exists(), rel
        assert backup_file.read_text(encoding="utf-8") == text
    redacted = json.loads((tmp_path / "plan.redacted.json").read_text(encoding="utf-8"))
    assert str(root) not in json.dumps(redacted)


def test_apply_prune_derived_opt_in(tmp_path: Path) -> None:
    root = tmp_path / "root"
    make_tree(root)
    backup = tmp_path / "backup"
    proc = subprocess.run(
        [
            sys.executable,
            str(PURGE),
            "--root",
            str(root),
            "--retention-days",
            "0.001",
            "--apply",
            "--prune-derived",
            "--backup-dir",
            str(backup),
            "--out",
            str(tmp_path / "plan2.json"),
        ],
        capture_output=True,
        text=True,
        check=False,
    )
    assert proc.returncode == 0, proc.stderr
    plan = json.loads((tmp_path / "plan2.json").read_text(encoding="utf-8"))
    assert plan["counts"]["errors"] == 0
    # Without --prune-derived the vector is preserved; with it, the old vector
    # is a retention candidate and should be backed up/deleted.
    assert not (root / "vectors/product.bin").exists()
    assert (backup / "files" / "vectors/product.bin").exists()


def test_apply_requires_retention(tmp_path: Path) -> None:
    root = tmp_path / "root"
    make_tree(root)
    proc = subprocess.run(
        [sys.executable, str(PURGE), "--root", str(root), "--apply"],
        capture_output=True,
        text=True,
        check=False,
    )
    assert proc.returncode == 2
    assert "retention-days" in proc.stderr


def test_public_report_has_no_absolute_paths(tmp_path: Path) -> None:
    root = tmp_path / "root"
    make_tree(root)
    proc = subprocess.run(
        [
            sys.executable,
            str(PURGE),
            "--root",
            str(root),
            "--retention-days",
            "1",
            "--public-report",
            "--out",
            str(tmp_path / "plan.json"),
        ],
        capture_output=True,
        text=True,
        check=False,
    )
    assert proc.returncode == 0, proc.stderr
    redacted = (tmp_path / "plan.redacted.json").read_text(encoding="utf-8")
    assert str(root) not in redacted
    assert str(tmp_path) not in redacted


def test_private_dir_creation_and_refusal(tmp_path: Path) -> None:
    target = tmp_path / "private"
    assert purge._ensure_private_dir(target) == target
    assert target.stat().st_mode & 0o777 == 0o700

    nested = tmp_path / "a" / "b" / "c"
    assert purge._ensure_private_dir(nested) == nested
    for directory in (nested.parent, nested.parent.parent, nested):
        assert directory.stat().st_mode & 0o777 == 0o700

    unsafe = tmp_path / "unsafe"
    unsafe.mkdir()
    unsafe.chmod(0o777)
    with pytest.raises(ValueError):
        purge._ensure_private_dir(unsafe)

    group_readable = tmp_path / "group-readable"
    group_readable.mkdir()
    group_readable.chmod(0o755)
    with pytest.raises(ValueError):
        purge._ensure_private_dir(group_readable)

    link = tmp_path / "link"
    link.symlink_to(unsafe)
    with pytest.raises(ValueError):
        purge._ensure_private_dir(link)


def test_safe_output_refuses_symlink_and_unsafe_parent(tmp_path: Path) -> None:
    target = tmp_path / "target.json"
    target.write_text("{}", encoding="utf-8")
    link = tmp_path / "link.json"
    link.symlink_to(target)
    with pytest.raises(ValueError):
        purge._safe_output_path(link)

    unsafe = tmp_path / "unsafe"
    unsafe.mkdir()
    unsafe.chmod(0o777)
    with pytest.raises(ValueError):
        purge._safe_output_path(unsafe / "out.json")


def test_rejects_symlink_root(tmp_path: Path) -> None:
    root = tmp_path / "root"
    make_tree(root)
    link = tmp_path / "link"
    link.symlink_to(root, target_is_directory=True)
    proc = subprocess.run(
        [
            sys.executable,
            str(PURGE),
            "--root",
            str(link),
            "--retention-days",
            "1",
            "--out",
            str(tmp_path / "plan.json"),
        ],
        capture_output=True,
        text=True,
        check=False,
    )
    assert proc.returncode == 2
    assert "symlink" in proc.stderr.lower()


def test_default_plan_output_is_private(tmp_path: Path) -> None:
    root = tmp_path / "root"
    make_tree(root)
    proc = subprocess.run(
        [sys.executable, str(PURGE), "--root", str(root), "--retention-days", "1"],
        capture_output=True,
        text=True,
        check=False,
    )
    assert proc.returncode == 0, proc.stderr
    payload = json.loads(proc.stdout)
    out = Path(payload["out"])
    assert out.is_file()
    assert out.parent.stat().st_mode & 0o777 == 0o700


def test_apply_default_backup_is_private(tmp_path: Path) -> None:
    root = tmp_path / "root"
    make_tree(root)
    proc = subprocess.run(
        [
            sys.executable,
            str(PURGE),
            "--root",
            str(root),
            "--retention-days",
            "0.001",
            "--apply",
            "--out",
            str(tmp_path / "plan.json"),
        ],
        capture_output=True,
        text=True,
        check=False,
    )
    assert proc.returncode == 0, proc.stderr
    plan = json.loads((tmp_path / "plan.json").read_text(encoding="utf-8"))
    backup = Path(plan["backup_dir"])
    assert backup.is_dir()
    assert backup.stat().st_mode & 0o777 == 0o700
    assert (backup / "files" / "cache" / "old.txt").is_file()
