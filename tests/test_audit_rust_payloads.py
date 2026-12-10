import importlib.util
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "audit_rust_payloads.py"


def load_scan():
    spec = importlib.util.spec_from_file_location("audit_rust_payloads", SCRIPT)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.scan_paths


def test_scan_json_counts_empty_and_zero(tmp_path):
    path = tmp_path / "payload.json"
    path.write_text(
        json.dumps({"empty_obj": {}, "empty_list": [], "zero": [0, 0.0, ""]}),
        encoding="utf-8",
    )
    report = load_scan()([path], 100)
    assert report["totals"]["files"] == 1
    assert report["totals"]["empty_containers"] == 2
    assert report["totals"]["zero_candidates"] == 2
    assert report["totals"]["empty_strings"] == 1


def test_scan_csv_empty_and_zero_cells(tmp_path):
    path = tmp_path / "payload.csv"
    path.write_text("a,b\n0,\n1,2\n", encoding="utf-8")
    report = load_scan()([path], 100)
    assert report["totals"]["csv"] == 1
    assert report["totals"]["csv_empty_cells"] == 1
    assert report["totals"]["csv_zero_cells"] == 1


def test_cli_fail_on_empty(tmp_path):
    path = tmp_path / "bad.json"
    path.write_text('{"ok": [], "value": 1}', encoding="utf-8")
    proc = subprocess.run(
        [sys.executable, str(SCRIPT), "--paths", str(path), "--fail-on-empty"],
        capture_output=True,
        text=True,
        check=False,
    )
    assert proc.returncode == 1
    assert "empty_containers" in proc.stdout


def test_cli_success_without_empty(tmp_path):
    path = tmp_path / "ok.json"
    path.write_text('{"value": 1, "text": "ok"}', encoding="utf-8")
    proc = subprocess.run(
        [sys.executable, str(SCRIPT), "--paths", str(path)],
        capture_output=True,
        text=True,
        check=False,
    )
    assert proc.returncode == 0
    assert '"empty_containers": 0' in proc.stdout