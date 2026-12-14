#!/usr/bin/env python3
"""
OmniMind State MCP (read-only).

Leitura leve do estado do sistema, sem escrita e sem mutação de kernel:

- kernel ternário: /proc/omnimind/ternary_state (real) ou arquivo simulado;
- SQLite gemelo/machine: schema, consultas SELECT/PRAGMA e integridade/migrations;
- GGUF: arquitetura, camadas, hidden/FFN, contexto, heads e contagem de params;
- NPZ de ativações: formas, metadados e um resumo numericot (sem derrubar vetores).

Uso como servidor MCP stdio:
    python3 mcp/omnimind_state_mcp.py

Uso CLI (testes/diagnostico):
    python3 mcp/omnimind_state_mcp.py --cli kernel-sources
    python3 mcp/omnimind_state_mcp.py --cli kernel --path ~/.local/share/omnimind/ternary_state
    python3 mcp/omnimind_state_mcp.py --cli sqlite-tables --db data/monitor/sovereign_gemelo_runtime.sqlite
    python3 mcp/omnimind_state_mcp.py --cli sql --db ... --sql "SELECT * FROM _migrations"
    python3 mcp/omnimind_state_mcp.py --cli db-integrity --db ...
    python3 mcp/omnimind_state_mcp.py --cli gguf --path model.gguf
    python3 mcp/omnimind_state_mcp.py --cli activations --limit 5
    python3 mcp/omnimind_state_mcp.py --cli models --models-dir /content/models

Toda ferramenta fecha a conexao SQLite em modo read-only e recusa statements
que nao sejam SELECT/WITH/DESCRIBE/SHOW/PRAGMA.
"""
from __future__ import annotations

import argparse
import json
import logging
import os
import sqlite3
from pathlib import Path
from typing import Any

logger = logging.getLogger(__name__)

REPO_ROOT = Path(__file__).resolve().parents[1]
DEFAULT_GEMELO_DB = Path(
    os.environ.get("OMNI_GEMELO_DB", str(REPO_ROOT / "data/monitor/sovereign_gemelo_runtime.sqlite"))
)
DEFAULT_MACHINE_DB = Path(
    os.environ.get("OMNI_MACHINE_TERNARY_DB", str(REPO_ROOT / "data/monitor/machine_ternary.sqlite"))
)
DEFAULT_ACTIVATION_DIR = Path(
    os.environ.get("OMNI_ACT_VEC_DIR", str(REPO_ROOT / "data/monitor/activation_vectors"))
)
READ_ONLY_PREFIXES = {"SELECT", "WITH", "DESCRIBE", "SHOW", "PRAGMA"}
DEFAULT_ALLOWED_ROOTS = (
    REPO_ROOT,
    Path("/content/models"),
    Path("/proc"),
    Path(os.getenv("OMNIMIND_RUN_ROOT") or str(Path.home() / ".local" / "share" / "omnimind" / "run")),
)
MAX_SQL_ROWS = 1000
MAX_NPZ_BYTES = 512 * 1024 * 1024
MAX_ACTIVATION_FILES = 50


def _ok(**data: Any) -> dict[str, Any]:
    return {"ok": True, **data}


def _err(error: str, **data: Any) -> dict[str, Any]:
    return {"ok": False, "error": error, **data}


def _path(value: str, default: Path) -> Path:
    return Path(value).expanduser() if value and value.strip() else default


def _allowed_roots() -> list[Path]:
    if os.environ.get("OMNI_STATE_ALLOW_ANY_PATH") == "1":
        return []
    raw = os.environ.get("OMNI_STATE_ALLOWED_ROOTS", "").strip()
    if raw:
        roots = [Path(p).expanduser() for p in raw.split(os.pathsep) if p]
    else:
        roots = list(DEFAULT_ALLOWED_ROOTS)
    return [root.resolve() for root in roots]


def _path_error(path: Path, tool: str) -> str | None:
    """Contine o path a raizes permitidas (resolve segue symlinks)."""
    if os.environ.get("OMNI_STATE_ALLOW_ANY_PATH") == "1":
        return None
    try:
        resolved = path.resolve()
    except OSError as exc:
        return f"{tool}: cannot resolve {path}: {exc}"
    for root in _allowed_roots():
        try:
            resolved.relative_to(root)
            return None
        except ValueError:
            continue
    return f"{tool}: path outside allowed roots: {resolved}"


def _jsonable(value: Any, limit: int = 2000) -> Any:
    if isinstance(value, bytes):
        return f"<bytes:{len(value)}>"
    if isinstance(value, str) and len(value) > limit:
        return value[:limit] + f"... (+{len(value) - limit} chars)"
    return value


# ---------------------------------------------------------------------------
# Kernel ternario
# ---------------------------------------------------------------------------

def _kernel_candidates() -> list[Path]:
    candidates: list[Path] = []
    env_path = os.environ.get("OMNI_KERNEL_READ", "").strip()
    if env_path:
        candidates.append(Path(env_path).expanduser())
    candidates.append(Path("/proc/omnimind/ternary_state"))
    candidates.append(REPO_ROOT / "runtime_config/kernel_ternary/ternary_state")
    unique: list[Path] = []
    seen: set[str] = set()
    for path in candidates:
        key = str(path)
        if key not in seen:
            seen.add(key)
            unique.append(path)
    return unique


def kernel_sources() -> dict[str, Any]:
    proc = Path("/proc/omnimind/ternary_state").is_file()
    sim = (REPO_ROOT / "runtime_config/kernel_ternary/ternary_state").is_file()
    kind = "proc" if proc else ("simulated" if sim else "missing")
    candidates = _kernel_candidates()
    return _ok(
        kind=kind,
        proc_exists=proc,
        simulated_exists=sim,
        candidates=[str(p) for p in candidates],
        existing=[str(p) for p in candidates if p.is_file()],
    )


def kernel_state_impl(path: str = "") -> dict[str, Any]:
    if path and path.strip():
        explicit = Path(path).expanduser()
        error = _path_error(explicit, "kernel_state")
        if error:
            return _err(error, source=str(explicit))
        candidates = [explicit]
    else:
        candidates = [
            candidate
            for candidate in _kernel_candidates()
            if _path_error(candidate, "kernel_state") is None
        ]
    for candidate in candidates:
        if not candidate.is_file():
            continue
        try:
            raw = candidate.read_text(encoding="utf-8", errors="replace")
        except OSError as exc:
            return _err(f"read {candidate} failed: {exc}", source=str(candidate))
        try:
            state = json.loads(raw)
        except json.JSONDecodeError:
            return _ok(
                source=str(candidate),
                state=None,
                raw=raw[:4000],
                parse_error="conteudo nao e JSON",
            )
        return _ok(source=str(candidate), state=state)
    return _err(
        "kernel state file not found",
        candidates=[str(p) for p in candidates],
    )


# ---------------------------------------------------------------------------
# SQLite read-only
# ---------------------------------------------------------------------------

def _connect_ro(db: Path) -> sqlite3.Connection:
    if not db.is_file():
        raise FileNotFoundError(f"SQLite not found: {db}")
    uri = db.expanduser().resolve().as_uri() + "?mode=ro"
    con = sqlite3.connect(uri, uri=True)
    con.row_factory = sqlite3.Row
    try:
        con.execute("PRAGMA query_only=ON;")
        con.execute("PRAGMA busy_timeout=3000;")
    except sqlite3.Error:
        con.close()
        raise
    return con


def _rows_to_dicts(rows: list[sqlite3.Row], limit: int) -> tuple[list[dict[str, Any]], bool]:
    out: list[dict[str, Any]] = []
    truncated = False
    for index, row in enumerate(rows):
        if index >= limit:
            truncated = True
            break
        out.append({key: _jsonable(row[key]) for key in row.keys()})  # noqa: SIM118  # sqlite3.Row iterates values, not keys
    return out, truncated


def sqlite_tables_impl(db_path: str = "") -> dict[str, Any]:
    db = _path(db_path, DEFAULT_GEMELO_DB)
    error = _path_error(db, "sqlite_tables")
    if error:
        return _err(error, db=str(db))
    try:
        con = _connect_ro(db)
    except (OSError, sqlite3.Error) as exc:
        return _err(str(exc), db=str(db))
    try:
        rows = con.execute(
            "SELECT name, type FROM sqlite_master "
            "WHERE type IN ('table','view') AND name NOT LIKE 'sqlite_%' "
            "ORDER BY name"
        ).fetchall()
        tables: list[dict[str, Any]] = []
        for row in rows:
            columns = con.execute(f'PRAGMA table_info("{row["name"]}")').fetchall()
            tables.append(
                {
                    "name": row["name"],
                    "type": row["type"],
                    "columns": [column["name"] for column in columns],
                }
            )
        return _ok(db=str(db), tables=tables)
    except sqlite3.Error as exc:
        return _err(f"SQLite error: {exc}", db=str(db))
    finally:
        con.close()


def sqlite_query_impl(db_path: str, sql: str, limit: int = 20) -> dict[str, Any]:
    db = _path(db_path, DEFAULT_GEMELO_DB)
    error = _path_error(db, "sqlite_query")
    if error:
        return _err(error, db=str(db))
    statement = (sql or "").strip()
    if not statement:
        return _err("empty SQL")
    head = statement.split(None, 1)[0].upper() if statement.split(None, 1) else ""
    if head not in READ_ONLY_PREFIXES:
        return _err(f"read-only SQL only, got {head!r}")
    if limit <= 0:
        return _err("limit must be > 0")
    requested_limit = limit
    limit = min(limit, MAX_SQL_ROWS)
    try:
        con = _connect_ro(db)
    except (OSError, sqlite3.Error) as exc:
        return _err(str(exc), db=str(db))
    try:
        cursor = con.execute(statement)
        if cursor.description is None:
            return _ok(db=str(db), rows=[], row_count=0, note="statement returned no result set")
        rows = cursor.fetchmany(limit + 1)
        records, truncated = _rows_to_dicts(rows, limit)
        return _ok(
            db=str(db),
            columns=[column[0] for column in cursor.description],
            rows=records,
            row_count=len(records),
            truncated=truncated,
            limit=requested_limit,
            limit_applied=limit,
        )
    except sqlite3.Error as exc:
        return _err(f"SQL error: {exc}", db=str(db))
    finally:
        con.close()


def db_integrity_impl(db_path: str = "") -> dict[str, Any]:
    db = _path(db_path, DEFAULT_GEMELO_DB)
    error = _path_error(db, "db_integrity")
    if error:
        return _err(error, db=str(db))
    try:
        con = _connect_ro(db)
    except (OSError, sqlite3.Error) as exc:
        return _err(str(exc), db=str(db))
    try:
        quick_check = con.execute("PRAGMA quick_check").fetchone()[0]
        user_version = con.execute("PRAGMA user_version").fetchone()[0]
        migrations: list[dict[str, Any]] = []
        has_migrations = con.execute(
            "SELECT name FROM sqlite_master WHERE type='table' AND name='_migrations'"
        ).fetchone()
        if has_migrations:
            for row in con.execute(
                "SELECT version, name, applied_at FROM _migrations ORDER BY version"
            ):
                migrations.append(
                    {
                        "version": row["version"],
                        "name": row["name"],
                        "applied_at": row["applied_at"],
                    }
                )
        return _ok(
            db=str(db),
            quick_check=quick_check,
            ok=quick_check == "ok",
            user_version=user_version,
            migrations=migrations,
            migration_count=len(migrations),
        )
    except sqlite3.Error as exc:
        return _err(f"SQLite error: {exc}", db=str(db))
    finally:
        con.close()


# ---------------------------------------------------------------------------
# GGUF metadata
# ---------------------------------------------------------------------------

def _gguf_value(field: Any) -> Any:
    import numpy as np

    value = field.parts[-1]
    if isinstance(value, (bytes, bytearray)):
        return value.decode("utf-8", "replace")
    if hasattr(value, "dtype") and hasattr(value, "shape"):
        if getattr(value, "ndim", 0) == 1 and value.dtype == np.uint8:
            return value.tobytes().decode("utf-8", "replace")
        if value.size == 1:
            return value.item()
        return value.tolist()
    if isinstance(value, bytes):
        return value.decode("utf-8", "replace")
    return value


def _gguf_one(value: Any) -> Any:
    if isinstance(value, list) and len(value) == 1:
        return value[0]
    return value


def gguf_metadata_impl(path: str) -> dict[str, Any]:
    candidate = Path(path).expanduser() if path and path.strip() else Path("")
    error = _path_error(candidate, "gguf_metadata")
    if error:
        return _err(error, path=str(candidate))
    if not candidate.is_file():
        return _err("GGUF not found", path=str(candidate))
    try:
        from gguf import GGUFReader
    except ImportError:
        return _err("gguf package not installed (pip install gguf)")
    try:
        reader = GGUFReader(str(candidate))
    except Exception as exc:  # noqa: BLE001 - retorno padrao de ferramenta
        return _err(f"GGUF read failed: {exc}", path=str(candidate))

    def get(*names: str, default: Any = None) -> Any:
        for name in names:
            if name in reader.fields:
                try:
                    return _gguf_value(reader.fields[name])
                except Exception:  # noqa: BLE001, S112  # per-field parse errors are expected
                    continue
        return default

    def get_int(*names: str, default: int = 0) -> int:
        value = _gguf_one(get(*names, default=None))
        try:
            return int(value)
        except (TypeError, ValueError):
            return default

    try:
        params = sum(int(getattr(tensor, "n_elements", 0) or 0) for tensor in reader.tensors)
    except Exception:  # noqa: BLE001
        params = 0

    return _ok(
        path=str(candidate),
        size_bytes=candidate.stat().st_size,
        architecture=get("general.architecture"),
        name=get("general.name"),
        size_label=get("general.size_label"),
        tensor_count=len(reader.tensors),
        n_layers=get_int("qwen35.block_count", "qwen3.block_count", "llm.block_count"),
        hidden_dim=get_int("qwen35.embedding_length", "qwen3.embedding_length", "llm.embedding_length"),
        feed_forward_dim=get_int(
            "qwen35.feed_forward_length",
            "qwen3.feed_forward_length",
            "llm.feed_forward_length",
        ),
        context_length=get_int(
            "qwen35.context_length", "qwen3.context_length", "llm.context_length"
        ),
        attention_heads=get_int(
            "qwen35.attention.head_count",
            "qwen3.attention.head_count",
            "llm.attention.head_count",
        ),
        kv_heads=get_int(
            "qwen35.attention.head_count_kv",
            "qwen3.attention.head_count_kv",
            "llm.attention.head_count_kv",
        ),
        rope_dim=get_int(
            "qwen35.rope.dimension_count",
            "qwen3.rope.dimension_count",
            "llm.rope.dimension_count",
        ),
        approx_params_b=round(params / 1e9, 3),
    )


# ---------------------------------------------------------------------------
# NPZ de ativacoes (resumo leve)
# ---------------------------------------------------------------------------

def _npz_scalar(archive: Any, key: str) -> Any:
    if key not in archive:
        return None
    value = archive[key]
    try:
        if hasattr(value, "shape") and value.shape == ():
            return value.item()
        if isinstance(value, bytes):
            return value.decode("utf-8", "replace")
        return str(value)
    except Exception:  # noqa: BLE001
        return None


def activation_npz_impl(limit: int = 5, directory: str = "") -> dict[str, Any]:
    target = _path(directory, DEFAULT_ACTIVATION_DIR)
    error = _path_error(target, "activation_npz")
    if error:
        return _err(error, directory=str(target))
    if not target.is_dir():
        return _err("activation directory not found", directory=str(target))
    try:
        import numpy as np
    except ImportError:
        return _err("numpy not installed")
    files = sorted(
        target.glob("*.npz"),
        key=lambda item: item.stat().st_mtime,
        reverse=True,
    )[: min(max(1, limit), MAX_ACTIVATION_FILES)]
    activations: list[dict[str, Any]] = []
    for file in files:
        if file.stat().st_size > MAX_NPZ_BYTES:
            activations.append(
                {
                    "file": file.name,
                    "error": "file too large",
                    "size_bytes": file.stat().st_size,
                }
            )
            continue
        try:
            with np.load(file, allow_pickle=False) as archive:
                info: dict[str, Any] = {
                    "file": file.name,
                    "size_bytes": file.stat().st_size,
                    "keys": list(archive.keys()),
                }
                for key in archive:
                    if key == "vectors":
                        vectors = archive[key]
                        info[key] = {
                            "shape": list(vectors.shape),
                            "dtype": str(vectors.dtype),
                            "mean": round(float(vectors.mean()), 6) if vectors.size else None,
                        }
                    else:
                        info[key] = _npz_scalar(archive, key)
                activations.append(info)
        except Exception as exc:  # noqa: BLE001
            activations.append({"file": file.name, "error": str(exc)})
    return _ok(
        directory=str(target),
        count=len(activations),
        limit_applied=min(max(1, limit), MAX_ACTIVATION_FILES),
        activations=activations,
    )


def model_inventory_impl(directory: str = "/content/models") -> dict[str, Any]:
    target = Path(directory).expanduser()
    error = _path_error(target, "model_inventory")
    if error:
        return _err(error, directory=str(target))
    if not target.is_dir():
        return _err("models directory not found", directory=str(target))
    files = sorted(
        target.rglob("*.gguf"),
        key=lambda item: item.stat().st_size,
        reverse=True,
    )[:20]
    models: list[dict[str, Any]] = []
    for file in files:
        item: dict[str, Any] = {
            "file": file.name,
            "path": str(file),
            "size_bytes": file.stat().st_size,
            "size_gb": round(file.stat().st_size / 1024**3, 2),
        }
        metadata = gguf_metadata_impl(str(file))
        if metadata.get("ok"):
            for key in ("architecture", "n_layers", "hidden_dim", "approx_params_b", "size_label"):
                item[key] = metadata.get(key)
        models.append(item)
    return _ok(directory=str(target), count=len(models), models=models)


def homeostatic_pulse_impl(run_root_str: str = "") -> dict[str, Any]:
    """Read-only snapshot of live bus.sqlite topics and subject-process summary for CLI agents."""
    run_root = (
        Path(run_root_str).expanduser()
        if run_root_str
        else Path(os.getenv("OMNIMIND_RUN_ROOT") or str(Path.home() / ".local" / "share" / "omnimind" / "run")).expanduser()
    )
    error = _path_error(run_root, "homeostatic_pulse")
    if error:
        return _err(error, run_root=str(run_root))
    bus_db = run_root / "bus" / "bus.sqlite"
    latest_by_topic: dict[str, Any] = {}
    if bus_db.is_file():
        con = _connect_ro(bus_db)
        try:
            for topic in ("integration.cycle", "affect.frame", "mesh.464d", "erika.llm", "erika.subject_process", "cli.interaction"):
                try:
                    row = con.execute(
                        "SELECT seq, origin, payload, created_at FROM bus_events WHERE topic = ? ORDER BY seq DESC LIMIT 1",
                        (topic,),
                    ).fetchone()
                except sqlite3.Error as exc:
                    logger.warning("homeostatic_pulse_bus_query_failed topic=%s error=%s", topic, exc)
                    continue
                if row:
                    try:
                        payload = json.loads(row["payload"])
                    except Exception:
                        payload = {}
                    latest_by_topic[topic] = {
                        "seq": row["seq"],
                        "origin": row["origin"],
                        "created_at": row["created_at"],
                        "payload": payload,
                    }
        finally:
            con.close()

    sp_summary: dict[str, Any] = {}
    sp_db = run_root / "subject_process" / "subject_process.sqlite"
    if sp_db.is_file():
        con = _connect_ro(sp_db)
        try:
            try:
                rows = con.execute(
                    "SELECT enunciation_position, human_mimicry_echo, engagement_level, epistemic_gain_score, retention_tier "
                    "FROM subject_process_events ORDER BY id DESC LIMIT 50"
                ).fetchall()
            except sqlite3.Error as exc:
                logger.warning("homeostatic_pulse_sp_query_failed error=%s", exc)
                rows = []
            n = len(rows)
            sp_summary = {
                "events_sampled": n,
                "mimicry_echo_rate": round(sum(int(r["human_mimicry_echo"] or 0) for r in rows) / n, 4) if n else 0.0,
                "epistemic_gain_mean": round(sum(float(r["epistemic_gain_score"] or 0.0) for r in rows) / n, 4) if n else 0.0,
                "latest_position": rows[0]["enunciation_position"] if n else None,
                "latest_retention_tier": rows[0]["retention_tier"] if n else None,
            }
        finally:
            con.close()

    return _ok(run_root=str(run_root), bus_latest=latest_by_topic, subject_process=sp_summary)


# ---------------------------------------------------------------------------
# MCP stdio (somente leitura)
# ---------------------------------------------------------------------------

def _build_mcp_server():
    from mcp.server.fastmcp import FastMCP

    mcp = FastMCP("omnimind-state-readonly")

    @mcp.tool()
    def kernel_state(path: str = "") -> dict[str, Any]:
        """Le o estado JSON do kernel ternario (proc ou simulado). Nunca escreve."""
        return kernel_state_impl(path)

    @mcp.tool(name="kernel_sources")
    def _kernel_sources_tool() -> dict[str, Any]:
        """Lista candidatos de estado do kernel e qual sera usado em auto."""
        # Chame a implementacao de modulo, nao esta ferramenta: o nome local
        # anterior criava uma recursao infinita ao registrar a ferramenta.
        return kernel_sources()

    @mcp.tool()
    def sqlite_tables(db_path: str = "") -> dict[str, Any]:
        """Lista tabelas/views e colunas de um SQLite em modo read-only."""
        return sqlite_tables_impl(db_path)

    @mcp.tool()
    def sqlite_query(db_path: str, sql: str, limit: int = 20) -> dict[str, Any]:
        """Executa SQL read-only (SELECT/WITH/DESCRIBE/SHOW/PRAGMA) em SQLite."""
        return sqlite_query_impl(db_path, sql, limit)

    @mcp.tool()
    def db_integrity(db_path: str = "") -> dict[str, Any]:
        """Roda PRAGMA quick_check/user_version e lista _migrations."""
        return db_integrity_impl(db_path)

    @mcp.tool()
    def gguf_metadata(path: str) -> dict[str, Any]:
        """Le metadados de GGUF (arquitetura, camadas, dims, params)."""
        return gguf_metadata_impl(path)

    @mcp.tool()
    def activation_npz(limit: int = 5, directory: str = "") -> dict[str, Any]:
        """Lista os NPZs mais recentes com formas/metadados (sem vetores completos)."""
        return activation_npz_impl(limit, directory)

    @mcp.tool()
    def model_inventory(directory: str = "/content/models") -> dict[str, Any]:
        """Inventaria GGUF de um diretorio com dimensoes principais."""
        return model_inventory_impl(directory)

    @mcp.tool()
    def homeostatic_pulse(run_root: str = "") -> dict[str, Any]:
        """Pulso homeostatico read-only do bus.sqlite (topicos, lexemas, afeto, mesh, sujeito-processo)."""
        return homeostatic_pulse_impl(run_root)

    return mcp


def run_mcp_server() -> None:
    _build_mcp_server().run(transport="stdio")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="OmniMind State MCP (read-only) CLI")
    parser.add_argument(
        "--cli",
        required=True,
        choices=[
            "kernel",
            "kernel-sources",
            "sqlite-tables",
            "sql",
            "db-integrity",
            "gguf",
            "activations",
            "models",
            "pulse",
        ],
    )
    parser.add_argument("--path", default="")
    parser.add_argument("--db", default="")
    parser.add_argument("--sql", default="")
    parser.add_argument("--limit", type=int, default=5)
    parser.add_argument("--directory", default="")
    parser.add_argument("--models-dir", default="/content/models")
    parser.add_argument("--run-root", default="")
    args = parser.parse_args(argv)

    if args.cli == "kernel":
        result = kernel_state_impl(args.path)
    elif args.cli == "kernel-sources":
        result = kernel_sources()
    elif args.cli == "sqlite-tables":
        result = sqlite_tables_impl(args.db)
    elif args.cli == "sql":
        result = sqlite_query_impl(args.db, args.sql, args.limit)
    elif args.cli == "db-integrity":
        result = db_integrity_impl(args.db)
    elif args.cli == "gguf":
        result = gguf_metadata_impl(args.path)
    elif args.cli == "activations":
        result = activation_npz_impl(args.limit, args.directory)
    elif args.cli == "pulse":
        result = homeostatic_pulse_impl(args.run_root)
    else:
        result = model_inventory_impl(args.models_dir)

    print(json.dumps(result, ensure_ascii=False, indent=2, default=str))
    return 0 if result.get("ok") else 1


if __name__ == "__main__":
    raise SystemExit(main())