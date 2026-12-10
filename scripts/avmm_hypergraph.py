#!/usr/bin/env python3
# SPDX-License-Identifier: CC-BY-NC-ND-4.0
"""Build a read-only AVMM hypergraph of public HF repos and local repos/reports.

Nodes: repos, files, roots. Edges: contains. Public-only by default; local
paths are relative to a root label (no absolute local paths). The output is
self-sanitized (tokens/IPs/internal paths/PIDs) before writing.
"""
from __future__ import annotations

import argparse
import json
import os
import stat
import subprocess
import sys
import tempfile
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

try:
    import pyarrow as pa
    import pyarrow.parquet as pq
except Exception:  # noqa: BLE001  # pragma: no cover - optional pyarrow import
    pa = None
    pq = None

sys.path.insert(0, str(Path(__file__).resolve().parent))
from sanitize_for_upload import scan_parquet, scan_text

EXCLUDE_DIRS = {
    ".git", ".hg", ".svn", "target", "node_modules", "__pycache__", ".venv",
    "venv", "dist", "build", ".mypy_cache", ".pytest_cache", ".ipynb_checkpoints",
    "site-packages", "coverage", "htmlcov", "wandb",
}
INCLUDE_SUFFIXES = {
    ".md", ".markdown", ".txt", ".rst", ".org", ".py", ".rs", ".toml", ".cfg",
    ".ini", ".yaml", ".yml", ".json", ".jsonl", ".ndjson", ".csv", ".tsv",
    ".sql", ".sh", ".bash", ".zsh", ".ts", ".js", ".jsx", ".tsx", ".html",
    ".css", ".cpp", ".cc", ".cxx", ".c", ".h", ".hpp", ".java", ".kt", ".go",
    ".rb", ".php", ".pl", ".lua", ".tex", ".bib", ".cmake", ".mk", ".proto",
    ".log", ".ipynb", ".parquet", ".sqlite", ".sqlite3", ".db", ".zip", ".tar",
    ".gz", ".tgz",
}
PRIORITY_TERMS = ("report", "audit", "review", "study", "docs", "readme", "notes")


def _now() -> str:
    return datetime.now(UTC).replace(microsecond=0).isoformat()


def _sha256(path: Path, limit: int = 2_000_000) -> str | None:
    try:
        if path.stat().st_size > limit:
            return None
        import hashlib

        h = hashlib.sha256()
        with path.open("rb") as fh:
            for chunk in iter(lambda: fh.read(1024 * 1024), b""):
                h.update(chunk)
        return h.hexdigest()
    except OSError:
        return None


def _fmt_size(n: int) -> str:
    for unit in ("B", "KiB", "MiB", "GiB"):
        if n < 1024 or unit == "GiB":
            return f"{n:.1f}{unit}" if unit != "B" else f"{n}B"
        n /= 1024
    return f"{n:.1f}GiB"


def _priority(path: Path) -> int:
    name = path.name.lower()
    if any(term in name for term in PRIORITY_TERMS):
        return 0
    if path.suffix.lower() in {".md", ".txt", ".rst", ".jsonl", ".csv", ".log"}:
        return 1
    if path.suffix.lower() in {".py", ".rs", ".toml", ".yaml", ".yml", ".sql", ".sh"}:
        return 2
    return 3


def _git_info(root: Path) -> dict[str, Any]:
    info: dict[str, Any] = {"is_git": (root / ".git").exists()}
    if not info["is_git"]:
        return info
    def git(*args: str) -> str | None:
        try:
            return subprocess.check_output(
                ["git", "-C", str(root), *args],
                text=True,
                stderr=subprocess.DEVNULL,
                timeout=10,
            ).strip()
        except Exception:  # noqa: BLE001  # optional git metadata failure
            return None
    info["head"] = git("rev-parse", "HEAD")
    info["branch"] = git("rev-parse", "--abbrev-ref", "HEAD")
    status = git("status", "--porcelain")
    info["dirty"] = bool(status)
    info["dirty_entries"] = len(status.splitlines()) if status else 0
    return info


def _hf_items(api, author: str, include_private: bool) -> dict[str, list[tuple[str, Any]]]:
    items: dict[str, list[tuple[str, Any]]] = {"model": [], "dataset": [], "space": []}
    for repo_type, fetcher in (
        ("model", api.list_models),
        ("dataset", api.list_datasets),
        ("space", api.list_spaces),
    ):
        try:
            rows = fetcher(author=author, limit=1000)
        except TypeError:
            try:
                rows = fetcher(limit=1000)
            except Exception as exc:  # noqa: BLE001  # optional listing failure
                print(f"WARN: {repo_type} list failed: {exc}", file=sys.stderr)
                continue
        except Exception as exc:  # noqa: BLE001  # optional listing failure
            print(f"WARN: {repo_type} list failed: {exc}", file=sys.stderr)
            continue
        for item in rows:
            if not str(getattr(item, "id", "")).startswith(author + "/"):
                continue
            if not include_private and getattr(item, "private", False):
                continue
            items[repo_type].append((repo_type, item))
    return items


def _hf_files(api, repo_id: str, repo_type: str) -> tuple[list[dict[str, Any]], str | None]:
    try:
        tree = api.list_repo_tree(repo_id, repo_type=repo_type, recursive=True)
    except Exception as exc:  # noqa: BLE001
        return [], str(exc)
    files: list[dict[str, Any]] = []
    for entry in tree:
        path = getattr(entry, "path", None)
        if not path:
            continue
        size = getattr(entry, "size", None)
        if size is None:
            continue  # folder
        files.append(
            {
                "path": path,
                "size": int(size),
                "format": path.lower().rsplit(".", 1)[-1] if "." in Path(path).name else "",
                "oid": getattr(entry, "oid", None),
                "last_modified": str(getattr(entry, "last_modified", "") or ""),
            }
        )
    return files, None


def build_hf(
    api, author: str, include_private: bool, max_repos_per_type: int, tree: bool
) -> tuple[list[dict], list[dict], dict]:
    nodes: list[dict] = []
    edges: list[dict] = []
    stats = {
        "hf_repos": 0,
        "hf_files": 0,
        "hf_errors": 0,
        "hf_repos_by_type": {},
        "hf_available_by_type": {},
        "unique_repo_ids": 0,
        "duplicate_repo_id_groups": 0,
        "same_repo_id_edges": 0,
    }
    items_by_type = _hf_items(api, author, include_private)
    stats["hf_available_by_type"] = {k: len(v) for k, v in items_by_type.items()}
    node_ids: set[str] = set()
    repo_ids: dict[str, list[str]] = {}
    for repo_type, items in items_by_type.items():
        selected = items[:max_repos_per_type]
        stats["hf_repos_by_type"][repo_type] = len(selected)
        for _, item in selected:
            repo_id = item.id
            node_id = f"hf:{repo_type}:{repo_id}"
            if node_id in node_ids:
                continue
            node_ids.add(node_id)
            node = {
                "id": node_id,
                "type": "hf_repo",
                "hf_type": repo_type,
                "label": repo_id,
                "repo_id": repo_id,
                "private": bool(getattr(item, "private", False)),
                "last_modified": str(getattr(item, "lastModified", "") or ""),
                "downloads": int(getattr(item, "downloads", 0) or 0),
                "likes": int(getattr(item, "likes", 0) or 0),
                "tags": list(getattr(item, "tags", []) or [])[:50],
            }
            nodes.append(node)
            stats["hf_repos"] += 1
            repo_ids.setdefault(repo_id, []).append(node_id)
            files: list[dict] = []
            error = None
            if tree:
                files, error = _hf_files(api, repo_id, repo_type)
                if error:
                    stats["hf_errors"] += 1
                    node["tree_error"] = error
            for f in files:
                fname = f"hf:{repo_type}:{repo_id}::{f['path']}"
                nodes.append(
                    {
                        "id": fname,
                        "type": "hf_file",
                        "repo": node_id,
                        "label": f["path"],
                        "format": f["format"],
                        "size": f["size"],
                        "oid": f["oid"],
                        "last_modified": f["last_modified"],
                    }
                )
                edges.append({"source": node_id, "target": fname, "type": "contains"})
                stats["hf_files"] += 1
    for repo_id, ids in repo_ids.items():
        stats["unique_repo_ids"] += 1
        if len(ids) > 1:
            stats["duplicate_repo_id_groups"] += 1
            for target in ids[1:]:
                edges.append({"source": ids[0], "target": target, "type": "same_repo_id"})
                stats["same_repo_id_edges"] += 1
    return nodes, edges, stats


def build_local(
    roots: list[Path],
    max_files: int,
    max_hash: int,
) -> tuple[list[dict], list[dict], dict]:
    nodes: list[dict] = []
    edges: list[dict] = []
    stats = {"local_roots": 0, "local_repos": 0, "local_files": 0, "local_errors": 0}
    for root in roots:
        root = Path(root).expanduser()
        if not root.exists():
            continue
        label = root.name
        stats["local_roots"] += 1
        git = _git_info(root)
        if git["is_git"]:
            stats["local_repos"] += 1
        nodes.append(
            {
                "id": f"local:{label}",
                "type": "local_repo" if git["is_git"] else "local_tree",
                "label": label,
                "root_label": label,
                **{k: v for k, v in git.items() if k != "is_git"},
            }
        )
        candidates: list[tuple[int, int, Path]] = []
        for dirpath, dirnames, filenames in os.walk(root):
            dirnames[:] = sorted(d for d in dirnames if d not in EXCLUDE_DIRS)
            for filename in sorted(filenames):
                path = Path(dirpath) / filename
                if path.suffix.lower() not in INCLUDE_SUFFIXES:
                    continue
                try:
                    if not path.is_file() or path.stat().st_size > 50_000_000:
                        continue
                    size = path.stat().st_size
                except OSError:
                    continue
                rel = path.relative_to(root).as_posix()
                candidates.append((_priority(path), size, path))
                if len(candidates) >= max_files * 4:
                    break
            if len(candidates) >= max_files * 4:
                break
        candidates.sort(key=lambda x: (x[0], x[1], str(x[2])))
        for _, _, path in candidates[:max_files]:
            try:
                rel = path.relative_to(root).as_posix()
                size = path.stat().st_size
            except (OSError, ValueError):
                continue
            node_id = f"local:{label}::{rel}"
            nodes.append(
                {
                    "id": node_id,
                    "type": "local_file",
                    "repo": f"local:{label}",
                    "label": rel,
                    "root_label": label,
                    "format": path.suffix.lower().lstrip(".") or "none",
                    "size": size,
                    "sha256": _sha256(path, max_hash),
                }
            )
            edges.append({"source": f"local:{label}", "target": node_id, "type": "contains"})
            stats["local_files"] += 1
    return nodes, edges, stats


def _write_parquet(nodes: list[dict], edges: list[dict], out_json: Path) -> Path | None:
    if pa is None:
        return None
    node_rows = [
        {
            "id": n.get("id", ""),
            "type": n.get("type", ""),
            "label": n.get("label", ""),
            "repo": n.get("repo", ""),
            "root_label": n.get("root_label", ""),
            "format": n.get("format", ""),
            "size": n.get("size") if isinstance(n.get("size"), int) else None,
            "sha256": n.get("sha256") or "",
            "meta": json.dumps({k: v for k, v in n.items() if k not in {"id", "type", "label", "repo", "root_label", "format", "size", "sha256"}}, ensure_ascii=False),
        }
        for n in nodes
    ]
    edge_rows = [
        {"source": e.get("source", ""), "target": e.get("target", ""), "type": e.get("type", "")}
        for e in edges
    ]
    out_parquet = out_json.with_suffix(".parquet")
    pq.write_table(pa.Table.from_pylist(node_rows), out_parquet)
    pq.write_table(pa.Table.from_pylist(edge_rows), out_parquet.with_name(edges_name(out_parquet)))
    return out_parquet


def edges_name(parquet: Path) -> str:
    return parquet.name.replace(".parquet", ".edges.parquet")


def _ensure_safe_ancestors(path: Path) -> None:
    """Refuse paths below a non-sticky group/world-writable directory."""
    current = path.parent
    while True:
        if current.is_symlink():
            raise ValueError(f"refusing symlink parent directory: {current}")
        if current.exists():
            st = current.stat()
            if not stat.S_ISDIR(st.st_mode):
                raise ValueError(f"not a directory: {current}")
            if (st.st_mode & 0o022) and not (st.st_mode & stat.S_ISVTX):
                raise ValueError(
                    "parent directory is group/world-writable without sticky bit: "
                    f"{current}"
                )
            if current.parent == current:
                return
            current = current.parent
        else:
            if current.parent == current:
                return
            current = current.parent


def _ensure_private_dir(path: Path, *, create: bool = True) -> Path:
    """Return *path* as a private (0700) directory, or fail closed.

    Existing directories must be owned by the current user and must be private
    (no group/other permissions). Missing directories are created with mode 0700
    explicitly, never relying on the process umask. Symlinks are rejected.
    """
    path = path.expanduser()
    if path.is_symlink():
        raise ValueError(f"refusing symlink directory: {path}")
    _ensure_safe_ancestors(path)

    if path.exists():
        st = path.stat()
        if not stat.S_ISDIR(st.st_mode):
            raise ValueError(f"not a directory: {path}")
        if st.st_uid != os.geteuid():
            raise ValueError(f"directory not owned by current user: {path}")
        if st.st_mode & 0o077:
            raise ValueError(f"directory is not private (group/other permissions): {path}")
        return path

    if not create:
        raise FileNotFoundError(path)

    missing: list[Path] = []
    current = path
    while True:
        if current.is_symlink():
            raise ValueError(f"refusing symlink directory: {current}")
        if current.exists():
            break
        missing.append(current)
        if current.parent == current:
            break
        current = current.parent

    for directory in reversed(missing):
        try:
            directory.mkdir(mode=0o700)
        except FileExistsError:
            pass
        if directory.is_symlink() or not directory.is_dir():
            raise ValueError(f"not a directory: {directory}")
        os.chmod(directory, 0o700)

    st = path.lstat()
    if not stat.S_ISDIR(st.st_mode):
        raise ValueError(f"not a directory: {path}")
    if st.st_uid != os.geteuid():
        raise ValueError(f"directory not owned by current user: {path}")
    if st.st_mode & 0o077:
        raise ValueError(f"directory is not private (group/other permissions): {path}")
    return path


def _safe_output_path(path: Path) -> Path:
    """Validate *path* for writing and return a symlink-free, private-parent path."""
    path = path.expanduser()
    if path.is_symlink():
        raise ValueError(f"refusing symlink output path: {path}")
    parent = path.parent.resolve()
    _ensure_private_dir(parent)
    candidate = parent / path.name
    if candidate.is_symlink():
        raise ValueError(f"refusing symlink output path: {candidate}")
    if candidate.exists() and candidate.is_dir():
        raise ValueError(f"output path is a directory: {candidate}")
    return candidate


def main() -> int:
    parser = argparse.ArgumentParser(description="Build the AVMM hypergraph (public first).")
    parser.add_argument("--author", default=os.environ.get("OMNI_KNOWLEDGE_AUTHOR", "fabricioslv"))
    parser.add_argument("--include-private", action="store_true")
    parser.add_argument("--max-repos", type=int, default=1000, help="max repos per type (model/dataset/space)")
    parser.add_argument("--no-tree", action="store_true", help="repo-level metadata only")
    parser.add_argument("--include-local", action="store_true", help="include local repos/files (private/full phase)")
    parser.add_argument("--local-roots", action="append", default=None)
    parser.add_argument("--max-local-files", type=int, default=2000)
    parser.add_argument("--max-hash-bytes", type=int, default=2_000_000)
    parser.add_argument("--out", type=Path, default=None)
    parser.add_argument("--allow-risky", action="store_true")
    args = parser.parse_args()

    # CLI-supplied paths are untrusted when this tool is driven by an LLM:
    # validate roots and outputs before any filesystem access.
    roots: list[Path] = []
    if args.include_local:
        raw_roots = args.local_roots or [
            "/content/omnimind-native",
            "/content/omni_worker",
            "/content/OMNIMIND-KILOMBO-LIVE",
            "/content/Doxihewu-OmniMind-Kernel",
        ]
        for raw in raw_roots:
            root = Path(raw).expanduser()
            if root.is_symlink():
                print(f"ERROR: local root must not be a symlink: {root}", file=sys.stderr)
                return 2
            if not root.exists():
                print(f"WARN: local root not found: {root}", file=sys.stderr)
                continue
            if not root.is_dir():
                print(f"ERROR: local root not a directory: {root}", file=sys.stderr)
                return 2
            roots.append(root.resolve())
        if not roots:
            print("ERROR: no valid local roots", file=sys.stderr)
            return 2

    if args.out is None:
        out_json = Path(tempfile.mkdtemp(prefix="avmm-hypergraph-")) / "hypergraph.json"
    else:
        out_json = _safe_output_path(args.out)
    print("HF listing...", file=sys.stderr)
    try:
        from huggingface_hub import HfApi

        api = HfApi(token=os.environ.get("HF_TOKEN") or None)
        hf_nodes, hf_edges, hf_stats = build_hf(
            api, args.author, args.include_private, args.max_repos, not args.no_tree
        )
    except Exception as exc:  # noqa: BLE001
        print(f"WARN: HF unavailable: {exc}", file=sys.stderr)
        hf_nodes, hf_edges, hf_stats = [], [], {"hf_repos": 0, "hf_files": 0, "hf_errors": 1}

    print("Local inventory...", file=sys.stderr)
    if args.include_local:
        local_nodes, local_edges, local_stats = build_local(
            roots, args.max_local_files, args.max_hash_bytes
        )
    else:
        local_nodes, local_edges = [], []
        local_stats = {"local_roots": 0, "local_repos": 0, "local_files": 0, "local_errors": 0}
    nodes = hf_nodes + local_nodes
    edges = hf_edges + local_edges
    generated_at = _now()
    graph = {
        "schema": "avmm-hypergraph-v1",
        "generated_at": generated_at,
        "author": args.author,
        "public_hf_only": not args.include_private and not args.include_local,
        "local_included": args.include_local,
        "requires_private_review": bool(args.include_private or args.include_local),
        "hf_listing_snapshot": {
            "author": args.author,
            "public_only": not args.include_private,
            "available_by_type": hf_stats.get("hf_available_by_type", {}),
            "included_by_type": hf_stats.get("hf_repos_by_type", {}),
            "max_repos_per_type": args.max_repos,
            "snapshot_at": generated_at,
        },
        "nodes": nodes,
        "edges": edges,
        "stats": {**hf_stats, **local_stats},
        "policy": "docs/AVMM_DATA_POLICY.md",
    }

    # Self-sanitize the JSON payload before writing.
    text = json.dumps(graph, ensure_ascii=False, indent=2)
    findings = scan_text(text, [])
    if findings and not args.allow_risky:
        print(f"SANITIZE: {len(findings)} risky findings in hypergraph; refusing to write", file=sys.stderr)
        for f in findings[:20]:
            print(f"  {f}", file=sys.stderr)
        return 2
    out_json.write_text(text, encoding="utf-8")
    parquet = _write_parquet(nodes, edges, out_json)
    if parquet is not None:
        pfind = scan_parquet(parquet, [])
        if pfind and not args.allow_risky:
            print(f"SANITIZE: {len(pfind)} risky findings in parquet", file=sys.stderr)
            return 2

    print(
        json.dumps(
            {
                "ok": True,
                "out_json": str(out_json),
                "out_parquet": str(parquet) if parquet else None,
                "stats": graph["stats"],
                "nodes": len(nodes),
                "edges": len(edges),
                "risky_findings": len(findings),
            },
            ensure_ascii=False,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())