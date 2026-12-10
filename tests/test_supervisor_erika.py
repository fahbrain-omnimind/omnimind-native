"""Tests for the dual-mode supervisor (systemd vs loop) and kernel echo."""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import supervisor_erika as sup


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


def _loop_supervisor(tmp_path: Path, **overrides) -> sup.Supervisor:
    args = argparse.Namespace(
        root=tmp_path,
        mode="loop",
        services="both",
        interval=1.0,
        daemon_stale_s=60.0,
        grace_s=0.0,
        server_timeout=2.0,
        host="127.0.0.1",
        port=8099,
        upstream="",
        kernel_mode="simulated",
        allow_missing_kernel=True,
        kernel_write=tmp_path / "ternary",
        kernel_read=tmp_path / "ternary_state",
        gemelo_db=tmp_path / "gemelo.sqlite",
        machine_db=tmp_path / "machine.sqlite",
        shm=tmp_path / "nsh.bin",
        act_dir=tmp_path / "vectors",
        base_delay=1.0,
        max_delay=5.0,
        max_consecutive=2,
        open_s=10.0,
        no_audit=True,
        start_timeout=5.0,
    )
    for key, value in overrides.items():
        setattr(args, key, value)
    return sup.make_supervisor(args)


class _FakeProc:
    def __init__(self, pid: int) -> None:
        self.pid = pid

    def poll(self) -> None:
        return None

    def terminate(self) -> None:
        return None

    def wait(self, timeout: float | None = None) -> int:
        return 0


def test_stop_daemon_clears_gemelo_daemon_pid(tmp_path: Path) -> None:
    supervisor = _loop_supervisor(tmp_path)
    supervisor.daemon_proc = _FakeProc(4242)
    pid_file = tmp_path / "runtime_config/pids/gemelo-daemon.pid"
    pid_file.write_text("4242", encoding="utf-8")

    supervisor.stop_daemon()

    assert not pid_file.exists()
    assert supervisor.daemon_proc is None


def test_stop_server_clears_erika_server_pid(tmp_path: Path) -> None:
    supervisor = _loop_supervisor(tmp_path)
    supervisor.server_proc = _FakeProc(4243)
    pid_file = tmp_path / "runtime_config/pids/erika-server.pid"
    pid_file.write_text("4243", encoding="utf-8")

    supervisor.stop_server()

    assert not pid_file.exists()
    assert supervisor.server_proc is None


def test_services_to_restart_only_unhealthy(monkeypatch, tmp_path: Path) -> None:
    supervisor = _loop_supervisor(tmp_path)
    monkeypatch.setattr(supervisor, "_daemon_health_any", lambda: (True, "ok"))
    monkeypatch.setattr(supervisor, "_server_health_any", lambda: (False, "down"))

    assert supervisor.services_to_restart() == ["server"]

    monkeypatch.setattr(supervisor, "_daemon_health_any", lambda: (False, "down"))
    assert sorted(supervisor.services_to_restart()) == ["daemon", "server"]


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
        check=False,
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
        check=False,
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
        check=False,
    )
    assert proc.returncode == 0, proc.stderr
    text = out.read_text()
    assert "OMNI_KERNEL_MODE=simulated" in text
    assert "runtime_config/kernel_ternary/ternary" in text


def test_default_shm_is_private_under_root(tmp_path: Path) -> None:
    supervisor = _loop_supervisor(tmp_path, shm=None)
    assert supervisor.shm == tmp_path / "runtime_config/shm/omnimind_gemelo_observer.bin"
    assert supervisor.shm.parent.stat().st_mode & 0o777 == 0o700


def test_private_runtime_dir_rejects_symlink_parent(tmp_path: Path) -> None:
    real = tmp_path / "real"
    real.mkdir()
    link = tmp_path / "link"
    link.symlink_to(real)
    with pytest.raises(ValueError):
        sup._ensure_private_dir(link / "shm")


def test_explicit_shm_missing_parent_rejected(tmp_path: Path) -> None:
    with pytest.raises(ValueError):
        _loop_supervisor(tmp_path, shm=tmp_path / "missing" / "shm.bin")


def test_explicit_shm_symlink_rejected(tmp_path: Path) -> None:
    target = tmp_path / "target.bin"
    target.write_text("x", encoding="utf-8")
    link = tmp_path / "shm.bin"
    link.symlink_to(target)
    with pytest.raises(ValueError):
        _loop_supervisor(tmp_path, shm=link)


def test_write_env_refuses_missing_parent_and_symlink(tmp_path: Path) -> None:
    supervisor = _loop_supervisor(tmp_path)
    with pytest.raises(ValueError):
        supervisor.write_env(tmp_path / "missing" / "out.env")

    target = tmp_path / "target.env"
    link = tmp_path / "link.env"
    link.symlink_to(target)
    with pytest.raises(ValueError):
        supervisor.write_env(link)


def test_write_env_rejects_public_temp_output(tmp_path: Path) -> None:
    supervisor = _loop_supervisor(tmp_path)
    public = Path(tempfile.mkdtemp(prefix="omnimind-env-public-"))
    public.chmod(0o755)
    try:
        with pytest.raises(ValueError):
            supervisor.write_env(public / "out.env", allow_cwd=False)
    finally:
        shutil.rmtree(public)
