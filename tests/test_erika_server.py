"""Tests for the Erika control server (no GPU/kernel required)."""

from __future__ import annotations

import asyncio
import json
import os
import sqlite3
import tarfile
from pathlib import Path

import pytest
from fastapi import HTTPException
from fastapi.testclient import TestClient

from server import erika_server as srv
from server import machine_ternary as mt


class _LoopbackPeerASGI:
    """ASGI wrapper that presents a loopback peer to the auth middleware.

    TestClient otherwise reports the synthetic peer "testclient" (non-loopback),
    which must not silently disable the fail-closed path in tests.
    """

    def __init__(self, app):
        self.app = app

    async def __call__(self, scope, receive, send):
        scope = dict(scope)
        scope["client"] = ("127.0.0.1", 12345)
        await self.app(scope, receive, send)


def _client() -> TestClient:
    # Simulate a local client (the auth middleware keys off the peer, not the
    # bind address) while keeping the loopback ASGI server address.
    return TestClient(_LoopbackPeerASGI(srv.app), base_url="http://127.0.0.1")


class _DummyApp:
    async def __call__(self, scope, receive, send) -> None:
        await send({"type": "http.response.start", "status": 200, "headers": []})
        await send({"type": "http.response.body", "body": b"ok"})


def _middleware_status(middleware, scope) -> int:
    async def _run() -> int:
        messages = []

        async def send(message):
            messages.append(message)

        await middleware(scope, None, send)
        return messages[0]["status"]

    return asyncio.run(_run())


def write_fixtures(root: Path) -> None:
    (root / "data/consciousness").mkdir(parents=True, exist_ok=True)
    (root / "runtime_config").mkdir(parents=True, exist_ok=True)
    (root / "data/monitor").mkdir(parents=True, exist_ok=True)
    import datetime

    ts = datetime.datetime.now(datetime.timezone.utc).isoformat()
    (root / "data/current_sovereign_state.json").write_text(
        json.dumps(
            {
                "timestamp": ts,
                "writer_source": "sovereign_primary",
                "phi": 12.4,
                "psi": 1.1,
                "sigma": 0.92,
                "epsilon": 0.31,
                "maat": 0.77,
            }
        )
    )
    (root / "data/consciousness/dodecatiad_live.json").write_text(
        json.dumps(
            {
                "canonical_source": "sovereign_primary",
                "writers": {},
                "houses": {"phi": 12.4, "psi": 1.1, "sigma": 0.92, "epsilon": 0.31, "maat": 0.77},
                "frameworks": {"phi_iit_normalized": 0.5, "phi_iit_nats": 7.5},
            }
        )
    )
    (root / "runtime_config/kernel_basal_pulse_latest.json").write_text(
        json.dumps({"runtime_summary": {"pressure_level": "low", "swap_used_percent": 0.5}})
    )


def configure(tmp_path: Path, monkeypatch) -> None:
    write_fixtures(tmp_path)
    (tmp_path / "proc").mkdir(parents=True, exist_ok=True)
    monkeypatch.setattr(srv, "ROOT", tmp_path)
    monkeypatch.setattr(
        srv,
        "DAEMON_BIN",
        Path(os.getenv("OMNI_TEST_DAEMON_BIN", "target/debug/omnimind-gemelo-daemon")),
    )
    monkeypatch.setattr(srv, "DB_PATH", tmp_path / "data/monitor/sovereign_gemelo_runtime.sqlite")
    monkeypatch.setattr(srv, "MACHINE_DB", tmp_path / "data/monitor/machine_ternary.sqlite")
    monkeypatch.setattr(srv, "KERNEL_WRITE", tmp_path / "proc/ternary")
    monkeypatch.setattr(srv, "KERNEL_READ", tmp_path / "proc/ternary_state")
    monkeypatch.setattr(srv, "ACT_DIR", tmp_path / "data/monitor/activation_vectors")
    monkeypatch.setattr(srv, "UPSTREAM", "")
    monkeypatch.setenv("OMNI_GEMELO_SHM", str(tmp_path / "nsh.bin"))
    monkeypatch.setenv("OMNIMIND_KERNEL_TERNARY_ECHO", "0")
    # Existing tests exercise the default safe mode: loopback, no token.
    # Dedicated auth tests opt in explicitly below.
    monkeypatch.delenv("OMNI_ERIKA_API_TOKEN", raising=False)
    monkeypatch.delenv("OMNI_ERIKA_API_TOKEN_FILE", raising=False)
    monkeypatch.delenv("OMNI_ERIKA_REQUIRE_AUTH", raising=False)
    monkeypatch.delenv("OMNI_ERIKA_ALLOW_INSECURE_NO_AUTH", raising=False)


def test_machine_ternary_bands_and_kleene() -> None:
    assert mt.band_trit(0.1, 0.7, 0.9) == mt.POS
    assert mt.band_trit(0.8, 0.7, 0.9) == mt.ZERO
    assert mt.band_trit(0.95, 0.7, 0.9) == mt.NEG
    assert mt.kleene_min(mt.NEG, mt.POS) == mt.NEG
    assert mt.kleene_min(mt.ZERO, mt.POS) == mt.ZERO
    assert mt.kleene_min_all([mt.POS, mt.ZERO, mt.NEG]) == mt.NEG
    assert mt.tier_for_vram(24.0) == "tier2_l4"
    assert mt.tier_for_vram(80.0) == "tier3_datacenter"


def test_machine_ternary_evaluates_with_fake_telemetry(monkeypatch, tmp_path: Path) -> None:
    monkeypatch.setattr(
        mt,
        "read_cpu",
        lambda: {"model": "test", "cores": 12, "threads": 12, "load1": 0.2,
                 "load5": 0.2, "load15": 0.2, "load_per_core": 0.2},
    )
    monkeypatch.setattr(
        mt,
        "read_mem",
        lambda: {"total_gb": 64.0, "available_gb": 32.0},
    )
    monkeypatch.setattr(
        mt,
        "read_gpu",
        lambda: {
            "name": "NVIDIA L4",
            "vram_total_gb": 22.5,
            "vram_used_gb": 20.0,
            "temp_c": 70.0,
            "power_w": 60.0,
        },
    )
    state = mt.evaluate(tmp_path / "machine.sqlite")
    assert state["machine_tier"] == "tier2_l4"
    # 20/22.5 = 0.889 is between warn 0.85 and crit 0.95 -> ZERO
    assert state["axes"]["vram"] == mt.ZERO
    assert state["health"] in (mt.ZERO, mt.NEG)
    assert tmp_path.joinpath("machine.sqlite").exists()


def test_machine_no_gpu_excludes_vram_and_thermal_power(monkeypatch, tmp_path: Path) -> None:
    monkeypatch.setattr(
        mt,
        "read_cpu",
        lambda: {"model": "test", "cores": 12, "threads": 12, "load1": 0.2,
                 "load5": 0.2, "load15": 0.2, "load_per_core": 0.2},
    )
    monkeypatch.setattr(mt, "read_mem", lambda: {"total_gb": 64.0, "available_gb": 32.0})
    monkeypatch.setattr(mt, "read_gpu", lambda: None)
    state = mt.evaluate(tmp_path / "machine.sqlite")
    assert "vram" not in state["axes"]
    assert "thermal" not in state["axes"]
    assert "power" not in state["axes"]
    assert state["machine_tier"] == "cpu"
    assert state["health"] == mt.POS


def test_machine_missing_metric_is_unknown_not_positive(monkeypatch, tmp_path: Path) -> None:
    monkeypatch.setattr(
        mt,
        "read_cpu",
        lambda: {"model": "test", "cores": 12, "threads": 12, "load1": 0.2,
                 "load5": 0.2, "load15": 0.2, "load_per_core": 0.2},
    )
    monkeypatch.setattr(mt, "read_mem", lambda: {"total_gb": 64.0, "available_gb": 32.0})
    monkeypatch.setattr(
        mt,
        "read_gpu",
        lambda: {
            "name": "NVIDIA L4",
            "vram_total_gb": None,
            "vram_used_gb": None,
            "temp_c": 70.0,
            "power_w": 60.0,
        },
    )
    state = mt.evaluate(tmp_path / "machine2.sqlite")
    assert state["axes"]["vram"] == mt.ZERO  # unknown, not POS
    assert state["health"] == mt.ZERO


def test_kernel_write_read_ok_and_mismatch(tmp_path: Path, monkeypatch) -> None:
    configure(tmp_path, monkeypatch)
    write = tmp_path / "proc/ternary"
    read = tmp_path / "proc/ternary_state"
    write.parent.mkdir(parents=True, exist_ok=True)
    read.write_text(json.dumps({"tryte_6_value": 123, "seq": 1, "writes": 1}))

    client = _client()
    ok = client.post("/kernel/ternary/write", json={"value": 123}).json()
    assert ok["ok"] is True
    assert ok["sent"] == 123
    assert ok["read"] == 123
    assert write.read_text() == "123\n"

    read.write_text(json.dumps({"tryte_6_value": 122, "seq": 2, "writes": 2}))
    bad = client.post("/kernel/ternary/write", json={"value": 123}).json()
    assert bad["ok"] is False
    assert "mismatch" in (bad["error"] or "")


def test_kernel_write_trits() -> None:
    assert srv._value_to_trits(280) == [1, 0, 1, 1, 0, 1]
    assert srv._trits_to_value([1, 0, 1, 1, 0, 1]) == 280
    assert srv._value_to_trits(-1) == [-1, 0, 0, 0, 0, 0]
    assert srv._trits_to_value([-1, 0, 0, 0, 0, 0]) == -1


def test_daemon_tick_kernel_bridge_end_to_end(tmp_path: Path, monkeypatch) -> None:
    if not Path(os.getenv("OMNI_TEST_DAEMON_BIN", "target/debug/omnimind-gemelo-daemon")).exists():
        pytest.skip("daemon binary not built (cargo build -p omnimind-shadow --bin omnimind-gemelo-daemon)")
    configure(tmp_path, monkeypatch)
    client = _client()

    # 1) tick with bridge disabled to seed shadow_telemetry and learn the tryte.
    first = client.post("/daemon/tick", json={"bridge": False})
    assert first.status_code == 200, first.text
    first_body = first.json()
    assert first_body["exit_code"] == 0

    conn = sqlite3.connect(srv.DB_PATH)
    sent = conn.execute(
        "SELECT kernel_tryte_val FROM shadow_telemetry ORDER BY id DESC LIMIT 1"
    ).fetchone()[0]
    conn.close()
    assert sent is not None

    # 2) point the shim readback at the sent value, then tick with bridge on.
    #    The shadow value can drift by a trit between ticks; retry until the
    #    readback converges (bounded, so a genuinely broken bridge fails).
    final = None
    for attempt in range(4):
        srv.KERNEL_READ.write_text(
            json.dumps({"tryte_6_value": sent, "seq": attempt + 1, "writes": attempt + 1})
        )
        final = client.post("/daemon/tick", json={"bridge": True})
        body = final.json()
        sync = body.get("kernel_sync")
        if sync and sync.get("ok") == 1:
            break
        # update sent to the value the daemon just wrote and try again
        conn = sqlite3.connect(srv.DB_PATH)
        row = conn.execute(
            "SELECT sent_value FROM kernel_ternary_sync ORDER BY id DESC LIMIT 1"
        ).fetchone()
        conn.close()
        if row is None:
            break
        sent = row[0]

    assert final is not None
    body = final.json()
    assert body["ok"] is True, body
    assert body["kernel_sync"] is not None
    assert body["kernel_sync"]["ok"] == 1
    assert body["kernel_sync"]["sent_value"] == body["kernel_sync"]["read_value"]


def test_daemon_tick_simulated_echo(tmp_path: Path, monkeypatch) -> None:
    if not Path(os.getenv("OMNI_TEST_DAEMON_BIN", "target/debug/omnimind-gemelo-daemon")).exists():
        pytest.skip("daemon binary not built")
    configure(tmp_path, monkeypatch)
    monkeypatch.setenv("OMNIMIND_KERNEL_TERNARY_ECHO", "1")
    srv.KERNEL_READ.unlink(missing_ok=True)
    client = _client()
    assert client.post("/daemon/tick", json={"bridge": False}).status_code == 200
    body = client.post("/daemon/tick", json={"bridge": True}).json()
    assert body["ok"] is True, body
    assert body["kernel_sync"] is not None
    assert body["kernel_sync"]["ok"] == 1
    assert body["kernel_sync"]["sent_value"] == body["kernel_sync"]["read_value"]


def test_kernel_write_simulated_echo(tmp_path: Path, monkeypatch) -> None:
    configure(tmp_path, monkeypatch)
    monkeypatch.setenv("OMNIMIND_KERNEL_TERNARY_ECHO", "1")
    client = _client()
    resp = client.post("/kernel/ternary/write", json={"value": 280})
    assert resp.status_code == 200
    body = resp.json()
    assert body["ok"] is True, body
    assert body["mode"] == "simulated"
    assert body["read"] == 280
    assert srv.KERNEL_READ.exists()
    read = client.get("/kernel/ternary")
    assert read.status_code == 200
    state = read.json()["state"]
    assert state["tryte_6_value"] == 280
    assert state["simulated"] is True


def test_daemon_tick_simulated_writes_readback_file(tmp_path: Path, monkeypatch) -> None:
    if not Path(os.getenv("OMNI_TEST_DAEMON_BIN", "target/debug/omnimind-gemelo-daemon")).exists():
        pytest.skip("daemon binary not built")
    configure(tmp_path, monkeypatch)
    monkeypatch.setenv("OMNIMIND_KERNEL_TERNARY_ECHO", "1")
    srv.KERNEL_READ.unlink(missing_ok=True)
    client = _client()
    assert client.post("/daemon/tick", json={"bridge": False}).status_code == 200
    body = client.post("/daemon/tick", json={"bridge": True}).json()
    assert body["ok"] is True, body
    assert srv.KERNEL_READ.exists()
    state = json.loads(srv.KERNEL_READ.read_text())
    assert state["tryte_6_value"] == body["kernel_sync"]["sent_value"]
    assert state["simulated"] is True


def test_production_state_reports_rows(tmp_path: Path, monkeypatch) -> None:
    if not Path(os.getenv("OMNI_TEST_DAEMON_BIN", "target/debug/omnimind-gemelo-daemon")).exists():
        pytest.skip("daemon binary not built")
    configure(tmp_path, monkeypatch)
    client = _client()
    client.post("/daemon/tick", json={"bridge": False})
    state = client.get("/production/state").json()
    assert state["counts"]["shadow_telemetry"] >= 1
    assert state["counts"]["gemelo_snapshots"] >= 1
    assert state["last_shadow"], "last_shadow should include the persisted row"
    assert "ts_utc" in state["last_shadow"][0]
    assert "recorded_at" not in state["last_shadow"][0]
    assert "machine" in state and "machine_history" in state


def test_machine_db_has_user_version_and_index(tmp_path: Path, monkeypatch) -> None:
    configure(tmp_path, monkeypatch)
    client = _client()
    assert client.get("/machine/ternary").status_code == 200
    conn = sqlite3.connect(srv.MACHINE_DB)
    try:
        version = conn.execute("PRAGMA user_version").fetchone()[0]
        indexes = {
            row[0]
            for row in conn.execute(
                "SELECT name FROM sqlite_master WHERE type='index'"
            )
        }
        migrations = conn.execute(
            "SELECT version, name FROM _migrations ORDER BY version"
        ).fetchall()
    finally:
        conn.close()
    assert version == 1
    assert "idx_machine_ternary_state_ts" in indexes
    assert (1, "baseline_machine_ternary_state") in migrations


def test_kernel_write_rejects_out_of_range(tmp_path: Path, monkeypatch) -> None:
    configure(tmp_path, monkeypatch)
    client = _client()
    for payload in ({"value": 1000}, {"value": 1000, "as_trits": True}, {"value": -1000, "as_trits": True}):
        resp = client.post("/kernel/ternary/write", json=payload)
        assert resp.status_code == 422, resp.text


def test_v1_models_is_model_agnostic() -> None:
    client = _client()
    data = client.get("/v1/models").json()["data"][0]
    assert data["id"] == srv.MODEL_ID
    assert "gemma" not in data["id"].lower()
    assert data["capabilities"]["kernel_ternary_bridge"] is True


def test_chat_completions_without_upstream_is_actionable() -> None:
    client = _client()
    resp = client.post(
        "/v1/chat/completions",
        json={"model": srv.MODEL_ID, "messages": [{"role": "user", "content": "oi"}]},
    )
    assert resp.status_code == 502
    assert "ERIKA_UPSTREAM_URL" in resp.json()["detail"]


def test_knowledge_search_local_endpoint(tmp_path: Path, monkeypatch) -> None:
    configure(tmp_path, monkeypatch)
    docs = tmp_path / "docs"
    docs.mkdir()
    (docs / "note.md").write_text("psi e sigma\n", encoding="utf-8")
    with tarfile.open(tmp_path / "docs.tar.gz", "w:gz") as tf:
        tf.add(docs / "note.md", arcname="notes/note.md")
    db = tmp_path / "test.sqlite"
    con = sqlite3.connect(db)
    con.execute("CREATE TABLE notes(id INTEGER PRIMARY KEY, text TEXT)")
    con.execute("INSERT INTO notes(text) VALUES ('psi sigma repression')")
    con.commit()
    con.close()

    client = _client()
    resp = client.post(
        "/knowledge/search",
        json={
            "query": "psi sigma",
            "mode": "local",
            "roots": [str(docs)],
            "archives": [str(tmp_path / "docs.tar.gz")],
            "dbs": [str(db)],
            "k": 5,
        },
    )
    assert resp.status_code == 200, resp.text
    body = resp.json()
    assert body["read_only"] is True
    assert body["mode"] == "local"
    assert body["lanes"]["local_text"]["hit_count"] >= 1
    assert body["lanes"]["local_archive"]["hit_count"] >= 1
    assert body["lanes"]["local_sqlite"]["hit_count"] >= 1

    assert client.post(
        "/knowledge/search", json={"query": "psi", "mode": "local", "roots": [str(tmp_path / "missing")]}
    ).status_code == 400
    assert client.post("/knowledge/search", json={"query": "  ", "mode": "local"}).status_code == 400
    assert client.post("/knowledge/search", json={"query": "psi", "mode": "hf"}).status_code == 400


def test_knowledge_catalog_schema_cross_with_mocks(monkeypatch, tmp_path: Path) -> None:
    configure(tmp_path, monkeypatch)
    from knowledge import cross as knowledge_cross
    from knowledge import hf as knowledge_hf

    monkeypatch.setattr(
        knowledge_hf,
        "catalog",
        lambda **kwargs: {
            "author": "fabricioslv",
            "total": 1,
            "datasets": [{"id": "org/ds", "private": False}],
            "truncated": False,
        },
    )
    monkeypatch.setattr(
        knowledge_hf,
        "schema",
        lambda **kwargs: {"repo": "org/ds", "revision": "main", "file": "a.parquet", "columns": []},
    )
    monkeypatch.setattr(
        knowledge_cross,
        "cross_search",
        lambda query, **kwargs: {"query": query, "hits": [], "hit_count": 0, "sources": {}},
    )

    client = _client()
    catalog = client.get("/knowledge/catalog").json()
    assert catalog["read_only"] is True and catalog["mode"] == "catalog"
    assert catalog["total"] == 1

    schema = client.get("/knowledge/schema", params={"repo": "org/ds"}).json()
    assert schema["read_only"] is True and schema["mode"] == "schema"
    assert schema["repo"] == "org/ds"

    cross = client.post("/knowledge/cross", json={"query": "q", "repos": ["org/ds"]}).json()
    assert cross["read_only"] is True and cross["mode"] == "cross"
    assert cross["hit_count"] == 0


def test_knowledge_hf_endpoint_with_mock(monkeypatch) -> None:
    from knowledge import hf as knowledge_hf

    monkeypatch.setattr(
        knowledge_hf,
        "search_dataset",
        lambda repo, query, k=5, **kwargs: {
            "repo": repo,
            "hits": [
                {
                    "_file": "part.parquet",
                    "_row": 0,
                    "_score": 2,
                    "text": "psi sigma",
                    "url": "https://huggingface.co/datasets/org/ds/resolve/main/part.parquet",
                }
            ],
            "hit_count": 1,
        },
    )
    client = _client()
    resp = client.post(
        "/knowledge/search",
        json={"query": "psi sigma", "mode": "hf", "repo": "org/ds", "k": 3},
    )
    assert resp.status_code == 200, resp.text
    body = resp.json()
    assert body["read_only"] is True and body["mode"] == "hf"
    assert body["hit_count"] == 1
    assert body["hits"][0]["_file"] == "part.parquet"

    monkeypatch.setattr(
        knowledge_hf,
        "search_dataset",
        lambda *args, **kwargs: {"repo": "org/ds", "error": "boom", "hits": []},
    )
    assert client.post(
        "/knowledge/search", json={"query": "psi", "mode": "hf", "repo": "org/ds"}
    ).status_code == 502


def test_validate_bind_non_loopback_requires_usable_token(monkeypatch) -> None:
    monkeypatch.delenv("OMNI_ERIKA_API_TOKEN", raising=False)
    monkeypatch.delenv("OMNI_ERIKA_API_TOKEN_FILE", raising=False)
    monkeypatch.delenv("OMNI_ERIKA_ALLOW_INSECURE_NO_AUTH", raising=False)
    with pytest.raises(SystemExit):
        srv._validate_bind("0.0.0.0")
    monkeypatch.setenv("OMNI_ERIKA_API_TOKEN", "test-token")
    srv._validate_bind("0.0.0.0")
    monkeypatch.delenv("OMNI_ERIKA_API_TOKEN")
    monkeypatch.setenv("OMNI_ERIKA_API_TOKEN_FILE", "/nonexistent/token")
    with pytest.raises(SystemExit):
        srv._validate_bind("0.0.0.0")
    monkeypatch.delenv("OMNI_ERIKA_API_TOKEN_FILE")
    monkeypatch.setenv("OMNI_ERIKA_ALLOW_INSECURE_NO_AUTH", "1")
    srv._validate_bind("0.0.0.0")


def test_loopback_auto_auth_for_mutating_endpoint(tmp_path: Path, monkeypatch) -> None:
    configure(tmp_path, monkeypatch)
    monkeypatch.setenv("OMNIMIND_KERNEL_TERNARY_ECHO", "1")
    client = _client()
    assert client.get("/v1/models").status_code == 200
    resp = client.post("/kernel/ternary/write", json={"value": 7})
    assert resp.status_code == 200, resp.text
    assert resp.json()["ok"] is True


def test_token_required_even_on_loopback(monkeypatch) -> None:
    monkeypatch.setenv("OMNI_ERIKA_API_TOKEN", "test-token-123")
    client = _client()
    assert client.get("/v1/models").status_code == 401
    assert (
        client.get(
            "/v1/models", headers={"Authorization": "Bearer test-token-123"}
        ).status_code
        == 200
    )
    assert client.get("/v1/models", headers={"X-API-Key": "test-token-123"}).status_code == 200
    assert client.get(
        "/v1/models", headers={"Authorization": "Bearer wrong-token"}
    ).status_code == 401
    # /health is the public liveness endpoint.
    assert client.get("/health").status_code == 200


def test_non_loopback_without_token_fails_closed(monkeypatch) -> None:
    monkeypatch.delenv("OMNI_ERIKA_API_TOKEN", raising=False)
    monkeypatch.delenv("OMNI_ERIKA_API_TOKEN_FILE", raising=False)
    monkeypatch.delenv("OMNI_ERIKA_REQUIRE_AUTH", raising=False)
    monkeypatch.delenv("OMNI_ERIKA_ALLOW_INSECURE_NO_AUTH", raising=False)
    client = TestClient(srv.app, base_url="http://0.0.0.0")
    assert client.get("/health").status_code == 200
    assert client.get("/v1/models").status_code == 503
    assert client.post("/kernel/ternary/write", json={"value": 1}).status_code == 503


def test_require_auth_fails_closed_without_token(monkeypatch) -> None:
    monkeypatch.delenv("OMNI_ERIKA_API_TOKEN", raising=False)
    monkeypatch.delenv("OMNI_ERIKA_API_TOKEN_FILE", raising=False)
    monkeypatch.setenv("OMNI_ERIKA_REQUIRE_AUTH", "1")
    client = _client()
    assert client.get("/v1/models").status_code == 503
    assert client.get("/health").status_code == 200


def test_token_file_is_supported_and_missing_file_fails_closed(
    monkeypatch, tmp_path: Path
) -> None:
    token_file = tmp_path / "control-token"
    token_file.write_text("file-token-456\n", encoding="utf-8")
    monkeypatch.setenv("OMNI_ERIKA_API_TOKEN_FILE", str(token_file))
    monkeypatch.delenv("OMNI_ERIKA_API_TOKEN", raising=False)
    client = _client()
    assert client.get("/v1/models").status_code == 401
    assert (
        client.get(
            "/v1/models", headers={"Authorization": "Bearer file-token-456"}
        ).status_code
        == 200
    )

    monkeypatch.setenv("OMNI_ERIKA_API_TOKEN_FILE", str(tmp_path / "missing"))
    assert client.get("/v1/models").status_code == 503


def test_insecure_non_loopback_opt_in(monkeypatch) -> None:
    monkeypatch.delenv("OMNI_ERIKA_API_TOKEN", raising=False)
    monkeypatch.delenv("OMNI_ERIKA_API_TOKEN_FILE", raising=False)
    monkeypatch.delenv("OMNI_ERIKA_REQUIRE_AUTH", raising=False)
    monkeypatch.setenv("OMNI_ERIKA_ALLOW_INSECURE_NO_AUTH", "1")
    client = TestClient(srv.app, base_url="http://0.0.0.0")
    assert client.get("/v1/models").status_code == 200


def test_auth_uses_client_peer_not_bind_address(monkeypatch) -> None:
    """Regression: uvicorn's scope['server'] is the per-connection local address.

    A loopback peer is auto-authenticated even when the socket is bound to a
    wildcard address; a non-loopback peer must be denied in that same setup.
    """
    monkeypatch.delenv("OMNI_ERIKA_API_TOKEN", raising=False)
    monkeypatch.delenv("OMNI_ERIKA_API_TOKEN_FILE", raising=False)
    monkeypatch.delenv("OMNI_ERIKA_REQUIRE_AUTH", raising=False)
    monkeypatch.delenv("OMNI_ERIKA_ALLOW_INSECURE_NO_AUTH", raising=False)
    middleware = srv.ControlPlaneAuthMiddleware(_DummyApp())
    scope = {
        "type": "http",
        "path": "/v1/models",
        "method": "GET",
        "headers": [],
        "server": ["0.0.0.0", 8080],
        "client": ["127.0.0.1", 12345],
    }
    assert _middleware_status(middleware, scope) == 200
    scope["client"] = ["203.0.113.5", 12345]
    assert _middleware_status(middleware, scope) == 503


def test_daemon_tick_passes_validated_mode(tmp_path: Path, monkeypatch) -> None:
    configure(tmp_path, monkeypatch)
    captured: dict[str, object] = {}

    def fake_tick(bridge: bool, mode: str = "observer") -> dict[str, object]:
        if mode not in {"observer", "full-twin", "auto-failover"}:
            raise HTTPException(422, f"invalid daemon mode: {mode}")
        captured["bridge"] = bridge
        captured["mode"] = mode
        return {"exit_code": 0, "kernel": "ok", "stdout_tail": "", "stderr_tail": ""}

    monkeypatch.setattr(srv, "_daemon_tick", fake_tick)
    client = _client()
    body = client.post("/daemon/tick", json={"bridge": True, "mode": "full-twin"}).json()
    assert captured == {"bridge": True, "mode": "full-twin"}
    assert body["mode"] == "full-twin"
    assert body["ok"] is True

    captured.clear()
    client.post("/daemon/tick", json={"bridge": False, "mode": "auto-failover"})
    assert captured == {"bridge": False, "mode": "auto-failover"}

    captured.clear()
    assert client.post("/daemon/tick", json={"bridge": False}).status_code == 200
    assert captured == {"bridge": False, "mode": "observer"}

    # Invalid modes must fail closed at the boundary (not reach the daemon).
    captured.clear()
    assert client.post("/daemon/tick", json={"bridge": False, "mode": "bogus"}).status_code == 422
    assert captured == {}


def test_kernel_write_uses_unique_temporary_file(tmp_path: Path, monkeypatch) -> None:
    configure(tmp_path, monkeypatch)
    monkeypatch.setenv("OMNIMIND_KERNEL_TERNARY_ECHO", "0")
    client = _client()
    assert client.post("/kernel/ternary/write", json={"value": 280}).status_code == 200
    leftovers = [p.name for p in (tmp_path / "proc").glob("*.tmp*")]
    assert leftovers == []


def test_aeff_gate_blocks_writes_when_machine_health_negative(tmp_path: Path, monkeypatch) -> None:
    configure(tmp_path, monkeypatch)
    monkeypatch.setattr(srv.mt, "evaluate", lambda *args, **kwargs: {"health": -1, "axis_names": {"thermal": "neg"}})
    client = _client()

    r1 = client.post("/kernel/ternary/write", json={"value": 10})
    assert r1.status_code == 403
    assert r1.json()["detail"]["refusal_record"]["reason_code"] == "AEFF_MACHINE_HEALTH_NEGATIVE"

    r2 = client.post("/daemon/tick", json={"bridge": False, "mode": "full-twin"})
    assert r2.status_code == 403
    assert r2.json()["detail"]["refusal_record"]["blocked_action"] == "daemon_tick:full-twin"

    r3 = client.get("/machine/ternary?persist=true")
    assert r3.status_code == 403
    assert client.get("/machine/ternary?persist=false").status_code == 200


def test_omni3_codec_and_status_endpoint(tmp_path: Path, monkeypatch) -> None:
    configure(tmp_path, monkeypatch)
    monkeypatch.setenv("OMNI_IPC_STATE_SOCK", str(tmp_path / "missing_omni3.sock"))
    payload = {"cycle": 42, "phi": 0.88}
    frame = srv.encode_omni3_frame(payload)
    assert frame.startswith(b"OMNI3\x01")
    assert srv.decode_omni3_frame(frame) == payload

    client = _client()
    resp = client.get("/omni3/status")
    assert resp.status_code == 200
    body = resp.json()
    assert body["ok"] is True
    assert body["available"] is False
    assert body["protocol"] == "OMNI3"
    assert body["codec_self_test"] is True


def test_subject_process_write_failure_fails_open(tmp_path: Path, monkeypatch) -> None:
    configure(tmp_path, monkeypatch)
    monkeypatch.setenv("OMNIMIND_KERNEL_TERNARY_ECHO", "0")
    monkeypatch.setattr(srv, "UPSTREAM", "http://127.0.0.1:1")
    monkeypatch.setattr(
        srv.sp,
        "record_subject_process_turn",
        lambda **kwargs: (_ for _ in ()).throw(sqlite3.OperationalError("database is locked")),
    )
    monkeypatch.setattr(
        srv.hc,
        "discharge_turn",
        lambda **kwargs: {"state": {"mesh": {}, "affect": {}}, "anchor_edges_written": 0},
    )

    async def fake_post(url, payload=None, **kwargs):
        import httpx

        return httpx.Response(
            200,
            json={
                "model": "qwen3-8b",
                "usage": {"prompt_tokens": 3, "completion_tokens": 4},
                "choices": [{"message": {"content": "ok"}, "finish_reason": "stop"}],
            },
        )

    monkeypatch.setattr(srv.httpx.AsyncClient, "post", fake_post)
    client = _client()
    resp = client.post(
        "/v1/chat/completions",
        json={"model": "qwen3-8b", "messages": [{"role": "user", "content": "hello"}]},
    )
    assert resp.status_code == 200
    assert resp.json()["choices"][0]["message"]["content"] == "ok"
    assert "X-OmniMind-Enunciation" not in resp.headers
