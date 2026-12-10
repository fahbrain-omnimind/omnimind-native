# SPDX-License-Identifier: CC-BY-NC-ND-4.0
"""Read-only knowledge search/cross tests (local fixtures, no network)."""
from __future__ import annotations

import gzip
import json
import shutil
import sqlite3
import subprocess
import sys
import tarfile
import tempfile
import zipfile
from pathlib import Path

import pyarrow as pa
import pyarrow.parquet as pq
import pytest

from knowledge import cross, local, parquet

ROOT = Path(__file__).resolve().parents[1]
CLI = ROOT / "scripts" / "erika_knowledge_search.py"


@pytest.fixture()
def workspace(tmp_path: Path) -> dict[str, Path]:
    docs = tmp_path / "docs"
    docs.mkdir()
    (docs / "note.md").write_text(
        "# Freud\npsi e sigma\nrepressao no inconsciente\n",
        encoding="utf-8",
    )
    (docs / "app.py").write_text(
        'def psi():\n    return "sigma"\n',
        encoding="utf-8",
    )
    (tmp_path / "single.txt.gz").write_bytes(b"")
    with gzip.open(tmp_path / "single.txt.gz", "wb") as handle:
        handle.write(b"psi sigma in gzip\n")

    with tarfile.open(tmp_path / "docs.tar.gz", "w:gz") as tf:
        tf.add(docs / "note.md", arcname="notes/note.md")
    with zipfile.ZipFile(tmp_path / "docs.zip", "w") as zf:
        zf.write(docs / "app.py", arcname="code/app.py")

    db = tmp_path / "test.sqlite"
    con = sqlite3.connect(db)
    con.execute("CREATE TABLE notes(id INTEGER PRIMARY KEY, text TEXT)")
    con.execute("CREATE TABLE escaping(id INTEGER PRIMARY KEY, phi_value TEXT, other TEXT)")
    con.execute("INSERT INTO notes(text) VALUES ('psi sigma repression')")
    con.execute("INSERT INTO escaping(phi_value, other) VALUES ('phi_value', 'phiXvalue')")
    con.commit()
    con.close()

    parquet_path = tmp_path / "data.parquet"
    pq.write_table(
        pa.table({"id": [1, 2], "text": ["psi sigma", "omega only"]}),
        parquet_path,
    )
    esc_path = tmp_path / "escape.parquet"
    pq.write_table(
        pa.table({"id": [1, 2], "text": ["phi_value", "phiXvalue"]}),
        esc_path,
    )
    return {
        "root": tmp_path,
        "docs": docs,
        "tar": tmp_path / "docs.tar.gz",
        "zip": tmp_path / "docs.zip",
        "gz": tmp_path / "single.txt.gz",
        "db": db,
        "parquet": parquet_path,
        "escape_parquet": esc_path,
    }


def test_search_text_finds_line_and_terms(workspace: dict[str, Path]) -> None:
    result = local.search_text(
        "psi sigma",
        roots=[workspace["docs"]],
        max_hits=10,
    )
    assert result["terms"] == ["psi", "sigma"]
    assert result["hit_count"] >= 2
    note = next(h for h in result["hits"] if h["file"].endswith("note.md"))
    assert note["line"] == 2
    assert note["score"] == 2
    assert "psi e sigma" in note["text"]


def test_search_archives_tar_zip_and_gzip(workspace: dict[str, Path]) -> None:
    result = local.search_archives(
        "psi sigma",
        archives=[workspace["tar"], workspace["zip"], workspace["gz"]],
        max_hits=20,
    )
    assert not result["errors"]
    members = {(Path(h["archive"]).name, h["member"]) for h in result["hits"]}
    assert ("docs.tar.gz", "notes/note.md") in members
    assert ("docs.zip", "code/app.py") in members
    assert ("single.txt.gz", "single.txt") in members


def test_search_sqlite_and_like_escape(workspace: dict[str, Path]) -> None:
    result = local.search_sqlite("repression", dbs=[workspace["db"]], max_hits=10)
    assert result["hit_count"] == 1
    hit = result["hits"][0]
    assert hit["table"] == "notes"
    assert hit["row_id"] == 1
    assert hit["row"]["text"] == "psi sigma repression"

    escaped = local.search_sqlite("phi_value", dbs=[workspace["db"]], max_hits=10)
    assert escaped["hit_count"] == 1
    assert escaped["hits"][0]["row"]["phi_value"] == "phi_value"
    assert escaped["hits"][0]["row"]["other"] == "phiXvalue"


def test_search_parquet_local_and_like_escape(workspace: dict[str, Path]) -> None:
    result = parquet.search_files([str(workspace["parquet"])], "psi sigma", k=10)
    assert "error" not in result
    assert result["hit_count"] == 1
    hit = result["hits"][0]
    assert hit["_row"] == 0
    assert hit["_score"] == 2
    assert hit["text"] == "psi sigma"

    escaped = parquet.search_files([str(workspace["escape_parquet"])], "phi_value", k=10)
    assert escaped["hit_count"] == 1
    assert escaped["hits"][0]["_row"] == 0


def test_search_local_lanes(workspace: dict[str, Path]) -> None:
    result = local.search_local(
        "psi sigma",
        roots=[workspace["root"]],
        archives=[workspace["tar"], workspace["zip"], workspace["gz"]],
        dbs=[workspace["db"]],
        k=10,
    )
    assert result["hit_count"] == len(result["hits"])
    assert result["lanes"]["local_text"]["hit_count"] >= 1
    assert result["lanes"]["local_archive"]["hit_count"] >= 1
    assert result["lanes"]["local_sqlite"]["hit_count"] >= 1
    assert result["lanes"]["local_parquet"]["hit_count"] >= 1
    assert not any(error.get("lane") == "local_parquet" for error in result["errors"])
    assert {h["source"] for h in result["hits"]} >= {
        "local_text",
        "local_archive",
        "local_sqlite",
        "local_parquet",
    }


def test_defaults_do_not_use_public_temp_paths() -> None:
    public_markers = ("/tmp/", "/var/tmp/", "/dev/shm/")
    defaults = [
        *local.DEFAULT_ROOTS,
        *local.DEFAULT_DBS,
        *local.DEFAULT_ARCHIVE_GLOBS,
    ]
    for value in defaults:
        assert not any(marker in value for marker in public_markers), value


def test_public_temp_root_requires_private_permissions() -> None:
    public = Path(tempfile.mkdtemp(prefix="omnimind-knowledge-public-"))
    public.chmod(0o755)
    try:
        (public / "note.md").write_text("psi sigma\n", encoding="utf-8")
        result = local.search_text("psi", roots=[public])
        assert result["hit_count"] == 0
        assert result["scanned_files"] == 0
    finally:
        shutil.rmtree(public)


def test_private_temp_root_is_allowed(tmp_path: Path) -> None:
    private = tmp_path / "private"
    private.mkdir(mode=0o700)
    (private / "note.md").write_text("psi sigma\n", encoding="utf-8")
    result = local.search_text("psi", roots=[private])
    assert result["hit_count"] == 1


def test_public_temp_db_requires_private_parent() -> None:
    public = Path(tempfile.mkdtemp(prefix="omnimind-knowledge-public-db-"))
    public.chmod(0o755)
    try:
        db = public / "test.sqlite"
        con = sqlite3.connect(db)
        con.execute("CREATE TABLE notes(id INTEGER PRIMARY KEY, text TEXT)")
        con.execute("INSERT INTO notes(text) VALUES ('psi sigma')")
        con.commit()
        con.close()

        result = local.search_sqlite("psi", dbs=[db])
        assert result["hit_count"] == 0
        assert any("not a safe read path" in error["error"] for error in result["errors"])
    finally:
        shutil.rmtree(public)


def test_public_temp_archive_requires_private_parent() -> None:
    public = Path(tempfile.mkdtemp(prefix="omnimind-knowledge-public-arch-"))
    public.chmod(0o755)
    try:
        source = public / "note.md"
        source.write_text("psi sigma\n", encoding="utf-8")
        archive = public / "docs.tar.gz"
        with tarfile.open(archive, "w:gz") as tf:
            tf.add(source, arcname="note.md")

        result = local.search_archives("psi", archives=[archive])
        assert result["hit_count"] == 0
        assert result["archives"] == []
    finally:
        shutil.rmtree(public)


def test_query_sql_read_only_policy() -> None:
    for sql in (
        "DROP TABLE x",
        "INSERT INTO t VALUES (1)",
        "DELETE FROM t",
        "ATTACH DATABASE 'x' AS y",
        "INSTALL httpfs",
        "LOAD httpfs",
        "SET timezone='UTC'",
        "PRAGMA wal_checkpoint(TRUNCATE)",
        "CREATE TABLE t(x)",
        "TRUNCATE t",
    ):
        with pytest.raises(ValueError):
            parquet.query_sql(
                ["https://example.com/a.parquet"],
                sql,
                require_repo="org/ds",
            )
    with pytest.raises(ValueError):
        parquet.query_sql(
            ["https://example.com/a.parquet"],
            "SELECT 1",
            require_repo="org/ds",
        )


def test_cross_merges_and_dedupes(monkeypatch, workspace: dict[str, Path]) -> None:
    def fake_search(repo: str, query: str, k: int = 5, **kwargs):
        return {
            "repo": repo,
            "hits": [
                {
                    "_file": "part.parquet",
                    "_row": 0,
                    "_score": 2,
                    "text": "psi sigma",
                    "url": "https://huggingface.co/datasets/org/ds/resolve/main/part.parquet",
                },
                {
                    "_file": "part.parquet",
                    "_row": 1,
                    "_score": 1,
                    "text": "psi only",
                    "url": "https://huggingface.co/datasets/org/ds/resolve/main/part.parquet",
                },
            ],
        }

    monkeypatch.setattr(cross.hf, "search_dataset", fake_search)
    result = cross.cross_search(
        "psi sigma",
        repos=["org/ds"],
        roots=[workspace["root"]],
        archives=[workspace["tar"], workspace["zip"]],
        dbs=[workspace["db"]],
        k_hf=2,
        k_local=10,
    )
    assert result["sources"]["hf"] == 2
    assert result["hits"][0]["source"] == "hf"
    assert result["hits"][0]["repo"] == "org/ds"
    assert any(hit["source"] == "local_text" for hit in result["hits"])
    assert any(hit["source"] == "local_archive" for hit in result["hits"])
    assert any(hit["source"] == "local_sqlite" for hit in result["hits"])
    assert any(hit["source"] == "local_parquet" for hit in result["hits"])
    assert result["read_only"] is True

    deduped = cross._dedupe(
        [
            {"source": "hf", "location": "r::f#0"},
            {"source": "hf", "location": "r::f#0"},
            {"source": "local_text", "location": "/a:1"},
        ]
    )
    assert len(deduped) == 2


def test_cli_local_json(workspace: dict[str, Path], capsys) -> None:
    completed = subprocess.run(
        [
            sys.executable,
            str(CLI),
            "-q",
            "psi sigma",
            "--mode",
            "local",
            "--roots",
            str(workspace["root"]),
            "--archives",
            str(workspace["tar"]),
            "--archives",
            str(workspace["zip"]),
            "--dbs",
            str(workspace["db"]),
            "--k",
            "3",
            "--format",
            "json",
        ],
        check=False,
        capture_output=True,
        text=True,
    )
    assert completed.returncode == 0, completed.stderr
    payload = json.loads(completed.stdout)
    assert payload["hit_count"] >= 1
    assert payload["lanes"]["local_text"]["hit_count"] >= 1
    assert payload["read_only"] is True


def test_cli_validation_errors(capsys) -> None:
    missing_query = subprocess.run(
        [sys.executable, str(CLI), "--mode", "local"],
        check=False,
        capture_output=True,
        text=True,
    )
    assert missing_query.returncode == 2
    hf_missing_repo = subprocess.run(
        [sys.executable, str(CLI), "-q", "psi", "--mode", "hf"],
        check=False,
        capture_output=True,
        text=True,
    )
    assert hf_missing_repo.returncode == 2
    schema_missing_repo = subprocess.run(
        [sys.executable, str(CLI), "--schema"],
        check=False,
        capture_output=True,
        text=True,
    )
    assert schema_missing_repo.returncode == 2