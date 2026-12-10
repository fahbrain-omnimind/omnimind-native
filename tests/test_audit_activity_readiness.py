"""Tests for the read-only Erika activity/readiness audit CLI."""
from __future__ import annotations

import importlib.util
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
AUDIT = ROOT / "scripts" / "audit_activity_readiness.py"
HELPER_PATH = Path(__file__).with_name("test_erika_status.py")

_SPEC = importlib.util.spec_from_file_location("erika_status_test_helpers", HELPER_PATH)
assert _SPEC and _SPEC.loader
_helpers = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(_helpers)


def _run_audit(tmp_path: Path, *args: str) -> subprocess.CompletedProcess[str]:
    env = os.environ.copy()
    env.pop("OMNI_ERIKA_API_TOKEN", None)
    env.pop("OMNI_ERIKA_API_TOKEN_FILE", None)
    return subprocess.run(
        [
            sys.executable,
            str(AUDIT),
            "--gemelo-db",
            str(tmp_path / "data/monitor/sovereign_gemelo_runtime.sqlite"),
            "--machine-db",
            str(tmp_path / "data/monitor/machine_ternary.sqlite"),
            "--act-dir",
            str(tmp_path / "data/monitor/activation_vectors"),
            "--steer-state",
            str(tmp_path / "runtime_config/steer_state.json"),
            "--live-act-dir",
            str(tmp_path / "no-live-vectors"),
            *args,
        ],
        capture_output=True,
        text=True,
        env=env,
        timeout=60,
        check=False,
    )


def _json_report(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def test_audit_clean_ready_exit0_and_no_writes(tmp_path: Path) -> None:
    _helpers._install_banks(tmp_path)
    gemelo = tmp_path / "data/monitor/sovereign_gemelo_runtime.sqlite"
    machine = tmp_path / "data/monitor/machine_ternary.sqlite"
    before = {str(p): p.stat().st_mtime_ns for p in (gemelo, machine)}
    json_path = tmp_path / "audit.json"
    md_path = tmp_path / "audit.md"
    proc = _run_audit(
        tmp_path,
        "--no-http",
        "--json",
        str(json_path),
        "--md",
        str(md_path),
    )
    assert proc.returncode == 0, proc.stdout + proc.stderr
    report = _json_report(json_path)
    assert report["readiness"] == "ready"
    assert report["ok"] is True
    assert report["side_effects"]["unchanged"] is True
    assert report["checks"]["http_probes"] is False
    assert md_path.exists() and json_path.exists()
    assert oct(json_path.stat().st_mode & 0o777) == "0o600"
    assert oct(md_path.stat().st_mode & 0o777) == "0o600"
    after = {str(p): p.stat().st_mtime_ns for p in (gemelo, machine)}
    assert before == after


def test_audit_degraded_exit1_and_allow_degraded(tmp_path: Path) -> None:
    _helpers._install_banks(tmp_path, sync_history_error=True, sync_seq=False)
    json_path = tmp_path / "degraded.json"
    md_path = tmp_path / "degraded.md"
    proc = _run_audit(
        tmp_path,
        "--no-http",
        "--json",
        str(json_path),
        "--md",
        str(md_path),
    )
    assert proc.returncode == 1
    report = _json_report(json_path)
    assert report["readiness"] == "degraded"
    assert "kernel_sync_historical_errors" in report["reasons"]
    assert "kernel_sync_seq_columns_full_null" in report["reasons"]

    allowed = _run_audit(
        tmp_path,
        "--no-http",
        "--allow-degraded",
        "--json",
        str(tmp_path / "delegated.json"),
        "--md",
        str(tmp_path / "delegated.md"),
    )
    assert allowed.returncode == 0
    allowed_report = _json_report(tmp_path / "delegated.json")
    assert allowed_report["readiness"] == "degraded"
    assert allowed_report["ok"] is True


def test_audit_missing_banks_exit1(tmp_path: Path) -> None:
    json_path = tmp_path / "missing.json"
    md_path = tmp_path / "missing.md"
    proc = _run_audit(
        tmp_path,
        "--no-http",
        "--json",
        str(json_path),
        "--md",
        str(md_path),
    )
    assert proc.returncode == 1
    report = _json_report(json_path)
    assert report["readiness"] == "error"
    assert "gemelo_db_unreadable_or_integrity" in report["reasons"]


def test_audit_http_unreachable_policy(tmp_path: Path) -> None:
    _helpers._install_banks(tmp_path)
    json_path = tmp_path / "unreachable.json"
    proc = _run_audit(
        tmp_path,
        "--no-http",
        "--base-url",
        "http://127.0.0.1:1",
        "--json",
        str(json_path),
        "--md",
        str(tmp_path / "unreachable.md"),
    )
    # --no-http wins; this only checks the flag combination.
    assert proc.returncode == 0
    assert _json_report(json_path)["checks"]["http_probes"] is False

    json_path2 = tmp_path / "unreachable2.json"
    proc2 = _run_audit(
        tmp_path,
        "--base-url",
        "http://127.0.0.1:1",
        "--json",
        str(json_path2),
        "--md",
        str(tmp_path / "unreachable2.md"),
    )
    assert proc2.returncode == 1
    report2 = _json_report(json_path2)
    assert any(reason.startswith("http_failing:") for reason in report2["reasons"])

    allowed = _run_audit(
        tmp_path,
        "--base-url",
        "http://127.0.0.1:1",
        "--allow-unreachable",
        "--json",
        str(tmp_path / "unreachable3.json"),
        "--md",
        str(tmp_path / "unreachable3.md"),
    )
    assert allowed.returncode == 0
    report3 = _json_report(tmp_path / "unreachable3.json")
    assert any(path in report3["warnings"] for path in ("/health", "/machine/state"))


def test_audit_help() -> None:
    proc = subprocess.run(
        [sys.executable, str(AUDIT), "--help"],
        capture_output=True,
        text=True,
        timeout=30,
        check=False,
    )
    assert proc.returncode == 0
    assert "--no-http" in proc.stdout
    assert "--strict-side-effects" in proc.stdout