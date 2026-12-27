from __future__ import annotations

import sys
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parents[1] / "scripts"
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import omnimind_systemd_units as units  # noqa: E402


def _write_manifest(tmp_path: Path, runtime_root: str) -> Path:
    rt = tmp_path / "runtime"
    rt.mkdir(parents=True, exist_ok=True)
    (rt / "manifest.yaml").write_text(
        f'runtime_root: "{runtime_root}"\n',
        encoding="utf-8",
    )
    return tmp_path


def test_manifest_run_root_default_fallback_when_unset(tmp_path: Path, monkeypatch) -> None:
    monkeypatch.delenv("OMNIMIND_RUN_ROOT", raising=False)
    root = _write_manifest(tmp_path, "${OMNIMIND_RUN_ROOT:-~/.local/share/omnimind/run}")
    resolved = units.manifest_run_root(root)
    assert "${" not in str(resolved)
    assert resolved == Path("~/.local/share/omnimind/run").expanduser()


def test_manifest_run_root_override_when_set(tmp_path: Path, monkeypatch) -> None:
    override = str(tmp_path / "custom-run-root")
    monkeypatch.setenv("OMNIMIND_RUN_ROOT", override)
    root = _write_manifest(tmp_path, "${OMNIMIND_RUN_ROOT:-~/.local/share/omnimind/run}")
    resolved = units.manifest_run_root(root)
    assert "${" not in str(resolved)
    assert resolved == Path(override)


def test_unit_for_never_emits_unexpanded_env_ref(tmp_path: Path, monkeypatch) -> None:
    monkeypatch.delenv("OMNIMIND_RUN_ROOT", raising=False)
    root = _write_manifest(tmp_path, "${OMNIMIND_RUN_ROOT:-~/.local/share/omnimind/run}")
    run_root = tmp_path / "systemd-run"
    target_dir = tmp_path / "target"
    row = [
        "gemelo",
        "omnimind-gemelo",
        "omnimind-gemelo",
        "service",
        "present",
        "omnimind-gemelo",
        "crates/omnimind-gemelo/src/bin/omnimind-gemelo.rs",
        "${OMNIMIND_RUN_ROOT:-~/.local/share/omnimind/run}/gemelo/state.sqlite",
        "${OMNIMIND_RUN_ROOT:-~/.local/share/omnimind/run}/gemelo/metrics.json",
        "--ticks 0 --state-dir ${OMNIMIND_RUN_ROOT:-~/.local/share/omnimind/run}/gemelo",
    ]
    unit = units.unit_for(row, root, run_root, target_dir)
    assert unit is not None
    assert "${" not in unit
    assert f"--state-dir {run_root / 'gemelo'}" in unit
