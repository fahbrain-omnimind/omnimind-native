"""Tests for the dual-mode supervisor (systemd vs loop) and kernel echo."""

from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import supervisor_erika as sup  # noqa: E402


def test_detect_forced_modes(monkeypatch) -> None:
    monkeypatch.setenv("OMNI_ENV_MODE", "baremetal")
    monkeypatch.setenv("OMNI_SYSTEMD", "1")
    p = sup.detect_env()
    assert p.mode == "baremetal"
    assert p.systemd is True
    assert p.suggested_runner == "systemd"

    monkeypatch.setenv("OMNI_ENV_MODE", "vm")
    monkeypatch.setenv("OMNI_SYSTEMD", "0")
    p = sup.detect_env()
    assert p.mode == "vm"
    assert p.suggested_runner == "loop"

    monkeypatch.setenv("OMNI_ENV_MODE", "container")
    p = sup.detect_env()
    assert p.container is True
    assert p.suggested_runner == "loop"


def test_kernel_auto_uses_proc_or_simulated(tmp_path: Path) -> None:
    proc = sup.resolve_kernel_mode("auto", tmp_path, True)
    assert proc.kind == "proc"
    assert proc.daemon_flag == "native"

    sim = sup.resolve_kernel_mode("auto", tmp_path, False)
    assert sim.kind == "simulated"
    assert sim.daemon_flag == "local"
    assert sim.write == tmp_path / "runtime_config/kernel_ternary/ternary"
    assert "echo" in sim.note


def test_kernel_proc_missing_requires_override(tmp_path: Path) -> None:
    with pytest.raises(sup.KernelModeError):
        sup.resolve_kernel_mode("proc", tmp_path, False)
    fallback = sup.resolve_kernel_mode("proc", tmp_path, False, allow_missing=True)
    assert fallback.kind == "simulated"


def test_kernel_off(tmp_path: Path) -> None:
    plan = sup.resolve_kernel_mode("off", tmp_path, True)
    assert plan.kind == "off"
    assert plan.daemon_flag == "off"


def test_build_daemon_cmd_includes_kernel_plan(tmp_path: Path) -> None:
    plan = sup.resolve_kernel_mode("simulated", tmp_path, False)
    cmd = sup.build_daemon_cmd(
        tmp_path / "daemon", tmp_path, plan, tmp_path / "nsh.bin", tmp_path / "g.db"
    )
    assert "--kernel-ternary" in cmd
    assert cmd[cmd.index("--kernel-ternary") + 1] == "local"
    assert str(plan.write) in cmd
    assert str(plan.read) in cmd
    assert "--db-path" in cmd
    assert cmd[cmd.index("--db-path") + 1] == str(tmp_path / "g.db")


def test_backoff_caps_at_max() -> None:
    delays = [sup.backoff_delay(i, 5.0, 2.0, 60.0) for i in range(1, 7)]
    assert delays[:4] == [5.0, 10.0, 20.0, 40.0]
    assert delays[4] == 60.0 and delays[5] == 60.0


def test_circuit_opens_and_rearms() -> None:
    c = sup.Circuit(max_consecutive=2, open_s=60.0)
    assert c.allow() is True
    c.record_failure()
    assert c.allow() is True
    c.record_failure()
    assert c.opened_at is not None
    assert c.allow() is False
    c.opened_at -= 61.0
    assert c.allow() is True
    assert c.consecutive == 0


def test_build_server_env_sets_echo_only_for_simulated(tmp_path: Path) -> None:
    sim = sup.resolve_kernel_mode("simulated", tmp_path, False)
    env = sup.build_server_env(
        tmp_path, sim, tmp_path / "g.db", tmp_path / "m.db", tmp_path / "nsh.bin",
        tmp_path / "act", "127.0.0.1", 8081, "",
    )
    assert env["OMNIMIND_KERNEL_TERNARY_ECHO"] == "1"
    assert env["OMNIMIND_KERNEL_TERNARY_ENV"] == "simulated"

    proc = sup.resolve_kernel_mode("proc", tmp_path, True)
    env2 = sup.build_server_env(
        tmp_path, proc, tmp_path / "g.db", tmp_path / "m.db", tmp_path / "nsh.bin",
        tmp_path / "act", "127.0.0.1", 8081, "",
    )
    assert "OMNIMIND_KERNEL_TERNARY_ECHO" not in env2


def test_print_plan_simulated(tmp_path: Path) -> None:
    env = os.environ.copy()
    env["OMNI_ENV_MODE"] = "container"
    proc = subprocess.run(
        [
            sys.executable,
            str(ROOT / "scripts/supervisor_erika.py"),
            "print-plan",
            "--root",
            str(tmp_path),
            "--mode",
            "loop",
            "--kernel-mode",
            "simulated",
            "--services",
            "none",
        ],
        capture_output=True,
        text=True,
        env=env,
    )
    assert proc.returncode == 0, proc.stderr
    data = json.loads(proc.stdout)
    assert data["kernel"]["kind"] == "simulated"
    assert data["kernel"]["daemon_flag"] == "local"
    assert "--kernel-ternary" in data["daemon_cmd"]


def test_print_plan_proc_missing_fails_without_override(tmp_path: Path) -> None:
    env = os.environ.copy()
    env["OMNI_ENV_MODE"] = "container"
    proc = subprocess.run(
        [
            sys.executable,
            str(ROOT / "scripts/supervisor_erika.py"),
            "print-plan",
            "--root",
            str(tmp_path),
            "--mode",
            "loop",
            "--kernel-mode",
            "proc",
            "--services",
            "none",
        ],
        capture_output=True,
        text=True,
        env=env,
    )
    assert proc.returncode == 2


def test_write_env_includes_paths(tmp_path: Path) -> None:
    env = os.environ.copy()
    env["OMNI_ENV_MODE"] = "vm"
    out = tmp_path / "out.env"
    proc = subprocess.run(
        [
            sys.executable,
            str(ROOT / "scripts/supervisor_erika.py"),
            "write-env",
            "--root",
            str(tmp_path),
            "--mode",
            "loop",
            "--kernel-mode",
            "simulated",
            "--env-out",
            str(out),
        ],
        capture_output=True,
        text=True,
        env=env,
    )
    assert proc.returncode == 0, proc.stderr
    text = out.read_text()
    assert "OMNI_KERNEL_MODE=simulated" in text
    assert "runtime_config/kernel_ternary/ternary" in text
