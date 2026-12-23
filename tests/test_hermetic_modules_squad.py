"""Hermetic pytest squad for selected OmniMind native modules.

Ground rules enforced here:
* everything lives under ``tmp_path``; no production DB, no /content/drive,
  no network, no real HuggingFace/Sonar data;
* torch is never required (the single upstream-mesh test skips when absent);
* fake credentials only (constructed at runtime; see TOKEN) and the
  documentation IP 192.0.2.12);
* subprocesses inherit a sanitized environment for network-bearing CLIs.

Run: python3 -m pytest -q tests/test_hermetic_modules_squad.py
"""
from __future__ import annotations

import errno
import fcntl
import hashlib
import importlib.util
import json
import os
import sqlite3
import stat
import subprocess
import sys
import time
from pathlib import Path

import numpy as np
import pytest

ROOT = Path(__file__).resolve().parents[1]


SCRIPTS = ROOT / "scripts"
SERVER = ROOT / "server"
for _path in (str(SCRIPTS), str(SERVER), str(ROOT)):
    if _path not in sys.path:
        sys.path.insert(0, _path)

import build_steer_matrix as builder
import path_safety

from server import erika_status

# ---------------------------------------------------------------------------
# Fake secrets and small helpers
# ---------------------------------------------------------------------------

TOKEN = "hf_" + "abcdefghijklmnopqrstuvwxyz1234567"
IP = "192.0.2.12"
INTERNAL_PATH = "/tmp/omnimind/secret"
SECRETS = (TOKEN, IP, INTERNAL_PATH)


def _assert_no_secrets(*texts: str) -> None:
    for text in texts:
        for secret in SECRETS:
            assert secret not in text, f"secret leaked into output: {secret!r}"


def _sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def _tree_hashes(root: Path) -> dict[str, str]:
    if not root.is_dir():
        return {}
    return {
        path.relative_to(root).as_posix(): _sha256(path)
        for path in sorted(root.rglob("*"))
        if path.is_file()
    }


def _snapshot_files(paths: list[Path]) -> dict[str, tuple[int, int, str] | None]:
    out: dict[str, tuple[int, int, str] | None] = {}
    for path in paths:
        if path.exists() and path.is_file():
            out[str(path)] = (path.stat().st_size, path.stat().st_mtime_ns, _sha256(path))
        else:
            out[str(path)] = None
    return out


def _run_subprocess(
    script: Path, args: list[str], *, env_extra: dict[str, str] | None = None
) -> subprocess.CompletedProcess[str]:
    return _run_subprocess_env(script, args, env_extra=env_extra)


def _run_subprocess_env(
    script: Path,
    args: list[str],
    *,
    env_extra: dict[str, str] | None = None,
) -> subprocess.CompletedProcess[str]:
    env = os.environ.copy()
    env.pop("OMNI_ERIKA_API_TOKEN", None)
    env.pop("OMNI_ERIKA_API_TOKEN_FILE", None)
    if env_extra:
        env.update(env_extra)
    return subprocess.run(
        [sys.executable, str(script), *args],
        capture_output=True,
        text=True,
        timeout=60,
        check=False,
        env=env,
    )


def _assert_sqlite_clean(path: Path) -> None:
    """Read every live text/blob value and fail if a fake secret is present.

    Deliberately does not scan raw freelist pages (SQLite may retain overwritten
    bytes there after UPDATE); it asserts the visible logical content is clean.
    """
    conn = sqlite3.connect(f"file:{path}?mode=ro", uri=True)
    try:
        tables = [
            row[0]
            for row in conn.execute(
                "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'"
            )
        ]
        for table in tables:
            for row in conn.execute(f'SELECT * FROM "{table}"'):
                for value in row:
                    if isinstance(value, str):
                        _assert_no_secrets(value)
                    elif isinstance(value, bytes):
                        _assert_no_secrets(value.decode("utf-8", errors="ignore"))
    finally:
        conn.close()


def _assert_tree_clean(root: Path) -> None:
    for path in sorted(root.rglob("*")):
        if not path.is_file():
            continue
        if path.suffix.lower() in {".sqlite", ".sqlite3", ".db"}:
            _assert_sqlite_clean(path)
            continue
        _assert_no_secrets(path.read_bytes().decode("utf-8", errors="ignore"))


# ---------------------------------------------------------------------------
# scripts/path_safety.py
# ---------------------------------------------------------------------------


def test_safe_input_rejects_symlink_and_intermediate_symlink(tmp_path: Path) -> None:
    private = tmp_path / "private"
    private.mkdir(mode=0o700)
    real = private / "real.txt"
    real.write_text("hello", encoding="utf-8")
    link = tmp_path / "link.txt"
    link.symlink_to(real)

    with pytest.raises(path_safety.UnsafePathError, match="symlink input"):
        path_safety.safe_input_path(link, roots=(tmp_path,))

    

    inner = tmp_path / "inner"
    inner.mkdir()
    inner_link = inner / "linkdir"
    inner_link.symlink_to(private)
    with pytest.raises(path_safety.UnsafePathError, match="symlink in path"):
        path_safety.safe_input_path(inner_link / "real.txt", roots=(tmp_path,))


def test_safe_input_allow_symlink_flag_should_permit_final_symlink(
    tmp_path: Path,
) -> None:
    private = tmp_path / "private"
    private.mkdir(mode=0o700)
    real = private / "real.txt"
    real.write_text("hello", encoding="utf-8")
    link = tmp_path / "link.txt"
    link.symlink_to(real)
    # The final symlink is resolved and root-checked; intermediate symlinks
    # remain rejected (see the symlink-in-path test above).
    assert (
        path_safety.safe_input_path(link, roots=(tmp_path,), allow_symlink=True)
        == real.resolve()
    )


def test_safe_input_rejects_prefix_bypass_without_trailing_separator(tmp_path: Path) -> None:
    base = tmp_path / "base"
    base.mkdir(mode=0o700)
    evil = tmp_path / "base-evil"
    evil.mkdir(mode=0o700)
    (evil / "x.txt").write_text("not a child of base", encoding="utf-8")

    with pytest.raises(path_safety.UnsafePathError, match="outside allowed roots"):
        path_safety.safe_input_path(evil / "x.txt", roots=[base])

    # Same bypass for output parents (no os.path.join-style startswith check).
    with pytest.raises(path_safety.UnsafePathError, match="outside allowed roots"):
        path_safety.safe_output_path(evil / "out.txt", roots=[base])


def test_safe_input_missing_directory_and_wrong_kind(tmp_path: Path) -> None:
    private = tmp_path / "private"
    private.mkdir(mode=0o700)
    with pytest.raises(FileNotFoundError):
        path_safety.safe_input_path(private / "missing.txt", roots=(tmp_path,))
    with pytest.raises(path_safety.UnsafePathError, match="not a regular file"):
        path_safety.safe_input_path(private, roots=(tmp_path,))
    outside = tmp_path / "outside"
    outside.mkdir()
    (outside / "x.txt").write_text("outside", encoding="utf-8")
    with pytest.raises(path_safety.UnsafePathError, match="outside allowed roots"):
        path_safety.safe_input_path(outside / "x.txt", roots=(private,))


def test_safe_output_path_symlink_directory_and_non_private_parent(tmp_path: Path) -> None:
    private = tmp_path / "private"
    private.mkdir(mode=0o700)
    target = tmp_path / "sentinel.txt"
    target.write_text("keep", encoding="utf-8")
    link = private / "out.txt"
    link.symlink_to(target)

    with pytest.raises(path_safety.UnsafePathError, match="symlink output"):
        path_safety.safe_output_path(link, roots=(tmp_path,))

    (private / "dir").mkdir()
    with pytest.raises(path_safety.UnsafePathError, match="is a directory"):
        path_safety.safe_output_path(private / "dir", roots=(tmp_path,))

    shared = tmp_path / "shared"
    shared.mkdir(mode=0o755)
    os.chmod(shared, 0o755)
    with pytest.raises(path_safety.UnsafePathError, match="not private"):
        path_safety.safe_output_path(shared / "out.txt", roots=(tmp_path,))

    # private_parent=False still requires a private-safe ancestor and a root.
    open_dir = tmp_path / "open"
    open_dir.mkdir(mode=0o777)
    os.chmod(open_dir, 0o777)
    with pytest.raises(path_safety.UnsafePathError, match="group/world-writable"):
        path_safety.safe_output_path(
            open_dir / "out2.txt", roots=(tmp_path,), private_parent=False
        )


def test_ensure_private_dir_creates_0700_and_enforces_existing(tmp_path: Path) -> None:
    nested = tmp_path / "a" / "b" / "c"
    created = path_safety.ensure_private_dir(nested)
    assert created == nested
    for path in (nested.parent.parent, nested.parent, nested):
        assert stat.S_ISDIR(path.stat().st_mode)
        assert path.stat().st_mode & 0o777 == 0o700

    with pytest.raises(FileNotFoundError):
        path_safety.ensure_private_dir(tmp_path / "missing" / "deep", create=False)

    shared = tmp_path / "shared"
    shared.mkdir(mode=0o755)
    os.chmod(shared, 0o755)
    with pytest.raises(path_safety.UnsafePathError, match="not private"):
        path_safety.ensure_private_dir(shared)

    file_path = tmp_path / "plain.txt"
    file_path.write_text("x", encoding="utf-8")
    with pytest.raises(path_safety.UnsafePathError, match="not a directory"):
        path_safety.ensure_private_dir(file_path)

    link = tmp_path / "linkdir"
    link.symlink_to(nested)
    with pytest.raises(path_safety.UnsafePathError, match="symlink directory"):
        path_safety.ensure_private_dir(link)


def test_ensure_safe_ancestors_rejects_non_sticky_world_writable(tmp_path: Path) -> None:
    open_dir = tmp_path / "open"
    open_dir.mkdir(mode=0o777)
    os.chmod(open_dir, 0o777)
    with pytest.raises(path_safety.UnsafePathError, match="group/world-writable"):
        path_safety.ensure_safe_ancestors(open_dir / "child")

    private = tmp_path / "private"
    private.mkdir(mode=0o700)
    path_safety.ensure_safe_ancestors(private / "child")  # must not raise


def test_atomic_write_private_0600_unique_tmp_and_no_prefix_bypass(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    private = tmp_path / "private"
    private.mkdir(mode=0o700)
    target = private / "report.txt"

    seen: dict[str, Path] = {}
    real_replace = os.replace

    def spy(src, dst):  # type: ignore[no-untyped-def]
        seen["src"] = Path(src)
        seen["dst"] = Path(dst)
        return real_replace(src, dst)

    monkeypatch.setattr(path_safety.os, "replace", spy)

    written = path_safety.atomic_write_private(target, "first\n", roots=(tmp_path,))
    assert written == target
    assert target.read_text(encoding="utf-8") == "first\n"
    assert target.stat().st_mode & 0o777 == 0o600
    assert seen["src"] != target
    assert seen["src"].parent == target.parent
    assert seen["src"].name.startswith(f".{target.name}.")
    assert seen["src"].name.endswith(".tmp")
    # No predictable ``<name>.tmp`` or ``<name>.tmp*`` sibling was used.
    assert seen["src"].name not in {f"{target.name}.tmp", f"{target.name}.tmpXXXX"}
    assert not any(p.name.endswith(".tmp") for p in private.iterdir() if p != seen["src"])

    # Overwrite stays 0600 and atomic.
    path_safety.atomic_write_private(target, "second\n", roots=(tmp_path,))
    assert target.read_text(encoding="utf-8") == "second\n"
    assert target.stat().st_mode & 0o777 == 0o600
    assert not list(private.glob("*.tmp"))
    assert not list(private.glob(".*.tmp"))

    # Symlink destination is refused and the sentinel is untouched.
    sentinel = tmp_path / "sentinel.txt"
    sentinel.write_text("keep", encoding="utf-8")
    link = private / "linked.txt"
    link.symlink_to(sentinel)
    with pytest.raises(path_safety.UnsafePathError, match="symlink output"):
        path_safety.atomic_write_private(link, "pwned", roots=(tmp_path,))
    assert sentinel.read_text(encoding="utf-8") == "keep"
    assert not list(private.glob("*.tmp"))

    # Failed replace leaves no temp behind and keeps the old content.
    def boom(src, dst):  # type: ignore[no-untyped-def]
        raise OSError("disk full")

    monkeypatch.setattr(path_safety.os, "replace", boom)
    with pytest.raises(OSError, match="disk full"):
        path_safety.atomic_write_private(target, "third\n", roots=(tmp_path,))
    assert target.read_text(encoding="utf-8") == "second\n"
    assert not list(private.glob("*.tmp"))
    assert not list(private.glob(".*.tmp"))


def test_open_regular_file_uses_o_nofollow_on_validation_race(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    private = tmp_path / "private"
    private.mkdir(mode=0o700)
    real = private / "real.txt"
    real.write_text("data", encoding="utf-8")
    link = private / "link.txt"
    link.symlink_to(real)

    # Simulate a TOCTOU where validation returned a symlink path anyway.
    monkeypatch.setattr(
        path_safety, "safe_input_path", lambda *args, **kwargs: link
    )
    with pytest.raises(OSError) as excinfo:
        path_safety.open_regular_file(link, roots=(tmp_path,))
    assert excinfo.value.errno == errno.ELOOP

    # A directory that slips past validation must be rejected after fstat.
    monkeypatch.setattr(
        path_safety, "safe_input_path", lambda *args, **kwargs: private
    )
    with pytest.raises(path_safety.UnsafePathError, match="not a regular file"):
        path_safety.open_regular_file(private, roots=(tmp_path,))


def test_iter_private_files_skips_symlinks_non_regular_and_excludes(
    tmp_path: Path,
) -> None:
    root = tmp_path / "root"
    (root / "sub").mkdir(parents=True)
    (root / "a.txt").write_text("a", encoding="utf-8")
    (root / "sub" / "b.txt").write_text("b", encoding="utf-8")
    (root / "c.tmp").write_text("temp", encoding="utf-8")
    outside = tmp_path / "outside.txt"
    outside.write_text("outside", encoding="utf-8")
    (root / "link.txt").symlink_to(outside)
    (root / "dir.npz").mkdir()
    os.mkfifo(root / "fifo.npz")

    found = sorted(
        path.relative_to(root).as_posix()
        for path in path_safety.iter_private_files(root, exclude=["*.tmp"])
    )
    assert found == ["a.txt", "sub/b.txt"]
    assert all(not path.is_symlink() for path in path_safety.iter_private_files(root))


# ---------------------------------------------------------------------------
# scripts/build_steer_matrix.py (numpy-only; torch skipped if absent)
# ---------------------------------------------------------------------------


def test_build_steer_roundtrip_layout_and_mode(tmp_path: Path) -> None:
    vectors = np.arange(4 * 8, dtype=np.float32).reshape(4, 8) / 100.0
    out = tmp_path / "steer.bin"

    builder.write_steer_bin(out, vectors, 0.25)

    assert builder.read_steer_meta(out) == (4, 8, 0.25)
    raw = np.fromfile(out, dtype=np.float32, offset=12)
    assert raw.size == 4 * 8
    np.testing.assert_allclose(raw.reshape(4, 8), vectors)
    assert out.stat().st_mode & 0o777 == 0o644
    assert not list(tmp_path.glob("*.tmp"))
    assert not list(tmp_path.glob(".*.tmp"))


def test_write_steer_bin_uses_unique_temp_and_atomic_replace(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    vectors = np.zeros((3, 16), dtype=np.float32)
    vectors[:] = np.arange(48, dtype=np.float32).reshape(3, 16) / 1000.0
    out = tmp_path / "steer.bin"

    seen: dict[str, Path] = {}
    real_replace = os.replace

    def spy(src, dst):  # type: ignore[no-untyped-def]
        seen["src"] = Path(src)
        seen["dst"] = Path(dst)
        return real_replace(src, dst)

    monkeypatch.setattr(path_safety.os, "replace", spy)
    builder.write_steer_bin(out, vectors, 0.5)

    assert seen["dst"] == out
    assert seen["src"] != out
    assert seen["src"].parent == out.parent
    assert seen["src"].name.startswith(f".{out.name}.")
    assert seen["src"].name.endswith(".tmp")
    assert seen["src"].name not in {f"{out.name}.tmp", f"{out.name}.tmpXXXX"}
    assert not list(tmp_path.glob("*.tmp"))
    assert not list(tmp_path.glob(".*.tmp"))


def test_write_steer_bin_refuses_symlink_target_and_does_not_write_through(
    tmp_path: Path,
) -> None:
    sentinel = tmp_path / "sentinel.bin"
    sentinel.write_bytes(b"do not touch")
    out = tmp_path / "steer.bin"
    out.symlink_to(sentinel)
    vectors = np.ones((2, 4), dtype=np.float32)

    with pytest.raises(path_safety.UnsafePathError, match="symlink output"):
        builder.write_steer_bin(out, vectors, 0.1)

    assert sentinel.read_bytes() == b"do not touch"
    assert not list(tmp_path.glob("*.tmp"))
    assert not list(tmp_path.glob(".*.tmp"))


def test_read_steer_meta_and_load_vectors_reject_symlink_and_outside_roots(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    vectors = np.arange(6, dtype=np.float32).reshape(2, 3)
    npy = tmp_path / "vectors.npy"
    np.save(npy, vectors)
    link = tmp_path / "vectors-link.npy"
    link.symlink_to(npy)
    bin_path = tmp_path / "steer.bin"
    builder.write_steer_bin(bin_path, vectors, 0.5)
    bin_link = tmp_path / "steer-link.bin"
    bin_link.symlink_to(bin_path)

    with pytest.raises(path_safety.UnsafePathError, match="symlink input"):
        builder.read_steer_meta(bin_link)
    with pytest.raises(path_safety.UnsafePathError, match="symlink input"):
        builder.load_vectors(link)

    # Pretend the allowed root is a subdirectory; everything else is outside.
    allowed = tmp_path / "allowed"
    allowed.mkdir(mode=0o700)
    blocked = tmp_path / "blocked"
    blocked.mkdir(mode=0o700)
    np.save(blocked / "vectors.npy", vectors)
    builder.write_steer_bin(blocked / "steer.bin", vectors, 0.1)
    monkeypatch.setattr(builder, "DEFAULT_READ_ROOTS", (allowed,))
    monkeypatch.setattr(builder, "DEFAULT_WRITE_ROOTS", (tmp_path,))

    with pytest.raises(path_safety.UnsafePathError, match="outside allowed roots"):
        builder.read_steer_meta(blocked / "steer.bin")
    with pytest.raises(path_safety.UnsafePathError, match="outside allowed roots"):
        builder.load_vectors(blocked / "vectors.npy")


def test_load_vectors_npy_npz_1d_expansion_and_rejects_bad_input(
    tmp_path: Path,
) -> None:
    matrix = np.arange(12, dtype=np.float32).reshape(3, 4)
    npy = tmp_path / "matrix.npy"
    np.save(npy, matrix)
    npz = tmp_path / "matrix.npz"
    np.savez(npz, vectors=matrix)
    one_d = tmp_path / "one.npy"
    np.save(one_d, np.arange(4, dtype=np.float32))
    bad_suffix = tmp_path / "vectors.txt"
    bad_suffix.write_text("nope", encoding="utf-8")
    three_d = tmp_path / "three.npy"
    np.save(three_d, np.zeros((2, 2, 2), dtype=np.float32))

    np.testing.assert_array_equal(builder.load_vectors(npy), matrix)
    np.testing.assert_array_equal(builder.load_vectors(npz), matrix)
    expanded = builder.load_vectors(one_d)
    assert expanded.shape == (1, 4)
    np.testing.assert_array_equal(expanded[0], np.arange(4, dtype=np.float32))

    with pytest.raises(ValueError, match="use .npy ou .npz"):
        builder.load_vectors(bad_suffix)
    with pytest.raises(ValueError, match="vectors must be 1D/2D"):
        builder.load_vectors(three_d)


def test_resolve_layers_bounds_and_determinism() -> None:
    assert builder.resolve_layers(64, "spread", 4) == [0, 21, 42, 63]
    assert builder.resolve_layers(8, "all", 8) == list(range(8))
    assert builder.resolve_layers(8, "0,2,4", 3) == [0, 2, 4]
    for args in (
        (8, "all", 4),
        (8, "0,99", 2),
        (8, "spread", 9),
        (0, "spread", 1),
        (8, "0,1", 3),
    ):
        with pytest.raises(ValueError):
            builder.resolve_layers(*args)

    source = [np.arange(4, dtype=np.float32), np.arange(4, dtype=np.float32) + 1]
    first = builder.build_matrix(source, 8, 4, [0, 2], 0.25, seed=7)
    second = builder.build_matrix(source, 8, 4, [0, 2], 0.25, seed=7)
    np.testing.assert_array_equal(first, second)
    assert first.shape == (4, 8)
    assert np.all(first[1] == 0) and np.all(first[3] == 0)
    assert np.any(first[0] != 0) and np.any(first[2] != 0)


def test_build_steer_cli_roundtrip_without_torch(tmp_path: Path) -> None:
    vectors = np.arange(3 * 8, dtype=np.float32).reshape(3, 8) / 100.0
    vectors_path = tmp_path / "vectors.npy"
    np.save(vectors_path, vectors)
    out = tmp_path / "steer.bin"

    proc = _run_subprocess(
        SCRIPTS / "build_steer_matrix.py",
        [
            "--vectors",
            str(vectors_path),
            "--hidden-dim",
            "8",
            "--n-layers",
            "4",
            "--layers",
            "0,1,3",
            "--alpha",
            "0.5",
            "--out",
            str(out),
        ],
    )
    assert proc.returncode == 0, proc.stderr
    payload = json.loads(proc.stdout)
    assert payload["ok"] is True
    assert payload["layers"] == [0, 1, 3]
    assert payload["n_layers"] == 4 and payload["hidden_dim"] == 8
    assert payload["alpha"] == 0.5
    expected = builder.build_matrix(
        [vectors[0], vectors[1], vectors[2]], 8, 4, [0, 1, 3], 0.5
    )
    np.testing.assert_allclose(
        np.fromfile(out, dtype=np.float32, offset=12).reshape(4, 8), expected
    )
    assert builder.read_steer_meta(out) == (4, 8, 0.5)

    # Invalid layer selection exits 2 and writes no output.
    bad_out = tmp_path / "bad.bin"
    bad = _run_subprocess(
        SCRIPTS / "build_steer_matrix.py",
        [
            "--vectors",
            str(vectors_path),
            "--hidden-dim",
            "8",
            "--n-layers",
            "4",
            "--layers",
            "0,1,99",
            "--out",
            str(bad_out),
        ],
    )
    assert bad.returncode == 2
    assert "out of range" in bad.stderr
    assert not bad_out.exists()


def test_upstream_mesh_requires_experimental_flag_without_torch(tmp_path: Path) -> None:
    # Fails before any torch import, so this test works in torch-less CI.
    with pytest.raises(ValueError, match="experimental"):
        builder.build(
            upstream_mesh=tmp_path / "mesh.pt",
            hidden_dim=8,
            n_layers=2,
            layers_arg="spread",
            alpha=0.1,
        )


def test_upstream_mesh_projection_with_torch_if_available(tmp_path: Path) -> None:
    torch = pytest.importorskip("torch")
    mesh = tmp_path / "mesh.pt"
    torch.save(
        {
            "a": torch.arange(8, dtype=torch.float32).reshape(2, 4),
            "b": torch.arange(4, dtype=torch.float32),
        },
        mesh,
    )
    source = builder._mesh_source_vectors(mesh)
    assert len(source) == 2
    matrix, _layers, label = builder.build(
        upstream_mesh=mesh,
        hidden_dim=8,
        n_layers=4,
        layers_arg="spread",
        alpha=0.1,
        allow_experimental_upstream=True,
    )
    assert label.startswith("upstream-mesh")
    assert matrix.shape == (4, 8)
    assert np.isfinite(matrix).all()


# ---------------------------------------------------------------------------
# server/erika_status.py (read-only)
# ---------------------------------------------------------------------------

GEMELO_SCHEMA = """
CREATE TABLE gemelo_snapshots (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    recorded_at REAL NOT NULL,
    cycle INTEGER,
    integration_cycle INTEGER,
    writer_source TEXT,
    writer_role TEXT,
    status TEXT,
    pressure_level TEXT,
    bootstrap_stage TEXT,
    phi_iit_normalized REAL,
    phi_iit_nats REAL,
    sigma REAL,
    epsilon REAL,
    payload_json TEXT NOT NULL
);
CREATE TABLE shadow_telemetry (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    ts_utc REAL NOT NULL,
    cycle INTEGER NOT NULL,
    cycle_type TEXT NOT NULL,
    action TEXT NOT NULL,
    trits_json TEXT NOT NULL,
    syndrome_7 INTEGER NOT NULL,
    kleene_gate TEXT NOT NULL,
    kernel_tryte_val INTEGER
);
CREATE TABLE kernel_ternary_sync (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    recorded_at REAL NOT NULL,
    cycle INTEGER NOT NULL,
    environment TEXT NOT NULL,
    sent_value INTEGER NOT NULL,
    read_value INTEGER,
    read_seq INTEGER,
    read_writes INTEGER,
    ok INTEGER NOT NULL,
    skipped INTEGER NOT NULL,
    error TEXT
);
CREATE TABLE _migrations (
    version INTEGER PRIMARY KEY,
    name TEXT,
    applied_at REAL
);
"""

MACHINE_SCHEMA = """
CREATE TABLE machine_ternary_state (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    ts REAL NOT NULL,
    machine_tier TEXT NOT NULL,
    health INTEGER NOT NULL,
    axes_json TEXT NOT NULL,
    payload_json TEXT NOT NULL
);
CREATE TABLE _migrations (
    version INTEGER PRIMARY KEY,
    name TEXT,
    applied_at REAL
);
"""


def _install_banks(
    root: Path,
    *,
    snapshot_status: str = "sovereign_soma_active",
    history_error: bool = False,
    seq: bool = True,
    machine_health: int = 1,
    activations: bool = True,
    steer: str = "active",
) -> dict[str, Path]:
    """Create private temp DBs/steer/activation fixtures (no production paths)."""
    now = time.time()
    data = root / "data" / "monitor"
    data.mkdir(parents=True, exist_ok=True)
    gemelo = data / "sovereign_gemelo_runtime.sqlite"
    machine = data / "machine_ternary.sqlite"
    act_dir = data / "activation_vectors"
    act_dir.mkdir(parents=True, exist_ok=True)
    runtime = root / "runtime_config"
    runtime.mkdir(parents=True, exist_ok=True)
    steer_path = runtime / "steer_state.json"

    conn = sqlite3.connect(gemelo)
    try:
        conn.executescript(GEMELO_SCHEMA)
        snapshot_rows = []
        for index in range(2):
            snapshot_rows.append(
                (
                    now - 120 * (2 - index),
                    index + 1,
                    index + 1,
                    "test",
                    "test",
                    snapshot_status,
                    "nominal" if index % 2 == 0 else "low",
                    "observer_mode" if index % 2 == 0 else "live",
                    0.5 + 0.01 * index,
                    7.5 + 0.1 * index,
                    0.92 + 0.01 * index,
                    0.31 + 0.01 * index,
                    json.dumps({"test": True}),
                )
            )
        conn.executemany(
            "INSERT INTO gemelo_snapshots "
            "(recorded_at, cycle, integration_cycle, writer_source, writer_role, "
            "status, pressure_level, bootstrap_stage, phi_iit_normalized, "
            "phi_iit_nats, sigma, epsilon, payload_json) "
            "VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            snapshot_rows,
        )
        shadow_rows = [
            (
                now - 120 * (2 - index),
                index + 1,
                "Micro",
                "WAIT_FOR_INPUT",
                json.dumps([1, 0, -1]),
                index % 4,
                "-",
                index - 1,
            )
            for index in range(2)
        ]
        conn.executemany(
            "INSERT INTO shadow_telemetry "
            "(ts_utc, cycle, cycle_type, action, trits_json, syndrome_7, "
            "kleene_gate, kernel_tryte_val) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            shadow_rows,
        )
        sync_rows: list[tuple] = []
        if history_error:
            sync_rows.append(
                (now - 3600, 1, "simulated", 5, None, None, None, 0, 0, "old failure")
            )
        read_seq, read_writes = (8, 9) if seq else (None, None)
        if not history_error:
            sync_rows.append(
                (
                    now - 3600,
                    1,
                    "simulated",
                    5,
                    5,
                    6,
                    7,
                    1,
                    0,
                    None,
                )
            )
        sync_rows.append(
            (
                now - 60,
                2,
                "simulated",
                6,
                6,
                read_seq,
                read_writes,
                1,
                0,
                None,
            )
        )
        conn.executemany(
            "INSERT INTO kernel_ternary_sync "
            "(recorded_at, cycle, environment, sent_value, read_value, read_seq, "
            "read_writes, ok, skipped, error) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            sync_rows,
        )
        conn.execute("INSERT INTO _migrations VALUES (1, 'baseline', ?)", (now,))
        conn.execute("PRAGMA user_version = 1")
        conn.commit()
    finally:
        conn.close()

    machine_rows = [
        (now - 120, "tier2_l4", machine_health, "{}", "{}"),
        (now - 60, "tier2_l4", machine_health, "{}", "{}"),
    ]
    conn = sqlite3.connect(machine)
    try:
        conn.executescript(MACHINE_SCHEMA)
        conn.executemany(
            "INSERT INTO machine_ternary_state "
            "(ts, machine_tier, health, axes_json, payload_json) "
            "VALUES (?, ?, ?, ?, ?)",
            machine_rows,
        )
        conn.execute("INSERT INTO _migrations VALUES (1, 'baseline', ?)", (now,))
        conn.execute("PRAGMA user_version = 1")
        conn.commit()
    finally:
        conn.close()

    if activations:
        np.savez(
            act_dir / "ready.npz",
            vectors=np.zeros((2, 4), dtype=np.float16),
            ts=now,
            task="test",
        )
    if steer == "active":
        steer_path.write_text(json.dumps({"active": True, "mode": "test"}), encoding="utf-8")
    elif steer == "inactive":
        steer_path.write_text(json.dumps({"active": False, "mode": "test"}), encoding="utf-8")
    else:
        steer_path.write_text("{not json", encoding="utf-8")
    return {
        "gemelo": gemelo,
        "machine": machine,
        "act": act_dir,
        "steer": steer_path,
        "live": root / "no-live-vectors",
    }


def test_build_status_ready_and_no_writes(tmp_path: Path) -> None:
    paths = _install_banks(tmp_path)
    before = _snapshot_files(
        [paths["gemelo"], paths["machine"], paths["steer"]]
    )
    act_before = _tree_hashes(paths["act"])
    live_before = _tree_hashes(paths["live"])

    status = erika_status.build_status(
        gemelo_db=paths["gemelo"],
        machine_db=paths["machine"],
        act_dir=paths["act"],
        steer_path=paths["steer"],
        live_act_dir=paths["live"],
        now=time.time(),
    )

    assert status["readiness"] == "ready"
    assert status["ok"] is True
    assert status["reasons"] == []
    assert status["gemelo_db"]["tables"]["kernel_ternary_sync"]["count"] == 2
    assert status["machine_db"]["tables"]["machine_ternary_state"]["count"] == 2
    assert status["activations"]["count"] == 1
    assert status["activations"]["empty"] is False
    assert status["steer"]["active"] is True
    assert status["steer"]["status"] == "ok"
    assert status["flags"]["observer_standby"] is False
    assert _snapshot_files([paths["gemelo"], paths["machine"], paths["steer"]]) == before
    assert _tree_hashes(paths["act"]) == act_before
    assert _tree_hashes(paths["live"]) == live_before


def test_build_status_degraded_on_corrupt_steer_and_missing_banks(tmp_path: Path) -> None:
    paths = _install_banks(tmp_path, steer="corrupt")
    status = erika_status.build_status(
        gemelo_db=paths["gemelo"],
        machine_db=paths["machine"],
        act_dir=paths["act"],
        steer_path=paths["steer"],
        now=time.time(),
    )
    assert status["readiness"] == "degraded"
    assert "steer_state_corrupt" in status["reasons"]

    missing = _install_banks(tmp_path / "empty", activations=False, steer="inactive")
    missing["gemelo"].unlink()
    missing["machine"].unlink()
    status = erika_status.build_status(
        gemelo_db=missing["gemelo"],
        machine_db=missing["machine"],
        act_dir=missing["act"],
        steer_path=missing["steer"],
        now=time.time(),
    )
    assert status["readiness"] == "error"
    assert status["ok"] is False
    assert "gemelo_db_unreadable_or_integrity" in status["reasons"]
    assert "machine_db_unreadable_or_integrity" in status["reasons"]


def test_steer_summary_path_rejected_symlink_and_outside_root(tmp_path: Path) -> None:
    allowed = tmp_path / "allowed"
    allowed.mkdir(mode=0o700)
    valid = allowed / "steer_state.json"
    valid.write_text(json.dumps({"active": True}), encoding="utf-8")

    # Symlink anywhere in the input chain is rejected, even if the target is
    # itself inside the trusted roots.
    link = allowed / "link.json"
    link.symlink_to(valid)
    rejected = erika_status._steer_summary(link)
    assert rejected["status"] == "path_rejected"
    assert rejected["ok"] is False
    assert "UnsafePathError" in rejected["error"]

    # A non-symlink path outside every trusted root is rejected before access.
    outside = Path("/etc/omnimind-squad-no-such/steer_state.json")
    rejected_outside = erika_status._steer_summary(outside)
    assert rejected_outside["status"] == "path_rejected"
    assert "UnsafePathError" in rejected_outside["error"]

    # Missing inside a root is benign; a directory is not regular; corrupt JSON
    # is reported rather than crashing.
    assert erika_status._steer_summary(allowed / "nope.json")["status"] == "no_data"
    directory = allowed / "dir.json"
    directory.mkdir()
    assert erika_status._steer_summary(directory)["status"] == "invalid"
    assert erika_status._steer_summary(directory)["source"] == "not_regular"
    (allowed / "corrupt.json").write_text("{not json", encoding="utf-8")
    corrupt = erika_status._steer_summary(allowed / "corrupt.json")
    assert corrupt["status"] == "corrupt"
    assert corrupt["ok"] is False


def test_steer_summary_valid_active_and_inactive(tmp_path: Path) -> None:
    allowed = tmp_path / "allowed"
    allowed.mkdir(mode=0o700)
    active = allowed / "active.json"
    active.write_text(json.dumps({"active": True, "mode": "x"}), encoding="utf-8")
    inactive = allowed / "inactive.json"
    inactive.write_text(json.dumps({"active": False}), encoding="utf-8")

    result = erika_status._steer_summary(active)
    assert result["status"] == "ok" and result["ok"] is True
    assert result["active"] is True and result["source"] == "file"
    assert result["keys"] == ["active", "mode"]
    assert result["state"] == {"active": True, "mode": "x"}

    result = erika_status._steer_summary(inactive)
    assert result["status"] == "ok"
    assert result["active"] is False


def test_activation_summary_skips_symlinks_and_non_regular_npz(tmp_path: Path) -> None:
    act = tmp_path / "activations"
    act.mkdir(mode=0o700)
    real = act / "real.npz"
    np.savez(real, vectors=np.zeros((2, 3), dtype=np.float16))
    outside = tmp_path / "outside.npz"
    np.savez(outside, vectors=np.ones((1, 2), dtype=np.float16))
    (act / "link.npz").symlink_to(outside)
    (act / "dir.npz").mkdir()

    before = _tree_hashes(act)
    summary = erika_status._activation_summary(act, None, items=10)

    assert summary["configured_exists"] is True
    assert summary["count"] == 1
    assert summary["ignored_non_regular"] == 2
    assert summary["empty"] is False
    assert summary["newest"] is not None
    assert summary["newest"]["file"] == "real.npz"
    assert summary["newest"]["vectors"]["shape"] == [2, 3]
    assert _tree_hashes(act) == before  # read-only

    # Empty configured bank with a live bank is reported and flagged by
    # build_status as a reason (covered fully in the next test).
    empty = tmp_path / "empty"
    empty.mkdir(mode=0o700)
    live = tmp_path / "live"
    live.mkdir(mode=0o700)
    np.savez(live / "live.npz", vectors=np.ones((2, 2), dtype=np.float16))
    summary = erika_status._activation_summary(empty, live, items=10)
    assert summary["count"] == 0 and summary["empty"] is True
    assert summary["live"] is not None and summary["live"]["count"] == 1
    assert "note" in summary


def test_activation_summary_live_bank_produces_reason(tmp_path: Path) -> None:
    banks = _install_banks(tmp_path / "banks")
    empty = tmp_path / "empty"
    empty.mkdir(mode=0o700)
    live = tmp_path / "live"
    live.mkdir(mode=0o700)
    np.savez(live / "live.npz", vectors=np.ones((2, 2), dtype=np.float16))

    status = erika_status.build_status(
        gemelo_db=banks["gemelo"],
        machine_db=banks["machine"],
        act_dir=empty,
        steer_path=banks["steer"],
        live_act_dir=live,
        now=time.time(),
    )
    assert status["readiness"] == "degraded"
    assert "activation_bank_empty_but_live_bank_present" in status["reasons"]
    assert status["activations"]["live"]["count"] == 1
    assert status["flags"]["live_bank_present"] is True


def test_activation_summary_missing_directory_reports_zero(tmp_path: Path) -> None:
    summary = erika_status._activation_summary(
        tmp_path / "does-not-exist", None, items=3
    )
    assert summary["count"] == 0
    assert summary["ignored_non_regular"] == 0
    assert summary["empty"] is False
    assert summary["status"] == "no_data"


# ---------------------------------------------------------------------------
# mcp/omnimind_hypergraph_mcp.py
# ---------------------------------------------------------------------------

_HG_SPEC = importlib.util.spec_from_file_location(
    "hermetic_omnimind_hypergraph_mcp",
    ROOT / "mcp" / "omnimind_hypergraph_mcp.py",
)
assert _HG_SPEC and _HG_SPEC.loader
hg = importlib.util.module_from_spec(_HG_SPEC)
_HG_SPEC.loader.exec_module(hg)


def _write_graph(directory: Path, name: str = "graph.json", **overrides) -> Path:
    repo_a = {
        "id": "hf:model:org/a",
        "type": "hf_repo",
        "hf_type": "model",
        "label": "org/a",
        "repo_id": "org/a",
        "private": False,
    }
    repo_b = {
        "id": "hf:dataset:org/a",
        "type": "hf_repo",
        "hf_type": "dataset",
        "label": "org/a",
        "repo_id": "org/a",
        "private": False,
    }
    file_a = {
        "id": "hf:model:org/a::README.md",
        "type": "hf_file",
        "repo": repo_a["id"],
        "label": "README.md",
        "format": "md",
        "size": 10,
    }
    file_b = {
        "id": "hf:dataset:org/a::data.parquet",
        "type": "hf_file",
        "repo": repo_b["id"],
        "label": "data.parquet",
        "format": "parquet",
        "size": 20,
    }
    nodes = [repo_a, repo_b, file_a, file_b]
    if overrides.get("private"):
        nodes[0]["private"] = True
    edges = [
        {"source": repo_a["id"], "target": file_a["id"], "type": "contains"},
        {"source": repo_b["id"], "target": file_b["id"], "type": "contains"},
        {"source": repo_a["id"], "target": repo_b["id"], "type": "same_repo_id"},
    ]
    repos = [node for node in nodes if node["type"] == "hf_repo"]
    files = [node for node in nodes if node["type"] == "hf_file"]
    stats = {
        "hf_repos": len(repos),
        "hf_files": len(files),
        "unique_repo_ids": len({node["repo_id"] for node in repos}),
        "duplicate_repo_id_groups": sum(
            1
            for repo_id in {node["repo_id"] for node in repos}
            if sum(1 for node in repos if node["repo_id"] == repo_id) > 1
        ),
        "same_repo_id_edges": sum(
            1 for edge in edges if edge["type"] == "same_repo_id"
        ),
    }
    graph = {
        "schema": "avmm-hypergraph-v1",
        "generated_at": "2026-12-10T00:00:00Z",
        "author": "hermetic-test",
        "public_hf_only": True,
        "local_included": overrides.get("local_included", False),
        "requires_private_review": overrides.get("requires_private_review", False),
        "nodes": nodes,
        "edges": edges,
        "stats": stats,
        "policy": "docs/AVMM_DATA_POLICY.md",
    }
    directory.mkdir(parents=True, exist_ok=True)
    path = directory / name
    path.write_text(json.dumps(graph, ensure_ascii=False, indent=2), encoding="utf-8")
    (directory / "manifest.sha256").write_text(
        f"{_sha256(path)}  {name}\n", encoding="utf-8"
    )
    return path


def _write_manifest(graph: Path, entries: list[tuple[str, bytes]]) -> None:
    lines = [f"{_sha256(graph)}  {graph.name}"]
    for name, content in entries:
        digest = hashlib.sha256(content).hexdigest()
        lines.append(f"{digest}  {name}")
    (graph.parent / "manifest.sha256").write_text("\n".join(lines) + "\n", encoding="utf-8")


def _hg_env(tmp_path: Path) -> dict[str, str]:
    return {"OMNI_HYPERGRAPH_ALLOW_ROOTS": str(tmp_path)}


def test_hypergraph_cli_summary_and_manifest_verification(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    graph = _write_graph(tmp_path)
    monkeypatch.setenv("OMNI_HYPERGRAPH_ALLOW_ROOTS", str(tmp_path))
    proc = _run_subprocess(
        ROOT / "mcp" / "omnimind_hypergraph_mcp.py",
        ["--graph", str(graph), "--cli", "summary"],
        env_extra=_hg_env(tmp_path),
    )
    assert proc.returncode == 0, proc.stderr
    data = json.loads(proc.stdout)
    assert data["ok"] is True
    assert data["manifest_verified"] is True
    assert data["counts"] == {
        "nodes": 4,
        "files": 2,
        "repos": 2,
        "unique_repo_ids": 1,
        "duplicate_repo_id_groups": 1,
        "same_repo_id_edges": 1,
        "edges": 3,
    }

    # In-process API: search/neighbors/repo/file all stay within the graph.
    loaded = hg.Hypergraph(graph)
    assert {node["id"] for node in loaded.search("org/a", node_type="hf_repo")} == {
        "hf:model:org/a",
        "hf:dataset:org/a",
    }
    assert loaded.neighbors("hf:model:org/a")["count"] == 2
    assert loaded.repo("org/a")["total_files"] == 2
    assert loaded.file("hf:model:org/a::README.md")["repo"]["id"] == "hf:model:org/a"


@pytest.mark.parametrize("kind", ["dotdot", "absolute", "symlink"])
def test_hypergraph_manifest_entries_reject_escape_or_symlink(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, kind: str
) -> None:
    monkeypatch.setenv("OMNI_HYPERGRAPH_ALLOW_ROOTS", str(tmp_path))
    graph_dir = tmp_path / "graph"
    graph = _write_graph(graph_dir)
    outside = tmp_path / "outside.json"
    outside.write_text('{"outside": true}', encoding="utf-8")

    if kind == "dotdot":
        entries = [("../outside.json", outside.read_bytes())]
    elif kind == "absolute":
        entries = [(str(outside), outside.read_bytes())]
    else:
        (graph_dir / "link.json").symlink_to(outside)
        entries = [("link.json", outside.read_bytes())]

    _write_manifest(graph, entries)
    with pytest.raises(hg.HypergraphError):
        hg.Hypergraph(graph)


def test_hypergraph_cli_manifest_escape_exit3_and_symlink_graph_exit3(
    tmp_path: Path,
) -> None:
    graph_dir = tmp_path / "graph"
    graph = _write_graph(graph_dir)
    outside = tmp_path / "outside.json"
    outside.write_text('{"outside": true}', encoding="utf-8")
    _write_manifest(graph, [("../outside.json", outside.read_bytes())])
    proc = _run_subprocess(
        ROOT / "mcp" / "omnimind_hypergraph_mcp.py",
        ["--graph", str(graph), "--cli", "summary"],
        env_extra=_hg_env(tmp_path),
    )
    assert proc.returncode == 3
    payload = json.loads(proc.stdout)
    assert payload["ok"] is False
    assert "escapes" in payload["error"]

    symlink_graph = tmp_path / "symlink.json"
    symlink_graph.symlink_to(graph)
    proc = _run_subprocess(
        ROOT / "mcp" / "omnimind_hypergraph_mcp.py",
        ["--graph", str(symlink_graph), "--cli", "summary"],
        env_extra=_hg_env(tmp_path),
    )
    assert proc.returncode == 3
    assert "symlink" in json.loads(proc.stdout)["error"]


@pytest.mark.parametrize(
    "overrides",
    [
        {"private": True},
        {"local_included": True},
        {"requires_private_review": True},
    ],
)
def test_hypergraph_public_only_flags_exit3(
    tmp_path: Path, overrides: dict
) -> None:
    graph = _write_graph(tmp_path, **overrides)
    proc = _run_subprocess(
        ROOT / "mcp" / "omnimind_hypergraph_mcp.py",
        ["--graph", str(graph), "--cli", "summary"],
        env_extra=_hg_env(tmp_path),
    )
    assert proc.returncode == 3
    payload = json.loads(proc.stdout)
    assert payload["ok"] is False
    assert "refusing to serve" in payload["error"]


def test_hypergraph_cli_outside_roots_exit2_and_missing_query_exit2(
    tmp_path: Path,
) -> None:
    graph = _write_graph(tmp_path)
    # No allow-roots override: the temp pytest tree is not a default root.
    proc = _run_subprocess(
        ROOT / "mcp" / "omnimind_hypergraph_mcp.py",
        ["--graph", str(graph), "--cli", "summary"],
    )
    assert proc.returncode == 3
    assert "outside allowed roots" in json.loads(proc.stdout)["error"]

    proc = _run_subprocess(
        ROOT / "mcp" / "omnimind_hypergraph_mcp.py",
        ["--graph", str(graph), "--cli", "search"],
        env_extra=_hg_env(tmp_path),
    )
    assert proc.returncode == 2  # argparse parser.error for a missing query


def test_hypergraph_default_private_root_and_legacy_guard(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    default_root = tmp_path / "hg-public"
    path_safety.ensure_private_dir(default_root)
    graph = _write_graph(default_root, name="hypergraph-public.json")
    assert default_root.stat().st_mode & 0o777 == 0o700
    assert graph.stat().st_mode & 0o777 == 0o644

    monkeypatch.setattr(hg, "DEFAULT_HG_ROOT", default_root)
    monkeypatch.setattr(hg, "DEFAULT_GRAPH", default_root / "hypergraph-public.json")
    monkeypatch.setattr(
        hg, "DEFAULT_LEGACY_GRAPH", tmp_path / "legacy" / "hypergraph-public.json"
    )
    monkeypatch.delenv("OMNI_HYPERGRAPH_ALLOW_ROOTS", raising=False)
    monkeypatch.delenv("OMNI_HYPERGRAPH_JSON", raising=False)

    loaded = hg.Hypergraph()
    assert loaded.path == default_root / "hypergraph-public.json"
    assert loaded.manifest_verified is True
    assert loaded.summary()["public_only"] is True

    # A private legacy graph is migrated once into a 0700 default root with
    # 0600 files; a world-writable legacy root is never served from.
    private_legacy = tmp_path / "legacy-private"
    private_legacy.mkdir(mode=0o700)
    _write_graph(private_legacy, name="hypergraph-public.json")
    new_root = tmp_path / "hg-new"
    monkeypatch.setattr(hg, "DEFAULT_HG_ROOT", new_root)
    monkeypatch.setattr(hg, "DEFAULT_GRAPH", new_root / "hypergraph-public.json")
    monkeypatch.setattr(
        hg, "DEFAULT_LEGACY_GRAPH", private_legacy / "hypergraph-public.json"
    )
    assert hg._ensure_default_graph() == new_root / "hypergraph-public.json"
    assert new_root.stat().st_mode & 0o777 == 0o700
    assert (new_root / "hypergraph-public.json").stat().st_mode & 0o777 == 0o600
    assert (new_root / "manifest.sha256").stat().st_mode & 0o777 == 0o600

    world_writable_legacy = tmp_path / "legacy-open"
    world_writable_legacy.mkdir(mode=0o777)
    os.chmod(world_writable_legacy, 0o777)
    _write_graph(world_writable_legacy, name="hypergraph-public.json")
    refused_root = tmp_path / "hg-refused"
    monkeypatch.setattr(hg, "DEFAULT_HG_ROOT", refused_root)
    monkeypatch.setattr(hg, "DEFAULT_GRAPH", refused_root / "hypergraph-public.json")
    monkeypatch.setattr(
        hg,
        "DEFAULT_LEGACY_GRAPH",
        world_writable_legacy / "hypergraph-public.json",
    )
    assert hg._ensure_default_graph() == refused_root / "hypergraph-public.json"
    assert not refused_root.exists()


# ---------------------------------------------------------------------------
# scripts/audit_activity_readiness.py (subprocess, read-only)
# ---------------------------------------------------------------------------

AUDIT_ACTIVITY = SCRIPTS / "audit_activity_readiness.py"


def _run_audit(
    tmp_path: Path,
    *args: str,
    env_extra: dict[str, str] | None = None,
) -> subprocess.CompletedProcess[str]:
    return _run_subprocess(
        AUDIT_ACTIVITY,
        [
            "--gemelo-db",
            str(tmp_path / "data" / "monitor" / "sovereign_gemelo_runtime.sqlite"),
            "--machine-db",
            str(tmp_path / "data" / "monitor" / "machine_ternary.sqlite"),
            "--act-dir",
            str(tmp_path / "data" / "monitor" / "activation_vectors"),
            "--steer-state",
            str(tmp_path / "runtime_config" / "steer_state.json"),
            "--live-act-dir",
            str(tmp_path / "no-live-vectors"),
            "--timeout",
            "1",
            *args,
        ],
        env_extra=env_extra,
    )


def _audit_report(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def test_audit_activity_ready_private_0600_outputs_and_no_side_effects(
    tmp_path: Path,
) -> None:
    paths = _install_banks(tmp_path)
    before = _snapshot_files(
        [paths["gemelo"], paths["machine"], paths["steer"]]
    )
    act_before = _tree_hashes(paths["act"])
    out = tmp_path / "out"
    out.mkdir(mode=0o700)
    os.chmod(out, 0o700)
    json_path = out / "audit.json"
    md_path = out / "audit.md"

    proc = _run_audit(
        tmp_path,
        "--no-http",
        "--strict-side-effects",
        "--json",
        str(json_path),
        "--md",
        str(md_path),
    )
    assert proc.returncode == 0, proc.stdout + proc.stderr
    report = _audit_report(json_path)
    assert report["readiness"] == "ready"
    assert report["ok"] is True
    assert report["side_effects"]["unchanged"] is True
    assert report["checks"]["strict_side_effects"] is True
    assert report["checks"]["http_probes"] is False
    assert report["banks"]["gemelo_db"]["readable"] is True
    assert report["activations"]["count"] == 1
    assert report["steer"]["active"] is True
    assert oct(json_path.stat().st_mode & 0o777) == "0o600"
    assert oct(md_path.stat().st_mode & 0o777) == "0o600"
    assert _snapshot_files([paths["gemelo"], paths["machine"], paths["steer"]]) == before
    assert _tree_hashes(paths["act"]) == act_before


def test_audit_activity_default_outdir_is_private_0700_and_files_0600(
    tmp_path: Path,
) -> None:
    _install_banks(tmp_path)
    out = tmp_path / "default-out"
    proc = _run_audit(tmp_path, "--no-http", "--out-dir", str(out))
    assert proc.returncode == 0, proc.stdout + proc.stderr
    assert out.stat().st_mode & 0o777 == 0o700
    outputs = sorted(p for p in out.iterdir() if p.is_file())
    assert len(outputs) == 2
    assert {p.suffix for p in outputs} == {".json", ".md"}
    assert all(p.name.startswith("erika_activity_") for p in outputs)
    assert all(oct(p.stat().st_mode & 0o777) == "0o600" for p in outputs)


def test_audit_activity_non_private_output_exits_2(tmp_path: Path) -> None:
    _install_banks(tmp_path)
    shared = tmp_path / "shared"
    shared.mkdir(mode=0o755)
    os.chmod(shared, 0o755)
    json_path = shared / "audit.json"
    md_path = shared / "audit.md"

    proc = _run_audit(
        tmp_path,
        "--no-http",
        "--json",
        str(json_path),
        "--md",
        str(md_path),
    )
    assert proc.returncode == 2
    assert "ERROR" in proc.stderr
    assert not json_path.exists() and not md_path.exists()

    # --allow-output-root cannot make a non-private parent private.
    proc = _run_audit(
        tmp_path,
        "--no-http",
        "--allow-output-root",
        str(shared),
        "--json",
        str(json_path),
        "--md",
        str(md_path),
    )
    assert proc.returncode == 2
    assert not json_path.exists()


def test_audit_activity_allow_root_for_banks(tmp_path: Path) -> None:
    alt_tmp = tmp_path / "alt_tmp"
    alt_tmp.mkdir(mode=0o700)
    # DBs live outside the subprocess temp root; steer/activations live inside it.
    banks = _install_banks(tmp_path / "outside_banks")
    live_banks = _install_banks(alt_tmp)
    out = alt_tmp / "out"
    base = [
        "--gemelo-db",
        str(banks["gemelo"]),
        "--machine-db",
        str(banks["machine"]),
        "--act-dir",
        str(live_banks["act"]),
        "--steer-state",
        str(live_banks["steer"]),
        "--live-act-dir",
        str(alt_tmp / "no-live"),
        "--no-http",
        "--out-dir",
        str(out),
    ]

    denied = _run_subprocess_env(
        AUDIT_ACTIVITY, base, env_extra={"TMPDIR": str(alt_tmp)}
    )
    assert denied.returncode == 2
    assert "outside allowed roots" in denied.stderr

    allowed = _run_subprocess_env(
        AUDIT_ACTIVITY,
        [*base, "--allow-root", str(tmp_path / "outside_banks")],
        env_extra={"TMPDIR": str(alt_tmp)},
    )
    assert allowed.returncode == 0, allowed.stdout + allowed.stderr
    outputs = sorted(p for p in out.iterdir() if p.is_file())
    assert len(outputs) == 2
    report = _audit_report(next(p for p in outputs if p.suffix == ".json"))
    assert report["readiness"] == "ready"
    assert all(oct(p.stat().st_mode & 0o777) == "0o600" for p in outputs)


def test_audit_activity_allow_output_root_for_outputs(tmp_path: Path) -> None:
    alt_tmp = tmp_path / "alt_tmp"
    alt_tmp.mkdir(mode=0o700)
    _install_banks(alt_tmp)
    out_priv = tmp_path / "out_priv"
    out_priv.mkdir(mode=0o700)
    json_path = out_priv / "audit.json"
    md_path = out_priv / "audit.md"
    base = [
        "--gemelo-db",
        str(alt_tmp / "data" / "monitor" / "sovereign_gemelo_runtime.sqlite"),
        "--machine-db",
        str(alt_tmp / "data" / "monitor" / "machine_ternary.sqlite"),
        "--act-dir",
        str(alt_tmp / "data" / "monitor" / "activation_vectors"),
        "--steer-state",
        str(alt_tmp / "runtime_config" / "steer_state.json"),
        "--live-act-dir",
        str(alt_tmp / "no-live"),
        "--no-http",
        "--json",
        str(json_path),
        "--md",
        str(md_path),
    ]
    env = {"TMPDIR": str(alt_tmp)}

    denied = _run_subprocess_env(AUDIT_ACTIVITY, base, env_extra=env)
    assert denied.returncode == 2
    assert not json_path.exists()

    allowed = _run_subprocess_env(
        AUDIT_ACTIVITY,
        [*base, "--allow-output-root", str(out_priv)],
        env_extra=env,
    )
    assert allowed.returncode == 0, allowed.stdout + allowed.stderr
    assert oct(json_path.stat().st_mode & 0o777) == "0o600"
    assert oct(md_path.stat().st_mode & 0o777) == "0o600"
    assert _audit_report(json_path)["readiness"] == "ready"


def test_audit_activity_degraded_exit1_and_allow_degraded(tmp_path: Path) -> None:
    _install_banks(tmp_path, history_error=True)
    json_path = tmp_path / "degraded.json"
    md_path = tmp_path / "degraded.md"
    proc = _run_audit(
        tmp_path,
        "--no-http",
        "--json",
        str(json_path),
        "--md",
        str(md_path),
    )
    assert proc.returncode == 1
    report = _audit_report(json_path)
    assert report["readiness"] == "degraded"
    assert "kernel_sync_historical_errors" in report["reasons"]

    allowed = _run_audit(
        tmp_path,
        "--no-http",
        "--allow-degraded",
        "--json",
        str(tmp_path / "delegated.json"),
        "--md",
        str(tmp_path / "delegated.md"),
    )
    assert allowed.returncode == 0
    assert _audit_report(tmp_path / "delegated.json")["ok"] is True


# ---------------------------------------------------------------------------
# scripts/audit_kernel_system.py
# ---------------------------------------------------------------------------

AUDIT_KERNEL = SCRIPTS / "audit_kernel_system.py"


def _make_kernel_dbs(tmp_path: Path) -> tuple[Path, Path]:
    gemelo = tmp_path / "gemelo.sqlite"
    machine = tmp_path / "machine.sqlite"
    now = time.time()
    conn = sqlite3.connect(gemelo)
    try:
        conn.execute("PRAGMA user_version = 1")
        conn.execute(
            "CREATE TABLE gemelo_snapshots (id INTEGER PRIMARY KEY, cycle INTEGER, payload_json TEXT)"
        )
        conn.execute(
            "CREATE TABLE shadow_telemetry (id INTEGER PRIMARY KEY, cycle INTEGER, kernel_tryte_val INTEGER)"
        )
        conn.execute(
            "CREATE TABLE kernel_ternary_sync ("
            "id INTEGER PRIMARY KEY, cycle INTEGER, sent_value INTEGER, read_value INTEGER, "
            "ok INTEGER, skipped INTEGER, error TEXT)"
        )
        conn.execute(
            "INSERT INTO kernel_ternary_sync "
            "(cycle, sent_value, read_value, ok, skipped, error) VALUES (1, 280, 280, 1, 0, NULL)"
        )
        conn.execute(
            "CREATE TABLE _migrations (version INTEGER PRIMARY KEY, name TEXT, applied_at REAL)"
        )
        conn.execute("INSERT INTO _migrations VALUES (1, 'baseline', ?)", (now,))
        conn.commit()
    finally:
        conn.close()

    conn = sqlite3.connect(machine)
    try:
        conn.execute("PRAGMA user_version = 1")
        conn.execute(
            "CREATE TABLE machine_ternary_state ("
            "id INTEGER PRIMARY KEY, ts REAL, machine_tier TEXT, health INTEGER, axes_json TEXT, "
            "payload_json TEXT)"
        )
        conn.execute(
            "INSERT INTO machine_ternary_state "
            "(ts, machine_tier, health, axes_json, payload_json) VALUES (1, 'tier2_l4', 1, '{}', '{}')"
        )
        conn.execute(
            "CREATE TABLE _migrations (version INTEGER PRIMARY KEY, name TEXT, applied_at REAL)"
        )
        conn.execute("INSERT INTO _migrations VALUES (1, 'baseline', ?)", (now,))
        conn.commit()
    finally:
        conn.close()
    return gemelo, machine


def _run_kernel(
    tmp_path: Path,
    gemelo: Path,
    machine: Path,
    *extra: str,
    json_out: Path | None = None,
) -> subprocess.CompletedProcess[str]:
    args = [
        "--gemelo-db",
        str(gemelo),
        "--machine-db",
        str(machine),
        "--proc-read",
        str(tmp_path / "proc_state.json"),
        "--proc-write",
        str(tmp_path / "proc_write"),
        "--daemon-bin",
        str(tmp_path / "missing_daemon"),
        "--ko",
        str(tmp_path / "missing.ko"),
    ]
    if json_out is not None:
        args += ["--json", str(json_out)]
    args += list(extra)
    return _run_subprocess(AUDIT_KERNEL, args)


def test_audit_kernel_json_private_tmp_exit0_and_no_writes(tmp_path: Path) -> None:
    gemelo, machine = _make_kernel_dbs(tmp_path)
    before = _snapshot_files([gemelo, machine])
    out = tmp_path / "out"
    out.mkdir(mode=0o700)
    json_path = out / "audit.json"
    proc = _run_kernel(
        tmp_path,
        gemelo,
        machine,
        json_out=json_path,
    )
    assert proc.returncode == 0, proc.stdout + proc.stderr
    assert "OK:" in proc.stdout
    report = json.loads(json_path.read_text(encoding="utf-8"))
    assert report["ok"] is True
    assert not any(check["status"] == "FAIL" for check in report["checks"])
    assert oct(json_path.stat().st_mode & 0o777) == "0o600"
    assert _snapshot_files([gemelo, machine]) == before  # read-only


def test_audit_kernel_non_private_json_dir_exits_2(tmp_path: Path) -> None:
    gemelo, machine = _make_kernel_dbs(tmp_path)
    shared = tmp_path / "shared"
    shared.mkdir(mode=0o755)
    os.chmod(shared, 0o755)
    proc = _run_kernel(
        tmp_path,
        gemelo,
        machine,
        json_out=shared / "audit.json",
    )
    assert proc.returncode == 2
    assert "invalid --json path" in proc.stderr
    assert not (shared / "audit.json").exists()


def test_audit_kernel_proc_read_valid_symlink_and_outside_roots(tmp_path: Path) -> None:
    gemelo, machine = _make_kernel_dbs(tmp_path)
    state = tmp_path / "proc_state.json"
    state.write_text(
        json.dumps({"tryte_6_value": 123, "seq": 7, "writes": 2}), encoding="utf-8"
    )
    json_path = tmp_path / "audit.json"

    # Valid proc file is OK.
    proc = _run_kernel(tmp_path, gemelo, machine, json_out=json_path)
    assert proc.returncode == 0, proc.stdout + proc.stderr
    assert any(
        check["status"] == "OK" and "tryte_6_value=123" in check["detail"]
        for check in json.loads(json_path.read_text())["checks"]
    )

    # Symlinked proc file is rejected (O_NOFOLLOW-style path rejection).
    link = tmp_path / "proc_link.json"
    link.symlink_to(state)
    proc = _run_kernel(
        tmp_path, gemelo, machine, "--proc-read", str(link), json_out=json_path
    )
    assert proc.returncode == 1
    report = json.loads(json_path.read_text())
    failed = [c for c in report["checks"] if c["status"] == "FAIL"]
    assert any("path rejected" in c["detail"] and "symlink" in c["detail"] for c in failed)

    # A regular file outside every allowed root is rejected before parsing.
    proc = _run_kernel(
        tmp_path,
        gemelo,
        machine,
        "--proc-read",
        "/dev/null",
        json_out=json_path,
    )
    assert proc.returncode == 1
    report = json.loads(json_path.read_text())
    failed = [c for c in report["checks"] if c["status"] == "FAIL"]
    assert any("outside allowed roots" in c["detail"] for c in failed)

    # Non-regular (directory) and malformed JSON are rejected, not crashed on.
    (tmp_path / "proc_dir.json").mkdir()
    proc = _run_kernel(
        tmp_path,
        gemelo,
        machine,
        "--proc-read",
        str(tmp_path / "proc_dir.json"),
        json_out=json_path,
    )
    assert proc.returncode == 1
    assert any(
        "not a regular file" in c["detail"]
        for c in json.loads(json_path.read_text())["checks"]
        if c["status"] == "FAIL"
    )

    (tmp_path / "proc_bad.json").write_text("{not json", encoding="utf-8")
    proc = _run_kernel(
        tmp_path,
        gemelo,
        machine,
        "--proc-read",
        str(tmp_path / "proc_bad.json"),
        json_out=json_path,
    )
    assert proc.returncode == 1
    assert any(c["status"] == "FAIL" for c in json.loads(json_path.read_text())["checks"])


# ---------------------------------------------------------------------------
# scripts/omnimind_backup_supervisor.py (hermetic, no network/remote mounts)
# ---------------------------------------------------------------------------

BACKUP = SCRIPTS / "omnimind_backup_supervisor.py"
RUN_ID_RE = __import__("re").compile(r"^\d{8}T\d{6}Z-[0-9a-f]{8}$")


def _write_sqlite(path: Path, *, token: bool = True) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    conn = sqlite3.connect(path)
    try:
        conn.execute("CREATE TABLE events(id INTEGER PRIMARY KEY, msg TEXT, payload BLOB)")
        msg = f"token {TOKEN} ip {IP} path {INTERNAL_PATH}" if token else "clean"
        conn.execute("INSERT INTO events(msg,payload) VALUES(?,?)", (msg, b"binary-payload"))
        conn.commit()
    finally:
        conn.close()


def _make_sources(tmp_path: Path) -> dict[str, Path]:
    src = tmp_path / "src"
    inv = tmp_path / "inv"
    src.mkdir(mode=0o700, exist_ok=True)
    inv.mkdir(mode=0o700, exist_ok=True)
    report = src / "report.txt"
    report.write_text(
        f"clean line\nhf token={TOKEN} ip={IP} path={INTERNAL_PATH}\n",
        encoding="utf-8",
    )
    db = src / "private.db"
    _write_sqlite(db)
    npz = src / "acts.npz"
    np.savez(npz, vectors=np.arange(12, dtype=np.float32).reshape(3, 4))
    candidate = inv / "new_runtime.sqlite"
    _write_sqlite(candidate)
    return {
        "report": report,
        "db": db,
        "npz": npz,
        "candidate": candidate,
        "src": src,
        "inv": inv,
    }


def _config(
    tmp_path: Path,
    sources: list[dict],
    *,
    upload: bool = True,
    retention: int = 2,
    auto: bool = True,
) -> tuple[Path, Path, Path]:
    local = tmp_path / "local"
    gdrive = tmp_path / "gdrive"
    local.mkdir(mode=0o700, exist_ok=True)
    gdrive.mkdir(mode=0o700, exist_ok=True)
    os.chmod(local, 0o700)
    os.chmod(gdrive, 0o700)
    config = {
        "schema": "omnimind-backup-supervisor-v1",
        "interval_seconds": 1800,
        "retention_valid": retention,
        "local_backup_root": str(local),
        "gdrive_root": str(gdrive),
        "upload": upload,
        "auto_include_candidates": auto,
        # The config itself contains fake secrets; the backup output must not.
        "note": f"hf token={TOKEN} ip={IP} path={INTERNAL_PATH}",
        "allow_read_roots": [str(tmp_path / "src"), str(tmp_path / "inv")],
        "inventory_roots": [str(tmp_path / "inv")],
        "sources": sources,
    }
    path = tmp_path / "backup.json"
    path.write_text(json.dumps(config, indent=2), encoding="utf-8")
    os.chmod(path, 0o600)
    return path, local, gdrive


def _default_sources(tmp_path: Path) -> list[dict]:
    return [
        {"name": "reports", "paths": [str(tmp_path / "src/report.txt")], "mode": "text"},
        {"name": "dbs", "paths": [str(tmp_path / "src/private.db")], "mode": "sqlite"},
        {"name": "activations", "paths": [str(tmp_path / "src/acts.npz")], "mode": "binary"},
    ]


def _backup(config: Path, *args: str) -> subprocess.CompletedProcess[str]:
    return _run_subprocess(
        BACKUP, ["--once", "--config", str(config), *args]
    )


def _runs(root: Path) -> list[Path]:
    if not root.is_dir():
        return []
    return sorted(
        p
        for p in root.iterdir()
        if p.is_dir() and RUN_ID_RE.match(p.name) and (p / "manifest.json").is_file()
    )


def _valid_runs(root: Path) -> list[Path]:
    out: list[Path] = []
    for run in _runs(root):
        try:
            status = json.loads((run / "_RESTORATION_POINT.json").read_text())["status"]
        except (OSError, json.JSONDecodeError, KeyError):
            status = "invalid"
        if status == "valid":
            out.append(run)
    return out


def _manifest(run: Path) -> dict:
    return json.loads((run / "manifest.json").read_text(encoding="utf-8"))


def _assert_run_valid_and_sanitized(run: Path) -> None:
    manifest = _manifest(run)
    assert manifest["schema"] == "omnimind-backup-manifest-v1"
    assert manifest["counts"]["files"] == 4
    assert all(entry["path"].startswith("data/") for entry in manifest["files"])
    for entry in manifest["files"]:
        digest = _sha256(run / entry["path"])
        assert digest == entry["sha256"]
    _assert_tree_clean(run)

    marker = json.loads((run / "_RESTORATION_POINT.json").read_text())
    assert marker["status"] == "valid"
    assert marker["manifest_sha256"] == _sha256(run / "manifest.json")
    assert (run.stat().st_mode & 0o777) == 0o700
    assert (run / "manifest.json").stat().st_mode & 0o777 == 0o600
    assert (run / "data/reports/000000_report.txt").stat().st_mode & 0o777 == 0o600


def test_backup_sanitizes_output_valid_manifest_auto_candidate_and_permissions(
    tmp_path: Path,
) -> None:
    _make_sources(tmp_path)
    config, local, gdrive = _config(tmp_path, _default_sources(tmp_path))
    assert TOKEN in config.read_text(encoding="utf-8")  # config did contain secrets

    proc = _backup(config)
    assert proc.returncode == 0, proc.stdout + proc.stderr
    summary = json.loads(proc.stdout)
    assert summary["ok"] is True
    assert summary["files"] == 4  # 3 explicit + 1 auto candidate
    assert summary["candidates"] == 1

    runs = _valid_runs(local)
    assert len(runs) == 1
    remote_runs = _valid_runs(gdrive)
    assert len(remote_runs) == 1
    run = runs[0]
    assert run.name == remote_runs[0].name
    _assert_run_valid_and_sanitized(run)

    manifest = _manifest(run)
    candidate_entries = [
        entry for entry in manifest["files"] if "new_runtime" in entry["path"]
    ]
    assert len(candidate_entries) == 1
    assert candidate_entries[0]["redacted"] is True
    assert candidate_entries[0]["action"] == "redacted_sqlite"
    assert any(
        item["path"] == "new_runtime.sqlite"
        for item in manifest["inventory_candidates"]
    )

    # The redacted report and database are logically clean.
    report_text = (run / "data/reports/000000_report.txt").read_text(encoding="utf-8")
    _assert_no_secrets(report_text)
    assert "clean line" in report_text
    _assert_sqlite_clean(run / "data/dbs/000001_private.db")
    candidate = next(
        p
        for p in (run / "data").rglob("*.sqlite")
        if p.is_file() and "new_runtime" in p.name
    )
    _assert_sqlite_clean(candidate)


def test_backup_retention_keeps_two_valid_runs_locally_and_remotely(
    tmp_path: Path,
) -> None:
    _make_sources(tmp_path)
    config, local, gdrive = _config(tmp_path, _default_sources(tmp_path))
    for _ in range(3):
        proc = _backup(config)
        assert proc.returncode == 0, proc.stdout + proc.stderr
    assert len(_valid_runs(local)) == 2
    assert len(_valid_runs(gdrive)) == 2
    assert {p.name for p in _valid_runs(local)} == {p.name for p in _valid_runs(gdrive)}
    for run in _valid_runs(local):
        _assert_run_valid_and_sanitized(run)
    # The newest run still includes the auto-included candidate.
    newest = max(_valid_runs(local), key=lambda p: p.name)
    assert any("new_runtime" in e["path"] for e in _manifest(newest)["files"])


def test_backup_missing_required_source_exits_1_without_valid_upload(
    tmp_path: Path,
) -> None:
    _make_sources(tmp_path)
    config, local, gdrive = _config(tmp_path, _default_sources(tmp_path))
    broken = json.loads(config.read_text(encoding="utf-8"))
    broken["sources"].append(
        {"name": "missing", "paths": [str(tmp_path / "src" / "nope.db")], "mode": "sqlite"}
    )
    bad_config = tmp_path / "broken.json"
    bad_config.write_text(json.dumps(broken), encoding="utf-8")
    os.chmod(bad_config, 0o600)

    proc = _backup(bad_config)
    assert proc.returncode == 1
    assert "missing source" in proc.stderr
    assert _valid_runs(local) == []
    assert _valid_runs(gdrive) == []
    failures = list((local / "reports").glob("*-FAILED.json"))
    assert failures
    report = json.loads(failures[-1].read_text(encoding="utf-8"))
    assert report["status"] == "failed"
    assert report["counts"]["errors"] >= 1


def test_backup_sensitive_unicode_npz_refuses_then_override_is_flagged(
    tmp_path: Path,
) -> None:
    _make_sources(tmp_path)
    secret_npz = tmp_path / "src" / "secret.npz"
    np.savez(secret_npz, note=np.array([f"visible_秘密 {TOKEN}"]))
    config, local, gdrive = _config(
        tmp_path,
        [{"name": "secret", "paths": [str(secret_npz)], "mode": "binary"}],
        upload=False,
        auto=False,
    )

    proc = _backup(config)
    assert proc.returncode == 1
    assert "sensitive" in proc.stderr.lower()
    assert _valid_runs(local) == []
    assert _valid_runs(gdrive) == []
    assert list((local / "reports").glob("*-FAILED.json"))

    allowed = _backup(config, "--allow-unredacted-binary")
    assert allowed.returncode == 0, allowed.stdout + allowed.stderr
    run = _valid_runs(local)[0]
    manifest = _manifest(run)
    entry = manifest["files"][0]
    assert entry["action"] == "copied_binary_unredacted"
    assert entry["findings"] >= 1
    # The manifest/report are metadata: they must not embed the token.
    _assert_no_secrets(json.dumps(manifest))
    assert TOKEN not in (local / "reports" / f"{run.name}.json").read_text(
        encoding="utf-8"
    )
    # The explicit override really copies the sensitive NPZ verbatim.
    copied = next(p for p in (run / "data").rglob("*.npz"))
    assert copied.read_bytes() == secret_npz.read_bytes()
    report = json.loads((local / "reports" / f"{run.name}.json").read_text())
    assert any("explicit override" in w for w in report["warnings"])


def test_backup_lock_returns_3(tmp_path: Path) -> None:
    _make_sources(tmp_path)
    config, local, _ = _config(tmp_path, _default_sources(tmp_path))
    lock_path = local / ".supervisor.lock"
    fd = os.open(lock_path, os.O_CREAT | os.O_RDWR, 0o600)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX)
        proc = _backup(config)
    finally:
        fcntl.flock(fd, fcntl.LOCK_UN)
        os.close(fd)
    assert proc.returncode == 3
    assert "lock" in proc.stderr.lower()


def test_backup_dry_run_writes_nothing(tmp_path: Path) -> None:
    _make_sources(tmp_path)
    config, local, gdrive = _config(tmp_path, _default_sources(tmp_path))
    proc = _backup(config, "--dry-run")
    assert proc.returncode == 0, proc.stdout + proc.stderr
    summary = json.loads(proc.stdout)
    assert summary["ok"] is True
    assert summary["files"] == 4
    assert len(summary["candidates"]) == 1
    assert summary["candidates"][0]["path"] == "new_runtime.sqlite"
    assert _runs(local) == []
    assert _runs(gdrive) == []
    assert not (local / "reports").exists()
    assert not (gdrive / "reports").exists()