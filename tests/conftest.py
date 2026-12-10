import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "server"))
sys.path.insert(0, str(ROOT))


@pytest.fixture(autouse=True)
def _private_tmp_roots(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """Trust the private pytest tmp dir as the temp root for hermetic tests.

    Production ``temp_root()`` falls back to ``/tmp/omnimind`` because /tmp is
    world-writable; tests pass a private 0700 tmp_path instead.
    """
    monkeypatch.setenv("TMPDIR", str(tmp_path))
    for mod_name, attr in (
        ("build_steer_matrix", "DEFAULT_READ_ROOTS"),
        ("build_steer_matrix", "DEFAULT_WRITE_ROOTS"),
        ("erika_status", "STATUS_READ_ROOTS"),
        ("server.erika_status", "STATUS_READ_ROOTS"),
    ):
        mod = sys.modules.get(mod_name)
        if mod is None:
            continue
        value = getattr(mod, attr, None)
        if isinstance(value, tuple):
            monkeypatch.setattr(mod, attr, value + (tmp_path,))
    yield
