"""Tests for scripts/export_pages_synthesis.py."""

from __future__ import annotations

import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import export_pages_synthesis as eps  # noqa: E402


def test_build_synthesis_sanitizes_paths_and_includes_all_sections(tmp_path: pathlib.Path) -> None:
    kc = tmp_path / "kernel-core"
    kc.mkdir()
    (kc / "metrics.json").write_text(
        json.dumps(
            {
                "service": "omnimind-kernel-engines-service",
                "status": "operational",
                "cycles_total": 42,
                "cycles_ok": 42,
                "cycles_failed": 0,
                "pid": 99999,
                "db_path": "/root/.local/share/omnimind/run/kernel-core/state.sqlite",
                "last_error": "missing /home/secret/file.json",
                "domain": {
                    "core": {"epsilon": {"value": 0.5}, "phi": {"value": 10.0}},
                    "engines": {"kernel": {"status": "operational"}},
                },
            }
        ),
        encoding="utf-8",
    )

    syn = eps.build_synthesis(tmp_path, audits_dir=None)
    raw = json.dumps(syn)
    assert "/root/" not in raw
    assert "/home/" not in raw
    assert "99999" not in raw
    assert "db_path" not in raw
    for key in (
        "summary",
        "kernel_and_engines",
        "integration_and_kuramoto",
        "mesh_sectors_and_ecc",
        "admissibility_and_consciousness",
        "iit4_empirical_syntheses",
        "daemons",
    ):
        assert key in syn
    assert syn["kernel_and_engines"]["cycles_total"] == 42
    assert any(d["name"] == "kernel-core" and "<runtime-path>" in (d.get("last_error") or "") for d in syn["daemons"])
