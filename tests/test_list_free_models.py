"""Tests for the dynamic model discovery script."""
from __future__ import annotations

import importlib.util
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "list_free_models.py"

_SPEC = importlib.util.spec_from_file_location("list_free_models", SCRIPT)
assert _SPEC and _SPEC.loader
models = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(models)


def _model(id: str, prompt: str, completion: str, context: int) -> dict:
    return {
        "id": id,
        "name": id,
        "pricing": {"prompt": prompt, "completion": completion},
        "context_length": context,
        "max_completion_tokens": None,
    }


def test_is_free_and_normalize() -> None:
    free = _model("a/free", "0", "0", 1000)
    paid = _model("b/paid", "0.000001", "0.000002", 2000)
    assert models.is_free(free)
    assert not models.is_free(paid)
    norm = models.normalize_openrouter(free)
    assert norm["free"] is True
    assert norm["context_length"] == 1000


def test_build_report_complete_and_preferred() -> None:
    data = {
        "data": [
            _model("nvidia/nemotron-3-ultra-550b-a55b:free", "0", "0", 1_000_000),
            _model("small/free", "0", "0", 8192),
            _model("paid/model", "0.000001", "0.000002", 128_000),
        ]
    }
    report = models.build_report(data, None)
    assert report["openrouter_total_models"] == 3
    assert report["openrouter_free_count"] == 2
    assert report["openrouter_free"][0]["id"] == "nvidia/nemotron-3-ultra-550b-a55b:free"
    assert "paid/model" not in {m["id"] for m in report["openrouter_free"]}


def test_fixture_main(tmp_path: Path) -> None:
    fixture = tmp_path / "fixture.json"
    fixture.write_text(
        json.dumps(
            {
                "data": [
                    _model("nvidia/nemotron-3-ultra-550b-a55b:free", "0", "0", 1_000_000),
                    _model("small/free", "0", "0", 8192),
                    _model("paid/model", "0.000001", "0.000002", 128_000),
                ]
            }
        ),
        encoding="utf-8",
    )
    out_json = tmp_path / "out.json"
    out_md = tmp_path / "out.md"
    proc = subprocess.run(
        [
            sys.executable,
            str(SCRIPT),
            "--fixture",
            str(fixture),
            "--no-nvidia",
            "--json",
            str(out_json),
            "--md",
            str(out_md),
        ],
        capture_output=True,
        text=True,
        timeout=60,
        check=False,
    )
    assert proc.returncode == 0, proc.stderr
    data = json.loads(out_json.read_text(encoding="utf-8"))
    assert data["openrouter_total_models"] == 3
    assert data["openrouter_free_count"] == 2
    assert out_md.exists() and out_md.stat().st_size > 0
