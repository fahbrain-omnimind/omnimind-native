#!/usr/bin/env python3
"""Shared canonical-path, symlink-safe, and private-directory helpers.

Used by read-only audits, MCP/CLI tools, and the backup supervisor so that
LLM- or operator-supplied paths cannot escape trusted roots or be redirected
through symlinks. Callers follow the same order:

    resolve -> validate against trusted roots -> open with O_NOFOLLOW ->
    read/write through the descriptor -> atomic replace.

The helpers deliberately avoid ``os.path.join`` as a validator: a base path
without a trailing separator would accept ``/base-evil`` as a child of
``/base``. Every containment check below uses the ``root in path.parents``
form or an explicit trailing separator.
"""
from __future__ import annotations

import hashlib
import os
import stat
import tempfile
from collections.abc import Iterable, Iterator
from pathlib import Path

PathLike = str | os.PathLike[str]


def temp_root() -> Path:
    """Return a trusted OmniMind temp directory.

    If ``$TMPDIR``/``/tmp`` is owned by the current user and not group or
    world-writable, it is used directly. Otherwise a private ``omnimind``
    child is returned and callers must pass it through ``ensure_private_dir``
    (0700) before persisting data.
    """
    base = Path(tempfile.gettempdir())
    try:
        st = base.stat()
    except OSError:
        return base / "omnimind"
    if st.st_uid == os.geteuid() and (st.st_mode & 0o022) == 0:
        return base
    # S5443: the shared parent is only used to derive a private child.
    return base / "omnimind"  # noqa: S5443 - shared parent only derives a private child (NOSONAR)


# /tmp/data is the shared standard data directory (deploy: owned by the
# service user, not group/world-writable; 0755/0700). It is under /tmp but is
# not publicly writable; NOSONAR documents that constraint.
DATA_ROOT = Path("/tmp/data")  # NOSONAR - standard /tmp/data, permissions validated by deployment

DEFAULT_READ_ROOTS: tuple[Path, ...] = (
    Path.cwd(),
    temp_root(),
    DATA_ROOT,
    Path("/proc/omnimind"),
)
DEFAULT_WRITE_ROOTS: tuple[Path, ...] = (
    Path.cwd(),
    temp_root(),
    temp_root() / "omnimind",
    DATA_ROOT,
)


class UnsafePathError(ValueError):
    """Raised when a path escapes its roots, traverses a symlink, or is not regular."""


def _resolve_roots(roots: Iterable[PathLike] | None) -> tuple[Path, ...]:
    if roots is None:
        return ()
    resolved: list[Path] = []
    for root in roots:
        text = str(root).strip()
        if not text:
            continue
        resolved.append(Path(text).expanduser().resolve())
    return tuple(resolved)


def _within(path: Path, root: Path) -> bool:
    # A trailing separator is implicit in ``parents``; do not use startswith().
    return path == root or root in path.parents


def _within_any(path: Path, roots: Iterable[Path]) -> bool:
    return any(_within(path, root) for root in roots)


def _absolute_no_symlink(path: Path, *, allow_final_symlink: bool = False) -> Path:
    """Return an absolute path, rejecting symlink components.

    ``Path.resolve()`` would hide a symlink by following it. For security
    critical reads/writes we need the lexical absolute path and then inspect
    every component. With *allow_final_symlink*, only the final component may
    be a symlink (intermediate components are still rejected); callers then
    validate/open the resolved target with ``O_NOFOLLOW``.
    """
    absolute = Path(os.path.abspath(path))
    current = Path(absolute.parts[0])
    parts = absolute.parts[1:]
    for index, part in enumerate(parts):
        current = current / part
        is_final = index == len(parts) - 1
        if current.is_symlink() and not (allow_final_symlink and is_final):
            raise UnsafePathError(f"symlink in path: {current}")
    return absolute


def ensure_safe_ancestors(path: Path) -> None:
    """Refuse paths below a group/world-writable directory without sticky bit.

    Symlink components are rejected. Sticky directories such as ``/tmp`` are
    allowed for reads and for unique temporary files, but private outputs must
    still use a 0700 directory (``ensure_private_dir``).
    """
    current = _absolute_no_symlink(path)
    while True:
        if current.exists():
            st = current.stat()
            if not stat.S_ISDIR(st.st_mode):
                raise UnsafePathError(f"not a directory: {current}")
            if (st.st_mode & 0o022) and not (st.st_mode & stat.S_ISVTX):
                raise UnsafePathError(
                    "parent directory is group/world-writable without sticky bit: "
                    f"{current}"
                )
            if current.parent == current:
                return
            current = current.parent
        else:
            if current.parent == current:
                return
            current = current.parent


def ensure_private_dir(path: PathLike, *, create: bool = True) -> Path:
    """Return *path* as a private 0700 directory, or fail closed.

    Existing directories must be owned by the current user and private (no
    group/other permissions). Missing directories are created with mode 0700
    explicitly, never relying on the process umask. Symlink components are
    rejected.
    """
    raw = Path(path).expanduser()
    if raw.is_symlink():
        raise UnsafePathError(f"refusing symlink directory: {raw}")
    _absolute_no_symlink(raw)
    ensure_safe_ancestors(raw)

    if raw.exists():
        st = raw.stat()
        if not stat.S_ISDIR(st.st_mode):
            raise UnsafePathError(f"not a directory: {raw}")
        if st.st_uid != os.geteuid():
            raise UnsafePathError(f"directory not owned by current user: {raw}")
        if st.st_mode & 0o077:
            raise UnsafePathError(f"directory is not private (group/other permissions): {raw}")
        return raw

    if not create:
        raise FileNotFoundError(raw)

    missing: list[Path] = []
    current = raw
    while True:
        if current.is_symlink():
            raise UnsafePathError(f"refusing symlink directory: {current}")
        if current.exists():
            break
        missing.append(current)
        if current.parent == current:
            break
        current = current.parent

    for directory in reversed(missing):
        try:
            directory.mkdir(mode=0o700)
        except FileExistsError:
            pass
        if directory.is_symlink() or not directory.is_dir():
            raise UnsafePathError(f"not a directory: {directory}")
        os.chmod(directory, 0o700)

    st = raw.lstat()
    if not stat.S_ISDIR(st.st_mode):
        raise UnsafePathError(f"not a directory: {raw}")
    if st.st_uid != os.geteuid():
        raise UnsafePathError(f"directory not owned by current user: {raw}")
    if st.st_mode & 0o077:
        raise UnsafePathError(f"directory is not private (group/other permissions): {raw}")
    return raw


def default_audit_dir() -> Path:
    """Return the canonical private 0700 audit directory.

    Honors ``$OMNIMIND_AUDIT_DIR`` then ``$OMNI_AUDIT_DIR``. Without either
    variable, the trusted temp root's ``audits`` child is used. The directory
    is created (0700) when missing and validated/failed closed by
    :func:`ensure_private_dir`.
    """
    env_dir = os.environ.get("OMNIMIND_AUDIT_DIR") or os.environ.get("OMNI_AUDIT_DIR")
    base = Path(env_dir).expanduser() if env_dir else temp_root() / "audits"
    return ensure_private_dir(base)


def safe_input_path(
    path: PathLike,
    roots: Iterable[PathLike] | None = DEFAULT_READ_ROOTS,
    *,
    must_exist: bool = True,
    allow_symlink: bool = False,
) -> Path:
    """Validate and resolve an existing regular input path.

    *roots* defaults to the current directory, the system temp directory,
    ``/tmp/data``, and ``/proc/omnimind``. Pass an explicit sequence to
    restrict a tool further. Symlinks are rejected unless *allow_symlink* is
    true; in that case only the final component may be a symlink, the resolved
    target must still be within *roots* and a regular file, and the returned
    path is the resolved target (so :func:`open_regular_file` can use
    ``O_NOFOLLOW`` safely). Intermediate symlink components are always
    rejected.
    """
    raw = Path(path).expanduser()
    if not allow_symlink and raw.is_symlink():
        raise UnsafePathError(f"refusing symlink input path: {raw}")
    _absolute_no_symlink(raw, allow_final_symlink=allow_symlink)
    resolved = raw.resolve()
    if must_exist and not resolved.exists():
        raise FileNotFoundError(f"path not found: {raw}")
    if roots is not None:
        allowed = _resolve_roots(roots)
        if not _within_any(resolved, allowed):
            raise UnsafePathError(f"path outside allowed roots: {resolved}")
    if must_exist and not resolved.is_file():
        raise UnsafePathError(f"not a regular file: {resolved}")
    return resolved


def safe_directory_path(
    path: PathLike,
    roots: Iterable[PathLike] | None = DEFAULT_READ_ROOTS,
    *,
    must_exist: bool = True,
) -> Path:
    """Validate and resolve an existing directory path (symlinks rejected)."""
    raw = Path(path).expanduser()
    if raw.is_symlink():
        raise UnsafePathError(f"refusing symlink directory path: {raw}")
    _absolute_no_symlink(raw)
    resolved = raw.resolve()
    if must_exist and not resolved.exists():
        raise FileNotFoundError(f"path not found: {raw}")
    if roots is not None:
        allowed = _resolve_roots(roots)
        if not _within_any(resolved, allowed):
            raise UnsafePathError(f"path outside allowed roots: {resolved}")
    if must_exist and not resolved.is_dir():
        raise UnsafePathError(f"not a directory: {resolved}")
    return resolved


def safe_output_path(
    path: PathLike,
    roots: Iterable[PathLike] | None = DEFAULT_WRITE_ROOTS,
    *,
    private_parent: bool = True,
) -> Path:
    """Validate a write target and return a symlink-free path.

    With *private_parent* (default), the parent must be a private 0700
    directory (created if missing). With ``private_parent=False``, the parent
    must already exist and be below one of *roots*. The final component is
    rejected if it is a symlink or a directory.
    """
    raw = Path(path).expanduser()
    if raw.is_symlink():
        raise UnsafePathError(f"refusing symlink output path: {raw}")
    _absolute_no_symlink(raw.parent)
    parent = raw.parent
    if private_parent:
        parent = ensure_private_dir(parent)
    else:
        parent = parent.resolve()
        ensure_safe_ancestors(parent)
        if roots is not None:
            allowed = _resolve_roots(roots)
            if not any(_within(parent, root) for root in allowed):
                raise UnsafePathError(f"output parent outside allowed roots: {parent}")
    candidate = parent / raw.name
    if candidate.is_symlink():
        raise UnsafePathError(f"refusing symlink output path: {candidate}")
    if candidate.exists() and candidate.is_dir():
        raise UnsafePathError(f"output path is a directory: {candidate}")
    if roots is not None:
        allowed = _resolve_roots(roots)
        if not _within_any(candidate, allowed):
            raise UnsafePathError(f"output path outside allowed roots: {candidate}")
    return candidate


def open_regular_file(
    path: PathLike,
    roots: Iterable[PathLike] | None = DEFAULT_READ_ROOTS,
    *,
    flags: int = os.O_RDONLY,
    allow_symlink: bool = False,
) -> tuple[int, Path]:
    """Open a regular file with ``O_NOFOLLOW`` and return ``(fd, resolved_path)``.

    The caller owns the descriptor. Use ``os.fdopen`` to wrap it. This closes
    the TOCTOU window between path validation and opening. If
    *allow_symlink* is true, only a final symlink is permitted (after
    resolution/root checks); intermediate symlinks and symlink outputs are
    still rejected.
    """
    resolved = safe_input_path(path, roots, must_exist=True, allow_symlink=allow_symlink)
    nofollow = getattr(os, "O_NOFOLLOW", 0)
    cloexec = getattr(os, "O_CLOEXEC", 0)
    fd = os.open(resolved, flags | nofollow | cloexec)
    try:
        st = os.fstat(fd)
        if not stat.S_ISREG(st.st_mode):
            raise UnsafePathError(f"not a regular file: {resolved}")
    except BaseException:
        os.close(fd)
        raise
    return fd, resolved


def read_regular_bytes(
    path: PathLike,
    roots: Iterable[PathLike] | None = DEFAULT_READ_ROOTS,
) -> bytes:
    fd, _resolved = open_regular_file(path, roots)
    try:
        chunks: list[bytes] = []
        while True:
            chunk = os.read(fd, 1024 * 1024)
            if not chunk:
                break
            chunks.append(chunk)
        return b"".join(chunks)
    finally:
        os.close(fd)


def read_regular_text(
    path: PathLike,
    roots: Iterable[PathLike] | None = DEFAULT_READ_ROOTS,
    encoding: str = "utf-8",
) -> str:
    return read_regular_bytes(path, roots).decode(encoding)


def sha256_file(
    path: PathLike,
    roots: Iterable[PathLike] | None = DEFAULT_READ_ROOTS,
) -> str:
    fd, _resolved = open_regular_file(path, roots)
    digest = hashlib.sha256()
    try:
        while True:
            chunk = os.read(fd, 1024 * 1024)
            if not chunk:
                break
            digest.update(chunk)
        return digest.hexdigest()
    finally:
        os.close(fd)


def atomic_write_private(
    path: PathLike,
    text: str,
    roots: Iterable[PathLike] | None = DEFAULT_WRITE_ROOTS,
    *,
    mode: int = 0o600,
) -> Path:
    """Atomically write UTF-8 text to a private, symlink-free destination."""
    target = safe_output_path(path, roots, private_parent=True)
    fd, tmp = tempfile.mkstemp(
        prefix=f".{target.name}.", suffix=".tmp", dir=target.parent, text=True
    )
    try:
        os.fchmod(fd, mode)
        with os.fdopen(fd, "w", encoding="utf-8") as handle:
            handle.write(text)
            handle.flush()
            os.fsync(handle.fileno())
        os.replace(tmp, target)
    except BaseException:
        try:
            os.unlink(tmp)
        except OSError:
            pass
        raise
    return target


def atomic_write_binary(
    path: PathLike,
    data: bytes,
    roots: Iterable[PathLike] | None = DEFAULT_WRITE_ROOTS,
    *,
    mode: int = 0o644,
) -> Path:
    """Atomically write bytes, allowing sticky temp parents such as ``/tmp``."""
    raw = Path(path).expanduser()
    if raw.is_symlink():
        raise UnsafePathError(f"refusing symlink output path: {raw}")
    _absolute_no_symlink(raw.parent)
    parent = raw.parent
    if parent.exists():
        ensure_safe_ancestors(parent)
    else:
        # For binary artifacts, create the parent with the usual umask only if
        # it is already in a trusted root; callers should prefer a private dir.
        if roots is None or not _within_any(
            parent.resolve(), _resolve_roots(roots or DEFAULT_WRITE_ROOTS)
        ):
            raise UnsafePathError(f"output parent outside allowed roots: {parent}")
        parent.mkdir(mode=0o755, parents=True, exist_ok=True)
    candidate = parent / raw.name
    if candidate.is_symlink():
        raise UnsafePathError(f"refusing symlink output path: {candidate}")
    if candidate.exists() and candidate.is_dir():
        raise UnsafePathError(f"output path is a directory: {candidate}")
    if roots is not None and not _within_any(candidate, _resolve_roots(roots)):
        raise UnsafePathError(f"output path outside allowed roots: {candidate}")
    fd, tmp = tempfile.mkstemp(
        prefix=f".{candidate.name}.", suffix=".tmp", dir=parent
    )
    try:
        os.fchmod(fd, mode)
        with os.fdopen(fd, "wb") as handle:
            handle.write(data)
            handle.flush()
            os.fsync(handle.fileno())
        os.replace(tmp, candidate)
    except BaseException:
        try:
            os.unlink(tmp)
        except OSError:
            pass
        raise
    return candidate


def iter_private_files(root: PathLike, *, exclude: Iterable[str] = ()) -> Iterator[Path]:
    """Yield regular files below *root*, skipping symlinks and patterns."""
    root_path = Path(root).expanduser().resolve()
    if not root_path.is_dir():
        return
    import fnmatch

    for path in root_path.rglob("*"):
        if path.is_symlink() or not path.is_file():
            continue
        relative = path.relative_to(root_path).as_posix()
        if any(fnmatch.fnmatch(relative, pattern) for pattern in exclude):
            continue
        yield path