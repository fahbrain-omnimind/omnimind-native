#!/usr/bin/env python3
"""Read-only Erika activity/readiness audit.

Reuses ``server.erika_status.build_status`` for SQLite/activation/steer
inspection and probes the read-only HTTP surfaces. It never calls the
persisting ``/machine/ternary`` default, never writes kernels/steer config, and
writes only audit reports (0600).

Exit codes:
  0 = audited OK (ready/standby; warnings allowed unless --strict-warn)
  1 = degraded/error or HTTP failure (or --allow-degraded/--allow-unreachable not set)
  2 = usage/infrastructure error (bad args, unwritable output, httpx missing)
  3 = strict side-effect check failed (--strict-side-effects and outputs changed)

Examples:
  python3 scripts/audit_activity_readiness.py --no-http
  python3 scripts/audit_activity_readiness.py --base-url http://127.0.0.1:8081
  python3 scripts/audit_activity_readiness.py --allow-degraded --allow-unreachable
"""
from __future__ import annotations

import argparse
import json
import os
import socket
import stat
import sys
import time
from datetime import UTC, datetime
from pathlib import Path
from typing import Any
from urllib.parse import urlparse

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

SCRIPT_DIR = Path(__file__).resolve().parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

from path_safety import (
    DATA_ROOT,
    DEFAULT_READ_ROOTS,
    DEFAULT_WRITE_ROOTS,
    UnsafePathError,
    atomic_write_private,
    safe_directory_path,
    safe_input_path,
    safe_output_path,
    sha256_file,
    temp_root,
)

from server import erika_status as erika_status_module
from server.erika_status import Thresholds, build_status

try:
    import httpx
except ImportError:  # pragma: no cover
    httpx = None  # type: ignore[assignment]

DEFAULT_GEMELO_DB = ROOT / "data/monitor/sovereign_gemelo_runtime.sqlite"
DEFAULT_MACHINE_DB = ROOT / "data/monitor/machine_ternary.sqlite"
DEFAULT_ACT_DIR = ROOT / "data/monitor/activation_vectors"
DEFAULT_STEER_STATE = ROOT / "runtime_config/steer_state.json"
_DEFAULT_LIVE_ACT_DIR = Path(
    os.getenv(
        "OMNI_ACT_VEC_LIVE_DIR",
        str(temp_root() / "erika27b" / "vectors"),
    )
)
_DEFAULT_OUT_DIR = Path(
    os.getenv("OMNI_AUDIT_DIR", str(temp_root() / "audits"))
)
DEFAULT_LIVE_ACT_DIR = _DEFAULT_LIVE_ACT_DIR
DEFAULT_OUT_DIR = _DEFAULT_OUT_DIR

HTTP_PATHS = (
    "/health",
    "/production/state",
    "/erika/activations",
    "/erika/affect",
    "/erika/motor",
    "/erika/steer/status",
    "/machine/state",
    "/erika/status",
    "/kernel/ternary",
)


def _sha256(path: Path) -> str:
    """SHA-256 of a regular file, opened with O_NOFOLLOW and root-checked."""
    return sha256_file(path, DEFAULT_READ_ROOTS)


def _fingerprints(
    paths: list[Path], roots: tuple[Path, ...] = DEFAULT_READ_ROOTS
) -> dict[str, str | None]:
    out: dict[str, str | None] = {}
    for path in paths:
        try:
            out[str(path)] = sha256_file(path, roots)
        except FileNotFoundError:
            out[str(path)] = None
        except (OSError, UnsafePathError) as exc:
            # A changed/unsafe fingerprint must never look identical to the
            # pre-audit state; surface it as a distinct value.
            out[str(path)] = f"error:{type(exc).__name__}"
    return out


def _token() -> str | None:
    token = os.environ.get("OMNI_ERIKA_API_TOKEN", "").strip()
    if token:
        return token
    token_file = os.environ.get("OMNI_ERIKA_API_TOKEN_FILE", "").strip()
    if token_file:
        raw = Path(token_file).expanduser()
        try:
            st = raw.lstat()
            if stat.S_ISLNK(st.st_mode) or (st.st_mode & 0o077):
                # Refuse group/world-readable or symlinked token files: a
                # leaked token would otherwise be readable by other users.
                return None
            value = raw.read_text(encoding="utf-8").strip()
        except OSError:
            return None
        return value or None
    return None


def _is_loopback_host(host: str) -> bool:
    if not host:
        return False
    if host.lower() in {"localhost", "localhost.localdomain", "ip6-localhost"}:
        return True
    try:
        import ipaddress

        return ipaddress.ip_address(host).is_loopback
    except ValueError:
        return False


def _validate_base_url(base_url: str, allow_remote: bool) -> None:
    parsed = urlparse(base_url)
    if parsed.scheme not in {"http", "https"}:
        raise ValueError("base URL must use http or https")
    if parsed.username or parsed.password:
        raise ValueError("base URL must not contain credentials")
    host = parsed.hostname or ""
    if _is_loopback_host(host):
        return
    if allow_remote:
        return
    raise ValueError(f"refusing non-loopback base URL without --allow-remote-base-url: {host}")


def _http_probe(
    base_url: str,
    path: str,
    token: str | None,
    timeout: float,
) -> dict[str, Any]:
    if httpx is None:
        return {
            "path": path,
            "status_code": None,
            "ok": False,
            "error": "httpx unavailable",
        }
    url = base_url.rstrip("/") + path
    headers = {"Accept": "application/json"}
    if token:
        headers["Authorization"] = f"Bearer {token}"
    try:
        response = httpx.get(url, headers=headers, timeout=timeout)
    except Exception as exc:  # noqa: BLE001
        return {
            "path": path,
            "status_code": None,
            "ok": False,
            "error": f"{type(exc).__name__}: {exc}",
        }
    try:
        body: Any = response.json()
    except ValueError:
        body = None
    return {
        "path": path,
        "status_code": response.status_code,
        "ok": 200 <= response.status_code < 300,
        "body": body,
    }


def _classify_http(path: str, probe: dict[str, Any]) -> str:
    if probe.get("status_code") is None:
        return "unreachable"
    if 200 <= int(probe["status_code"]) < 300:
        body = probe.get("body")
        if not isinstance(body, dict):
            return "ok"
        if path == "/erika/steer/status" and body.get("ok") is False:
            return "failing"
        if path in {"/erika/activations", "/erika/affect", "/erika/motor"} and body.get("status") == "no_data":
            return "no_data"
        if path == "/kernel/ternary" and body.get("ok") is False:
            return "degraded"
        if path == "/health" and body.get("status") != "ok":
            return "failing"
        return "ok"
    if probe["status_code"] == 503 and path == "/kernel/ternary":
        return "degraded"
    return "failing"


def _write_private(
    path: Path,
    text: str,
    roots: tuple[Path, ...] = DEFAULT_WRITE_ROOTS,
) -> Path:
    """Write a 0600 report atomically, refusing symlinks/public parents."""
    target = safe_output_path(path, roots, private_parent=True)
    return atomic_write_private(target, text, roots=roots)


def _render_md(report: dict[str, Any]) -> str:
    lines = [
        f"# Erika activity/readiness audit — {report['audited_at']}",
        "",
        f"- Readiness: **{report['readiness'].upper()}**",
        f"- ok: {str(report['ok']).lower()}",
        f"- exit_code: {report['exit_code']}",
        f"- host: {report['host']}",
        f"- native commit: {report['native_commit']}",
        "",
        "## Reasons",
    ]
    lines.extend(f"- {reason}" for reason in report["reasons"] or ["(none)"])
    lines.append("")
    lines.append("## Warnings")
    lines.extend(f"- {warning}" for warning in report["warnings"] or ["(none)"])
    lines.extend(["", "## Banks", ""])
    for label, key in (("gemelo", "gemelo_db"), ("machine", "machine_db")):
        db = report["banks"][key]
        lines.append(f"### {label}: `{db.get('path')}`")
        lines.append(
            f"- exists/readable/integrity: {db.get('exists')} / "
            f"{db.get('readable')} / {db.get('integrity')}"
        )
        lines.append(f"- journal_mode/user_version: {db.get('journal_mode')} / "
                     f"{db.get('user_version')}")
        for table, table_report in db.get("tables", {}).items():
            lines.append(
                f"- `{table}`: count={table_report.get('count')} "
                f"age_s={table_report.get('age_s')} anomalies={table_report.get('anomalies')} "
                f"warnings={table_report.get('warnings')}"
            )
            if table_report.get("last"):
                lines.append(f"  - last: `{json.dumps(table_report['last'], ensure_ascii=False)[:1000]}`")
        lines.append("")
    lines.append("## Activations / steer")
    lines.append(f"- configured: `{report['activations'].get('configured_exists')}` "
                 f"count={report['activations'].get('count')} "
                 f"empty={report['activations'].get('empty')}")
    live = report["activations"].get("live") or {}
    if live:
        lines.append(f"- live bank: `{live.get('path')}` count={live.get('count')}")
    lines.append(f"- steer: status={report['steer'].get('status')} "
                 f"active={report['steer'].get('active')} source={report['steer'].get('source')}")
    lines.extend(["", "## HTTP probes (read-only; /machine/ternary not called)", ""])
    lines.append("| Path | HTTP | Class | Detail |")
    lines.append("|---|---|---|---|")
    for probe in report["http"]:
        detail = probe.get("error") or ""
        if probe.get("status_code") is not None:
            detail = f"HTTP {probe['status_code']}"
        if isinstance(probe.get("body"), dict):
            body = probe["body"]
            if body.get("status") not in (None, "ok"):
                detail += f" body.status={body.get('status')}"
            if body.get("ok") is False:
                detail += " body.ok=false"
        lines.append(
            f"| `{probe['path']}` | {probe.get('status_code') if probe.get('status_code') is not None else '—'} "
            f"| {probe.get('_class', 'unknown')} | {detail.replace('|', '/')[:300]} |"
        )
    lines.extend([
        "",
        "## Side effects",
        f"- databases/steer unchanged: {str(report['side_effects']['unchanged']).lower()}",
        f"- strict mode: {str(report['side_effects']['strict']).lower()}",
        "",
        "Output is local/private (0600). Do not publish raw audit reports.",
        "",
    ])
    return "\n".join(lines)


def build_arg_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="Read-only Erika activity/readiness audit")
    parser.add_argument("--gemelo-db", type=Path, default=DEFAULT_GEMELO_DB)
    parser.add_argument("--machine-db", type=Path, default=DEFAULT_MACHINE_DB)
    parser.add_argument("--act-dir", type=Path, default=DEFAULT_ACT_DIR)
    parser.add_argument("--steer-state", type=Path, default=DEFAULT_STEER_STATE)
    parser.add_argument("--live-act-dir", type=Path, default=DEFAULT_LIVE_ACT_DIR)
    parser.add_argument("--base-url", default="http://127.0.0.1:8081")
    parser.add_argument("--timeout", type=float, default=5.0)
    parser.add_argument("--json", type=Path, default=None, help="write JSON report here")
    parser.add_argument("--md", type=Path, default=None, help="write Markdown report here")
    parser.add_argument("--out-dir", type=Path, default=DEFAULT_OUT_DIR)
    parser.add_argument("--no-http", action="store_true", help="skip HTTP probes")
    parser.add_argument("--allow-unreachable", action="store_true")
    parser.add_argument("--allow-degraded", action="store_true")
    parser.add_argument("--strict-side-effects", action="store_true")
    parser.add_argument("--strict-warn", action="store_true")
    parser.add_argument("--now", type=float, default=None)
    parser.add_argument(
        "--allow-root",
        action="append",
        default=[],
        type=Path,
        help="extra trusted read root (repeatable); default: repo, temp, /tmp/data, /proc/omnimind",
    )
    parser.add_argument(
        "--allow-output-root",
        action="append",
        default=[],
        type=Path,
        help="extra trusted private output root (repeatable)",
    )
    parser.add_argument(
        "--allow-remote-base-url",
        action="store_true",
        help="allow HTTP probes to a non-loopback base URL (explicit opt-in)",
    )
    return parser


def _validated_input_file(path: Path, roots: tuple[Path, ...]) -> Path:
    resolved = safe_input_path(path, roots, must_exist=False)
    if resolved.exists() and not resolved.is_file():
        raise UnsafePathError(f"not a regular file: {resolved}")
    return resolved


def _validated_input_dir(path: Path, roots: tuple[Path, ...]) -> Path:
    resolved = safe_directory_path(path, roots, must_exist=False)
    if resolved.exists() and not resolved.is_dir():
        raise UnsafePathError(f"not a directory: {resolved}")
    return resolved


def main(argv: list[str] | None = None) -> int:
    args = build_arg_parser().parse_args(argv)
    thresholds = Thresholds()

    # The default audit directory must be private. If it is the stock
    # /tmp/omnimind/audits (0755 from earlier runs) and owned by us, tighten it
    # rather than silently writing 0600 reports into a group/world-writable
    # directory. Explicit --out-dir paths are still required to be private.
    if args.out_dir == DEFAULT_OUT_DIR and args.out_dir.is_dir():
        st = args.out_dir.stat()
        if st.st_uid == os.geteuid() and (st.st_mode & 0o077):
            os.chmod(args.out_dir, 0o700)
            print(f"NOTICE: tightened {args.out_dir} to 0700", file=sys.stderr)

    try:
        _validate_base_url(args.base_url, args.allow_remote_base_url)
        read_roots: tuple[Path, ...] = (
            ROOT,
            temp_root(),
            DATA_ROOT,
            Path("/proc/omnimind"),
            *args.allow_root,
        )
        write_roots: tuple[Path, ...] = (
            args.out_dir,
            temp_root(),
            temp_root() / "omnimind",
            ROOT,
            *args.allow_output_root,
        )
        _validated_input_file(args.gemelo_db, read_roots)
        _validated_input_file(args.machine_db, read_roots)
        _validated_input_file(args.steer_state, read_roots)
        _validated_input_dir(args.act_dir, read_roots)
        _validated_input_dir(args.live_act_dir, read_roots)
        output_paths = [p for p in (args.json, args.md) if p is not None]
        validated_outputs = [safe_output_path(p, write_roots, private_parent=True) for p in output_paths]
        if len({p.resolve() for p in validated_outputs}) != len(validated_outputs):
            raise ValueError("--json and --md must be different files")
    except (UnsafePathError, OSError, ValueError) as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 2

    fingerprints_before = _fingerprints(
        [args.gemelo_db, args.machine_db, Path(str(args.gemelo_db) + "-wal"),
         Path(str(args.machine_db) + "-wal"), args.steer_state],
        read_roots,
    )
    # build_status reads through erika_status.STATUS_READ_ROOTS; include the
    # audit's explicit --allow-root entries so custom bank roots work.
    original_status_roots = erika_status_module.STATUS_READ_ROOTS
    erika_status_module.STATUS_READ_ROOTS = (
        *original_status_roots,
        *args.allow_root,
    )
    try:
        status = build_status(
            gemelo_db=args.gemelo_db,
            machine_db=args.machine_db,
            act_dir=args.act_dir,
            steer_path=args.steer_state,
            live_act_dir=args.live_act_dir,
            now=args.now,
            thresholds=thresholds,
        )
    except Exception as exc:  # noqa: BLE001
        print(f"ERROR: build_status failed: {type(exc).__name__}: {exc}", file=sys.stderr)
        return 2
    finally:
        erika_status_module.STATUS_READ_ROOTS = original_status_roots

    probes: list[dict[str, Any]] = []
    http_failures: list[str] = []
    http_unreachable: list[str] = []
    http_warnings: list[str] = []
    if not args.no_http:
        token = _token()
        for path in HTTP_PATHS:
            probe = _http_probe(args.base_url, path, token, args.timeout)
            probe["_class"] = _classify_http(path, probe)
            probes.append(probe)
            if probe["_class"] == "failing":
                http_failures.append(path)
            elif probe["_class"] == "unreachable":
                http_unreachable.append(path)
            elif probe["_class"] in {"no_data", "degraded"}:
                http_warnings.append(path)
    else:
        for path in HTTP_PATHS:
            probes.append({"path": path, "status_code": None, "ok": False,
                           "error": "skipped (--no-http)", "_class": "skipped"})

    fingerprints_after = _fingerprints(
        [args.gemelo_db, args.machine_db, Path(str(args.gemelo_db) + "-wal"),
         Path(str(args.machine_db) + "-wal"), args.steer_state],
        read_roots,
    )
    unchanged = fingerprints_before == fingerprints_after

    reasons = list(status.get("reasons", []))
    warnings = list(status.get("warnings", []))
    all_http_errors = http_failures + http_unreachable
    if all_http_errors:
        reasons.append("http_failing:" + ",".join(all_http_errors))
    for path in http_warnings + http_unreachable:
        if path not in warnings:
            warnings.append(path)
    if not unchanged:
        warnings.append("database_or_steer_changed_during_audit")
        if args.strict_side_effects:
            reasons.append("strict_side_effect_violation")

    exit_code = 0
    if status.get("readiness") == "error" or (
        status.get("readiness") == "degraded" and not args.allow_degraded
    ):
        exit_code = 1
    if http_failures or (http_unreachable and not args.allow_unreachable):
        exit_code = 1
    if args.strict_side_effects and not unchanged:
        exit_code = 3
    if args.strict_warn and (warnings or http_warnings):
        exit_code = max(exit_code, 1)
    native_commit = "unknown"
    try:
        native_commit = (
            __import__("subprocess").run(
                ["git", "-C", str(ROOT), "rev-parse", "--short", "HEAD"],
                capture_output=True,
                text=True,
                timeout=5,
                check=False,
            ).stdout.strip() or "unknown"
        )
    except Exception:  # noqa: BLE001
        native_commit = "unknown"

    report = {
        "schema": "omnimind-erika-activity-audit-v1",
        "audited_at": datetime.now(UTC).replace(microsecond=0).isoformat(),
        "host": socket.gethostname(),
        "native_commit": native_commit,
        "mode": "read-only",
        "ok": exit_code == 0,
        "readiness": status.get("readiness"),
        "reasons": sorted(set(reasons)),
        "warnings": sorted(set(warnings)),
        "checks": {
            "status_readonly": True,
            "http_probes": not args.no_http,
            "strict_side_effects": args.strict_side_effects,
            "side_effects_unchanged": unchanged,
        },
        "banks": {
            "gemelo_db": status.get("gemelo_db"),
            "machine_db": status.get("machine_db"),
        },
        "activations": status.get("activations"),
        "steer": status.get("steer"),
        "machine_last": status.get("machine_last"),
        "http": probes,
        "side_effects": {
            "unchanged": unchanged,
            "strict": args.strict_side_effects,
        },
        "thresholds": {
            "gemelo_stale_s": thresholds.gemelo_stale_s,
            "machine_stale_s": thresholds.machine_stale_s,
            "activation_items": thresholds.activation_items,
        },
        "exit_code": exit_code,
    }
    md = _render_md(report)

    stamp = int(time.time())
    json_path = args.json or (args.out_dir / f"erika_activity_{stamp}.json")
    md_path = args.md or (args.out_dir / f"erika_activity_{stamp}.md")
    try:
        _write_private(
            json_path,
            json.dumps(report, ensure_ascii=False, indent=2, default=str) + "\n",
            roots=write_roots,
        )
        _write_private(md_path, md, roots=write_roots)
    except (OSError, UnsafePathError) as exc:
        print(f"ERROR: cannot write audit reports: {exc}", file=sys.stderr)
        return 2

    print(md)
    print(f"\nJSON: {json_path}")
    print(f"MD:   {md_path}")
    return exit_code


if __name__ == "__main__":
    raise SystemExit(main())