#!/usr/bin/env python3
"""Auditoria da base kernel/sistema (sem cérebro LLM).

Verifica, de forma read-only:
- bancos SQLite do gêmeo (`kernel_ternary_sync`, etc.) e do modelo ternário:
  integrity_check, user_version, tabelas/colunas esperadas, contagens e última
  sincronização (ok vs mismatch/skipped);
- shim proc (`ternary_state` JSON: valor, seq, writes, faixa);
- binário do daemon (executável) e, opcionalmente, o `.ko` do módulo C;
- artefatos do lab QEMU, se passados.

Exit 0 = sem FAILs; 1 = ao menos um FAIL. WARN não bloqueia (ex.: módulo não
carregado no host/Colab, binário não compilado, path de proc ausente).

Uso:
  python3 scripts/audit_kernel_system.py \
    --gemelo-db data/monitor/sovereign_gemelo_runtime.sqlite \
    --machine-db data/monitor/machine_ternary.sqlite \
    --proc-read /proc/omnimind/ternary_state \
    --daemon-bin target/release/omnimind-gemelo-daemon \
    --ko kernel_module/omnimind_ternary.ko \
    --json /tmp/audit_kernel_system.json
"""

from __future__ import annotations

import argparse
import json
import os
import sqlite3
import sys
import tempfile
from pathlib import Path

from path_safety import (
    DEFAULT_READ_ROOTS,
    UnsafePathError,
    atomic_write_private,
    read_regular_text,
    safe_input_path,
    safe_output_path,
)

Check = tuple[str, str, str]  # name, status (OK/WARN/FAIL), detail

AUDIT_READ_ROOTS: tuple[Path, ...] = (
    Path.cwd(),
    Path(tempfile.gettempdir()),
    Path("/tmp/data"),
    Path("/proc/omnimind"),
    *DEFAULT_READ_ROOTS,
)
AUDIT_WRITE_ROOTS: tuple[Path, ...] = (
    Path.cwd(),
    Path(tempfile.gettempdir()),
    Path("/tmp/data"),
)

GEMELO_TABLES: dict[str, list[str]] = {
    "gemelo_snapshots": ["id", "cycle", "payload_json"],
    "shadow_telemetry": ["id", "cycle", "kernel_tryte_val"],
    "kernel_ternary_sync": [
        "id",
        "cycle",
        "sent_value",
        "read_value",
        "ok",
        "skipped",
        "error",
    ],
}

MACHINE_TABLES: dict[str, list[str]] = {
    "machine_ternary_state": ["id", "ts", "machine_tier", "health", "axes_json"]
}


def _check(checks: list[Check], name: str, ok: bool, detail: str, warn_ok: bool = False) -> None:
    status = "OK" if ok else ("WARN" if warn_ok else "FAIL")
    checks.append((name, status, detail))


def audit_sqlite(
    path: Path,
    required: dict[str, list[str]],
    label: str,
    checks: list[Check],
    expected_migration: int = 1,
) -> None:
    if not path.exists():
        _check(checks, f"{label} exists", False, str(path), warn_ok=True)
        return
    try:
        resolved = safe_input_path(path, AUDIT_READ_ROOTS, must_exist=False)
    except UnsafePathError as exc:
        _check(checks, f"{label} exists", False, f"path rejected: {exc}")
        return
    if not resolved.exists() or not resolved.is_file():
        _check(checks, f"{label} exists", False, str(path), warn_ok=True)
        return
    try:
        # Build the SQLite URI from the validated, canonical path. Path.as_uri()
        # percent-encodes characters such as '?' and '#', so a CLI value cannot
        # inject additional URI parameters (mode=ro/query_only stays trusted).
        conn = sqlite3.connect(resolved.as_uri() + "?mode=ro", uri=True, timeout=5)
        conn.row_factory = sqlite3.Row
    except sqlite3.DatabaseError as exc:
        _check(checks, f"{label} open", False, str(exc))
        return

    try:
        integrity = conn.execute("PRAGMA integrity_check").fetchone()[0]
        _check(checks, f"{label} integrity_check", integrity == "ok", str(integrity))
        user_version = conn.execute("PRAGMA user_version").fetchone()[0]
        _check(checks, f"{label} user_version", user_version >= 1, str(user_version), warn_ok=True)

        for table, columns in required.items():
            exists = conn.execute(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?",
                (table,),
            ).fetchone()[0]
            if not exists:
                _check(checks, f"{label} table {table}", False, "missing")
                continue
            actual = {row[1] for row in conn.execute(f"PRAGMA table_info({table})")}
            missing = sorted(set(columns) - actual)
            _check(
                checks,
                f"{label} columns {table}",
                not missing,
                "ok" if not missing else f"missing: {', '.join(missing)}",
            )

        if "kernel_ternary_sync" in required:
            n = conn.execute("SELECT COUNT(*) FROM kernel_ternary_sync").fetchone()[0]
            ok = conn.execute(
                "SELECT COUNT(*) FROM kernel_ternary_sync WHERE ok = 1"
            ).fetchone()[0]
            _check(
                checks,
                f"{label} kernel_ternary_sync rows",
                n > 0,
                f"{ok} ok / {n - ok} mismatch+skipped",
                warn_ok=True,
            )
            if n:
                last = conn.execute(
                    "SELECT cycle, sent_value, read_value, ok, skipped, error "
                    "FROM kernel_ternary_sync ORDER BY id DESC LIMIT 1"
                ).fetchone()
                _check(
                    checks,
                    f"{label} last kernel sync",
                    bool(last["ok"]),
                    f"cycle={last['cycle']} sent={last['sent_value']} "
                    f"read={last['read_value']} ok={last['ok']} skipped={last['skipped']}"
                    + (f" error={last['error']}" if last["error"] else ""),
                    warn_ok=not bool(last["ok"]),
                )
        mig_exists = conn.execute(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='_migrations'"
        ).fetchone()[0]
        if not mig_exists:
            _check(checks, f"{label} migrations table", False,
                   "missing (legacy; created on next open)", warn_ok=True)
        else:
            row = conn.execute(
                "SELECT version, applied_at FROM _migrations WHERE version = ?",
                (expected_migration,),
            ).fetchone()
            if row is None:
                _check(checks, f"{label} migration v{expected_migration}", False, "not recorded")
            else:
                applied = row["applied_at"]
                stamp = f"{applied:.0f}" if isinstance(applied, (int, float)) else str(applied)
                _check(checks, f"{label} migration v{expected_migration}", True, f"applied_at={stamp}")
            uv = conn.execute("PRAGMA user_version").fetchone()[0]
            _check(checks, f"{label} user_version>=migration", uv >= expected_migration,
                   str(uv), warn_ok=True)
    except sqlite3.DatabaseError as exc:
        _check(checks, f"{label} query", False, str(exc))
    finally:
        conn.close()


def audit_proc(path: Path, checks: list[Check]) -> None:
    try:
        resolved = safe_input_path(path, AUDIT_READ_ROOTS, must_exist=False)
    except UnsafePathError as exc:
        _check(checks, f"proc read {path}", False, f"path rejected: {exc}")
        return
    if not resolved.exists():
        _check(checks, f"proc read {path}", False, "not found (module not loaded?)", warn_ok=True)
        return
    if not resolved.is_file():
        _check(checks, f"proc read {path}", False, "not a regular file")
        return
    try:
        state = json.loads(read_regular_text(resolved, AUDIT_READ_ROOTS))
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
        _check(checks, f"proc read {path}", False, str(exc))
        return
    value = state.get("tryte_6_value")
    seq = state.get("seq")
    writes = state.get("writes")
    valid = (
        isinstance(value, int)
        and -364 <= value <= 364
        and (seq is None or isinstance(seq, int))
        and (writes is None or isinstance(writes, int))
    )
    _check(
        checks,
        f"proc read {path}",
        valid,
        f"tryte_6_value={value} seq={seq} writes={writes}",
        warn_ok=not valid,
    )


def audit_file(path: Path, name: str, checks: list[Check], required: bool, executable: bool = False) -> None:
    if not path.exists():
        _check(checks, name, False, "not found", warn_ok=not required)
        return
    if path.is_dir():
        _check(checks, name, False, "is a directory")
        return
    ok = os.access(path, os.X_OK) if executable else path.stat().st_size > 0
    _check(checks, name, ok, f"{path.stat().st_size} bytes")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--gemelo-db", type=Path, default=Path("data/monitor/sovereign_gemelo_runtime.sqlite"))
    parser.add_argument("--machine-db", type=Path, default=Path("data/monitor/machine_ternary.sqlite"))
    parser.add_argument("--proc-read", type=Path, default=Path("/proc/omnimind/ternary_state"))
    parser.add_argument("--proc-write", type=Path, default=Path("/proc/omnimind/ternary"))
    parser.add_argument("--daemon-bin", type=Path, default=Path("target/release/omnimind-gemelo-daemon"))
    parser.add_argument("--ko", type=Path, default=Path("kernel_module/omnimind_ternary.ko"))
    parser.add_argument("--json", type=Path, default=None)
    args = parser.parse_args()

    json_out = None
    if args.json:
        try:
            json_out = safe_output_path(args.json, AUDIT_WRITE_ROOTS, private_parent=True)
        except (OSError, UnsafePathError) as exc:
            print(f"ERROR: invalid --json path: {exc}", file=sys.stderr)
            return 2

    checks: list[Check] = []
    audit_sqlite(args.gemelo_db, GEMELO_TABLES, "gemelo", checks)
    audit_sqlite(args.machine_db, MACHINE_TABLES, "machine", checks)
    audit_proc(args.proc_read, checks)

    if not args.proc_write.exists():
        _check(checks, "proc write writable", False, "not found (module not loaded?)", warn_ok=True)
    elif not os.access(args.proc_write, os.W_OK):
        _check(checks, "proc write writable", False, str(args.proc_write))
    else:
        _check(checks, "proc write writable", True, str(args.proc_write))

    audit_file(args.daemon_bin, "daemon binary", checks, required=False, executable=True)
    audit_file(args.ko, "kernel module .ko", checks, required=False, executable=False)

    fails = [c for c in checks if c[1] == "FAIL"]
    warns = [c for c in checks if c[1] == "WARN"]
    for name, status, detail in checks:
        print(f"[{status:4}] {name}: {detail}")
    status = "FAIL" if fails else "OK"
    print(f"\n{status}: {len(checks) - len(warns) - len(fails)} ok, "
          f"{len(warns)} warn, {len(fails)} fail")

    if json_out is not None:
        payload = json.dumps(
            {
                "ok": not fails,
                "checks": [
                    {"name": n, "status": s, "detail": d} for n, s, d in checks
                ],
            },
            ensure_ascii=False,
            indent=2,
        )
        try:
            atomic_write_private(json_out, payload, roots=AUDIT_WRITE_ROOTS)
        except (OSError, UnsafePathError) as exc:
            print(f"ERROR: cannot write --json: {exc}", file=sys.stderr)
            return 2
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
