#!/usr/bin/env python3
# SPDX-License-Identifier: CC-BY-NC-ND-4.0
"""Sanitize/redact files before public/private upload.

Scans text/JSON and Parquet string columns for tokens, private keys, IPs,
internal paths and optional PIDs. With --redact-dir, writes sanitized copies.
Exit 2 on risky findings unless --allow-risky (explicit review override).
"""
from __future__ import annotations

import argparse
import gzip
import ipaddress
import json
import os
import re
import shutil
import stat
import sys
from collections.abc import Callable, Iterable
from pathlib import Path
from typing import Any

try:
    import pyarrow.parquet as pq
except Exception:  # noqa: BLE001  # pragma: no cover - optional pyarrow import
    pq = None


PATTERNS: list[tuple[str, re.Pattern[str]]] = [
    ("hf_token", re.compile(r"hf_[A-Za-z0-9]{20,}")),
    ("github_token", re.compile(r"\b(?:ghp|gho|ghs|ghu|github_pat)_[A-Za-z0-9_]{20,}")),
    ("gitlab_token", re.compile(r"\bglpat-[A-Za-z0-9_]{20,}")),
    ("aws_key", re.compile(r"\bAKIA[0-9A-Z]{16}\b")),
    ("google_api_key", re.compile(r"\bAIza[0-9A-Za-z_-]{30,}\b")),
    ("openai_key", re.compile(r"\bsk-[A-Za-z0-9]{20,}\b")),
    ("private_key", re.compile(r"-----BEGIN (?:RSA |EC |OPENSSH |PGP )?PRIVATE KEY-----")),
    (
        "ipv4",
        re.compile(
            r"\b(?:(?:25[0-5]|2[0-4]\d|1?\d?\d)\.){3}(?:25[0-5]|2[0-4]\d|1?\d?\d)\b"
        ),
    ),
    (
        "internal_path",
        re.compile(
            r"(?:/tmp/(?:omnimind|data|opencode)/|/content/|/home/[A-Za-z0-9_.-]+/)[^\s\"'<>]*"
        ),
    ),
    ("windows_path", re.compile(r"\b[A-Za-z]:\\[^\s]*")),
    ("qanda", re.compile(r"(?<![\w<])QPANDA[A-Za-z0-9_/-]*(?![>\w])")),
]

GZIP_SUFFIXES = {".gz", ".gzip"}

PLACEHOLDERS = {
    "hf_token": "<REDACTED:HF_TOKEN>",
    "github_token": "<REDACTED:GITHUB_TOKEN>",
    "gitlab_token": "<REDACTED:GITLAB_TOKEN>",
    "aws_key": "<REDACTED:AWS_KEY>",
    "google_api_key": "<REDACTED:GOOGLE_KEY>",
    "openai_key": "<REDACTED:OPENAI_KEY>",
    "private_key": "<REDACTED:PRIVATE_KEY>",
    "ipv4": "<REDACTED:IP>",
    "ipv6": "<REDACTED:IP>",
    "internal_path": "<REDACTED:PATH>",
    "windows_path": "<REDACTED:PATH>",
    "qanda": "<REDACTED:QPANDA>",
}


def _key_used_replacement(match: re.Match[str]) -> str:
    value = match.group("value")
    if value.startswith('"'):
        return match.group("key") + '"<REDACTED:KEY_ID>"'
    return match.group("key") + "<REDACTED:KEY_ID>"


EXTRA_PATTERNS: list[tuple[str, re.Pattern[str], Callable[[re.Match[str]], str]]] = [
    (
        "key_used_value",
        re.compile(r'(?P<key>"?key_used"?\s*[=:]\s*)(?P<value>"[^"]*"|[^\s,;}"]+)'),
        _key_used_replacement,
    ),
]

IPV6_CANDIDATE = re.compile(
    r"(?<![0-9A-Za-z_.:-])(?:[0-9A-Fa-f]{0,4}:){2,7}[0-9A-Fa-f]{0,4}(?![0-9A-Za-z_.:-])"
)


def _is_ipv6(candidate: str) -> bool:
    if not any(c in "0123456789abcdefABCDEF" for c in candidate):
        return False
    try:
        ipaddress.IPv6Address(candidate)
        return True
    except ValueError:
        return False


def _compile_pids(pids: Iterable[int]) -> re.Pattern[str] | None:
    clean = {int(p) for p in pids if int(p) > 0}
    if not clean:
        return None
    alts = "|".join(str(p) for p in sorted(clean, key=lambda x: (-len(str(x)), str(x))))
    return re.compile(rf"\b(?:{alts})\b")


def make_redactor(pids: Iterable[int] | None = None):
    pid_re = _compile_pids(pids or [])

    def redact(text: str) -> str:
        # Normalize an already-redacted bare placeholder before scanning, and
        # keep the QPANDA pattern from nesting inside existing placeholders.
        text = text.replace("<QPANDA>", PLACEHOLDERS["qanda"])
        for name, pattern in PATTERNS:
            text = pattern.sub(PLACEHOLDERS[name], text)
        for _name, pattern, replacement in EXTRA_PATTERNS:
            text = pattern.sub(replacement, text)
        text = IPV6_CANDIDATE.sub(
            lambda m: PLACEHOLDERS["ipv6"] if _is_ipv6(m.group(0)) else m.group(0),
            text,
        )
        if pid_re is not None:
            text = pid_re.sub("<REDACTED:PID>", text)
        return text

    return redact


def scan_text(text: str, pids: Iterable[int] | None = None) -> list[dict[str, Any]]:
    pid_re = _compile_pids(pids or [])
    findings: list[dict[str, Any]] = []
    for lineno, line in enumerate(text.splitlines(), 1):
        for name, pattern in PATTERNS:
            for m in pattern.finditer(line):
                findings.append(
                    {
                        "type": name,
                        "line": lineno,
                        "offset": m.start(),
                        "snippet": line[max(0, m.start() - 40): m.end() + 40],
                    }
                )
        for name, pattern, _replacement in EXTRA_PATTERNS:
            for m in pattern.finditer(line):
                findings.append(
                    {
                        "type": name,
                        "line": lineno,
                        "offset": m.start(),
                        "snippet": line[max(0, m.start() - 40): m.end() + 40],
                    }
                )
        for m in IPV6_CANDIDATE.finditer(line):
            if _is_ipv6(m.group(0)):
                findings.append(
                    {
                        "type": "ipv6",
                        "line": lineno,
                        "offset": m.start(),
                        "snippet": line[max(0, m.start() - 40): m.end() + 40],
                    }
                )
        if pid_re is not None:
            for m in pid_re.finditer(line):
                findings.append(
                    {
                        "type": "pid",
                        "line": lineno,
                        "offset": m.start(),
                        "snippet": line[max(0, m.start() - 40): m.end() + 40],
                    }
                )
    return findings


def _read_gzip_text(path: Path) -> str:
    with gzip.open(path, "rt", encoding="utf-8", errors="replace") as fh:
        return fh.read()


def _write_gzip_text(path: Path, text: str) -> None:
    with gzip.open(path, "wt", encoding="utf-8") as fh:
        fh.write(text)


def _is_text(path: Path) -> bool:
    try:
        with path.open("rb") as fh:
            chunk = fh.read(4096)
    except OSError:
        return False
    if b"\x00" in chunk:
        return False
    try:
        chunk.decode("utf-8")
    except UnicodeDecodeError:
        return False
    return True


def _parquet_string_columns(path: Path) -> list[tuple[str, Any]]:
    if pq is None:
        return []
    try:
        table = pq.read_table(path)
    except Exception:  # noqa: BLE001  # unreadable parquet -> no string columns
        return []
    out = []
    for name in table.column_names:
        field = table.schema.field(name)
        if pa_string(field.type):
            out.append((name, table.column(name)))
    return out


def pa_string(tp: Any) -> bool:
    try:
        import pyarrow as pa

        return pa.types.is_string(tp) or pa.types.is_large_string(tp)
    except Exception:  # noqa: BLE001  # non-pyarrow type -> not a string column
        return False


def scan_parquet(path: Path, pids: Iterable[int] | None = None) -> list[dict[str, Any]]:
    findings: list[dict[str, Any]] = []
    for col, values in _parquet_string_columns(path):
        try:
            texts = values.to_pylist()
        except Exception:  # noqa: BLE001, S112  # per-column parse errors are skipped
            continue
        for idx, value in enumerate(texts):
            if not isinstance(value, str):
                continue
            for finding in scan_text(value, pids):
                findings.append(
                    {
                        "type": finding["type"],
                        "line": None,
                        "offset": finding["offset"],
                        "parquet_row": idx,
                        "column": col,
                        "snippet": finding["snippet"],
                    }
                )
    return findings


def process_file(
    path: Path,
    pids: Iterable[int] | None,
    redact_dir: Path | None,
    allow_binary_copy: bool,
) -> dict[str, Any]:
    result: dict[str, Any] = {"file": str(path), "findings": [], "action": "skipped"}
    if path.is_dir():
        return result
    if path.suffix.lower() == ".parquet":
        findings = scan_parquet(path, pids)
        result["findings"] = findings
        if redact_dir is not None and findings:
            # Preserve a safe flat name; exports are directory-flat. For nested
            # inputs, collisions are reported in the manifest by the caller.
            target = redact_dir / path.name
            target.parent.mkdir(parents=True, exist_ok=True)
            try:
                import pyarrow as pa

                table = pq.read_table(path)
                for col, values in _parquet_string_columns(path):
                    redacted = [redact_value(v, pids) if isinstance(v, str) else v for v in values.to_pylist()]
                    table = table.set_column(table.schema.get_field_index(col), col, pa.array(redacted, type=values.type))
                target = redact_dir / path.name
                target.parent.mkdir(parents=True, exist_ok=True)
                pq.write_table(table, target)
                result["action"] = "redacted_parquet"
            except Exception as exc:  # noqa: BLE001
                result["action"] = f"redact_failed: {exc}"
        elif redact_dir is not None and not findings:
            target = redact_dir / path.name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(path, target)
            result["action"] = "copied_clean_parquet"
        else:
            result["action"] = "reported_parquet"
        return result

    if path.suffix.lower() in GZIP_SUFFIXES:
        try:
            text = _read_gzip_text(path)
        except (OSError, EOFError) as exc:
            result["action"] = f"gzip_read_failed: {exc}"
            return result
        findings = scan_text(text, pids)
        result["findings"] = findings
        if redact_dir is not None:
            target = redact_dir / path.name
            target.parent.mkdir(parents=True, exist_ok=True)
            if findings:
                _write_gzip_text(target, redact_text(text, pids))
                result["action"] = "redacted_gzip"
            else:
                shutil.copy2(path, target)
                result["action"] = "copied_clean_gzip"
        else:
            result["action"] = "reported_gzip"
        return result

    if not _is_text(path):
        result["action"] = "binary_skipped"
        if allow_binary_copy and redact_dir is not None:
            # Only copy binaries when explicitly requested; they are not scanned.
            target = redact_dir / path.name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(path, target)
            result["action"] = "copied_binary_unscanned"
        return result

    try:
        text = path.read_text(encoding="utf-8", errors="replace")
    except OSError as exc:
        result["action"] = f"read_failed: {exc}"
        return result
    findings = scan_text(text, pids)
    result["findings"] = findings
    if redact_dir is not None:
        target = redact_dir / path.name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(redact_text(text, pids), encoding="utf-8")
        result["action"] = "redacted_text" if findings else "copied_clean_text"
    else:
        result["action"] = "reported_text"
    return result


def redact_value(value: str, pids: Iterable[int] | None) -> str:
    redact = make_redactor(pids)
    return redact(value)


def redact_text(text: str, pids: Iterable[int] | None) -> str:
    return make_redactor(pids)(text)


def _ensure_safe_ancestors(path: Path) -> None:
    """Refuse paths below a non-sticky group/world-writable directory."""
    current = path.parent
    while True:
        if current.is_symlink():
            raise ValueError(f"refusing symlink parent directory: {current}")
        if current.exists():
            st = current.stat()
            if not stat.S_ISDIR(st.st_mode):
                raise ValueError(f"not a directory: {current}")
            if (st.st_mode & 0o022) and not (st.st_mode & stat.S_ISVTX):
                raise ValueError(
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


def _ensure_private_dir(path: Path, *, create: bool = True) -> Path:
    """Return *path* as a private (0700) directory, or fail closed.

    Existing directories must be owned by the current user and must be private
    (no group/other permissions). Missing directories are created with mode 0700
    explicitly, never relying on the process umask. Symlinks are rejected.
    """
    path = path.expanduser()
    if path.is_symlink():
        raise ValueError(f"refusing symlink directory: {path}")
    _ensure_safe_ancestors(path)

    if path.exists():
        st = path.stat()
        if not stat.S_ISDIR(st.st_mode):
            raise ValueError(f"not a directory: {path}")
        if st.st_uid != os.geteuid():
            raise ValueError(f"directory not owned by current user: {path}")
        if st.st_mode & 0o077:
            raise ValueError(f"directory is not private (group/other permissions): {path}")
        return path

    if not create:
        raise FileNotFoundError(path)

    missing: list[Path] = []
    current = path
    while True:
        if current.is_symlink():
            raise ValueError(f"refusing symlink directory: {current}")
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
            raise ValueError(f"not a directory: {directory}")
        os.chmod(directory, 0o700)

    st = path.lstat()
    if not stat.S_ISDIR(st.st_mode):
        raise ValueError(f"not a directory: {path}")
    if st.st_uid != os.geteuid():
        raise ValueError(f"directory not owned by current user: {path}")
    if st.st_mode & 0o077:
        raise ValueError(f"directory is not private (group/other permissions): {path}")
    return path


def _safe_output_path(path: Path) -> Path:
    """Validate *path* for writing and return a symlink-free, private-parent path."""
    path = path.expanduser()
    if path.is_symlink():
        raise ValueError(f"refusing symlink output path: {path}")
    parent = path.parent.resolve()
    _ensure_private_dir(parent)
    candidate = parent / path.name
    if candidate.is_symlink():
        raise ValueError(f"refusing symlink output path: {candidate}")
    if candidate.exists() and candidate.is_dir():
        raise ValueError(f"output path is a directory: {candidate}")
    return candidate


def _safe_input_path(path: Path) -> Path:
    """Resolve an existing CLI input path (file or directory)."""
    path = path.expanduser()
    resolved = path.resolve()
    if not resolved.exists():
        raise FileNotFoundError(f"path not found: {path}")
    return resolved


def main() -> int:
    parser = argparse.ArgumentParser(description="Sanitize/redact files before upload.")
    parser.add_argument("paths", nargs="+", type=Path)
    parser.add_argument("--out", type=Path, default=None, help="report JSON path")
    parser.add_argument("--redact-dir", type=Path, default=None)
    parser.add_argument("--pids", type=Path, default=None, help="file with one PID per line")
    parser.add_argument("--pid", action="append", type=int, default=[])
    parser.add_argument("--allow-risky", action="store_true")
    parser.add_argument("--allow-binary-copy", action="store_true")
    args = parser.parse_args()

    # CLI-supplied paths are untrusted when this tool is driven by an LLM:
    # resolve them, reject symlinks, and require private directories before use.
    pids = list(args.pid)
    pids_path: Path | None = None
    if args.pids is not None:
        try:
            pids_path = _safe_input_path(args.pids)
            if not pids_path.is_file():
                raise ValueError(f"--pids is not a regular file: {args.pids}")
        except (OSError, ValueError) as exc:
            print(f"ERROR: invalid --pids path: {exc}", file=sys.stderr)
            return 2
        pids.extend(
            int(line.strip())
            for line in pids_path.read_text(encoding="utf-8", errors="replace").splitlines()
            if line.strip().isdigit()
        )

    redact_dir: Path | None = None
    if args.redact_dir is not None:
        try:
            redact_dir = _ensure_private_dir(args.redact_dir.expanduser())
        except (OSError, ValueError) as exc:
            print(f"ERROR: invalid --redact-dir: {exc}", file=sys.stderr)
            return 2

    out_path: Path | None = None
    if args.out is not None:
        try:
            out_path = _safe_output_path(args.out)
        except (OSError, ValueError) as exc:
            print(f"ERROR: invalid --out path: {exc}", file=sys.stderr)
            return 2

    redact_root = redact_dir.resolve() if redact_dir is not None else None
    out_resolved = out_path.resolve() if out_path is not None else None
    excluded: set[Path] = set()
    if redact_root is not None:
        excluded.add(redact_root)
    if out_resolved is not None:
        excluded.add(out_resolved)

    files: list[Path] = []
    for raw in args.paths:
        try:
            resolved = _safe_input_path(raw)
        except (OSError, ValueError) as exc:
            print(f"ERROR: invalid input path {raw}: {exc}", file=sys.stderr)
            return 2
        if any(resolved == ex or resolved.is_relative_to(ex) for ex in excluded):
            continue
        if resolved.is_dir():
            for p in resolved.rglob("*"):
                if p.is_symlink() or not p.is_file():
                    continue
                files.append(p)
        else:
            files.append(resolved)
    files = sorted(set(files))

    results = [
        process_file(path, pids, redact_dir, args.allow_binary_copy)
        for path in files
    ]
    findings = [f for r in results for f in r["findings"]]
    risky = bool(findings)
    redacted_ok = (
        redact_dir is not None
        and all(
            r["action"]
            in {
                "redacted_text",
                "copied_clean_text",
                "redacted_parquet",
                "copied_clean_parquet",
                "redacted_gzip",
                "copied_clean_gzip",
            }
            for r in results
        )
        and not any(
            str(r["action"]).startswith(("redact_failed", "read_failed")) for r in results
        )
    )
    report = {
        "ok": bool(args.allow_risky or (not risky) or redacted_ok),
        "risky": risky,
        "redacted": redacted_ok,
        "fully_redacted": redacted_ok,
        "allow_risky": args.allow_risky,
        "files": len(results),
        "findings_count": len(findings),
        "findings": findings[:1000],
        "results": [
            {k: v for k, v in r.items() if k != "findings"} | {"findings_count": len(r["findings"])}
            for r in results
        ],
        "redact_dir": str(redact_dir) if redact_dir is not None else None,
    }
    if out_path is not None:
        out_path.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")

    for r in results:
        if r["findings"]:
            print(f'{r["file"]}: {len(r["findings"])} finding(s)', file=sys.stderr)
    if risky and not args.allow_risky and not redacted_ok:
        print(
            "SANITIZE: risky findings present and not fully redacted; "
            "review the report and use --allow-risky only after explicit review",
            file=sys.stderr,
        )
        return 2
    if risky and redacted_ok:
        print(
            "SANITIZE: risky findings redacted; publish only from the redacted copy",
            file=sys.stderr,
        )
    print(f"sanitize: OK files={len(results)} findings={len(findings)} redact_dir={redact_dir}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())