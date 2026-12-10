"""Tests for read-only Erika activity/readiness status and NPZ endpoints."""
from __future__ import annotations

import json
import sqlite3
import time
from pathlib import Path

import numpy as np
import pytest
from fastapi.testclient import TestClient

from server import erika_server as srv


class _LoopbackPeerASGI:
    def __init__(self, app):
        self.app = app

    async def __call__(self, scope, receive, send):
        scope = dict(scope)
        scope["client"] = ("127.0.0.1", 12345)
        await self.app(scope, receive, send)


def _client() -> TestClient:
    return TestClient(_LoopbackPeerASGI(srv.app), base_url="http://127.0.0.1")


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
"""


def configure(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    (tmp_path / "data/monitor").mkdir(parents=True, exist_ok=True)
    (tmp_path / "runtime_config").mkdir(parents=True, exist_ok=True)
    monkeypatch.setattr(srv, "ROOT", tmp_path)
    monkeypatch.setattr(
        srv,
        "DB_PATH",
        tmp_path / "data/monitor/sovereign_gemelo_runtime.sqlite",
    )
    monkeypatch.setattr(
        srv,
        "MACHINE_DB",
        tmp_path / "data/monitor/machine_ternary.sqlite",
    )
    monkeypatch.setattr(
        srv,
        "ACT_DIR",
        tmp_path / "data/monitor/activation_vectors",
    )
    monkeypatch.delenv("OMNI_ERIKA_API_TOKEN", raising=False)
    monkeypatch.delenv("OMNI_ERIKA_API_TOKEN_FILE", raising=False)
    monkeypatch.delenv("OMNI_ERIKA_REQUIRE_AUTH", raising=False)
    monkeypatch.delenv("OMNI_ERIKA_ALLOW_INSECURE_NO_AUTH", raising=False)
    monkeypatch.setenv(
        "OMNI_ACT_VEC_LIVE_DIR",
        str(tmp_path / "no-live-vectors"),
    )


def _install_banks(
    root: Path,
    *,
    snapshot_status: str = "sovereign_soma_active",
    snapshot_count: int = 2,
    sync_history_error: bool = False,
    sync_seq: bool = True,
    machine_health: int = 1,
    activations: bool = True,
    steer: str = "valid",
    live_count: int = 0,
) -> tuple[Path, Path, Path, Path, Path]:
    now = time.time()
    gemelo = root / "data/monitor/sovereign_gemelo_runtime.sqlite"
    machine_db = root / "data/monitor/machine_ternary.sqlite"
    act_dir = root / "data/monitor/activation_vectors"
    live_dir = root / "live_vectors"
    steer_path = root / "runtime_config/steer_state.json"
    steer_path.parent.mkdir(parents=True, exist_ok=True)
    act_dir.mkdir(parents=True, exist_ok=True)
    live_dir.mkdir(parents=True, exist_ok=True)

    conn = sqlite3.connect(gemelo)
    try:
        conn.executescript(GEMELO_SCHEMA)
        snapshot_rows = []
        for index in range(snapshot_count):
            pressure = "nominal" if index % 2 == 0 else "low"
            bootstrap = "observer_mode" if index % 2 == 0 else "live"
            snapshot_rows.append(
                (
                    now - 60 * (snapshot_count - index),
                    index + 1,
                    index + 1,
                    "test",
                    "test",
                    snapshot_status,
                    pressure,
                    bootstrap,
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
                now - 60 * (snapshot_count - index),
                index + 1,
                "Micro",
                "WAIT_FOR_INPUT",
                json.dumps([1, 0, -1]),
                index % 4,
                "-",
                index - 1,
            )
            for index in range(snapshot_count)
        ]
        conn.executemany(
            "INSERT INTO shadow_telemetry "
            "(ts_utc, cycle, cycle_type, action, trits_json, syndrome_7, "
            "kleene_gate, kernel_tryte_val) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            shadow_rows,
        )
        sync_rows = []
        if sync_history_error:
            sync_rows.append(
                (now - 3600, 1, "simulated", 5, None, None, None, 0, 0, "old read failure")
            )
        else:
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
        if sync_seq:
            read_seq, read_writes = 8, 9
        else:
            read_seq, read_writes = None, None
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
        conn.commit()
    finally:
        conn.close()

    machine_rows = [
        (
            now - 120,
            "tier2_l4",
            0 if index % 2 == 0 else machine_health,
            json.dumps({"cpu": 0}),
            json.dumps({"test": True}),
        )
        for index in range(2)
    ]
    conn = sqlite3.connect(machine_db)
    try:
        conn.executescript(MACHINE_SCHEMA)
        conn.executemany(
            "INSERT INTO machine_ternary_state "
            "(ts, machine_tier, health, axes_json, payload_json) "
            "VALUES (?, ?, ?, ?, ?)",
            machine_rows,
        )
        conn.commit()
    finally:
        conn.close()

    if activations:
        np.savez(
            act_dir / "ready.npz",
            vectors=np.zeros((2, 4), dtype=np.float16),
            model="test",
            ts=now,
            task="test",
        )
    for index in range(live_count):
        np.savez(
            live_dir / f"live_{index}.npz",
            vectors=np.zeros((3, 8), dtype=np.float16),
            model="live",
            ts=now,
            task="live",
        )

    if steer == "valid":
        steer_path.write_text(
            json.dumps({"active": True, "mode": "test"}),
            encoding="utf-8",
        )
    elif steer == "corrupt":
        steer_path.write_text("{not json", encoding="utf-8")
    return gemelo, machine_db, act_dir, live_dir, steer_path


def _hashes(*paths: Path) -> dict[str, str]:
    import hashlib

    out: dict[str, str] = {}
    for path in paths:
        if not path.exists():
            continue
        digest = hashlib.sha256()
        with path.open("rb") as handle:
            for chunk in iter(lambda: handle.read(1024 * 1024), b""):
                digest.update(chunk)
        out[str(path)] = digest.hexdigest()
    return out


def _machine_count(path: Path) -> int:
    conn = sqlite3.connect(f"file:{path}?mode=ro", uri=True)
    try:
        return int(
            conn.execute("SELECT COUNT(*) FROM machine_ternary_state").fetchone()[0]
        )
    finally:
        conn.close()


def test_erika_status_ready_clean_banks_and_no_writes(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    configure(tmp_path, monkeypatch)
    _gemelo, _machine_db, _act_dir, _live_dir, _steer_path = _install_banks(tmp_path)
    monkeypatch.setenv("OMNI_ACT_VEC_LIVE_DIR", str(tmp_path / "no-live-vectors"))
    before = _hashes(
        _gemelo,
        _machine_db,
        Path(str(_gemelo) + "-wal"),
        Path(str(_machine_db) + "-wal"),
    )
    response = _client().get("/erika/status")
    after = _hashes(
        _gemelo,
        _machine_db,
        Path(str(_gemelo) + "-wal"),
        Path(str(_machine_db) + "-wal"),
    )
    assert response.status_code == 200
    body = response.json()
    assert body["readiness"] == "ready"
    assert body["ok"] is True
    assert body["reasons"] == []
    assert "machine_threshold_provenance_missing" in body["warnings"]
    assert body["gemelo_db"]["tables"]["kernel_ternary_sync"]["count"] == 2
    assert body["activations"]["count"] == 1
    assert body["activations"]["empty"] is False
    assert body["steer"]["active"] is True
    assert before == after


def test_erika_status_degraded_historical_kernel_errors_and_null_seq(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    configure(tmp_path, monkeypatch)
    _install_banks(tmp_path, sync_history_error=True, sync_seq=False)
    body = _client().get("/erika/status").json()
    assert body["readiness"] == "degraded"
    assert "kernel_sync_historical_errors" in body["reasons"]
    assert "kernel_sync_seq_columns_full_null" in body["reasons"]


def test_erika_status_standby_when_healthy_but_observer(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    configure(tmp_path, monkeypatch)
    _install_banks(tmp_path, snapshot_status="observer_standby", snapshot_count=1)
    body = _client().get("/erika/status").json()
    assert body["readiness"] == "standby"
    assert body["ok"] is True
    assert body["reasons"] == []
    assert body["flags"]["observer_standby"] is True
    assert "observer_standby" in body["warnings"]


def test_erika_status_error_when_banks_missing(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    configure(tmp_path, monkeypatch)
    body = _client().get("/erika/status").json()
    assert body["readiness"] == "error"
    assert body["ok"] is False
    assert "gemelo_db_unreadable_or_integrity" in body["reasons"]
    assert "machine_db_unreadable_or_integrity" in body["reasons"]


def test_erika_status_degraded_on_corrupt_steer(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    configure(tmp_path, monkeypatch)
    _install_banks(tmp_path, steer="corrupt")
    body = _client().get("/erika/status").json()
    assert body["readiness"] == "degraded"
    assert "steer_state_corrupt" in body["reasons"]
    steer = _client().get("/erika/steer/status").json()
    assert steer["ok"] is False
    assert steer["source"] == "corrupt"
    assert steer["active"] is None


def test_erika_status_degraded_when_configured_bank_empty_but_live_present(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    configure(tmp_path, monkeypatch)
    _install_banks(tmp_path, activations=False, live_count=1)
    monkeypatch.setenv("OMNI_ACT_VEC_LIVE_DIR", str(tmp_path / "live_vectors"))
    body = _client().get("/erika/status").json()
    assert body["readiness"] == "degraded"
    assert "activation_bank_empty_but_live_bank_present" in body["reasons"]
    assert body["activations"]["empty"] is True
    assert body["activations"]["live"]["count"] == 1


def test_erika_affect_motor_and_vectors_with_npz(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    configure(tmp_path, monkeypatch)
    _install_banks(tmp_path)
    npz_path = tmp_path / "data/monitor/activation_vectors/ready.npz"
    client = _client()
    affect = client.get("/erika/affect")
    assert affect.status_code == 200
    affect_body = affect.json()
    assert affect_body["status"] == "ok"
    assert affect_body["layers"] == 2
    assert affect_body["hidden"] == 4

    motor = client.get("/erika/motor")
    assert motor.status_code == 200
    motor_body = motor.json()
    assert motor_body["status"] == "ok"
    assert motor_body["layers"] == 2

    activations = client.get("/erika/activations?vectors=true")
    assert activations.status_code == 200
    items = activations.json()["items"]
    assert len(items) == 1
    assert items[0]["vectors"]["shape"] == [2, 4]
    assert items[0]["mtime"] == pytest.approx(npz_path.stat().st_mtime)


def test_erika_activations_empty_vs_missing(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    configure(tmp_path, monkeypatch)
    act_dir = tmp_path / "data/monitor/activation_vectors"
    act_dir.mkdir(parents=True, exist_ok=True)
    empty = _client().get("/erika/activations").json()
    assert empty["status"] == "ok"
    assert empty["count"] == 0
    assert empty.get("empty") is True

    act_dir.rmdir()
    missing = _client().get("/erika/activations")
    assert missing.status_code == 200
    assert missing.json()["status"] == "no_data"


def test_machine_state_and_persist_false_do_not_write(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    configure(tmp_path, monkeypatch)
    _install_banks(tmp_path)
    client = _client()
    before = _machine_count(tmp_path / "data/monitor/machine_ternary.sqlite")

    state = client.get("/machine/state")
    assert state.status_code == 200
    assert len(state.json()["history"]) == 2
    assert _machine_count(tmp_path / "data/monitor/machine_ternary.sqlite") == before

    read_only = client.get("/machine/ternary?persist=false")
    assert read_only.status_code == 200
    assert _machine_count(tmp_path / "data/monitor/machine_ternary.sqlite") == before

    client.get("/machine/ternary")
    assert _machine_count(tmp_path / "data/monitor/machine_ternary.sqlite") == before + 1