#!/usr/bin/env python3
"""Read-only MCP/CLI for the public AVMM hypergraph (avmm-hypergraph-v1).

The server never writes, never executes arbitrary SQL, and never serves
private/local data. It loads the verified public graph, checks the manifest
SHA-256 when available, and exposes summary/search/neighbors/repo/file tools.

Defaults:
  OMNI_HYPERGRAPH_JSON=/tmp/data/avmm/hg-public/hypergraph-public.json
  OMNI_HYPERGRAPH_ALLOW_ROOTS=/tmp/data/avmm/hg-public:/tmp/data/avmm/hg-public-redacted

The allowlist is a guardrail against accidentally pointing this MCP at private
data. Operators who stage the public graph elsewhere may extend it explicitly
with OMNI_HYPERGRAPH_ALLOW_ROOTS (colon-separated); that is a trusted-operator
setting, not a runtime user input.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import stat
import sys
import tempfile
from collections import Counter, defaultdict
from collections.abc import Callable, Iterable
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
SCRIPT_DIR = ROOT / "scripts"
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

from path_safety import (
    UnsafePathError,
    ensure_private_dir,
    safe_input_path,
    sha256_file,
)

DEFAULT_HG_ROOT = Path(tempfile.gettempdir()) / "omnimind" / "avmm" / "hg-public"
DEFAULT_GRAPH = DEFAULT_HG_ROOT / "hypergraph-public.json"
DEFAULT_LEGACY_GRAPH = (
    Path(tempfile.gettempdir()) / "data" / "avmm" / "hg-public" / "hypergraph-public.json"
)
DEFAULT_ALLOWED_ROOTS = (
    DEFAULT_HG_ROOT.resolve(),
    DEFAULT_LEGACY_GRAPH.parent.resolve(),
    (Path(tempfile.gettempdir()) / "data" / "avmm" / "hg-public-redacted").resolve(),
)
SCHEMA = "avmm-hypergraph-v1"
NODE_TYPES = {"hf_repo", "hf_file"}
REPO_TYPES = {"model", "dataset", "space"}
EDGE_TYPES = {"contains", "same_repo_id"}
MAX_LIMIT = 200
MAX_FILES = 5000


class HypergraphError(Exception):
    """Raised when the graph is missing, malformed, private, or hash-invalid."""


def _root_private_or_readonly(root: Path) -> bool:
    """True for a directory owned by us and not group/world-writable."""
    try:
        st = root.stat()
    except OSError:
        return False
    if not stat.S_ISDIR(st.st_mode):
        return False
    if st.st_uid != os.geteuid():
        return False
    return not (st.st_mode & 0o022)


def _ensure_default_graph() -> Path:
    """Keep the default graph in a private 0700 area.

    If the private default is absent, migrate a verified legacy public copy
    from the standard temp data area once. The legacy location is only read,
    never served directly when it is writable by group/other.
    """
    if DEFAULT_GRAPH.is_file():
        return DEFAULT_GRAPH
    legacy_parent = DEFAULT_LEGACY_GRAPH.parent
    if DEFAULT_LEGACY_GRAPH.is_file() and _root_private_or_readonly(legacy_parent):
        ensure_private_dir(DEFAULT_HG_ROOT)
        shutil.copyfile(DEFAULT_LEGACY_GRAPH, DEFAULT_GRAPH)
        os.chmod(DEFAULT_GRAPH, 0o600)
        manifest = DEFAULT_LEGACY_GRAPH.parent / "manifest.sha256"
        if manifest.is_file():
            shutil.copyfile(manifest, DEFAULT_HG_ROOT / "manifest.sha256")
            os.chmod(DEFAULT_HG_ROOT / "manifest.sha256", 0o600)
    return DEFAULT_GRAPH


def _allowed_roots() -> tuple[Path, ...]:
    raw = os.environ.get("OMNI_HYPERGRAPH_ALLOW_ROOTS")
    if raw:
        return tuple(
            Path(part).expanduser().resolve()
            for part in raw.split(os.pathsep)
            if part.strip()
        )
    roots = [DEFAULT_HG_ROOT.resolve()]
    legacy = DEFAULT_LEGACY_GRAPH.parent.resolve()
    if _root_private_or_readonly(legacy):
        roots.append(legacy)
    return tuple(roots)


def _resolve_path(path: str | os.PathLike[str] | None = None) -> Path:
    raw = path or os.environ.get("OMNI_HYPERGRAPH_JSON") or str(DEFAULT_GRAPH)
    if path is None and not Path(raw).expanduser().exists():
        # Migrate the verified legacy public graph into the private default.
        raw = str(_ensure_default_graph())
    try:
        return safe_input_path(raw, _allowed_roots(), must_exist=True)
    except (OSError, UnsafePathError) as exc:
        raise HypergraphError(str(exc)) from exc


def _parse_manifest(path: Path) -> dict[str, str]:
    entries: dict[str, str] = {}
    if not path.is_file():
        return entries
    for line in path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split(None, 1)
        if len(parts) != 2:
            continue
        digest, name = parts
        entries[name.lstrip("*")] = digest.lower()
    return entries


def _manifest_entry(parent: Path, name: str) -> Path:
    """Resolve a manifest entry without allowing escape or symlink redirection."""
    if Path(name).is_absolute() or ".." in Path(name).parts:
        raise HypergraphError(f"manifest entry escapes graph directory: {name!r}")
    candidate = parent / name
    if candidate.is_symlink():
        raise HypergraphError(f"manifest entry is a symlink: {name!r}")
    resolved = candidate.resolve()
    if resolved != parent and parent not in resolved.parents:
        raise HypergraphError(f"manifest entry escapes graph directory: {name!r}")
    return resolved


def _sha256(path: Path) -> str:
    return sha256_file(path, _allowed_roots())


def _verify_manifest(path: Path) -> bool:
    """Verify the graph and every file listed in its manifest.

    Returns True when verified, False when no manifest is present. Raises on a
    manifest that exists but does not cover the graph, lists a missing file,
    contains an unsafe path, or has any SHA-256 mismatch (fail-closed).
    """
    manifest = path.parent / "manifest.sha256"
    if not manifest.is_file():
        return False
    entries = _parse_manifest(manifest)
    if path.name not in entries:
        raise HypergraphError("manifest does not list the graph file")
    missing: list[str] = []
    mismatches: list[str] = []
    for name, digest in entries.items():
        candidate = _manifest_entry(path.parent, name)
        if not candidate.is_file():
            missing.append(name)
            continue
        if _sha256(candidate) != digest:
            mismatches.append(name)
    if missing:
        raise HypergraphError(f"manifest lists missing files: {', '.join(missing)}")
    if mismatches:
        raise HypergraphError(f"SHA256 mismatch for: {', '.join(mismatches)}")
    return True


def _node_summary(node: dict[str, Any]) -> dict[str, Any]:
    return {
        "id": node.get("id"),
        "type": node.get("type"),
        "label": node.get("label"),
        "repo_id": node.get("repo_id"),
        "repo": node.get("repo"),
        "hf_type": node.get("hf_type"),
        "format": node.get("format"),
        "size": node.get("size"),
        "private": node.get("private", False),
    }


def _edge_summary(graph: Hypergraph, edge: dict[str, str]) -> dict[str, Any]:
    source = graph.nodes.get(edge.get("source"), {})
    target = graph.nodes.get(edge.get("target"), {})
    return {
        "source": edge.get("source"),
        "target": edge.get("target"),
        "type": edge.get("type"),
        "source_label": source.get("label"),
        "target_label": target.get("label"),
    }


def _validate_graph(data: dict[str, Any]) -> None:
    if not isinstance(data, dict):
        raise HypergraphError("graph root is not a JSON object")
    if data.get("schema") != SCHEMA:
        raise HypergraphError(f"unsupported schema: {data.get('schema')!r}")
    if data.get("public_hf_only") is not True:
        raise HypergraphError("refusing to serve: public_hf_only is not true")
    if data.get("local_included") is not False:
        raise HypergraphError("refusing to serve: local_included is not false")
    if data.get("requires_private_review") is not False:
        raise HypergraphError("refusing to serve: requires_private_review is not false")

    nodes = data.get("nodes")
    edges = data.get("edges")
    if not isinstance(nodes, list) or not isinstance(edges, list):
        raise HypergraphError("nodes/edges must be lists")

    node_ids: set[str] = set()
    node_by_id: dict[str, dict[str, Any]] = {}
    for node in nodes:
        if not isinstance(node, dict):
            raise HypergraphError("node is not an object")
        node_id = node.get("id")
        if not isinstance(node_id, str) or not node_id:
            raise HypergraphError("node missing id")
        if node_id in node_ids:
            raise HypergraphError(f"duplicate node id: {node_id}")
        node_ids.add(node_id)
        node_by_id[node_id] = node
        if node.get("private") is True:
            raise HypergraphError("refusing to serve: private node present")
        node_type = node.get("type")
        if node_type not in NODE_TYPES:
            raise HypergraphError(f"unsupported node type: {node_type!r}")
        if node_type == "hf_repo":
            if not node.get("repo_id"):
                raise HypergraphError(f"repo node missing repo_id: {node_id}")
            if node.get("hf_type") not in REPO_TYPES:
                raise HypergraphError(f"repo node missing hf_type: {node_id}")
        else:
            if not node.get("repo"):
                raise HypergraphError(f"file node missing repo: {node_id}")
            if not node.get("label"):
                raise HypergraphError(f"file node missing label: {node_id}")

    for node in nodes:
        if node.get("type") == "hf_file":
            if node["repo"] not in node_by_id:
                raise HypergraphError(f"file node parent repo missing: {node['id']}")
            if node_by_id[node["repo"]].get("type") != "hf_repo":
                raise HypergraphError(f"file node parent is not a repo: {node['id']}")

    edge_keys: set[tuple[str, str, str]] = set()
    for edge in edges:
        if not isinstance(edge, dict):
            raise HypergraphError("edge is not an object")
        source = edge.get("source")
        target = edge.get("target")
        edge_type = edge.get("type")
        if source not in node_ids or target not in node_ids:
            raise HypergraphError(f"edge endpoint missing: {source} -> {target}")
        if edge_type not in EDGE_TYPES:
            raise HypergraphError(f"unsupported edge type: {edge_type!r}")
        key = (source, target, edge_type)
        if key in edge_keys:
            raise HypergraphError(f"duplicate edge: {key}")
        edge_keys.add(key)
        if edge_type == "contains":
            source_node = node_by_id[source]
            target_node = node_by_id[target]
            if source_node.get("type") != "hf_repo" or target_node.get("type") != "hf_file":
                raise HypergraphError(f"contains must connect repo -> file: {source} -> {target}")
        else:
            source_node = node_by_id[source]
            target_node = node_by_id[target]
            if (
                source_node.get("type") != "hf_repo"
                or target_node.get("type") != "hf_repo"
                or source_node.get("repo_id") != target_node.get("repo_id")
            ):
                raise HypergraphError(f"same_repo_id must connect repos with the same id: {source} <-> {target}")

    contains_sources: dict[str, set[str]] = defaultdict(set)
    for edge in edges:
        if edge["type"] == "contains":
            contains_sources[edge["target"]].add(edge["source"])
    for node in nodes:
        if node.get("type") == "hf_file" and node["repo"] not in contains_sources.get(node["id"], set()):
            raise HypergraphError(f"file node missing contains edge from its repo: {node['id']}")

    # Internal path-like values are a sanitization/privacy tripwire.
    for node in nodes:
        blob = json.dumps(node, ensure_ascii=False, sort_keys=True)
        if re.search(r"(?<![\w.])(/home|/tmp|/content)/\S+", blob):
            raise HypergraphError("refusing to serve: internal path-like value in node")


class Hypergraph:
    """In-memory read-only view of a validated public hypergraph."""

    def __init__(self, path: str | os.PathLike[str] | None = None) -> None:
        self.path = _resolve_path(path)
        self.manifest_verified = _verify_manifest(self.path)
        try:
            raw = json.loads(self.path.read_text(encoding="utf-8"))
        except json.JSONDecodeError as exc:
            raise HypergraphError(f"invalid JSON in {self.path}: {exc}") from exc
        _validate_graph(raw)
        self.data = raw
        self.nodes = {node["id"]: node for node in raw["nodes"]}
        self.edges = list(raw["edges"])
        self.edges_by_source: dict[str, list[dict[str, str]]] = defaultdict(list)
        self.edges_by_target: dict[str, list[dict[str, str]]] = defaultdict(list)
        for edge in self.edges:
            self.edges_by_source[edge["source"]].append(edge)
            self.edges_by_target[edge["target"]].append(edge)
        self.repo_nodes = [
            node for node in raw["nodes"] if node.get("type") == "hf_repo"
        ]
        self.repos_by_id: dict[str, list[dict[str, Any]]] = defaultdict(list)
        for node in self.repo_nodes:
            self.repos_by_id[node["repo_id"]].append(node)
        self.files_by_repo: dict[str, list[dict[str, Any]]] = defaultdict(list)
        for node in raw["nodes"]:
            if node.get("type") == "hf_file" and node.get("repo") in self.nodes:
                self.files_by_repo[node["repo"]].append(node)

        declared = raw.get("stats") or {}
        expected = {
            "hf_repos": len(self.repo_nodes),
            "hf_files": sum(len(files) for files in self.files_by_repo.values()),
            "unique_repo_ids": len(self.repos_by_id),
            "duplicate_repo_id_groups": sum(
                1 for members in self.repos_by_id.values() if len(members) > 1
            ),
            "same_repo_id_edges": sum(
                1 for edge in self.edges if edge["type"] == "same_repo_id"
            ),
        }
        checks = {
            key: declared.get(key) == value
            for key, value in expected.items()
            if key in declared
        }
        if checks and not all(checks.values()):
            raise HypergraphError(f"graph stats do not match content: {checks}")
        self.stats_checks = checks

    def _coverage(self) -> dict[str, Any]:
        nodes = list(self.nodes.values())
        total = len(nodes)
        sha256_nonempty = sum(1 for node in nodes if node.get("sha256"))
        oid_nonnull = sum(1 for node in nodes if node.get("oid"))
        last_modified_nonempty = sum(
            1 for node in nodes if node.get("last_modified")
        )
        return {
            "nodes": total,
            "sha256_nonempty": sha256_nonempty,
            "oid_nonnull": oid_nonnull,
            "last_modified_nonempty": last_modified_nonempty,
            "sha256_coverage": round(sha256_nonempty / total, 6) if total else 0.0,
            "oid_coverage": round(oid_nonnull / total, 6) if total else 0.0,
            "last_modified_coverage": (
                round(last_modified_nonempty / total, 6) if total else 0.0
            ),
        }

    def _warnings(self) -> list[str]:
        warnings: list[str] = []
        if not self.manifest_verified:
            warnings.append("manifest not found; SHA-256 not verified")
        coverage = self._coverage()
        if coverage["nodes"] and coverage["sha256_nonempty"] == 0:
            warnings.append(
                "node_sha256_coverage_zero (manifest covers package files, "
                "not per-node hashes)"
            )
        declared = self.data.get("stats") or {}
        if declared.get("hf_errors"):
            warnings.append(f"hf_errors={declared.get('hf_errors')} (listing errors recorded)")
        return warnings

    def summary(self) -> dict[str, Any]:
        node_types = Counter(node.get("type") for node in self.nodes.values())
        repo_types = Counter(node.get("hf_type") for node in self.repo_nodes)
        edge_types = Counter(edge["type"] for edge in self.edges)
        files = sum(len(files) for files in self.files_by_repo.values())
        unique_repo_ids = len(self.repos_by_id)
        duplicate_groups = sum(
            1 for members in self.repos_by_id.values() if len(members) > 1
        )
        same_repo_edges = sum(
            1 for edge in self.edges if edge["type"] == "same_repo_id"
        )
        return {
            "ok": True,
            "schema": self.data.get("schema"),
            "generated_at": self.data.get("generated_at"),
            "author": self.data.get("author"),
            "public_only": True,
            "local_included": False,
            "requires_private_review": False,
            "manifest_verified": self.manifest_verified,
            "counts": {
                "nodes": len(self.nodes),
                "files": files,
                "repos": len(self.repo_nodes),
                "unique_repo_ids": unique_repo_ids,
                "duplicate_repo_id_groups": duplicate_groups,
                "same_repo_id_edges": same_repo_edges,
                "edges": len(self.edges),
            },
            "by_type": {
                "nodes": dict(node_types),
                "edges": dict(edge_types),
                "repos": dict(repo_types),
            },
            "hf_listing_snapshot": self.data.get("hf_listing_snapshot"),
            "stats_match": bool(self.stats_checks) and all(self.stats_checks.values()),
            "stats_checks": self.stats_checks,
            "coverage": self._coverage(),
            "warnings": self._warnings(),
        }

    def check(self, include_path: bool = False) -> dict[str, Any]:
        result: dict[str, Any] = self.summary()
        if include_path:
            result["path"] = str(self.path)
        return {"ok": True, **result}

    def search(
        self,
        query: str,
        limit: int = 20,
        node_type: str | None = None,
        hf_type: str | None = None,
    ) -> list[dict[str, Any]]:
        needle = (query or "").strip().lower()
        if not needle:
            raise HypergraphError("query is required")
        try:
            limit = max(1, min(int(limit), MAX_LIMIT))
        except (TypeError, ValueError) as exc:
            raise HypergraphError("limit must be an integer") from exc
        if node_type is not None and node_type not in NODE_TYPES:
            raise HypergraphError(f"unknown node_type: {node_type!r}")
        if hf_type is not None and hf_type not in REPO_TYPES:
            raise HypergraphError(f"unknown hf_type: {hf_type!r}")
        results: list[dict[str, Any]] = []
        for node in self.nodes.values():
            if node_type is not None and node.get("type") != node_type:
                continue
            if hf_type is not None and node.get("hf_type") != hf_type:
                continue
            haystack = " ".join(
                str(node.get(key, ""))
                for key in ("id", "label", "repo_id", "repo", "format")
            ).lower()
            tags = node.get("tags")
            if isinstance(tags, list):
                haystack += " " + " ".join(str(tag) for tag in tags).lower()
            if needle in haystack:
                results.append(_node_summary(node))
                if len(results) >= limit:
                    break
        return results

    def neighbors(
        self,
        node_id: str,
        limit: int = 100,
    ) -> dict[str, Any]:
        if node_id not in self.nodes:
            raise HypergraphError(f"unknown node id: {node_id}")
        try:
            limit = max(1, min(int(limit), MAX_LIMIT))
        except (TypeError, ValueError) as exc:
            raise HypergraphError("limit must be an integer") from exc
        edges = self.edges_by_source.get(node_id, []) + self.edges_by_target.get(node_id, [])
        seen: set[tuple[str, str, str]] = set()
        result: list[dict[str, Any]] = []
        for edge in edges:
            key = (edge["source"], edge["target"], edge["type"])
            if key in seen:
                continue
            seen.add(key)
            other_id = edge["target"] if edge["source"] == node_id else edge["source"]
            result.append(
                {
                    "edge": _edge_summary(self, edge),
                    "other": _node_summary(self.nodes[other_id]),
                    "direction": "outgoing" if edge["source"] == node_id else "incoming",
                }
            )
            if len(result) >= limit:
                break
        return {
            "ok": True,
            "node": _node_summary(self.nodes[node_id]),
            "count": len(result),
            "edges": result,
        }

    def repo(
        self,
        repo_id: str,
        include_files: bool = True,
        max_files: int = 500,
    ) -> dict[str, Any]:
        matches = self.repos_by_id.get(repo_id)
        if not matches:
            raise HypergraphError(f"unknown repo_id: {repo_id}")
        try:
            max_files = max(0, min(int(max_files), MAX_FILES))
        except (TypeError, ValueError) as exc:
            raise HypergraphError("max_files must be an integer") from exc
        repos: list[dict[str, Any]] = []
        total_files = 0
        truncated = False
        for repo_node in matches:
            all_files = [
                self.nodes[edge["target"]]
                for edge in self.edges_by_source.get(repo_node["id"], [])
                if edge["type"] == "contains"
                and self.nodes.get(edge["target"], {}).get("type") == "hf_file"
            ]
            all_files.sort(key=lambda node: str(node.get("label", "")))
            aliases = [
                _edge_summary(self, edge)
                for edge in self.edges_by_source.get(repo_node["id"], [])
                + self.edges_by_target.get(repo_node["id"], [])
                if edge["type"] == "same_repo_id"
            ]
            if include_files:
                if len(all_files) > max_files:
                    truncated = True
                    files = all_files[:max_files]
                else:
                    files = all_files
            else:
                files = []
            total_files += len(all_files)
            repos.append(
                {
                    "node": _node_summary(repo_node),
                    "file_count": len(files) if include_files else 0,
                    "files": [_node_summary(node) for node in files] if include_files else [],
                    "same_repo_id": aliases,
                }
            )
        return {
            "ok": True,
            "repo_id": repo_id,
            "repos": repos,
            "total_files": total_files,
            "truncated": truncated,
        }

    def file(self, node_id: str) -> dict[str, Any]:
        node = self.nodes.get(node_id)
        if node is None:
            raise HypergraphError(f"unknown node id: {node_id}")
        if node.get("type") != "hf_file":
            raise HypergraphError("node is not an hf_file; use repo() for a repo")
        parents = [
            edge
            for edge in self.edges_by_target.get(node_id, [])
            if edge["type"] == "contains"
        ]
        repo_node = self.nodes.get(parents[0]["source"]) if parents else None
        return {
            "ok": True,
            "file": _node_summary(node),
            "repo": _node_summary(repo_node) if repo_node else None,
            "incoming_edges": [
                _edge_summary(self, edge) for edge in self.edges_by_target.get(node_id, [])
            ],
        }


def _tool(function: Callable[[], dict[str, Any]]) -> dict[str, Any]:
    try:
        return function()
    except HypergraphError as exc:
        return {"ok": False, "error": str(exc)}


def run_mcp_server() -> None:
    from mcp.server.fastmcp import FastMCP

    mcp = FastMCP("omnimind-hypergraph")
    graph: Hypergraph | None = None

    def get_graph() -> Hypergraph:
        nonlocal graph
        if graph is None:
            graph = Hypergraph()
        return graph

    @mcp.tool()
    def hypergraph_summary() -> dict[str, Any]:
        """Return counts, snapshot, and integrity status for the public hypergraph."""
        return _tool(lambda: get_graph().summary())

    @mcp.tool()
    def hypergraph_search(
        query: str,
        limit: int = 20,
        node_type: str | None = None,
        hf_type: str | None = None,
    ) -> dict[str, Any]:
        """Search public repo/file nodes by id, label, repo id, format, or tags."""
        def run() -> dict[str, Any]:
            results = get_graph().search(
                query,
                limit=limit,
                node_type=node_type,
                hf_type=hf_type,
            )
            return {
                "ok": True,
                "query": query,
                "count": len(results),
                "results": results,
            }
        return _tool(run)

    @mcp.tool()
    def hypergraph_neighbors(node_id: str, limit: int = 100) -> dict[str, Any]:
        """Return edges around a public node id (contains/same_repo_id)."""
        def run() -> dict[str, Any]:
            return get_graph().neighbors(node_id, limit=limit)
        return _tool(run)

    @mcp.tool()
    def hypergraph_repo(
        repo_id: str,
        include_files: bool = True,
        max_files: int = 500,
    ) -> dict[str, Any]:
        """Return public repo nodes, files, and same_repo_id aliases for a repo id."""
        def run() -> dict[str, Any]:
            return get_graph().repo(
                repo_id,
                include_files=include_files,
                max_files=max_files,
            )
        return _tool(run)

    @mcp.tool()
    def hypergraph_file(node_id: str) -> dict[str, Any]:
        """Return a public file node and its parent repo."""
        def run() -> dict[str, Any]:
            return get_graph().file(node_id)
        return _tool(run)

    @mcp.tool()
    def hypergraph_check() -> dict[str, Any]:
        """Validate/verify the loaded public graph and report its status."""
        return _tool(lambda: get_graph().check())

    mcp.run(transport="stdio")


def _emit(value: dict[str, Any]) -> None:
    print(json.dumps(value, ensure_ascii=False, indent=2, default=str))


def main(argv: Iterable[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Read-only public AVMM hypergraph MCP/CLI",
    )
    parser.add_argument("--graph", default=None, help="path to hypergraph-public.json")
    parser.add_argument(
        "--cli",
        choices=("summary", "search", "neighbors", "repo", "file", "check"),
        help="run a CLI mode instead of starting the MCP server",
    )
    parser.add_argument("query", nargs="?", help="query/search/neighbor/repo/file id")
    parser.add_argument("--limit", type=int, default=20, help="max results (<=200)")
    parser.add_argument("--max-files", type=int, default=500, help="max files for repo (<=5000)")
    parser.add_argument("--node-type", choices=sorted(NODE_TYPES), help="filter search by node type")
    parser.add_argument("--hf-type", choices=sorted(REPO_TYPES), help="filter search by repo type")
    parser.add_argument("--no-files", action="store_true", help="repo: omit file rows")
    args = parser.parse_args(list(argv) if argv is not None else None)

    if args.cli is None:
        run_mcp_server()
        return 0

    try:
        graph = Hypergraph(args.graph)
        if args.cli == "summary":
            output = graph.summary()
        elif args.cli == "check":
            output = graph.check(include_path=True)
        elif args.cli == "search":
            if not args.query:
                parser.error("query is required for --cli search")
            results = graph.search(
                args.query,
                limit=args.limit,
                node_type=args.node_type,
                hf_type=args.hf_type,
            )
            output = {
                "ok": True,
                "query": args.query,
                "count": len(results),
                "results": results,
            }
        elif args.cli == "neighbors":
            if not args.query:
                parser.error("query is required for --cli neighbors")
            output = graph.neighbors(args.query, limit=args.limit)
        elif args.cli == "repo":
            if not args.query:
                parser.error("query is required for --cli repo")
            output = graph.repo(
                args.query,
                include_files=not args.no_files,
                max_files=args.max_files,
            )
        elif args.cli == "file":
            if not args.query:
                parser.error("query is required for --cli file")
            output = graph.file(args.query)
        else:  # pragma: no cover - argparse enforces the choices
            parser.error(f"unknown cli mode: {args.cli}")
    except (HypergraphError, OSError) as exc:
        _emit({"ok": False, "error": str(exc)})
        return 3
    _emit(output)
    return 0


if __name__ == "__main__":
    sys.exit(main())