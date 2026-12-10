"""Hermetic tests for backup verification/restore (no torch, no prod DBs)."""
from __future__ import annotations

import json
import os
import shutil
import sqlite3
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BACKUP = ROOT / "scripts" / "omnimind_backup_supervisor.py"
RESTORE = ROOT / "scripts" / "omnimind_backup_restore.py"
TOKEN = "hf_" + "abcdefghijklmnopqrstuvwxyz1234567"
IP = "192.0.2.12"


def _sqlite(path: Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    conn = sqlite3.connect(path)
    conn.execute("CREATE TABLE events(id INTEGER PRIMARY KEY, msg TEXT, payload BLOB)")
    conn.execute(
        "INSERT INTO events(msg,payload) VALUES(?,?)",
        (f"token {TOKEN} ip {IP}", b"payload"),
    )
    conn.commit()
    conn.close()


def _layout(tmp_path: Path) -> tuple[Path, Path, Path]:
    src = tmp_path / "src"
    src.mkdir(mode=0o700, exist_ok=True)
    (src / "report.txt").write_text(
        f"clean\nhf={TOKEN} ip={IP} path=/tmp/omnimind/x\n", encoding="utf-8"
    )
    _sqlite(src / "private.db")
    local = tmp_path / "local"
    gdrive = tmp_path / "gdrive"
    local.mkdir(mode=0o700, exist_ok=True)
    gdrive.mkdir(mode=0o700, exist_ok=True)
    os.chmod(local, 0o700)
    os.chmod(gdrive, 0o700)
    config = {
        "schema": "omnimind-backup-supervisor-v1",
        "retention_valid": 2,
        "local_backup_root": str(local),
        "gdrive_root": str(gdrive),
        "upload": True,
        "auto_include_candidates": False,
        "allow_read_roots": [str(src)],
        "sources": [
            {"name": "reports", "paths": [str(src / "report.txt")], "mode": "text"},
            {"name": "dbs", "paths": [str(src / "private.db")], "mode": "sqlite"},
        ],
    }
    path = tmp_path / "config.json"
    path.write_text(json.dumps(config), encoding="utf-8")
    os.chmod(path, 0o600)
    return path, local, gdrive


def _run(script: Path, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, str(script), *args],
        capture_output=True,
        text=True,
        timeout=60,
        check=False,
    )


def _backup(tmp_path: Path) -> tuple[Path, Path, Path, str]:
    config, local, gdrive = _layout(tmp_path)
    proc = _run(BACKUP, "--once", "--config", str(config))
    assert proc.returncode == 0, proc.stdout + proc.stderr
    run_id = json.loads(proc.stdout)["run_id"]
    return config, local, gdrive, run_id


def _data_file(root: Path, suffix: str) -> Path:
    matches = list(root.rglob(f"*{suffix}"))
    assert matches, suffix
    return matches[0]


def test_restore_verifies_and_copies_sanitized_data(tmp_path: Path) -> None:
    _, local, _, run_id = _backup(tmp_path)
    run = local / run_id
    target = tmp_path / "restore"
    target.mkdir(mode=0o700, exist_ok=True)
    os.chmod(target, 0o700)
    proc = _run(RESTORE, "--run-dir", str(run), "--target", str(target))
    assert proc.returncode == 0, proc.stdout + proc.stderr
    result = json.loads(proc.stdout)
    assert result["ok"] is True and result["files"] == 2

    report = _data_file(target, "report.txt").read_text(encoding="utf-8")
    assert TOKEN not in report and IP not in report and "/tmp/omnimind" not in report
    db = _data_file(target, "private.db")
    conn = sqlite3.connect(db)
    msg, payload = conn.execute("SELECT msg,payload FROM events").fetchone()
    conn.close()
    assert TOKEN not in msg and IP not in msg
    assert payload == b"payload"

    assert (target / "_RESTORE_REPORT.json").is_file()
    assert (target / "_RESTORE_REPORT.json").stat().st_mode & 0o777 == 0o600


def test_restore_tampered_file_fails_before_writing_target(tmp_path: Path) -> None:
    _, local, _, run_id = _backup(tmp_path)
    tampered = tmp_path / "tampered"
    shutil.copytree(local / run_id, tampered)
    victim = _data_file(tampered, "report.txt")
    victim.write_text(victim.read_text(encoding="utf-8") + "tampered", encoding="utf-8")
    target = tmp_path / "should_not_exist"
    proc = _run(RESTORE, "--run-dir", str(tampered), "--target", str(target))
    assert proc.returncode == 1
    assert "SHA-256" in proc.stderr
    assert not target.exists()


def test_restore_non_empty_target_is_refused(tmp_path: Path) -> None:
    _, local, _, run_id = _backup(tmp_path)
    target = tmp_path / "occupied"
    target.mkdir(mode=0o700, exist_ok=True)
    (target / "keep.txt").write_text("keep", encoding="utf-8")
    proc = _run(RESTORE, "--run-dir", str(local / run_id), "--target", str(target))
    assert proc.returncode == 1
    assert "not empty" in proc.stderr
    assert (target / "keep.txt").read_text(encoding="utf-8") == "keep"


def test_restore_invalid_marker_is_refused(tmp_path: Path) -> None:
    _, local, _, run_id = _backup(tmp_path)
    bad = tmp_path / "bad_marker"
    shutil.copytree(local / run_id, bad)
    marker = bad / "_RESTORATION_POINT.json"
    data = json.loads(marker.read_text(encoding="utf-8"))
    data["status"] = "local_only"
    marker.write_text(json.dumps(data), encoding="utf-8")
    target = tmp_path / "target"
    proc = _run(RESTORE, "--run-dir", str(bad), "--target", str(target))
    assert proc.returncode == 1
    assert "not valid" in proc.stderr
    assert not target.exists()


def test_restore_from_remote_by_run_id_and_list(tmp_path: Path) -> None:
    _, local, gdrive, run_id = _backup(tmp_path)
    listed = _run(RESTORE, "--list", "--local-root", str(local), "--gdrive-root", str(gdrive))
    assert listed.returncode == 0, listed.stderr
    runs = json.loads(listed.stdout)["runs"]
    assert any(r["run_id"] == run_id and r["location"] == "gdrive" for r in runs)

    empty_local = tmp_path / "empty-local"
    empty_local.mkdir(mode=0o700, exist_ok=True)
    target = tmp_path / "remote-restore"
    target.mkdir(mode=0o700, exist_ok=True)
    os.chmod(target, 0o700)
    proc = _run(
        RESTORE,
        "--run-id",
        run_id,
        "--local-root",
        str(empty_local),
        "--gdrive-root",
        str(gdrive),
        "--target",
        str(target),
    )
    assert proc.returncode == 0, proc.stdout + proc.stderr
    assert _data_file(target, "report.txt").is_file()