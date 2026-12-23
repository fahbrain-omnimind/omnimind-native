# SPDX-License-Identifier: Apache-2.0
"""Tests for VM probes."""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPTS = ROOT / "scripts"
FALLBACK = Path("/content/omnimind-native/scripts")


def _script(name: str) -> Path:
    p = SCRIPTS / name
    if p.exists():
        return p
    return FALLBACK / name


def _run(script: Path, audit_dir: Path) -> subprocess.CompletedProcess:
    env = {
        **os.environ,
        "OMNI_AUDIT_DIR": str(audit_dir),
        "OMNIMIND_RUN_ROOT": os.environ.get("OMNIMIND_RUN_ROOT", str(ROOT / "data" / "run")),
    }
    return subprocess.run(
        [sys.executable, str(script), "--audit-dir", str(audit_dir)],
        capture_output=True, text=True, check=False, env=env,
    )


class TestVMProbes(unittest.TestCase):
    def setUp(self):
        self._audit_dirs: list[Path] = []

    def tearDown(self):
        for d in self._audit_dirs:
            shutil.rmtree(d, ignore_errors=True)

    def _tmp(self):
        base = ROOT / "data" / "audits" / "_pytest_vm_probes"
        base.mkdir(parents=True, exist_ok=True)
        os.chmod(base, 0o700)
        d = base / f"run_{os.getpid()}_{len(self._audit_dirs)}"
        d.mkdir(parents=True, exist_ok=True)
        os.chmod(d, 0o700)
        self._audit_dirs.append(d)
        return d

    def test_disentropy_probe(self):
        audit = self._tmp() / "audit"
        r = _run(_script("disentropy_qrng_probe.py"), audit)
        self.assertEqual(r.returncode, 0, r.stderr)
        outs = list(audit.glob("disentropy_probe_*.json"))
        self.assertTrue(outs)
        data = json.loads(outs[0].read_text())
        self.assertTrue(data["falsification_ok"])

    def test_e91_probe(self):
        audit = self._tmp() / "audit"
        r = _run(_script("e91_chsh_ipc_probe.py"), audit)
        self.assertEqual(r.returncode, 0, r.stderr)

    def test_quantum_darwinism_probe(self):
        audit = self._tmp() / "audit"
        r = _run(_script("quantum_darwinism_vm_probe.py"), audit)
        self.assertEqual(r.returncode, 0, f"stdout={r.stdout}\nstderr={r.stderr}")


if __name__ == "__main__":
    unittest.main()
