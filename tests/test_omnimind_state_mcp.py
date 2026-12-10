from __future__ import annotations

import asyncio
import json
import os
import sqlite3
import sys
from pathlib import Path

import numpy as np
import pytest

REPO_ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO_ROOT / "mcp"))

import omnimind_state_mcp as mcp

REAL_GGUF = Path(
    "/content/models/erika-qwen38-q4_k_m/"
    "erika-qwen38-27b-uncensored-agentic-Q4_K_M.gguf"
)


@pytest.fixture(autouse=True)
def _allow_tmp_and_repo(monkeypatch, tmp_path: Path) -> None:
    monkeypatch.setenv(
        "OMNI_STATE_ALLOWED_ROOTS",
        os.pathsep.join([str(tmp_path), str(REPO_ROOT), "/content/models"]),
    )
    monkeypatch.delenv("OMNI_STATE_ALLOW_ANY_PATH", raising=False)


def _write_fake_gguf(path: Path) -> Path:
    from gguf import GGUFWriter

    writer = GGUFWriter(str(path), "qwen35")
    writer.add_name("fake-qwen35")
    writer.add_size_label("27B")
    writer.add_embedding_length(5120)
    writer.add_block_count(65)
    writer.add_feed_forward_length(17408)
    writer.add_context_length(262144)
    writer.add_head_count(24)
    writer.add_head_count_kv(4)
    writer.add_rope_dimension_count(64)
    writer.add_tensor("token_embd.weight", np.zeros((5120, 4), dtype=np.float32))
    writer.write_header_to_file()
    writer.write_kv_data_to_file()
    writer.write_tensors_to_file()
    writer.close()
    return path


def _make_db(path: Path) -> Path:
    con = sqlite3.connect(path)
    con.executescript(
        """
        CREATE TABLE _migrations (
            version INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            applied_at REAL
        );
        CREATE TABLE kernel_ternary_sync (
            id INTEGER PRIMARY KEY,
            cycle INTEGER,
            sent_value INTEGER,
            read_value INTEGER,
            ok INTEGER,
            environment TEXT
        );
        INSERT INTO _migrations VALUES (1, 'baseline_tables_indexes_user_version', 1700000000.0);
        INSERT INTO kernel_ternary_sync VALUES (1, 7, 280, 280, 1, 'simulated');
        """
    )
    con.execute("PRAGMA user_version = 2")
    con.commit()
    con.close()
    return path


def test_sqlite_query_select_and_rejects_writes(tmp_path: Path) -> None:
    db = _make_db(tmp_path / "gemelo.sqlite")

    result = mcp.sqlite_query_impl(
        str(db),
        "SELECT cycle, sent_value, read_value, ok, environment "
        "FROM kernel_ternary_sync ORDER BY id",
    )
    assert result["ok"] is True
    assert result["row_count"] == 1
    assert result["rows"][0]["sent_value"] == 280
    assert result["rows"][0]["read_value"] == 280
    assert result["rows"][0]["environment"] == "simulated"

    rejected_write = mcp.sqlite_query_impl(str(db), "DELETE FROM kernel_ternary_sync")
    assert rejected_write["ok"] is False
    assert "read-only SQL only" in rejected_write["error"]

    rejected_multi = mcp.sqlite_query_impl(
        str(db), "SELECT 1; DROP TABLE kernel_ternary_sync"
    )
    assert rejected_multi["ok"] is False


def test_sqlite_tables_and_integrity(tmp_path: Path) -> None:
    db = _make_db(tmp_path / "gemelo.sqlite")

    tables = mcp.sqlite_tables_impl(str(db))
    assert tables["ok"] is True
    names = {table["name"]: table for table in tables["tables"]}
    assert "kernel_ternary_sync" in names
    assert "id" in names["kernel_ternary_sync"]["columns"]
    assert "sent_value" in names["kernel_ternary_sync"]["columns"]

    integrity = mcp.db_integrity_impl(str(db))
    assert integrity["ok"] is True
    assert integrity["quick_check"] == "ok"
    assert integrity["user_version"] == 2
    assert integrity["migration_count"] == 1
    assert integrity["migrations"][0]["name"] == "baseline_tables_indexes_user_version"


def test_kernel_state_reads_json_and_missing(tmp_path: Path) -> None:
    state_file = tmp_path / "ternary_state"
    state_file.write_text(
        json.dumps({"tryte_6_value": 280, "seq": 2, "environment": "simulated"}),
        encoding="utf-8",
    )

    result = mcp.kernel_state_impl(str(state_file))
    assert result["ok"] is True
    assert result["source"] == str(state_file)
    assert result["state"]["tryte_6_value"] == 280
    assert result["state"]["environment"] == "simulated"

    missing = mcp.kernel_state_impl(str(tmp_path / "does_not_exist"))
    assert missing["ok"] is False
    assert "not found" in missing["error"]


def test_activation_npz_summary_without_vectors(tmp_path: Path) -> None:
    directory = tmp_path / "activation_vectors"
    directory.mkdir()
    np.savez(
        directory / "20260101T000000_test.npz",
        vectors=np.arange(12, dtype=np.float32).reshape(3, 4),
        model=np.array("test-model"),
        ts=np.array("2026-01-01T00:00:00Z"),
        task=np.array("extraction"),
    )

    result = mcp.activation_npz_impl(5, str(directory))
    assert result["ok"] is True
    assert result["count"] == 1
    activation = result["activations"][0]
    assert activation["vectors"]["shape"] == [3, 4]
    assert activation["vectors"]["dtype"] == "float32"
    assert activation["model"] == "test-model"
    assert activation["ts"] == "2026-01-01T00:00:00Z"
    assert activation["task"] == "extraction"


def test_gguf_metadata_fake_and_inventory_recursive(tmp_path: Path) -> None:
    target = tmp_path / "nested" / "fake.gguf"
    target.parent.mkdir(parents=True, exist_ok=True)
    gguf = _write_fake_gguf(target)

    metadata = mcp.gguf_metadata_impl(str(gguf))
    assert metadata["ok"] is True
    assert metadata["architecture"] == "qwen35"
    assert metadata["size_label"] == "27B"
    assert metadata["n_layers"] == 65
    assert metadata["hidden_dim"] == 5120
    assert metadata["feed_forward_dim"] == 17408
    assert metadata["context_length"] == 262144
    assert metadata["attention_heads"] == 24
    assert metadata["kv_heads"] == 4
    assert metadata["rope_dim"] == 64
    assert metadata["tensor_count"] == 1

    inventory = mcp.model_inventory_impl(str(tmp_path))
    assert inventory["ok"] is True
    assert inventory["count"] == 1
    assert inventory["models"][0]["n_layers"] == 65


@pytest.mark.skipif(not REAL_GGUF.exists(), reason="GGUF real nao baixado neste ambiente")
def test_real_gguf_metadata() -> None:
    result = mcp.gguf_metadata_impl(str(REAL_GGUF))
    assert result["ok"] is True
    assert result["architecture"] == "qwen35"
    assert result["n_layers"] == 65
    assert result["hidden_dim"] == 5120
    assert result["feed_forward_dim"] == 17408
    assert result["attention_heads"] == 24
    assert result["kv_heads"] == 4
    assert result["rope_dim"] == 64
    assert result["size_label"] == "27B"
    assert 27.0 < result["approx_params_b"] < 27.6


def test_kernel_sources_tool_is_not_recursive() -> None:
    server = mcp._build_mcp_server()
    tools = asyncio.run(server.list_tools())
    assert "kernel_sources" in {tool.name for tool in tools}

    result = asyncio.run(server.call_tool("kernel_sources", {}))
    if isinstance(result, tuple):
        payload = result[1]
    elif isinstance(result, dict):
        payload = result
    else:
        payload = json.loads(result[0].text)
    assert payload["ok"] is True
    assert "candidates" in payload


def test_path_outside_allowlist_rejected(tmp_path: Path, monkeypatch) -> None:
    allowed = tmp_path / "allowed"
    allowed.mkdir()
    outside = tmp_path / "outside"
    outside.mkdir()
    db = _make_db(outside / "gemelo.sqlite")

    monkeypatch.setenv("OMNI_STATE_ALLOWED_ROOTS", str(allowed))
    monkeypatch.delenv("OMNI_STATE_ALLOW_ANY_PATH", raising=False)

    result = mcp.sqlite_query_impl(str(db), "SELECT 1")
    assert result["ok"] is False
    assert "outside allowed roots" in result["error"]


def test_sqlite_limit_capped(tmp_path: Path, monkeypatch) -> None:
    monkeypatch.setenv("OMNI_STATE_ALLOWED_ROOTS", str(tmp_path))
    monkeypatch.delenv("OMNI_STATE_ALLOW_ANY_PATH", raising=False)
    db = _make_db(tmp_path / "gemelo.sqlite")

    result = mcp.sqlite_query_impl(str(db), "SELECT * FROM kernel_ternary_sync", limit=10000)
    assert result["ok"] is True
    assert result["limit_applied"] == mcp.MAX_SQL_ROWS
    assert result["row_count"] == 1