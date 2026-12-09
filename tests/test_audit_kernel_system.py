"""Tests for scripts/audit_kernel_system.py (schema/integrity checks)."""

from __future__ import annotations

import json
import sqlite3
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "audit_kernel_system.py"


def make_gemel_db(path: Path) -> None:
    conn = sqlite3.connect(path)
    conn.execute("PRAGMA user_version = 1")
    conn.execute(
        "CREATE TABLE gemelo_snapshots (id INTEGER PRIMARY KEY, cycle INTEGER, payload_json TEXT)"
    )
    conn.execute(
        "CREATE TABLE shadow_telemetry (id INTEGER PRIMARY KEY, cycle INTEGER, kernel_tryte_val INTEGER)"
    )
    conn.execute(
        "CREATE TABLE kernel_ternary_sync ("
        "id INTEGER PRIMARY KEY, cycle INTEGER, sent_value INTEGER, read_value INTEGER, "
        "ok INTEGER, skipped INTEGER, error TEXT)"
    )
    conn.execute(
        "INSERT INTO kernel_ternary_sync "
        "(cycle, sent_value, read_value, ok, skipped, error) VALUES (1, 280, 280, 1, 0, NULL)"
    )
    conn.execute(
        "CREATE TABLE _migrations (version INTEGER PRIMARY KEY, name TEXT, applied_at REAL)"
    )
    conn.execute("INSERT INTO _migrations VALUES (1, 'baseline', 1.0)")
    conn.commit()
    conn.close()


def make_machine(path: Path) -> None:
    conn = sqlite3.connect(path)
    conn.execute("PRAGMA user_version = 1")
    conn.execute(
        "CREATE TABLE machine_ternary_state ("
        "id INTEGER PRIMARY KEY, ts REAL, machine_tier TEXT, health INTEGER, axes_json TEXT, "
        "payload_json TEXT)"
    )
    conn.execute(
        "INSERT INTO machine_ternary_state "
        "(ts, machine_tier, health, axes_json, payload_json) VALUES (1, 'tier2_l4', 1, '{}', '{}')"
    )
    conn.execute(
        "CREATE TABLE _migrations (version INTEGER PRIMARY KEY, name TEXT, applied_at REAL)"
    )
    conn.execute("INSERT INTO _migrations VALUES (1, 'baseline', 1.0)")
    conn.commit()
    conn.close()


def run_audit(tmp_path: Path, gemelo: Path, machine: Path) -> subprocess.CompletedProcess:
    out = tmp_path / "audit.json"
    return subprocess.run(
        [
            sys.executable,
            str(SCRIPT),
            "--gemelo-db",
            str(gemelo),
            "--machine-db",
            str(machine),
            "--proc-read",
            str(tmp_path / "missing_state.json"),
            "--proc-write",
            str(tmp_path / "missing_ternary"),
            "--daemon-bin",
            str(tmp_path / "missing_daemon"),
            "--ko",
            str(tmp_path / "missing.ko"),
            "--json",
            str(out),
        ],
        capture_output=True,
        text=True,
    )


def test_audit_ok_with_valid_dbs(tmp_path: Path) -> None:
    gemelo = tmp_path / "gemelo.sqlite"
    machine = tmp_path / "machine.sqlite"
    make_gemel_db(gemelo)
    make_machine(machine)
    proc = run_audit(tmp_path, gemelo, machine)
    assert proc.returncode == 0, proc.stdout + proc.stderr
    report = json.loads((tmp_path / "audit.json").read_text())
    assert report["ok"] is True
    assert not any(c["status"] == "FAIL" for c in report["checks"])


def test_audit_fails_on_missing_migration_version(tmp_path: Path) -> None:
    gemelo = tmp_path / "gemelo.sqlite"
    machine = tmp_path / "machine.sqlite"
    make_gemel_db(gemelo)
    make_machine(machine)
    conn = sqlite3.connect(gemelo)
    conn.execute("DELETE FROM _migrations WHERE version = 1")
    conn.commit()
    conn.close()
    proc = run_audit(tmp_path, gemelo, machine)
    assert proc.returncode == 1
    report = json.loads((tmp_path / "audit.json").read_text())
    assert report["ok"] is False
    assert any(c["status"] == "FAIL" and "migration v1" in c["name"] for c in report["checks"])


def test_audit_fails_on_missing_required_table(tmp_path: Path) -> None:
    gemelo = tmp_path / "gemelo.sqlite"
    machine = tmp_path / "machine.sqlite"
    make_gemel_db(gemelo)
    make_machine(machine)
    conn = sqlite3.connect(gemelo)
    conn.execute("DROP TABLE kernel_ternary_sync")
    conn.commit()
    conn.close()
    proc = run_audit(tmp_path, gemelo, machine)
    assert proc.returncode == 1
    report = json.loads((tmp_path / "audit.json").read_text())
    assert report["ok"] is False
    assert any(c["status"] == "FAIL" and "kernel_ternary_sync" in c["name"] for c in report["checks"])
