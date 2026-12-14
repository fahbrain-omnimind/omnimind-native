"""Read-only Erika activity/readiness status.

This module intentionally never writes to SQLite, the kernel, or the steering
config. It opens databases with ``mode=ro`` + ``query_only=ON`` and reports
counts, last rows, freshness, NULL/error/skipped distributions, and a
ready/standby/no_data/degraded/error verdict.

The control plane exposes it as ``GET /erika/status``; the standalone audit
script reuses the same helper so the HTTP probe and the DB report cannot drift.
"""
from __future__ import annotations

import io
import json
import sqlite3
import sys
import time
from collections.abc import Iterable, Mapping, Sequence
from dataclasses import dataclass
from datetime import UTC, datetime
from itertools import pairwise
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
SCRIPT_DIR = ROOT / "scripts"
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

from path_safety import (
    DATA_ROOT,
    DEFAULT_READ_ROOTS,
    UnsafePathError,
    read_regular_bytes,
    read_regular_text,
    safe_input_path,
    temp_root,
)

STATUS_READ_ROOTS: tuple[Path, ...] = (
    ROOT,
    temp_root(),
    temp_root() / "run",
    DATA_ROOT,
    Path("/proc/omnimind"),
    *DEFAULT_READ_ROOTS,
)

SCHEMA = "omnimind-erika-status-v1"

GEMELO_TABLES: tuple[dict[str, Any], ...] = (
    {
        "name": "gemelo_snapshots",
        "ts": "recorded_at",
        "stale_s": 900.0,
        "last_columns": [
            "id",
            "cycle",
            "writer_role",
            "status",
            "pressure_level",
            "bootstrap_stage",
            "phi_iit_normalized",
            "phi_iit_nats",
            "sigma",
            "epsilon",
            "recorded_at",
        ],
        "distributions": ("status", "pressure_level", "bootstrap_stage"),
        "null_checks": ("phi_iit_normalized", "sigma", "epsilon"),
        "constant_fields": (
            "phi_iit_normalized",
            "phi_iit_nats",
            "sigma",
            "epsilon",
            "pressure_level",
            "bootstrap_stage",
        ),
        "cycle_check": True,
    },
    {
        "name": "shadow_telemetry",
        "ts": "ts_utc",
        "stale_s": 900.0,
        "last_columns": [
            "id",
            "cycle",
            "cycle_type",
            "action",
            "trits_json",
            "syndrome_7",
            "kleene_gate",
            "kernel_tryte_val",
            "ts_utc",
        ],
        "distributions": ("cycle_type", "action", "kleene_gate"),
        "null_checks": (),
        "cycle_check": True,
    },
    {
        "name": "kernel_ternary_sync",
        "ts": "recorded_at",
        "stale_s": 900.0,
        "last_columns": [
            "id",
            "cycle",
            "environment",
            "sent_value",
            "read_value",
            "read_seq",
            "read_writes",
            "ok",
            "skipped",
            "error",
            "recorded_at",
        ],
        "distributions": ("environment", "ok", "skipped"),
        "null_checks": ("read_value", "read_seq", "read_writes"),
        "cycle_check": False,
    },
)

MACHINE_TABLES: tuple[dict[str, Any], ...] = (
    {
        "name": "machine_ternary_state",
        "ts": "ts",
        "stale_s": 600.0,
        "last_columns": [
            "id",
            "ts",
            "machine_tier",
            "health",
            "axes_json",
            "payload_json",
        ],
        "distributions": ("health", "machine_tier"),
        "null_checks": (),
        "cycle_check": False,
    },
)


@dataclass(frozen=True)
class Thresholds:
    gemelo_stale_s: float = 900.0
    machine_stale_s: float = 600.0
    activation_items: int = 3


def _connect_ro(path: Path) -> sqlite3.Connection | None:
    try:
        resolved = safe_input_path(
            path, STATUS_READ_ROOTS, must_exist=True, allow_symlink=False
        )
        # Path.as_uri() percent-encodes '?' '#' and other URI syntax, so a
        # CLI-supplied filename cannot inject extra SQLite parameters.
        conn = sqlite3.connect(resolved.as_uri() + "?mode=ro", uri=True, timeout=5)
        conn.row_factory = sqlite3.Row
        conn.execute("PRAGMA query_only=ON")
        return conn
    except (UnsafePathError, FileNotFoundError, OSError, sqlite3.Error):
        return None


def _scalar(conn: sqlite3.Connection, sql: str, params: Sequence[Any] = ()) -> Any:
    try:
        row = conn.execute(sql, params).fetchone()
    except sqlite3.Error:
        return None
    return None if row is None else row[0]


def _table_exists(conn: sqlite3.Connection, table: str) -> bool:
    return (
        _scalar(
            conn,
            "SELECT 1 FROM sqlite_master WHERE type='table' AND name=? LIMIT 1",
            (table,),
        )
        is not None
    )


def _columns(conn: sqlite3.Connection, table: str) -> list[str]:
    try:
        return [str(row[1]) for row in conn.execute(f'PRAGMA table_info("{table}")')]
    except sqlite3.Error:
        return []


def _count(conn: sqlite3.Connection, table: str) -> int:
    value = _scalar(conn, f'SELECT COUNT(*) FROM "{table}"')
    return int(value) if value is not None else 0


def _last_row(
    conn: sqlite3.Connection,
    table: str,
    columns: Sequence[str],
    order_column: str = "id",
) -> dict[str, Any] | None:
    available = set(_columns(conn, table))
    selected = [column for column in columns if column in available]
    if not selected:
        return None
    order = order_column if order_column in available else selected[0]
    try:
        row = conn.execute(
            f'SELECT {", ".join(selected)} FROM "{table}" ORDER BY "{order}" DESC LIMIT 1'
        ).fetchone()
    except sqlite3.Error:
        return None
    return dict(row) if row is not None else None


def _min_max(
    conn: sqlite3.Connection, table: str, ts_column: str
) -> tuple[float | None, float | None]:
    try:
        row = conn.execute(
            f'SELECT MIN("{ts_column}"), MAX("{ts_column}") FROM "{table}"'
        ).fetchone()
    except sqlite3.Error:
        return None, None
    if row is None:
        return None, None
    try:
        return float(row[0]), float(row[1])
    except (TypeError, ValueError):
        return None, None


def _null_count(conn: sqlite3.Connection, table: str, column: str) -> int | None:
    try:
        value = conn.execute(
            f'SELECT COUNT(*) FROM "{table}" WHERE "{column}" IS NULL'
        ).fetchone()[0]
    except sqlite3.Error:
        return None
    return int(value)


def _count_where(conn: sqlite3.Connection, table: str, where: str) -> int:
    try:
        value = conn.execute(f'SELECT COUNT(*) FROM "{table}" WHERE {where}').fetchone()[0]
    except sqlite3.Error:
        return 0
    return int(value)


def _distribution(
    conn: sqlite3.Connection, table: str, column: str, limit: int = 20
) -> dict[str, int]:
    try:
        rows = conn.execute(
            f'SELECT CAST("{column}" AS TEXT) AS value, COUNT(*) AS n '
            f'FROM "{table}" GROUP BY value ORDER BY n DESC, value LIMIT ?',
            (limit,),
        ).fetchall()
    except sqlite3.Error:
        return {}
    return {str(row["value"]): int(row["n"]) for row in rows}


def _constant_fields(
    conn: sqlite3.Connection, table: str, fields: Iterable[str]
) -> dict[str, dict[str, int | bool]]:
    out: dict[str, dict[str, int | bool]] = {}
    for field in fields:
        try:
            row = conn.execute(
                f'SELECT COUNT(*) AS total, '
                f'COUNT(DISTINCT COALESCE(CAST("{field}" AS TEXT), \'<null>\')) AS distinct_values '
                f'FROM "{table}"'
            ).fetchone()
        except sqlite3.Error:
            continue
        if row is None:
            continue
        total = int(row["total"])
        distinct = int(row["distinct_values"])
        out[field] = {"total": total, "distinct_values": distinct, "constant": total > 1 and distinct == 1}
    return out


def _cycle_health(
    conn: sqlite3.Connection, table: str, cycle_column: str = "cycle"
) -> dict[str, Any]:
    try:
        rows = [
            row[0]
            for row in conn.execute(
                f'SELECT "{cycle_column}" FROM "{table}" ORDER BY id'
            )
        ]
    except sqlite3.Error:
        return {"available": False}
    numbers: list[int] = []
    for value in rows:
        try:
            numbers.append(int(value))
        except (TypeError, ValueError):
            return {"available": False, "non_integer_cycles": len(rows)}
    duplicates = len(numbers) != len(set(numbers))
    regressions = any(right < left for left, right in pairwise(numbers))
    return {
        "available": True,
        "rows": len(numbers),
        "duplicates": duplicates,
        "regressions": regressions,
        "last_cycles": numbers[-10:],
    }


def _table_report(
    conn: sqlite3.Connection,
    spec: Mapping[str, Any],
    *,
    now: float,
) -> dict[str, Any]:
    table = str(spec["name"])
    ts_column = str(spec["ts"])
    report: dict[str, Any] = {
        "table": table,
        "exists": _table_exists(conn, table),
        "columns": _columns(conn, table),
        "anomalies": [],
        "warnings": [],
    }
    if not report["exists"]:
        report["error"] = "table missing"
        return report
    if ts_column not in report["columns"]:
        report["error"] = f"missing timestamp column {ts_column}"
        return report

    count = _count(conn, table)
    min_ts, max_ts = _min_max(conn, table, ts_column)
    age_s = None if max_ts is None else max(0.0, now - max_ts)
    last = _last_row(conn, table, spec.get("last_columns", []))
    report.update(
        {
            "count": count,
            "min_ts": min_ts,
            "max_ts": max_ts,
            "age_s": round(age_s, 3) if age_s is not None else None,
            "last": last,
            "null_counts": {},
            "distributions": {},
        }
    )

    for column in spec.get("null_checks", ()):
        value = _null_count(conn, table, str(column))
        if value is not None:
            report["null_counts"][str(column)] = value
    for column in spec.get("distributions", ()):
        report["distributions"][str(column)] = _distribution(
            conn, table, str(column)
        )

    stale_s = float(spec.get("stale_s", 900.0))
    if count == 0:
        report["anomalies"].append("empty")
    if age_s is not None and age_s > stale_s:
        report["anomalies"].append("stale")

    if table == "kernel_ternary_sync":
        total = count
        report["historical_error_rows"] = _count_where(
            conn, table, "error IS NOT NULL AND TRIM(CAST(error AS TEXT)) <> ''"
        )
        report["skipped_rows"] = _count_where(conn, table, "skipped != 0")
        report["read_seq_full_null"] = total > 0 and (
            report["null_counts"].get("read_seq") == total
        )
        report["read_writes_full_null"] = total > 0 and (
            report["null_counts"].get("read_writes") == total
        )
        report["last_ok"] = (last or {}).get("ok")
        if report["historical_error_rows"]:
            report["anomalies"].append("historical_errors")
        if report["skipped_rows"]:
            report["anomalies"].append("skipped_rows")
        if report["read_seq_full_null"] or report["read_writes_full_null"]:
            report["anomalies"].append("seq_columns_full_null")
        if (last or {}).get("ok") != 1:
            report["anomalies"].append("last_sync_failed")

    if table == "gemelo_snapshots":
        constants = _constant_fields(
            conn, table, spec.get("constant_fields", ())
        )
        report["constant_fields"] = constants
        if any(item.get("constant") for item in constants.values()):
            report["anomalies"].append("constant_fields")
        cycles = _cycle_health(conn, table)
        report["cycles"] = cycles
        if cycles.get("duplicates") or cycles.get("regressions"):
            report["anomalies"].append("cycle_anomaly")
        status = (last or {}).get("status")
        if isinstance(status, str) and (
            "standby" in status.lower() or "observer" in status.lower()
        ):
            report["warnings"].append("observer_standby")

    if table == "shadow_telemetry":
        cycles = _cycle_health(conn, table)
        report["cycles"] = cycles
        if cycles.get("duplicates") or cycles.get("regressions"):
            report["anomalies"].append("cycle_anomaly")

    if table == "machine_ternary_state":
        report["negative_health_rows"] = _count_where(conn, table, "health < 0")
        report["threshold_provenance"] = False
        report["warnings"].append("machine_threshold_provenance_missing")

    report["anomalies"] = sorted(set(report["anomalies"]))
    report["warnings"] = sorted(set(report["warnings"]))
    return report


def _db_report(
    path: Path,
    specs: Sequence[Mapping[str, Any]],
    *,
    now: float,
) -> dict[str, Any]:
    report: dict[str, Any] = {
        "path": str(path),
        "exists": path.exists(),
        "readable": False,
        "integrity": None,
        "journal_mode": None,
        "user_version": None,
        "migrations": None,
        "tables": {},
        "anomalies": [],
        "warnings": [],
        "error": None,
    }
    conn = _connect_ro(path)
    if conn is None:
        report["error"] = "missing or unreadable" if not path.exists() else "not readable"
        return report
    report["readable"] = True
    try:
        integrity = _scalar(conn, "PRAGMA quick_check")
        report["integrity"] = str(integrity) if integrity is not None else "error"
        journal = _scalar(conn, "PRAGMA journal_mode")
        report["journal_mode"] = str(journal) if journal is not None else None
        user_version = _scalar(conn, "PRAGMA user_version")
        report["user_version"] = int(user_version) if user_version is not None else None
        migration_count = _scalar(conn, "SELECT COUNT(*) FROM _migrations")
        max_version = _scalar(conn, "SELECT MAX(version) FROM _migrations")
        report["migrations"] = {
            "count": int(migration_count) if migration_count is not None else None,
            "max_version": int(max_version) if max_version is not None else None,
        }
        for spec in specs:
            report["tables"][str(spec["name"])] = _table_report(
                conn, spec, now=now
            )
        if report["integrity"] != "ok":
            report["anomalies"].append("integrity_failed")
        if report["user_version"] != 1:
            report["warnings"].append("unexpected_user_version")
    finally:
        conn.close()
    report["anomalies"] = sorted(set(report["anomalies"]))
    report["warnings"] = sorted(set(report["warnings"]))
    return report


def _npz_item(path: Path) -> dict[str, Any]:
    try:
        import numpy as np
    except ImportError:
        return {"file": path.name, "error": "numpy unavailable"}

    item: dict[str, Any] = {
        "file": path.name,
        "size_bytes": path.stat().st_size,
        "mtime": path.stat().st_mtime,
    }
    try:
        resolved = safe_input_path(path, STATUS_READ_ROOTS, must_exist=True)
        payload = read_regular_bytes(resolved, STATUS_READ_ROOTS)
        with np.load(io.BytesIO(payload), allow_pickle=False) as data:
            item["keys"] = list(data.keys())
            if "vectors" in data:
                arr = data["vectors"]
                info: dict[str, Any] = {
                    "shape": list(arr.shape),
                    "dtype": str(arr.dtype),
                    "size": int(arr.size),
                }
                if arr.size == 0:
                    info["empty"] = True
                if np.issubdtype(arr.dtype, np.floating):
                    info["finite"] = bool(np.isfinite(arr).all())
                    info["nan"] = int(np.isnan(arr).sum())
                else:
                    info["finite"] = True
                    info["nan"] = 0
                item["vectors"] = info
    except Exception as exc:  # noqa: BLE001
        item["error"] = f"{type(exc).__name__}: {exc}"
    return item


def _safe_npz_files(directory: Path) -> tuple[list[Path], int]:
    """List *.npz regular files, skipping symlinks and non-regular entries."""
    try:
        candidates = sorted(
            directory.glob("*.npz"), key=lambda p: p.stat().st_mtime, reverse=True
        )
    except OSError:
        return [], 0
    kept: list[Path] = []
    skipped = 0
    for path in candidates:
        try:
            kept.append(safe_input_path(path, STATUS_READ_ROOTS, must_exist=True))
        except (OSError, UnsafePathError):
            skipped += 1
    return kept, skipped


def _activation_summary(
    act_dir: Path,
    live_act_dir: Path | None,
    *,
    items: int,
) -> dict[str, Any]:
    try:
        files, ignored_non_regular = _safe_npz_files(act_dir)
    except OSError as exc:
        return {
            "configured_exists": False,
            "status": "no_data",
            "reason": f"activation dir unavailable: {exc}",
            "count": 0,
            "empty": False,
            "ignored_non_regular": 0,
            "items": [],
        }
    if not act_dir.is_dir():
        return {
            "configured_exists": False,
            "status": "no_data",
            "reason": f"activation dir not found: {act_dir}",
            "count": 0,
            "empty": False,
            "ignored_non_regular": 0,
            "items": [],
        }
    count = len(files)
    summarized = [_npz_item(path) for path in files[: max(0, items)]]
    summary: dict[str, Any] = {
        "configured_exists": True,
        "status": "ok",
        "count": count,
        "empty": count == 0,
        "ignored_non_regular": ignored_non_regular,
        "newest": summarized[0] if summarized else None,
        "items": summarized,
        "live": None,
    }
    if live_act_dir is not None and live_act_dir != act_dir:
        try:
            live_files, live_ignored = _safe_npz_files(live_act_dir)
        except OSError:
            live_files, live_ignored = [], 0
        if live_files:
            summary["live"] = {
                "path": str(live_act_dir),
                "count": len(live_files),
                "ignored_non_regular": live_ignored,
                "newest": _npz_item(live_files[0]),
            }
            if count == 0:
                summary["note"] = (
                    "configured activation bank is empty; a live bank exists elsewhere"
                )
    return summary


def _steer_summary(path: Path) -> dict[str, Any]:
    try:
        resolved = safe_input_path(path, STATUS_READ_ROOTS, must_exist=False)
    except (OSError, UnsafePathError) as exc:
        return {
            "exists": True,
            "status": "path_rejected",
            "ok": False,
            "active": None,
            "source": "path_rejected",
            "error": f"{type(exc).__name__}: {exc}",
        }
    if not resolved.exists():
        return {
            "exists": False,
            "status": "no_data",
            "ok": True,
            "active": False,
            "source": "none",
        }
    if not resolved.is_file():
        return {
            "exists": True,
            "status": "invalid",
            "ok": False,
            "active": None,
            "source": "not_regular",
        }
    try:
        state = json.loads(read_regular_text(resolved, STATUS_READ_ROOTS))
    except (json.JSONDecodeError, OSError, UnicodeDecodeError) as exc:
        return {
            "exists": True,
            "status": "corrupt",
            "ok": False,
            "active": None,
            "source": "corrupt",
            "error": f"{type(exc).__name__}: {exc}",
        }
    if not isinstance(state, dict):
        return {
            "exists": True,
            "status": "invalid",
            "ok": False,
            "active": None,
            "source": "invalid",
        }
    active = bool(state.get("active", False))
    out: dict[str, Any] = {
        "exists": True,
        "status": "ok",
        "ok": True,
        "active": active,
        "source": "file",
        "keys": sorted(state),
    }
    try:
        encoded = json.dumps(state, ensure_ascii=False)
    except (TypeError, ValueError):
        encoded = ""
    if len(encoded) <= 16384:
        out["state"] = state
    return out


def build_status(
    *,
    gemelo_db: Path,
    machine_db: Path,
    act_dir: Path,
    steer_path: Path,
    live_act_dir: Path | None = None,
    now: float | None = None,
    thresholds: Thresholds | None = None,
) -> dict[str, Any]:
    """Build a read-only readiness report. Never writes to any input."""
    thresholds = thresholds or Thresholds()
    now = time.time() if now is None else float(now)
    gemelo = _db_report(
        gemelo_db, GEMELO_TABLES, now=now
    )
    machine = _db_report(
        machine_db, MACHINE_TABLES, now=now
    )
    activations = _activation_summary(
        act_dir,
        live_act_dir,
        items=thresholds.activation_items,
    )
    steer = _steer_summary(steer_path)

    reasons: list[str] = []
    warnings: list[str] = []

    def require_table(report: dict[str, Any], name: str) -> bool:
        table = report.get("tables", {}).get(name, {})
        if not table.get("exists"):
            reasons.append(f"missing_table:{name}")
            return False
        return True

    gemelo_ok = require_table(gemelo, "gemelo_snapshots") and require_table(
        gemelo, "shadow_telemetry"
    ) and require_table(gemelo, "kernel_ternary_sync")
    machine_ok = require_table(machine, "machine_ternary_state")
    if not gemelo.get("readable") or gemelo.get("integrity") != "ok":
        reasons.append("gemelo_db_unreadable_or_integrity")
    if not machine.get("readable") or machine.get("integrity") != "ok":
        reasons.append("machine_db_unreadable_or_integrity")

    sync = gemelo.get("tables", {}).get("kernel_ternary_sync", {})
    if sync.get("exists"):
        if sync.get("last_ok") != 1:
            reasons.append("kernel_sync_last_failed")
        if sync.get("historical_error_rows"):
            reasons.append("kernel_sync_historical_errors")
        if sync.get("read_seq_full_null") or sync.get("read_writes_full_null"):
            reasons.append("kernel_sync_seq_columns_full_null")

    for db_report, table_name, stale_key in (
        (gemelo, "gemelo_snapshots", "gemelo_snapshots_stale"),
        (gemelo, "shadow_telemetry", "shadow_telemetry_stale"),
        (machine, "machine_ternary_state", "machine_ternary_stale"),
    ):
        table = db_report.get("tables", {}).get(table_name, {})
        age = table.get("age_s")
        if table.get("exists") and age is not None:
            limit = (
                thresholds.machine_stale_s
                if table_name == "machine_ternary_state"
                else thresholds.gemelo_stale_s
            )
            if age > limit:
                reasons.append(stale_key)

    if steer.get("status") == "corrupt":
        reasons.append("steer_state_corrupt")

    activations_empty = bool(
        activations.get("configured_exists") and activations.get("empty")
    )
    live_count = int((activations.get("live") or {}).get("count", 0))
    if activations_empty:
        if live_count:
            reasons.append("activation_bank_empty_but_live_bank_present")
        else:
            warnings.append("activation_bank_empty")

    standby = False
    snapshot = gemelo.get("tables", {}).get("gemelo_snapshots", {})
    last_status = (snapshot.get("last") or {}).get("status")
    if isinstance(last_status, str) and (
        "standby" in last_status.lower() or "observer" in last_status.lower()
    ):
        standby = True
        if not reasons:
            warnings.append("observer_standby")

    machine_table = machine.get("tables", {}).get("machine_ternary_state", {})
    if int(machine_table.get("negative_health_rows") or 0) > 0:
        warnings.append("machine_negative_health_rows")
    last_machine = (machine_table.get("last") or {}).get("health")
    if last_machine is not None and int(last_machine) < 0:
        warnings.append("machine_negative_health_last")

    if not gemelo_ok:
        # Missing required gemelo tables is a schema/availability error, not a warning.
        if "missing_table:gemelo_snapshots" not in reasons:
            reasons.append("gemelo_schema_incomplete")
    if not machine_ok:
        if "missing_table:machine_ternary_state" not in reasons:
            reasons.append("machine_schema_incomplete")

    if not gemelo.get("readable") or not machine.get("readable"):
        overall = "error"
    elif reasons:
        overall = "degraded"
    elif standby:
        overall = "standby"
    else:
        overall = "ready"

    for db_report in (gemelo, machine):
        for table_report in db_report.get("tables", {}).values():
            for warning in table_report.get("warnings", []):
                if warning not in warnings:
                    warnings.append(warning)

    return {
        "schema": SCHEMA,
        "ok": overall in ("ready", "standby"),
        "readiness": overall,
        "reasons": reasons,
        "warnings": warnings,
        "checked_at": datetime.fromtimestamp(now, UTC).isoformat(),
        "now": now,
        "gemelo_db": gemelo,
        "machine_db": machine,
        "activations": activations,
        "steer": steer,
        "machine_last": (machine.get("tables", {}).get("machine_ternary_state") or {}).get(
            "last"
        ),
        "flags": {
            "observer_standby": standby,
            "activation_bank_empty": activations_empty,
            "live_bank_present": live_count > 0,
        },
        "notes": [
            "Read-only: databases opened with mode=ro + query_only=ON; no kernel/steer writes.",
            "Historical kernel errors and full-NULL read_seq/read_writes are reported even when the last row is ok.",
            "machine_threshold_provenance_missing is a structural warning: stored rows do not record the thresholds used.",
        ],
    }