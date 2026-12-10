"""Tests for the read-only public AVMM hypergraph MCP/CLI."""
from __future__ import annotations

import hashlib
import importlib.util
import json
import os
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "omnimind_hypergraph_mcp",
    ROOT / "mcp" / "omnimind_hypergraph_mcp.py",
)
assert SPEC and SPEC.loader
hg = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(hg)

DEFAULT_STATS = {
    "hf_repos": 2,
    "hf_files": 2,
    "hf_errors": 0,
    "unique_repo_ids": 1,
    "duplicate_repo_id_groups": 1,
    "same_repo_id_edges": 1,
}


def make_graph(
    tmp_path: Path,
    *,
    name: str = "graph.json",
    private: bool = False,
    local_included: bool = False,
    requires_private_review: bool = False,
    stats: dict | None = None,
    tamper: bool = False,
    manifest: bool = True,
) -> Path:
    nodes = [
        {
            "id": "hf:model:org/a",
            "type": "hf_repo",
            "hf_type": "model",
            "label": "org/a",
            "repo_id": "org/a",
            "private": False,
        },
        {
            "id": "hf:dataset:org/a",
            "type": "hf_repo",
            "hf_type": "dataset",
            "label": "org/a",
            "repo_id": "org/a",
            "private": False,
        },
        {
            "id": "hf:model:org/a::README.md",
            "type": "hf_file",
            "repo": "hf:model:org/a",
            "label": "README.md",
            "format": "md",
            "size": 10,
        },
        {
            "id": "hf:dataset:org/a::data.parquet",
            "type": "hf_file",
            "repo": "hf:dataset:org/a",
            "label": "data.parquet",
            "format": "parquet",
            "size": 20,
        },
    ]
    edges = [
        {"source": "hf:model:org/a", "target": "hf:model:org/a::README.md", "type": "contains"},
        {"source": "hf:dataset:org/a", "target": "hf:dataset:org/a::data.parquet", "type": "contains"},
        {"source": "hf:model:org/a", "target": "hf:dataset:org/a", "type": "same_repo_id"},
    ]
    if private:
        nodes[0]["private"] = True
    graph = {
        "schema": "avmm-hypergraph-v1",
        "generated_at": "2026-12-10T00:00:00Z",
        "author": "fabricioslv",
        "public_hf_only": True,
        "local_included": local_included,
        "requires_private_review": requires_private_review,
        "nodes": nodes,
        "edges": edges,
        "stats": stats or DEFAULT_STATS,
        "policy": "docs/AVMM_DATA_POLICY.md",
    }
    path = tmp_path / name
    path.write_text(json.dumps(graph, ensure_ascii=False, indent=2), encoding="utf-8")
    if manifest:
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        (tmp_path / "manifest.sha256").write_text(
            f"{digest}  {path.name}\n",
            encoding="utf-8",
        )
    if tamper:
        path.write_text(
            path.read_text(encoding="utf-8").replace('"label": "org/a"', '"label": "org/aX"'),
            encoding="utf-8",
        )
    return path


@pytest.fixture()
def graph_path(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    monkeypatch.setenv("OMNI_HYPERGRAPH_ALLOW_ROOTS", str(tmp_path))
    return make_graph(tmp_path)


def test_summary_and_integrity(graph_path: Path) -> None:
    graph = hg.Hypergraph(graph_path)
    summary = graph.summary()
    assert summary["ok"] is True
    assert summary["counts"] == {
        "nodes": 4,
        "files": 2,
        "repos": 2,
        "unique_repo_ids": 1,
        "duplicate_repo_id_groups": 1,
        "same_repo_id_edges": 1,
        "edges": 3,
    }
    assert summary["by_type"]["repos"] == {"model": 1, "dataset": 1}
    assert summary["by_type"]["edges"] == {"contains": 2, "same_repo_id": 1}
    assert summary["manifest_verified"] is True
    assert summary["stats_match"] is True
    assert summary["coverage"]["sha256_nonempty"] == 0
    assert any("sha256" in warning for warning in summary["warnings"])


def test_search_repos_and_files(graph_path: Path) -> None:
    graph = hg.Hypergraph(graph_path)
    repos = graph.search("org/a", node_type="hf_repo")
    assert {item["id"] for item in repos} == {
        "hf:model:org/a",
        "hf:dataset:org/a",
    }
    files = graph.search("README.md", node_type="hf_file")
    assert [item["id"] for item in files] == ["hf:model:org/a::README.md"]
    assert graph.search("org/a", hf_type="model", node_type="hf_repo")[0]["id"] == "hf:model:org/a"


def test_neighbors_contains_and_alias(graph_path: Path) -> None:
    graph = hg.Hypergraph(graph_path)
    result = graph.neighbors("hf:model:org/a")
    assert result["ok"] is True
    assert result["count"] == 2
    assert {item["edge"]["type"] for item in result["edges"]} == {
        "contains",
        "same_repo_id",
    }
    alias = next(
        item
        for item in result["edges"]
        if item["edge"]["type"] == "same_repo_id"
    )
    assert alias["other"]["id"] == "hf:dataset:org/a"
    assert alias["direction"] == "outgoing"


def test_repo_returns_files_and_aliases(graph_path: Path) -> None:
    graph = hg.Hypergraph(graph_path)
    result = graph.repo("org/a")
    assert result["ok"] is True
    assert result["total_files"] == 2
    assert len(result["repos"]) == 2
    assert {entry["node"]["id"] for entry in result["repos"]} == {
        "hf:model:org/a",
        "hf:dataset:org/a",
    }
    for entry in result["repos"]:
        assert entry["file_count"] == 1
        assert len(entry["same_repo_id"]) == 1
    without = graph.repo("org/a", include_files=False)
    assert without["total_files"] == 2
    assert all(entry["file_count"] == 0 and entry["files"] == [] for entry in without["repos"])
    assert without["truncated"] is False


def test_file_and_repo_parent(graph_path: Path) -> None:
    graph = hg.Hypergraph(graph_path)
    result = graph.file("hf:model:org/a::README.md")
    assert result["ok"] is True
    assert result["file"]["label"] == "README.md"
    assert result["repo"]["id"] == "hf:model:org/a"
    with pytest.raises(hg.HypergraphError, match="not an hf_file"):
        graph.file("hf:model:org/a")


def test_check(graph_path: Path) -> None:
    graph = hg.Hypergraph(graph_path)
    result = graph.check()
    assert result["ok"] is True
    assert result["manifest_verified"] is True
    assert result["stats_match"] is True
    assert result["counts"]["nodes"] == 4
    assert "path" not in result
    assert graph.check(include_path=True)["path"] == str(graph_path)


def test_missing_manifest_is_reported_not_treated_as_verified(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setenv("OMNI_HYPERGRAPH_ALLOW_ROOTS", str(tmp_path))
    graph = hg.Hypergraph(make_graph(tmp_path, name="nomani.json", manifest=False))
    assert graph.manifest_verified is False
    assert any("manifest" in warning for warning in graph.summary()["warnings"])


@pytest.mark.parametrize(
    "kwargs",
    [
        {"private": True},
        {"local_included": True},
        {"requires_private_review": True},
    ],
)
def test_refuses_non_public_graphs(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    kwargs: dict,
) -> None:
    monkeypatch.setenv("OMNI_HYPERGRAPH_ALLOW_ROOTS", str(tmp_path))
    path = make_graph(tmp_path, name="g.json", **kwargs)
    with pytest.raises(hg.HypergraphError):
        hg.Hypergraph(path)


def test_refuses_tampered_manifest(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setenv("OMNI_HYPERGRAPH_ALLOW_ROOTS", str(tmp_path))
    path = make_graph(tmp_path, name="tampered.json", tamper=True)
    with pytest.raises(hg.HypergraphError, match="SHA256"):
        hg.Hypergraph(path)


def test_refuses_stats_mismatch(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setenv("OMNI_HYPERGRAPH_ALLOW_ROOTS", str(tmp_path))
    bad_stats = dict(DEFAULT_STATS, hf_files=999)
    path = make_graph(tmp_path, name="badstats.json", stats=bad_stats)
    with pytest.raises(hg.HypergraphError, match="stats"):
        hg.Hypergraph(path)


def test_refuses_paths_outside_allowed_roots(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.delenv("OMNI_HYPERGRAPH_ALLOW_ROOTS", raising=False)
    path = make_graph(tmp_path, name="outside.json")
    with pytest.raises(hg.HypergraphError, match="outside"):
        hg.Hypergraph(path)


def test_cli_summary_and_outside_root_exit_codes(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setenv("OMNI_HYPERGRAPH_ALLOW_ROOTS", str(tmp_path))
    path = make_graph(tmp_path, name="cli.json")
    env = os.environ.copy()
    proc = subprocess.run(
        [
            sys.executable,
            str(ROOT / "mcp" / "omnimind_hypergraph_mcp.py"),
            "--graph",
            str(path),
            "--cli",
            "summary",
        ],
        check=False,
        capture_output=True,
        text=True,
        env=env,
        timeout=30,
    )
    assert proc.returncode == 0, proc.stderr
    data = json.loads(proc.stdout)
    assert data["ok"] is True
    assert data["counts"]["nodes"] == 4

    monkeypatch.delenv("OMNI_HYPERGRAPH_ALLOW_ROOTS", raising=False)
    env = os.environ.copy()
    proc = subprocess.run(
        [
            sys.executable,
            str(ROOT / "mcp" / "omnimind_hypergraph_mcp.py"),
            "--graph",
            str(path),
            "--cli",
            "summary",
        ],
        check=False,
        capture_output=True,
        text=True,
        env=env,
        timeout=30,
    )
    assert proc.returncode == 3
    error = json.loads(proc.stdout)
    assert error["ok"] is False
    assert "outside" in error["error"]

def test_refuses_missing_manifest_file(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setenv("OMNI_HYPERGRAPH_ALLOW_ROOTS", str(tmp_path))
    path = make_graph(tmp_path, name="missing_manifest_file.json")
    manifest = tmp_path / "manifest.sha256"
    manifest.write_text(
        manifest.read_text(encoding="utf-8") + f"{'0' * 64}  absent.txt\n",
        encoding="utf-8",
    )
    with pytest.raises(hg.HypergraphError, match="missing files"):
        hg.Hypergraph(path)


def test_refuses_tampered_manifest_file(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setenv("OMNI_HYPERGRAPH_ALLOW_ROOTS", str(tmp_path))
    path = make_graph(tmp_path, name="tamper_extra.json")
    extra = tmp_path / "extra.txt"
    extra.write_text("original", encoding="utf-8")
    digest = hashlib.sha256(extra.read_bytes()).hexdigest()
    with (tmp_path / "manifest.sha256").open("a", encoding="utf-8") as handle:
        handle.write(f"{digest}  extra.txt\n")
    extra.write_text("tampered", encoding="utf-8")
    with pytest.raises(hg.HypergraphError, match="SHA256"):
        hg.Hypergraph(path)


def test_manifest_escape_and_absolute_entries_rejected(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("OMNI_HYPERGRAPH_ALLOW_ROOTS", str(tmp_path))
    path = make_graph(tmp_path, name="escape.json")
    digest = hashlib.sha256(b"evil").hexdigest()
    with (tmp_path / "manifest.sha256").open("a", encoding="utf-8") as handle:
        handle.write(f"{digest}  ../escape.json\n")
    with pytest.raises(hg.HypergraphError, match="escapes"):
        hg.Hypergraph(path)


def test_default_graph_is_migrated_to_private_0700(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    legacy = tmp_path / "legacy"
    legacy.mkdir(mode=0o777)
    os.chmod(legacy, 0o777)
    graph = legacy / "hypergraph-public.json"
    graph.write_text('{"schema":"avmm-hypergraph-v1"}', encoding="utf-8")
    (legacy / "manifest.sha256").write_text(
        f"{hashlib.sha256(graph.read_bytes()).hexdigest()}  hypergraph-public.json\n",
        encoding="utf-8",
    )
    private_root = tmp_path / "private-hg"
    monkeypatch.setattr(hg, "DEFAULT_HG_ROOT", private_root)
    monkeypatch.setattr(hg, "DEFAULT_GRAPH", private_root / "hypergraph-public.json")
    monkeypatch.setattr(hg, "DEFAULT_LEGACY_GRAPH", graph)

    # Insecure legacy parent (group/world-writable, no sticky) is not migrated.
    assert hg._ensure_default_graph() == private_root / "hypergraph-public.json"
    assert not (private_root / "hypergraph-public.json").exists()

    os.chmod(legacy, 0o700)
    migrated = hg._ensure_default_graph()
    assert migrated == private_root / "hypergraph-public.json"
    assert migrated.stat().st_mode & 0o777 == 0o600
    assert (private_root / "manifest.sha256").stat().st_mode & 0o777 == 0o600
    assert private_root.stat().st_mode & 0o777 == 0o700
