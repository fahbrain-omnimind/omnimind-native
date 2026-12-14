# SPDX-License-Identifier: Apache-2.0
"""Lightweight Python client for OmniMind's SQLite WAL cross-daemon bus (`bus.sqlite`)."""

from __future__ import annotations

import json
import os
import sqlite3
import time
from pathlib import Path
from typing import Any


def resolve_bus_db_path(run_root: Path | None = None) -> Path:
    env_bus = os.getenv("OMNIMIND_BUS_DB")
    if env_bus:
        return Path(env_bus).expanduser()
    root = (
        Path(run_root).expanduser()
        if run_root is not None
        else Path(
            os.getenv("OMNIMIND_RUN_ROOT")
            or str(Path.home() / ".local" / "share" / "omnimind" / "run")
        ).expanduser()
    )
    return root / "bus" / "bus.sqlite"


def _ensure_bus_schema(conn: sqlite3.Connection) -> None:
    conn.execute("PRAGMA journal_mode = WAL")
    conn.execute("PRAGMA synchronous = NORMAL")
    conn.execute("PRAGMA busy_timeout = 3000")
    conn.execute(
        """
        CREATE TABLE IF NOT EXISTS bus_events (
            seq INTEGER PRIMARY KEY AUTOINCREMENT,
            ts REAL NOT NULL,
            topic TEXT NOT NULL,
            origin TEXT NOT NULL,
            msg_type TEXT NOT NULL,
            payload TEXT NOT NULL,
            correlation_id TEXT,
            created_at REAL NOT NULL
        )
        """
    )
    conn.execute("CREATE INDEX IF NOT EXISTS ix_bus_topic_seq ON bus_events(topic, seq)")
    conn.execute("CREATE INDEX IF NOT EXISTS ix_bus_origin_seq ON bus_events(origin, seq)")
    conn.execute("CREATE INDEX IF NOT EXISTS ix_bus_ts ON bus_events(ts)")
    conn.execute(
        """
        CREATE TABLE IF NOT EXISTS bus_acks (
            seq INTEGER NOT NULL,
            daemon TEXT NOT NULL,
            acked_at REAL NOT NULL,
            PRIMARY KEY(seq, daemon)
        )
        """
    )
    conn.execute(
        """
        CREATE TABLE IF NOT EXISTS bus_cursors (
            daemon TEXT PRIMARY KEY,
            last_seq INTEGER NOT NULL,
            updated_at REAL NOT NULL
        )
        """
    )


def publish_bus_event(
    *,
    topic: str,
    origin: str,
    msg_type: str,
    payload: dict[str, Any],
    correlation_id: str | None = None,
    run_root: Path | None = None,
    bus_db: Path | None = None,
) -> int | None:
    """Publish an event to `bus.sqlite` (fail-open, returns seq or None)."""
    db_path = bus_db or resolve_bus_db_path(run_root)
    try:
        db_path.parent.mkdir(parents=True, exist_ok=True)
        now = time.time()
        conn = sqlite3.connect(str(db_path), timeout=3.0)
        try:
            _ensure_bus_schema(conn)
            cur = conn.execute(
                """
                INSERT INTO bus_events (ts, topic, origin, msg_type, payload, correlation_id, created_at)
                VALUES (?, ?, ?, ?, ?, ?, ?)
                """,
                (
                    now,
                    topic,
                    origin,
                    msg_type,
                    json.dumps(payload, default=str),
                    correlation_id,
                    now,
                ),
            )
            conn.commit()
            return int(cur.lastrowid) if cur.lastrowid is not None else None
        finally:
            conn.close()
    except (OSError, sqlite3.Error):
        return None
