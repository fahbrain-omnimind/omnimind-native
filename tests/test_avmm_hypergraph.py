# SPDX-License-Identifier: CC-BY-NC-ND-4.0
"""Tests for the public AVMM hypergraph per-type collection and aliases."""
from __future__ import annotations

import importlib.util
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
HYPERGRAPH = ROOT / "scripts" / "avmm_hypergraph.py"


def _load():
    spec = importlib.util.spec_from_file_location("avmm_hypergraph", HYPERGRAPH)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


hg = _load()


class FakeItem:
    def __init__(self, repo_id: str) -> None:
        self.id = repo_id
        self.private = False
        self.lastModified = "2026-12-10T00:00:00Z"
        self.downloads = 0
        self.likes = 0
        self.tags = []


class FakeApi:
    def __init__(self, items):
        self.items = items

    def _rows(self, repo_type):
        return [item for kind, item in self.items if kind == repo_type]

    def list_models(self, author=None, limit=1000):
        return self._rows("model")

    def list_datasets(self, author=None, limit=1000):
        return self._rows("dataset")

    def list_spaces(self, author=None, limit=1000):
        return self._rows("space")


def test_per_type_snapshot_and_same_repo_alias() -> None:
    items = [
        ("model", FakeItem("fabricioslv/a")),
        ("dataset", FakeItem("fabricioslv/a")),
        ("dataset", FakeItem("fabricioslv/b")),
        ("space", FakeItem("fabricioslv/c")),
    ]
    api = FakeApi(items)
    nodes, edges, stats = hg.build_hf(api, "fabricioslv", False, 1000, False)
    assert stats["hf_repos"] == 4
    assert stats["hf_repos_by_type"] == {"model": 1, "dataset": 2, "space": 1}
    assert stats["hf_available_by_type"] == {"model": 1, "dataset": 2, "space": 1}
    assert stats["unique_repo_ids"] == 3
    assert stats["duplicate_repo_id_groups"] == 1
    assert stats["same_repo_id_edges"] == 1
    assert any(e["type"] == "same_repo_id" for e in edges)
    assert any(n["id"] == "hf:model:fabricioslv/a" for n in nodes)
    assert any(n["id"] == "hf:dataset:fabricioslv/a" for n in nodes)
    assert any(n["id"] == "hf:space:fabricioslv/c" for n in nodes)


def test_max_repos_per_type() -> None:
    items = [
        ("model", FakeItem("fabricioslv/a")),
        ("dataset", FakeItem("fabricioslv/a")),
        ("dataset", FakeItem("fabricioslv/b")),
        ("space", FakeItem("fabricioslv/c")),
    ]
    api = FakeApi(items)
    _nodes, _edges, stats = hg.build_hf(api, "fabricioslv", False, 1, False)
    assert stats["hf_available_by_type"]["dataset"] == 2
    assert stats["hf_repos_by_type"]["dataset"] == 1
    assert stats["hf_repos"] == 3  # model + one dataset + space


def test_private_dir_creation(tmp_path: Path) -> None:
    nested = tmp_path / "a" / "b"
    assert hg._ensure_private_dir(nested) == nested
    assert nested.stat().st_mode & 0o777 == 0o700

    group_readable = tmp_path / "group-readable"
    group_readable.mkdir()
    group_readable.chmod(0o755)
    with pytest.raises(ValueError):
        hg._ensure_private_dir(group_readable)


def test_safe_output_refuses_symlink_and_unsafe_parent(tmp_path: Path) -> None:
    target = tmp_path / "target.json"
    target.write_text("{}", encoding="utf-8")
    link = tmp_path / "link.json"
    link.symlink_to(target)
    with pytest.raises(ValueError):
        hg._safe_output_path(link)

    unsafe = tmp_path / "unsafe"
    unsafe.mkdir()
    unsafe.chmod(0o777)
    with pytest.raises(ValueError):
        hg._safe_output_path(unsafe / "out.json")
