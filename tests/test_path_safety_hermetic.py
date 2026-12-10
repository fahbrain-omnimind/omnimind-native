"""Hermetic tests for the shared path-safety helpers (no prod data/network)."""
from __future__ import annotations

import os
import sys
import tempfile
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import path_safety as ps


def test_ensure_private_dir_creates_0700_and_rejects_insecure(tmp_path: Path) -> None:
    private = tmp_path / "private" / "nested"
    assert ps.ensure_private_dir(private) == private
    assert private.stat().st_mode & 0o777 == 0o700

    insecure = tmp_path / "insecure"
    insecure.mkdir(mode=0o755)
    os.chmod(insecure, 0o755)
    with pytest.raises(ps.UnsafePathError):
        ps.ensure_private_dir(insecure)

    # /tmp is sticky but not private; the helper must not treat it as safe.
    with pytest.raises(ps.UnsafePathError):
        ps.ensure_private_dir(Path(tempfile.gettempdir()))


def test_safe_input_path_roots_symlink_and_partial_traversal(tmp_path: Path) -> None:
    allowed = tmp_path / "allowed"
    allowed.mkdir(mode=0o700)
    good = allowed / "good.txt"
    good.write_text("ok", encoding="utf-8")
    assert ps.safe_input_path(good, [allowed]) == good.resolve()

    evil_root = tmp_path / "allowed-evil"
    evil_root.mkdir(mode=0o700)
    evil = evil_root / "x.txt"
    evil.write_text("evil", encoding="utf-8")
    # '/allowed-evil' must not be treated as inside '/allowed'.
    with pytest.raises(ps.UnsafePathError):
        ps.safe_input_path(evil, [allowed])

    link = allowed / "link.txt"
    link.symlink_to(good)
    with pytest.raises(ps.UnsafePathError):
        ps.safe_input_path(link, [allowed])


def test_safe_output_path_private_parent_and_symlink_target(tmp_path: Path) -> None:
    allowed = tmp_path / "allowed"
    allowed.mkdir(mode=0o700)
    out = ps.safe_output_path(allowed / "sub" / "x.json", [allowed], private_parent=True)
    assert out == allowed / "sub" / "x.json"
    assert out.parent.stat().st_mode & 0o777 == 0o700
    ps.atomic_write_private(out, "hello", roots=[allowed])
    assert out.read_text(encoding="utf-8") == "hello"
    assert out.stat().st_mode & 0o777 == 0o600

    link = allowed / "link.json"
    link.symlink_to(out)
    with pytest.raises(ps.UnsafePathError):
        ps.safe_output_path(link, [allowed], private_parent=True)

    insecure = tmp_path / "insecure"
    insecure.mkdir(mode=0o755)
    os.chmod(insecure, 0o755)
    with pytest.raises(ps.UnsafePathError):
        ps.safe_output_path(insecure / "x.json", [tmp_path], private_parent=True)


def test_atomic_write_binary_allows_sticky_tmp_and_leaves_no_temp(tmp_path: Path) -> None:
    allowed = tmp_path / "allowed"
    allowed.mkdir(mode=0o700)
    out = allowed / "steer.bin"
    ps.atomic_write_binary(out, b"binary", roots=[allowed], mode=0o644)
    assert out.read_bytes() == b"binary"
    assert out.stat().st_mode & 0o777 == 0o644
    assert not list(allowed.glob(".steer.bin.*.tmp"))

    link = allowed / "link.bin"
    link.symlink_to(out)
    with pytest.raises(ps.UnsafePathError):
        ps.atomic_write_binary(link, b"nope", roots=[allowed])


def test_open_regular_file_and_sha256_use_descriptors(tmp_path: Path) -> None:
    allowed = tmp_path / "allowed"
    allowed.mkdir(mode=0o700)
    path = allowed / "file.bin"
    path.write_bytes(b"hello")
    fd, _resolved = ps.open_regular_file(path, [allowed])
    try:
        assert os.read(fd, 5) == b"hello"
    finally:
        os.close(fd)
    assert ps.sha256_file(path, [allowed]) == __import__("hashlib").sha256(b"hello").hexdigest()

    link = allowed / "link.bin"
    link.symlink_to(path)
    with pytest.raises(ps.UnsafePathError):
        ps.open_regular_file(link, [allowed])


def test_iter_private_files_skips_symlinks_and_excludes(tmp_path: Path) -> None:
    root = tmp_path / "root"
    root.mkdir(mode=0o700)
    (root / "keep.txt").write_text("k", encoding="utf-8")
    (root / "skip.tmp").write_text("s", encoding="utf-8")
    hidden = root / "sub"
    hidden.mkdir()
    (hidden / "nested.txt").write_text("n", encoding="utf-8")
    (root / "link.txt").symlink_to(root / "keep.txt")
    files = {p.relative_to(root).as_posix() for p in ps.iter_private_files(root, exclude=["*.tmp"])}
    assert files == {"keep.txt", "sub/nested.txt"}

def test_open_regular_file_allows_only_final_symlink(tmp_path: Path) -> None:
    private = tmp_path / "private"
    private.mkdir(mode=0o700)
    real = private / "real.txt"
    real.write_text("hello", encoding="utf-8")
    link = tmp_path / "link.txt"
    link.symlink_to(real)
    fd, resolved = ps.open_regular_file(link, [tmp_path], allow_symlink=True)
    try:
        assert resolved == real.resolve()
        assert os.read(fd, 5) == b"hello"
    finally:
        os.close(fd)

    inner = tmp_path / "inner"
    inner.mkdir(mode=0o700)
    inner_link = inner / "linkdir"
    inner_link.symlink_to(private)
    with pytest.raises(ps.UnsafePathError):
        ps.open_regular_file(inner_link / "real.txt", [tmp_path], allow_symlink=True)
