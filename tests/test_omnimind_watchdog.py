# SPDX-License-Identifier: Apache-2.0
"""Regressão: o watchdog nunca deve deixar duas cópias do mesmo daemon vivas."""
from __future__ import annotations

import importlib.util
import os
import subprocess
import sys
import time
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "scripts" / "omnimind_watchdog.py"
_spec = importlib.util.spec_from_file_location("omnimind_watchdog_under_test", SCRIPT)
wd = importlib.util.module_from_spec(_spec)
sys.modules[_spec.name] = wd
_spec.loader.exec_module(wd)  # type: ignore[union-attr]


def _fake_daemon(tmp_path: Path, name: str) -> Path:
    """Binário falso (script) cujo cmdline contém o nome do daemon."""
    bin_path = tmp_path / name
    bin_path.write_text("#!/usr/bin/env python3\nimport time\ntime.sleep(300)\n")
    bin_path.chmod(0o755)
    return bin_path


def test_terminate_previous_ignores_pid_that_is_not_the_service(tmp_path):
    other = subprocess.Popen(["sleep", "30"])
    try:
        assert wd._terminate_previous(other.pid, "omnimind-never-this-binary", 0.5) == "none"
        assert other.poll() is None, "um PID alheio (reciclado) não pode ser morto"
    finally:
        other.kill()
        other.wait()


def test_terminate_previous_stops_the_live_instance(tmp_path):
    bin_path = _fake_daemon(tmp_path, "omnimind-fake-service")
    proc = subprocess.Popen([str(bin_path)])
    try:
        time.sleep(0.3)
        assert wd._pid_is_service(proc.pid, "omnimind-fake-service")
        assert wd._terminate_previous(proc.pid, "omnimind-fake-service", 5.0) in {"terminated", "killed"}
        proc.wait(timeout=5)
        assert proc.returncode is not None
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()


def test_restart_daemon_leaves_exactly_one_instance(tmp_path, monkeypatch):
    run_root = tmp_path / "run"
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    name = next(iter(wd.DAEMON_SPECS))
    bin_name, _ = wd.DAEMON_SPECS[name]
    _fake_daemon(bin_dir, bin_name)
    monkeypatch.setitem(wd.DAEMON_SPECS, name, (bin_name, []))

    ok1, pid1, _ = wd._restart_daemon(run_root, bin_dir, name)
    time.sleep(0.3)
    ok2, pid2, msg2 = wd._restart_daemon(run_root, bin_dir, name)
    time.sleep(0.3)
    try:
        assert ok1 and ok2 and pid1 != pid2
        assert "prev=terminated" in msg2 or "prev=killed" in msg2
        assert not wd._pid_is_service(pid1, bin_name), "instância anterior ainda viva"
        assert wd._pid_is_service(pid2, bin_name)
        assert int((run_root / name / "service.pid").read_text()) == pid2
    finally:
        for pid in (pid1, pid2):
            if pid:
                try:
                    os.kill(pid, 9)
                except OSError:
                    pass
