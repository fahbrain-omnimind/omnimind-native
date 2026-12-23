"""Hermetic tests for the private backup supervisor (no torch, no prod DBs)."""
from __future__ import annotations

import fcntl
import json
import os
import re
import sqlite3
import subprocess
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "omnimind_backup_supervisor.py"
RUN_ID_RE = re.compile(r"^\d{8}T\d{6}Z-[0-9a-f]{8}$")
TOKEN = "hf_" + "abcdefghijklmnopqrstuvwxyz1234567"
IP = "192.0.2.12"


def _write_sqlite(path: Path, *, token: bool = True) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    conn = sqlite3.connect(path)
    conn.execute("CREATE TABLE events(id INTEGER PRIMARY KEY, msg TEXT, payload BLOB)")
    msg = "token " + TOKEN + " ip " + IP if token else "clean"
    conn.execute("INSERT INTO events(msg,payload) VALUES(?,?)", (msg, b"binary-payload"))
    conn.commit()
    conn.close()


def _make_sources(tmp_path: Path) -> dict[str, Path]:
    src = tmp_path / "src"
    inv = tmp_path / "inv"
    src.mkdir(mode=0o700, exist_ok=True)
    inv.mkdir(mode=0o700, exist_ok=True)
    report = src / "report.txt"
    report.write_text(
        f"clean line\nhf token={TOKEN} ip={IP} path=/tmp/omnimind/secret\n",
        encoding="utf-8",
    )
    db = src / "private.db"
    _write_sqlite(db)
    npz = src / "acts.npz"
    np.savez(
        npz,
        vectors=np.arange(12, dtype=np.float32).reshape(3, 4),
        meta=np.array(
            f"{TOKEN} ip {IP} path=/tmp/omnimind/secret", dtype="<U160"
        ),
    )
    candidate = inv / "new_runtime.sqlite"
    _write_sqlite(candidate)
    return {"report": report, "db": db, "npz": npz, "candidate": candidate, "src": src, "inv": inv}


def _config(
    tmp_path: Path,
    sources: list[dict],
    *,
    inventory_roots: list[str] | None = None,
    upload: bool = True,
    retention: int = 2,
    auto: bool = True,
    extra: dict | None = None,
) -> tuple[Path, Path, Path]:
    local = tmp_path / "local"
    gdrive = tmp_path / "gdrive"
    local.mkdir(mode=0o700, exist_ok=True)
    gdrive.mkdir(mode=0o700, exist_ok=True)
    os.chmod(local, 0o700)
    os.chmod(gdrive, 0o700)
    config = {
        "schema": "omnimind-backup-supervisor-v1",
        "interval_seconds": 1800,
        "retention_valid": retention,
        "local_backup_root": str(local),
        "gdrive_root": str(gdrive),
        "upload": upload,
        "auto_include_candidates": auto,
        "allow_read_roots": [str(tmp_path / "src"), str(tmp_path / "inv")],
        "inventory_roots": inventory_roots or [str(tmp_path / "inv")],
        "sources": sources,
        **(extra or {}),
    }
    path = tmp_path / "backup.json"
    path.write_text(json.dumps(config, indent=2), encoding="utf-8")
    os.chmod(path, 0o600)
    return path, local, gdrive


def _default_sources(tmp_path: Path) -> list[dict]:
    return [
        {"name": "reports", "paths": [str(tmp_path / "src/report.txt")], "mode": "text"},
        {"name": "dbs", "paths": [str(tmp_path / "src/private.db")], "mode": "sqlite"},
        {"name": "activations", "paths": [str(tmp_path / "src/acts.npz")], "mode": "npz"},
    ]


def _run(config: Path, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, str(SCRIPT), "--once", "--config", str(config), *args],
        capture_output=True,
        text=True,
        timeout=60,
        check=False,
    )


def _runs(root: Path) -> list[Path]:
    if not root.is_dir():
        return []
    return sorted(
        p
        for p in root.iterdir()
        if p.is_dir() and RUN_ID_RE.match(p.name) and (p / "manifest.json").is_file()
    )


def _valid_runs(root: Path) -> list[Path]:
    out: list[Path] = []
    for run in _runs(root):
        try:
            status = json.loads((run / "_RESTORATION_POINT.json").read_text())["status"]
        except (OSError, json.JSONDecodeError, KeyError):
            status = "invalid"
        if status == "valid":
            out.append(run)
    return out


def _manifest(run: Path) -> dict:
    return json.loads((run / "manifest.json").read_text(encoding="utf-8"))


def _test_layout(tmp_path: Path) -> tuple[Path, Path, Path]:
    _make_sources(tmp_path)
    config, local, gdrive = _config(
        tmp_path,
        _default_sources(tmp_path),
        inventory_roots=[str(tmp_path / "inv")],
    )
    return config, local, gdrive


def test_backup_sanitizes_uploads_and_verifies_restoration_point(tmp_path: Path) -> None:
    config, local, gdrive = _test_layout(tmp_path)
    proc = _run(config)
    assert proc.returncode == 0, proc.stdout + proc.stderr
    summary = json.loads(proc.stdout)
    assert summary["ok"] is True
    assert summary["files"] == 4  # 3 explicit + 1 auto candidate
    assert summary["candidates"] == 1

    runs = _valid_runs(local)
    assert len(runs) == 1
    remote_runs = _valid_runs(gdrive)
    assert len(remote_runs) == 1
    run = runs[0]
    assert run.name == remote_runs[0].name
    manifest = _manifest(run)
    assert manifest["schema"] == "omnimind-backup-manifest-v1"
    assert manifest["counts"]["files"] == 4
    assert all(entry["path"].startswith("data/") for entry in manifest["files"])

    # Every manifest hash matches the stored bytes.
    for entry in manifest["files"]:
        digest = __import__("hashlib").sha256((run / entry["path"]).read_bytes()).hexdigest()
        assert digest == entry["sha256"]

    report = (run / "data/reports/000000_report.txt").read_text(encoding="utf-8")
    assert TOKEN not in report and IP not in report and "/tmp/omnimind" not in report
    assert "clean line" in report

    db_path = run / "data/dbs/000001_private.db"
    conn = sqlite3.connect(db_path)
    msg, payload = conn.execute("SELECT msg,payload FROM events").fetchone()
    conn.close()
    assert TOKEN not in msg and IP not in msg
    assert payload == b"binary-payload"

    # The auto candidate is included and redacted too.
    candidate_entries = [
        entry for entry in manifest["files"] if "new_runtime" in entry["path"]
    ]
    assert len(candidate_entries) == 1
    assert candidate_entries[0]["redacted"] is True

    # NPZ string metadata is redacted while numeric arrays are preserved.
    npz_entries = [entry for entry in manifest["files"] if entry["mode"] == "npz"]
    assert len(npz_entries) == 1
    assert npz_entries[0]["action"] == "redacted_npz"
    staged_npz = run / npz_entries[0]["path"]
    with np.load(tmp_path / "src/acts.npz", allow_pickle=False) as src_data, np.load(
        staged_npz, allow_pickle=False
    ) as staged_data:
        np.testing.assert_array_equal(src_data["vectors"], staged_data["vectors"])
        meta = str(staged_data["meta"])
        assert TOKEN not in meta and IP not in meta and "/tmp/omnimind" not in meta

    # Restoration points are valid in both locations and share the manifest hash.
    local_marker = json.loads((run / "_RESTORATION_POINT.json").read_text())
    remote_marker = json.loads((remote_runs[0] / "_RESTORATION_POINT.json").read_text())
    assert local_marker["status"] == "valid"
    assert remote_marker["status"] == "valid"
    assert local_marker["manifest_sha256"] == remote_marker["manifest_sha256"]

    # Private permissions: directories 0700, files 0600.
    assert (run.stat().st_mode & 0o777) == 0o700
    assert (run / "manifest.json").stat().st_mode & 0o777 == 0o600
    assert (run / "data/reports/000000_report.txt").stat().st_mode & 0o777 == 0o600
    assert (local / "reports").stat().st_mode & 0o777 == 0o700


def test_retention_keeps_two_valid_runs_locally_and_remotely(tmp_path: Path) -> None:
    config, local, gdrive = _test_layout(tmp_path)
    for _ in range(4):
        proc = _run(config)
        assert proc.returncode == 0, proc.stdout + proc.stderr
    assert len(_valid_runs(local)) == 2
    assert len(_valid_runs(gdrive)) == 2
    assert {p.name for p in _valid_runs(local)} == {p.name for p in _valid_runs(gdrive)}
    # The newest two runs remain; older valid runs were pruned.
    latest = {_manifest(p)["run_id"] for p in _valid_runs(local)}
    assert len(latest) == 2


def test_missing_required_source_fails_closed_and_uploads_nothing(tmp_path: Path) -> None:
    config, local, gdrive = _test_layout(tmp_path)
    broken = json.loads(config.read_text())
    broken["sources"].append(
        {"name": "missing", "paths": [str(tmp_path / "src/nope.db")], "mode": "sqlite"}
    )
    bad_config = tmp_path / "broken.json"
    bad_config.write_text(json.dumps(broken), encoding="utf-8")
    proc = _run(bad_config)
    assert proc.returncode == 1
    assert "missing source" in proc.stderr
    assert _valid_runs(local) == []
    assert _valid_runs(gdrive) == []
    failures = list((local / "reports").glob("*-FAILED.json"))
    assert failures
    report = json.loads(failures[-1].read_text())
    assert report["status"] == "failed"
    assert report["counts"]["errors"] >= 1


def test_missing_allowed_is_recorded_and_backup_continues(tmp_path: Path) -> None:
    config, local, gdrive = _test_layout(tmp_path)
    broken = json.loads(config.read_text())
    broken["sources"].append(
        {"name": "missing", "paths": [str(tmp_path / "src/nope.db")], "mode": "sqlite"}
    )
    bad_config = tmp_path / "broken.json"
    bad_config.write_text(json.dumps(broken), encoding="utf-8")
    proc = _run(bad_config, "--allow-missing-sources")
    assert proc.returncode == 0, proc.stdout + proc.stderr
    assert len(_valid_runs(local)) == 1
    assert len(_valid_runs(gdrive)) == 1
    report = json.loads((_valid_runs(local)[0] / "manifest.json").read_text())
    assert len(report["missing"]) == 1


def test_sensitive_binary_refuses_upload_and_override_is_flagged(tmp_path: Path) -> None:
    config, local, gdrive = _test_layout(tmp_path)
    secret_npz = tmp_path / "src" / "secret.npz"
    np.savez(secret_npz, note=np.array([TOKEN]))
    broken = json.loads(config.read_text())
    broken["sources"] = [{"name": "secret", "paths": [str(secret_npz)], "mode": "binary"}]
    broken["auto_include_candidates"] = False
    bad_config = tmp_path / "secret.json"
    bad_config.write_text(json.dumps(broken), encoding="utf-8")

    proc = _run(bad_config)
    assert proc.returncode == 1
    assert "sensitive" in proc.stderr
    assert _valid_runs(local) == []
    assert _valid_runs(gdrive) == []
    assert list((local / "reports").glob("*-FAILED.json"))

    allowed = _run(bad_config, "--allow-unredacted-binary")
    assert allowed.returncode == 0, allowed.stdout + allowed.stderr
    run = _valid_runs(local)[0]
    manifest = _manifest(run)
    entry = manifest["files"][0]
    assert entry["action"] == "copied_binary_unredacted"
    assert entry["findings"] >= 1
    report = json.loads((local / "reports" / f"{run.name}.json").read_text())
    assert any("explicit override" in warning for warning in report["warnings"])


def test_inventory_auto_include_and_opt_out(tmp_path: Path) -> None:
    config, local, _gdrive = _test_layout(tmp_path)
    proc = _run(config)
    assert proc.returncode == 0
    assert len(_manifest(_valid_runs(local)[0])["files"]) == 4

    # A new unprotected-looking database is auto-included on the next run.
    _write_sqlite(tmp_path / "inv" / "another.db")
    proc2 = _run(config)
    assert proc2.returncode == 0
    manifest2 = _manifest(local / json.loads(proc2.stdout)["run_id"])
    assert len(manifest2["files"]) == 5
    assert any("another" in entry["path"] for entry in manifest2["files"])

    # With auto_include_candidates=false, it is only a coverage candidate.
    no_auto = json.loads(config.read_text())
    no_auto["auto_include_candidates"] = False
    no_config = tmp_path / "noauto.json"
    no_config.write_text(json.dumps(no_auto), encoding="utf-8")
    # Use a fresh local/gdrive pair so retention does not obscure the count.
    local2, gdrive2 = tmp_path / "local2", tmp_path / "gdrive2"
    local2.mkdir(mode=0o700, exist_ok=True)
    gdrive2.mkdir(mode=0o700, exist_ok=True)
    os.chmod(local2, 0o700)
    os.chmod(gdrive2, 0o700)
    no_auto["local_backup_root"] = str(local2)
    no_auto["gdrive_root"] = str(gdrive2)
    no_config.write_text(json.dumps(no_auto), encoding="utf-8")
    proc3 = _run(no_config)
    assert proc3.returncode == 0
    manifest3 = _manifest(_valid_runs(local2)[0])
    assert len(manifest3["files"]) == 3
    assert any(c["path"] == "another.db" for c in manifest3["inventory_candidates"])


def test_lock_returns_3(tmp_path: Path) -> None:
    config, local, _ = _test_layout(tmp_path)
    lock_path = local / ".supervisor.lock"
    fd = os.open(lock_path, os.O_CREAT | os.O_RDWR, 0o600)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX)
        proc = _run(config)
    finally:
        fcntl.flock(fd, fcntl.LOCK_UN)
        os.close(fd)
    assert proc.returncode == 3
    assert "lock" in proc.stderr.lower()


def test_dry_run_writes_nothing(tmp_path: Path) -> None:
    config, local, gdrive = _test_layout(tmp_path)
    proc = _run(config, "--dry-run")
    assert proc.returncode == 0, proc.stdout + proc.stderr
    payload = json.loads(proc.stdout)
    assert payload["ok"] is True
    assert payload["files"] == 4
    assert _runs(local) == []
    assert _runs(gdrive) == []
    assert not (local / "reports").exists()


def test_no_upload_is_local_only_and_never_touches_remote(tmp_path: Path) -> None:
    config, local, gdrive = _test_layout(tmp_path)
    proc = _run(config, "--no-upload")
    assert proc.returncode == 0, proc.stdout + proc.stderr
    assert len(_valid_runs(local)) == 1
    assert _runs(gdrive) == []
    marker = json.loads((_valid_runs(local)[0] / "_RESTORATION_POINT.json").read_text())
    assert marker["status"] == "valid"
    assert marker["upload_enabled"] is False


def test_upload_failure_keeps_local_only_run(tmp_path: Path) -> None:
    config, local, gdrive = _test_layout(tmp_path)
    os.chmod(gdrive, 0o755)  # not private -> fail closed on upload
    proc = _run(config)
    assert proc.returncode == 1
    assert "upload failed" in proc.stderr
    runs = _runs(local)
    assert len(runs) == 1
    marker = json.loads((runs[0] / "_RESTORATION_POINT.json").read_text())
    assert marker["status"] == "local_only"
    assert (local / "reports" / f"{runs[0].name}-LOCAL_ONLY.json").is_file()
    assert _valid_runs(gdrive) == []


def test_incremental_cache_reuses_unchanged_and_resanitizes_modified(tmp_path: Path) -> None:
    config, local, _ = _test_layout(tmp_path)
    p1 = _run(config, "--no-upload")
    assert p1.returncode == 0, p1.stdout + p1.stderr

    # Second run with unchanged files reuses sanitized cache for non-SQLite files
    p2 = _run(config, "--no-upload")
    assert p2.returncode == 0, p2.stdout + p2.stderr
    run2 = max(_valid_runs(local), key=lambda p: p.stat().st_mtime_ns)
    manifest2 = json.loads((run2 / "manifest.json").read_text())
    report_entry2 = next(f for f in manifest2["files"] if f["source"] == "reports")
    assert report_entry2["action"].startswith("cached_")

    # Modifying source invalidates cache entry and forces full re-redaction
    report = tmp_path / "src" / "report.txt"
    report.write_text(f"updated hf={TOKEN}\n", encoding="utf-8")
    p3 = _run(config, "--no-upload")
    assert p3.returncode == 0, p3.stdout + p3.stderr
    run3 = max(_valid_runs(local), key=lambda p: p.stat().st_mtime_ns)
    manifest3 = json.loads((run3 / "manifest.json").read_text())
    report_entry3 = next(f for f in manifest3["files"] if f["source"] == "reports")
    assert report_entry3["action"] == "redacted_text"
