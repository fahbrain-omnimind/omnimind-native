# SPDX-License-Identifier: CC-BY-NC-ND-4.0
"""Tests for the AVMM sanitizer and SQLite -> Parquet/JSON export (fixtures only)."""
from __future__ import annotations

import importlib.util
import json
import gzip
import sqlite3
import subprocess
import sys
from pathlib import Path

import pyarrow.parquet as pq
import pytest

ROOT = Path(__file__).resolve().parents[1]
SANITIZE = ROOT / "scripts" / "sanitize_for_upload.py"
EXPORT = ROOT / "scripts" / "sqlite_to_parquet_json.py"


def _load(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


sanitize = _load("sanitize_for_upload", SANITIZE)

# Built at runtime so the literal does not look like a real token to the
# repository's secret scanner; the sanitizer pattern is still exercised.
FAKE_HF = "hf_" + "A" * 32


def _run(args: list[Path]) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, str(SANITIZE), *map(str, args)],
        capture_output=True,
        text=True,
    )


def test_ipv6_not_timestamp() -> None:
    text = "time 2026-08-16 21:53:00+00:00\nipv6 2001:db8::1 ::1 fe80::1\n"
    findings = sanitize.scan_text(text)
    assert [f["type"] for f in findings if f["line"] == 1] == []
    assert len([f for f in findings if f["type"] == "ipv6"]) == 3
    out = sanitize.make_redactor()(text)
    assert "2026-08-16 21:53:00+00:00" in out
    assert out.count("<REDACTED:IP>") == 3


def test_redact_keeps_timestamp_and_redacts_secrets() -> None:
    text = (
        "at 2026-08-16 21:53:00+00:00 "
        f"token {FAKE_HF} "
        "ip 192.168.1.42 path /tmp/omnimind/x"
    )
    out = sanitize.make_redactor()(text)
    assert "2026-08-16 21:53:00+00:00" in out
    assert FAKE_HF not in out
    assert "192.168.1.42" not in out
    assert "/tmp/omnimind/x" not in out
    assert "<REDACTED:HF_TOKEN>" in out
    assert "<REDACTED:IP>" in out
    assert "<REDACTED:PATH>" in out


def test_sanitize_gate_and_redaction(tmp_path: Path) -> None:
    src = tmp_path / "src"
    src.mkdir()
    (src / "clean.txt").write_text("hello\n", encoding="utf-8")
    (src / "risky.txt").write_text(
        f"token {FAKE_HF}\n"
        "ip 192.168.1.42\n"
        "path /tmp/omnimind/x\n",
        encoding="utf-8",
    )
    out = tmp_path / "report.json"
    redacted = tmp_path / "redacted"

    strict = _run([src, "--out", out])
    assert strict.returncode == 2
    report = json.loads(out.read_text(encoding="utf-8"))
    assert report["risky"] is True and report["redacted"] is False

    proc = _run([src, "--out", out, "--redact-dir", redacted])
    assert proc.returncode == 0, proc.stderr
    report = json.loads(out.read_text(encoding="utf-8"))
    assert report["risky"] is True and report["redacted"] is True
    red_text = (redacted / "risky.txt").read_text(encoding="utf-8")
    assert FAKE_HF not in red_text
    assert "192.168.1.42" not in red_text
    assert "/tmp/omnimind/x" not in red_text
    assert "<REDACTED:HF_TOKEN>" in red_text


def test_key_used_and_qanda_redaction() -> None:
    text = '{"key_used": "ABC123DEF", "note": "QPANDA/xyz 192.168.1.42"}'
    out = sanitize.make_redactor()(text)
    assert "ABC123DEF" not in out
    assert "QPANDA/xyz" not in out
    assert "192.168.1.42" not in out
    assert "<REDACTED:KEY_ID>" in out
    assert "<REDACTED:QPANDA>" in out
    assert json.loads(out)["key_used"] == "<REDACTED:KEY_ID>"


def test_qanda_placeholder_is_idempotent() -> None:
    redact = sanitize.make_redactor()
    assert redact("<QPANDA>") == "<REDACTED:QPANDA>"
    assert redact("<REDACTED:QPANDA>") == "<REDACTED:QPANDA>"
    assert redact('{"key_used": "<QPANDA>"}') == '{"key_used": "<REDACTED:KEY_ID>"}'
    assert redact("QPANDA/ABC") == "<REDACTED:QPANDA>"
    assert "<REDACTED:<QPANDA>>" not in redact("<QPANDA>")


def test_gzip_redaction(tmp_path: Path) -> None:
    src = tmp_path / "src"
    src.mkdir()
    payload = f"token {FAKE_HF}\nip 192.168.1.42 path /tmp/omnimind/x\n"
    with gzip.open(src / "secret.txt.gz", "wt", encoding="utf-8") as fh:
        fh.write(payload)
    with gzip.open(src / "clean.txt.gz", "wt", encoding="utf-8") as fh:
        fh.write("clean\n")
    out = tmp_path / "report.json"
    redacted = tmp_path / "redacted"

    proc = _run([src, "--out", out, "--redact-dir", redacted])
    assert proc.returncode == 0, proc.stderr
    report = json.loads(out.read_text(encoding="utf-8"))
    assert report["redacted"] is True
    red = gzip.open(redacted / "secret.txt.gz", "rt", encoding="utf-8").read()
    assert FAKE_HF not in red
    assert "192.168.1.42" not in red
    assert "/tmp/omnimind/x" not in red
    assert "<REDACTED:HF_TOKEN>" in red
    assert gzip.open(redacted / "clean.txt.gz", "rt", encoding="utf-8").read() == "clean\n"


def test_export_sqlite_redacted(tmp_path: Path) -> None:
    db = tmp_path / "cycles.sqlite"
    con = sqlite3.connect(db)
    con.execute(
        "CREATE TABLE cycles (id INTEGER PRIMARY KEY, telemetry_json TEXT, report_path TEXT)"
    )
    con.execute(
        "INSERT INTO cycles VALUES (1, ?, ?)",
        ('{"log": "/tmp/omnimind/logs/x.log"}', "/tmp/omnimind/reports/x.json"),
    )
    con.commit()
    con.close()

    out_dir = tmp_path / "exports"
    proc = subprocess.run(
        [sys.executable, str(EXPORT), str(db), "--out-dir", str(out_dir), "--sanitize"],
        capture_output=True,
        text=True,
    )
    assert proc.returncode == 0, proc.stderr
    manifest = json.loads((out_dir / "manifest.json").read_text(encoding="utf-8"))
    assert manifest["publishable"] is True
    assert manifest["publish_from"] == "redacted"
    assert manifest["sanitize_risky_findings"] >= 2

    red_parquet = out_dir / "redacted" / "cycles.parquet"
    assert red_parquet.is_file()
    red_table = pq.read_table(red_parquet)
    red_texts = [
        v
        for col in red_table.column_names
        for v in red_table.column(col).to_pylist()
        if isinstance(v, str)
    ]
    red_joined = "\n".join(red_texts)
    assert "/tmp/omnimind/logs/x.log" not in red_joined
    assert "/tmp/omnimind/reports/x.json" not in red_joined
    assert "<REDACTED:PATH>" in red_joined

    raw_table = pq.read_table(out_dir / "cycles.parquet")
    raw_texts = [
        v
        for col in raw_table.column_names
        for v in raw_table.column(col).to_pylist()
        if isinstance(v, str)
    ]
    assert "/tmp/omnimind/logs/x.log" in "\n".join(raw_texts)