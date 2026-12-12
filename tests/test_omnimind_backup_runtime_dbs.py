"""Hermetic tests for runtime DB + Parquet lake backup/restore (P0 backup).

Covers the tree layout (``tree_root``/``restore_root`` -> manifest
``restore_path``), live SQLite with WAL folded into the snapshot, restore into
an empty target with SHA-256 + integrity verification, unsafe restore_path
rejection, and the boot restore script (skip live data, restore, replace).
"""
from __future__ import annotations

import hashlib
import importlib.util
import json
import os
import sqlite3
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPTS = ROOT / "scripts"
SUPERVISOR = SCRIPTS / "omnimind_backup_supervisor.py"
RESTORE = SCRIPTS / "omnimind_backup_restore.py"
BOOT = SCRIPTS / "omnimind_boot_restore.sh"
HAS_PYARROW = importlib.util.find_spec("pyarrow") is not None

if str(SCRIPTS) not in sys.path:
    sys.path.insert(0, str(SCRIPTS))


def _sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def _open_sqlite(path: Path, rows: int, *, wal: bool) -> sqlite3.Connection:
    path.parent.mkdir(parents=True, exist_ok=True)
    conn = sqlite3.connect(path)
    if wal:
        conn.execute("PRAGMA journal_mode=WAL")
        conn.execute("PRAGMA synchronous=NORMAL")
    conn.execute(
        "CREATE TABLE IF NOT EXISTS events (id INTEGER PRIMARY KEY, msg TEXT, payload BLOB)"
    )
    for index in range(rows):
        conn.execute("INSERT INTO events(msg,payload) VALUES(?,?)", (f"row {index}", b"payload"))
    conn.commit()
    return conn


def _write_parquet(path: Path, rows: int) -> None:
    if not HAS_PYARROW:
        return
    import pyarrow as pa
    import pyarrow.parquet as pq

    path.parent.mkdir(parents=True, exist_ok=True)
    table = pa.table({"cycle": list(range(rows)), "label": [f"c{i}" for i in range(rows)]})
    pq.write_table(table, path)


def _build_run_root(base: Path) -> tuple[Path, list[sqlite3.Connection]]:
    run_root = base / "run"
    conns: list[sqlite3.Connection] = []
    # Live DB with uncheckpointed WAL rows: the backup must fold them in.
    conns.append(_open_sqlite(run_root / "integration-loop" / "state.sqlite", 3, wal=True))
    fed = run_root / "integration-loop" / "federation"
    fed.mkdir(parents=True, exist_ok=True)
    (fed / "dodecatiad_live.json").write_text('{"cycle": 7, "houses": 12}\n', encoding="utf-8")
    (fed / "dodecatiad_live.jsonl").write_text('{"cycle": 7}\n', encoding="utf-8")
    _write_parquet(fed / "parquet" / "dodecatiad_live" / "dt=2026-12-12" / "part-000001.parquet", 2)
    (run_root / "integration-loop" / "metrics.json").write_text('{"cycles_total": 7}\n', encoding="utf-8")
    (run_root / "integration-loop" / "service.log").write_text("noise\n", encoding="utf-8")
    # Second service: plain (non-WAL) DB + mesh lake layout.
    conns.append(_open_sqlite(run_root / "mesh" / "state.sqlite", 2, wal=False))
    _write_parquet(
        run_root / "mesh" / "parquet" / "mesh_cycles" / "dt=2026-12-12" / "run=mesh-x" / "part-000007.parquet",
        1,
    )
    return run_root, conns


def _config(base: Path, run_root: Path) -> Path:
    local = base / "backups"
    gdrive = base / "gdrive"
    local.mkdir(mode=0o700, exist_ok=True)
    gdrive.mkdir(mode=0o700, exist_ok=True)
    for path in (local, gdrive):
        os.chmod(path, 0o700)
    config = {
        "schema": "omnimind-backup-supervisor-v1",
        "interval_seconds": 60,
        "retention_valid": 2,
        "local_backup_root": str(local),
        "gdrive_root": str(gdrive),
        "upload": False,
        "auto_include_candidates": False,
        "allow_missing_sources": False,
        "allow_parquet_copy_without_pyarrow": True,
        "allow_read_roots": [str(base)],
        "inventory_roots": [],
        "sources": [
            {
                "name": "runtime_integration_loop",
                "paths": [str(run_root / "integration-loop")],
                "tree_root": str(run_root / "integration-loop"),
                "restore_root": "integration-loop",
                "mode": "auto",
            },
            {
                "name": "runtime_mesh",
                "paths": [str(run_root / "mesh")],
                "tree_root": str(run_root / "mesh"),
                "restore_root": "mesh",
                "mode": "auto",
            },
        ],
    }
    path = base / "config.json"
    path.write_text(json.dumps(config, indent=2), encoding="utf-8")
    os.chmod(path, 0o600)
    return path


def _supervise(config: Path, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, str(SUPERVISOR), "--once", "--config", str(config), *args],
        capture_output=True,
        text=True,
        timeout=120,
        check=False,
    )


def _restore(run_dir: Path, target: Path, *extra: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [
            sys.executable,
            str(RESTORE),
            "--run-dir",
            str(run_dir),
            "--target",
            str(target),
            *extra,
        ],
        capture_output=True,
        text=True,
        timeout=120,
        check=False,
    )


def _run_dirs(root: Path) -> list[Path]:
    return sorted(p for p in root.iterdir() if p.is_dir() and (p / "manifest.json").is_file())


def _setup(tmp_path: Path) -> tuple[Path, Path, list[sqlite3.Connection]]:
    run_root, conns = _build_run_root(tmp_path)
    config = _config(tmp_path, run_root)
    return run_root, config, conns


def test_tree_backup_layout_and_excludes_wal(tmp_path: Path) -> None:
    run_root, config, conns = _setup(tmp_path)
    try:
        assert (run_root / "integration-loop" / "state.sqlite-wal").is_file()
        proc = _supervise(config)
        assert proc.returncode == 0, proc.stdout + proc.stderr
    finally:
        for conn in conns:
            conn.close()

    run_dir = _run_dirs(tmp_path / "backups")[0]
    manifest = json.loads((run_dir / "manifest.json").read_text(encoding="utf-8"))
    assert manifest["restore_roots"] == ["integration-loop", "mesh"]
    assert manifest["counts"]["restore_files"] == manifest["counts"]["files"]
    paths = {entry["path"] for entry in manifest["files"]}
    restore_paths = {entry["restore_path"] for entry in manifest["files"]}
    assert "data/runtime_integration_loop/state.sqlite" in paths
    assert "data/runtime_integration_loop/federation/dodecatiad_live.json" in paths
    assert "integration-loop/state.sqlite" in restore_paths
    assert "integration-loop/federation/parquet/dodecatiad_live/dt=2026-12-12/part-000001.parquet" in restore_paths
    assert "mesh/parquet/mesh_cycles/dt=2026-12-12/run=mesh-x/part-000007.parquet" in restore_paths
    # WAL/SHM and logs are never part of a restoration point.
    assert not any(p.endswith(("-wal", "-shm", "-journal")) for p in paths)
    assert not any(p.endswith(".log") for p in paths)
    # The snapshot contains the rows that were still in the source WAL.
    snapshot = sqlite3.connect(run_dir / "data/runtime_integration_loop/state.sqlite")
    try:
        assert snapshot.execute("SELECT COUNT(*) FROM events").fetchone()[0] == 3
        assert snapshot.execute("PRAGMA integrity_check").fetchone()[0] == "ok"
    finally:
        snapshot.close()


def test_restore_rebuilds_runtime_tree_with_sha_and_integrity(tmp_path: Path) -> None:
    _run_root, config, conns = _setup(tmp_path)
    try:
        proc = _supervise(config)
        assert proc.returncode == 0, proc.stdout + proc.stderr
    finally:
        for conn in conns:
            conn.close()
    run_dir = _run_dirs(tmp_path / "backups")[0]
    target = tmp_path / "restored"
    proc = _restore(run_dir, target)
    assert proc.returncode == 0, proc.stdout + proc.stderr
    result = json.loads(proc.stdout)
    assert result["ok"] is True
    assert result["layout"] == "restore_path"
    assert result["integrity"]["sqlite_checked"] == 2
    assert result["integrity"]["sqlite_ok"] == 2
    assert result["integrity"]["sqlite_rows"] == 5  # 3 (loop) + 2 (mesh)
    assert result["integrity"]["errors"] == []
    if HAS_PYARROW:
        assert result["integrity"]["parquet_checked"] == 2
        assert result["integrity"]["parquet_ok"] == 2
        assert result["integrity"]["parquet_rows"] == 3  # 2 + 1

    # Bytes are exactly the manifest hashes, at the runtime-relative paths.
    manifest = json.loads((run_dir / "manifest.json").read_text(encoding="utf-8"))
    for entry in manifest["files"]:
        restored = target / entry["restore_path"]
        assert restored.is_file()
        assert _sha256(restored) == entry["sha256"]
    restored_tree = {
        p.relative_to(target).as_posix() for p in target.rglob("*") if p.is_file()
    }
    assert restored_tree == {entry["restore_path"] for entry in manifest["files"]} | {
        "_RESTORE_REPORT.json"
    }
    # No WAL/SHM sidecars leak into the restored tree.
    assert not any(p.endswith(("-wal", "-shm", "-journal")) for p in restored_tree)
    assert (target.stat().st_mode & 0o777) == 0o700
    assert (target / "integration-loop" / "state.sqlite").stat().st_mode & 0o777 == 0o600
    assert (target / "integration-loop").stat().st_mode & 0o777 == 0o700
    # Restored DB is readable and has the live rows.
    conn = sqlite3.connect(f"file:{target / 'integration-loop' / 'state.sqlite'}?mode=ro&immutable=1", uri=True)
    try:
        assert conn.execute("SELECT COUNT(*) FROM events").fetchone()[0] == 3
    finally:
        conn.close()


def test_restore_rejects_unsafe_restore_path_before_writing(tmp_path: Path) -> None:
    _run_root, config, conns = _setup(tmp_path)
    try:
        assert _supervise(config).returncode == 0
    finally:
        for conn in conns:
            conn.close()
    run_dir = _run_dirs(tmp_path / "backups")[0]
    manifest_path = run_dir / "manifest.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    assert manifest["files"][0].get("restore_path")
    manifest["files"][0]["restore_path"] = "../escape/state.sqlite"
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    marker = json.loads((run_dir / "_RESTORATION_POINT.json").read_text(encoding="utf-8"))
    marker["manifest_sha256"] = _sha256(manifest_path)
    (run_dir / "_RESTORATION_POINT.json").write_text(json.dumps(marker), encoding="utf-8")

    target = tmp_path / "unsafe-target"
    proc = _restore(run_dir, target)
    assert proc.returncode == 1
    assert "unsafe restore path" in proc.stderr
    assert not target.exists()


def test_dry_run_reports_specs_and_writes_nothing(tmp_path: Path) -> None:
    _run_root, config, conns = _setup(tmp_path)
    try:
        proc = _supervise(config, "--dry-run")
        assert proc.returncode == 0, proc.stdout + proc.stderr
    finally:
        for conn in conns:
            conn.close()
    payload = json.loads(proc.stdout)
    assert payload["files"] == payload["restore_files"] > 0
    names = {spec["name"] for spec in payload["specs"]}
    assert names == {"runtime_integration_loop", "runtime_mesh"}
    assert "integration-loop/state.sqlite" in payload["restore_samples"]
    assert not (tmp_path / "backups").exists() or not any((tmp_path / "backups").iterdir())


def _install_gdrive_run(base: Path) -> Path:
    run_dir = _run_dirs(base / "backups")[-1]
    gdrive = base / "gdrive"
    dest = gdrive / run_dir.name
    if dest.exists():
        import shutil

        shutil.rmtree(dest)
    import shutil

    shutil.copytree(run_dir, dest)
    os.chmod(dest, 0o700)
    return dest


def _boot(base: Path, run_root: Path, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [
            "bash",
            str(BOOT),
            "--run-root",
            str(run_root),
            "--gdrive-root",
            str(base / "gdrive"),
            "--local-root",
            str(base / "no-local"),
            "--journal",
            str(base / "boot_restore.json"),
            *args,
        ],
        capture_output=True,
        text=True,
        timeout=120,
        check=False,
    )


def test_boot_restore_skips_live_restores_and_replaces(tmp_path: Path) -> None:
    _run_root, config, conns = _setup(tmp_path)
    try:
        assert _supervise(config).returncode == 0
    finally:
        for conn in conns:
            conn.close()
    _install_gdrive_run(tmp_path)
    target = tmp_path / "boot-run"

    dry = _boot(tmp_path, target, "--dry-run")
    assert dry.returncode == 0, dry.stdout + dry.stderr
    dry_payload = json.loads(dry.stdout)
    assert dry_payload["dry_run"] is True
    assert dry_payload["would_skip_live_data"] is False
    assert not target.exists()

    first = _boot(tmp_path, target)
    assert first.returncode == 0, first.stdout + first.stderr
    journal = json.loads(first.stdout)
    assert journal["status"] == "restored"
    assert journal["sha256_verified"] == journal["files"]
    assert journal["sqlite_ok"] == journal["sqlite_checked"] == 2
    assert journal["source_manifest_sha256"]
    assert (target / "integration-loop" / "state.sqlite").is_file()
    assert (target.stat().st_mode & 0o777) == 0o700
    digest_before = _sha256(target / "integration-loop" / "state.sqlite")

    # Second boot with live data: keep it, never overwrite.
    second = _boot(tmp_path, target)
    assert second.returncode == 0, second.stdout + second.stderr
    skipped = json.loads(second.stdout)
    assert skipped["status"] == "skipped_live_data"
    assert skipped["live_state_dirs"] == 2
    assert _sha256(target / "integration-loop" / "state.sqlite") == digest_before

    # Explicit --replace moves the old root aside and restores.
    replaced = _boot(tmp_path, target, "--replace")
    assert replaced.returncode == 0, replaced.stdout + replaced.stderr
    payload = json.loads(replaced.stdout)
    assert payload["status"] == "restored"
    assert payload["replaced_previous_run_root"]
    assert Path(payload["replaced_previous_run_root"]).is_dir()
    assert (target / "integration-loop" / "state.sqlite").is_file()


def test_parquet_requires_pyarrow_or_explicit_opt_in(tmp_path: Path, monkeypatch) -> None:
    """Without pyarrow the default is fail-closed; the opt-in copies and says so."""
    import omnimind_backup_supervisor as supervisor
    from sanitize_for_upload import make_redactor

    src = tmp_path / "part-000001.parquet"
    src.write_bytes(b"PAR1" + b"\x00" * 32)
    dst = tmp_path / "out.parquet"
    monkeypatch.setitem(sys.modules, "pyarrow", None)

    try:
        supervisor._redact_parquet(src, dst, make_redactor())
    except supervisor.BackupError as exc:
        assert "pyarrow is required" in str(exc)
    else:  # pragma: no cover - fail closed must raise
        raise AssertionError("parquet redaction without pyarrow must fail closed")

    result = supervisor._redact_parquet(
        src, dst, make_redactor(), allow_copy_without_pyarrow=True
    )
    assert result.action == "copied_parquet_no_column_redaction"
    assert result.note
    assert dst.read_bytes() == src.read_bytes()


def test_runtime_configs_parse_and_cover_the_four_run_dbs() -> None:
    from omnimind_backup_supervisor import _config_from, _load_json

    for name in ("backup_supervisor.runtime.json", "backup_supervisor.example.json"):
        path = ROOT / "config" / name
        config = _config_from(_load_json(path), path)
        runtime = {
            spec.name: spec for spec in config["sources"] if spec.name.startswith("runtime_")
        }
        assert set(runtime) == {
            "runtime_integration_loop",
            "runtime_workspace",
            "runtime_kernel_core",
            "runtime_mesh",
        }
        expected = {
            "runtime_integration_loop": "integration-loop",
            "runtime_workspace": "workspace",
            "runtime_kernel_core": "kernel-core",
            "runtime_mesh": "mesh",
        }
        for spec_name, run_id in expected.items():
            spec = runtime[spec_name]
            assert spec.tree_root == f"/tmp/omnimind/run/{run_id}"
            assert spec.restore_root == run_id
            assert spec.paths == [f"/tmp/omnimind/run/{run_id}"]
            assert spec.required is True
