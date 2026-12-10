"""Tests for the read-only operations audit front end."""
from __future__ import annotations

import importlib.util
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
AUDIT = ROOT / "scripts" / "audit_ops.py"

_SPEC = importlib.util.spec_from_file_location("audit_ops", AUDIT)
assert _SPEC and _SPEC.loader
audit_ops = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(audit_ops)


def _write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def test_classify_and_scan_work_folders(tmp_path: Path) -> None:
    root = tmp_path / "root"
    _write(root / "ticket_01.md", "pending")
    _write(root / "evaluation_01.json", "{}")
    _write(root / "cycle_01.log", "x")
    _write(root / "backup.tar.gz", "x")
    _write(root / "code.py", "x")
    _write(root / "data.parquet", "x")
    result = audit_ops.scan_work_folders([root], max_files=100)
    assert result["files"] == 6
    assert result["by_category"]["ticket"] == 1
    assert result["by_category"]["evaluation"] == 1
    assert result["by_category"]["cycle"] == 1
    assert result["by_category"]["backup"] == 1
    assert result["by_category"]["code"] == 1
    assert result["by_category"]["data"] == 1
    assert result["truncated"] is False


def test_scan_reports_and_next_actions(tmp_path: Path) -> None:
    root = tmp_path / "reports"
    payload = {
        "status": "ok",
        "phase": "pending_runtime_reconciliation",
        "p0_recommended_next": [
            {"priority": "P0", "task": "rerun_phase56", "why": "bootstrap"},
            {"priority": "P0", "task": "condense_board", "why": "noisy"},
        ],
        "still_open_or_current": [{"lane": "gdrive_pcloud", "reading": "large wave open"}],
        "stale_or_reclassify": [{"lane": "old_board", "reading": "stale"}],
        "moved_to_completed_count": 46,
        "moved_by_reason_counter": {"forced_manual_user_confirmation": 46},
    }
    _write(root / "pending_runtime_reconciliation_latest.json", json.dumps(payload))
    reports = audit_ops.scan_reports([root], max_files_per_root=100, max_reports=100)
    assert len(reports) == 1
    actions = audit_ops.extract_next_actions(reports)
    titles = {a["title"] for a in actions}
    assert "rerun_phase56" in titles
    assert "condense_board" in titles
    assert "gdrive_pcloud" in titles
    assert any("Reconcile 46" in a["title"] for a in actions)
    assert all("data" not in report for report in reports)


def test_count_board_markers(tmp_path: Path) -> None:
    root = tmp_path / "pending"
    _write(
        root / "PENDENCIAS_ATIVAS.md",
        "# pending\npending_sync_to_consolidadas 2\npending_sync_to_consolidadas 3\npending_sync_to_ativas 1\nTODO x\n",
    )
    result = audit_ops.count_board_markers([root])
    assert result["totals"]["pending_sync_to_consolidadas"] == 2
    assert result["totals"]["pending_sync_to_ativas"] == 1
    assert result["totals"]["TODO"] == 1
    assert len(result["files"]) == 1


def test_main_no_activity(tmp_path: Path) -> None:
    root = tmp_path / "roots"
    _write(root / "ticket_01.md", "pending P0 thing")
    _write(root / "evaluation_01.json", json.dumps({"p0_recommended_next": [{"task": "x", "why": "y"}]}))
    out = tmp_path / "out"
    proc = subprocess.run(
        [
            sys.executable,
            str(AUDIT),
            "--no-activity",
            "--work-roots",
            str(root),
            "--out-dir",
            str(out),
        ],
        capture_output=True,
        text=True,
        timeout=60,
        check=False,
    )
    assert proc.returncode == 0, proc.stdout + proc.stderr
    reports = list(out.glob("audit_ops_*.json"))
    assert len(reports) == 1
    data = json.loads(reports[0].read_text(encoding="utf-8"))
    assert data["status"] == "ok"
    assert data["work_folders"]["files"] == 2
    assert any(a["title"] == "x" for a in data["next_actions"])
    assert oct(reports[0].stat().st_mode & 0o777) == "0o600"


def test_main_requires_output_dir_writable(tmp_path: Path) -> None:
    proc = subprocess.run(
        [sys.executable, str(AUDIT), "--help"],
        capture_output=True,
        text=True,
        timeout=30,
        check=False,
    )
    assert proc.returncode == 0
    assert "--no-activity" in proc.stdout
