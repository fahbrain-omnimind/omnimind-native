"""Erika control server for the OmniMind Gêmeo (omnimind-native).

This is the orchestration/control plane — it does NOT run GGUF inference.
It couples:

- the kernel ternary shim (`/proc/omnimind/ternary` + `ternary_state`),
- the native Rust daemon (`omnimind-gemelo-daemon`, observer/full-twin ticks
  with the optional kernel bridge and WAL persistence),
- the non-binary machine model (`server/machine_ternary.py`, trits
  {-1,0,+1} with Kleene aggregation),
- optional GGUF inference upstream (`ERIKA_UPSTREAM_URL`, e.g. llama-server
  serving Qwen3-8B) for a single `/v1/chat/completions` proxy.

Erika-compatible surface (mirrors omni_worker's methods, adapted):
- `/health`, `/v1/models`, `/v1/chat/completions` (proxy),
- `/kernel/ternary` (read/write with readback),
- `/daemon/tick` (one Rust daemon tick + kernel bridge result),
- `/production/state` (WAL tables + machine ternary history),
- `/erika/activations` (NPZ capture listing/extraction),
- `/erika/affect`, `/erika/motor`, `/erika/steer/status` (read-only views),
- `/erika/status` (read-only bank/readiness report; no writes),
- `/machine/state` (read-only machine bank history; does not persist),
- `/machine/ternary` (compat endpoint; persists by default, `?persist=false`
  is read-only and is what audits should use),
- `/knowledge/catalog`, `/knowledge/schema`, `/knowledge/search`,
  `/knowledge/cross` (read-only HF parquet + local text/archives/DBs).

Authentication / binding:
    Default: bind 127.0.0.1 (loopback). Loopback requests are auto-authenticated
    (local trust). Set OMNI_ERIKA_API_TOKEN or OMNI_ERIKA_API_TOKEN_FILE to
    require a bearer token (or X-API-Key) for every endpoint except /health,
    including loopback. OMNI_ERIKA_REQUIRE_AUTH=1 forces token auth even on
    loopback and fails closed when no token is configured. A non-loopback client
    without a usable token fails closed (503) unless
    OMNI_ERIKA_ALLOW_INSECURE_NO_AUTH=1 is set explicitly. The launcher and
    `__main__` default to loopback; non-loopback clients are still denied
    without a token even if the socket is bound to a wildcard address.

Run:
    uvicorn server.erika_server:app --host 127.0.0.1 --port 8081
"""

from __future__ import annotations

import ipaddress
import json
import logging
import os
import secrets
import socket
import sqlite3
import struct
import subprocess
import tempfile
import time
from pathlib import Path
from typing import Any

import httpx
from fastapi import FastAPI, HTTPException, Request
from fastapi.responses import JSONResponse
from pydantic import BaseModel

try:  # optional at import time; NPZ endpoints return 503 if unavailable
    import numpy as np
except ImportError:  # pragma: no cover
    np = None  # type: ignore[assignment]

try:  # package import (server.erika_server)
    from . import homeostatic_coupling as hc
    from . import machine_ternary as mt
    from . import subject_process as sp
    from .content_policy import classify_chat_body
    from .sensitive_modules import sensitive_modules_status
    from .t0_prefill_gate import classify_t0_prefill
except ImportError:  # direct script/module import
    import homeostatic_coupling as hc  # type: ignore[import-not-found]
    import machine_ternary as mt
    import subject_process as sp  # type: ignore[import-not-found]
    from content_policy import classify_chat_body  # type: ignore[import-not-found]
    from sensitive_modules import sensitive_modules_status  # type: ignore[import-not-found]
    from t0_prefill_gate import classify_t0_prefill  # type: ignore[import-not-found]

logger = logging.getLogger(__name__)

ROOT = Path(os.getenv("OMNI_PROJECT_ROOT", Path.cwd()))
DAEMON_BIN = Path(os.getenv("OMNI_DAEMON_BIN", ROOT / "target/release/omnimind-gemelo-daemon"))
DB_PATH = Path(os.getenv("OMNI_GEMELO_DB", ROOT / "data/monitor/sovereign_gemelo_runtime.sqlite"))
MACHINE_DB = Path(
    os.getenv("OMNI_MACHINE_TERNARY_DB", ROOT / "data/monitor/machine_ternary.sqlite")
)
KERNEL_WRITE = Path(os.getenv("OMNI_KERNEL_TERNARY_WRITE", "/proc/omnimind/ternary"))
KERNEL_READ = Path(os.getenv("OMNI_KERNEL_TERNARY_READ", "/proc/omnimind/ternary_state"))
ACT_DIR = Path(os.getenv("OMNI_ACT_VEC_DIR", ROOT / "data/monitor/activation_vectors"))
UPSTREAM = os.getenv("ERIKA_UPSTREAM_URL", "").rstrip("/")
MODEL_ID = os.getenv("ERIKA_MODEL_ID", "qwen3-8b")
MODEL_QUANT = os.getenv("ERIKA_MODEL_QUANT", "Q4_K_M")
CTX_SIZE = int(os.getenv("ERIKA_CTX_SIZE", "8192"))
NG_LAYERS = os.getenv("ERIKA_N_GPU_LAYERS", "99")
DAEMON_TIMEOUT_S = float(os.getenv("OMNI_DAEMON_TIMEOUT_S", "60"))

# ---------------------------------------------------------------------------
# Control plane authentication / binding
# ---------------------------------------------------------------------------
# Default: loopback-only with local auto-auth. A token, when configured, is
# mandatory for every non-health route (including loopback). There is no
# "auth disabled on a wildcard bind" path unless explicitly opted into.
TOKEN_ENV = "OMNI_ERIKA_API_TOKEN"
TOKEN_FILE_ENV = "OMNI_ERIKA_API_TOKEN_FILE"
REQUIRE_AUTH_ENV = "OMNI_ERIKA_REQUIRE_AUTH"
ALLOW_INSECURE_NO_AUTH_ENV = "OMNI_ERIKA_ALLOW_INSECURE_NO_AUTH"
PUBLIC_PATHS = frozenset({"/health"})

_TRUTHY = {"1", "true", "yes", "on"}


def _is_loopback_host(host: str) -> bool:
    if not host:
        return False
    if host.lower() in {"localhost", "localhost.localdomain", "ip6-localhost"}:
        return True
    try:
        return ipaddress.ip_address(host).is_loopback
    except ValueError:
        return False


def _load_auth_secret() -> tuple[str | None, bool]:
    """Return (secret, fail_closed_if_no_secret).

    A configured token file that is missing/empty/unreadable fails closed.
    """
    env_token = os.environ.get(TOKEN_ENV, "").strip()
    if env_token:
        return env_token, False
    token_file = os.environ.get(TOKEN_FILE_ENV, "").strip()
    if token_file:
        try:
            value = Path(token_file).read_text(encoding="utf-8").strip()
        except OSError:
            return None, True
        if not value:
            return None, True
        return value, False
    return None, False


def _scope_peer_host(scope: Any) -> str:
    client = scope.get("client")
    if isinstance(client, (tuple, list)) and client and client[0]:
        return str(client[0])
    return ""


def _bearer_token(scope: Any) -> str:
    values: dict[str, str] = {}
    for key, value in scope.get("headers") or []:
        try:
            values[key.decode("latin-1").lower()] = value.decode("latin-1")
        except UnicodeDecodeError:
            continue
    authorization = values.get("authorization", "")
    if authorization.lower().startswith("bearer "):
        return authorization[7:].strip()
    return values.get("x-api-key", "")


async def _send_json(send: Any, status_code: int, payload: dict[str, Any]) -> None:
    body = json.dumps(payload, separators=(",", ":")).encode("utf-8")
    await send(
        {
            "type": "http.response.start",
            "status": status_code,
            "headers": [
                (b"content-type", b"application/json"),
                (b"content-length", str(len(body)).encode("ascii")),
                (b"cache-control", b"no-store"),
                (b"www-authenticate", b'Bearer realm="omnimind-control"'),
            ],
        }
    )
    await send({"type": "http.response.body", "body": body})


def _validate_bind(host: str) -> None:
    """Fail closed when a non-loopback bind has no usable token."""
    if _is_loopback_host(host):
        return
    secret, _ = _load_auth_secret()
    if secret is not None:
        return
    if os.environ.get(ALLOW_INSECURE_NO_AUTH_ENV, "").strip().lower() in _TRUTHY:
        return
    raise SystemExit(
        f"refusing to bind {host}: the control plane defaults to loopback. "
        f"Set {TOKEN_ENV} or {TOKEN_FILE_ENV} for non-loopback access, or "
        f"{ALLOW_INSECURE_NO_AUTH_ENV}=1 for an explicitly insecure bind."
    )


class ControlPlaneAuthMiddleware:
    """Fail-closed authentication for the Erika control plane.

    * Token configured (env or file): mandatory Bearer/X-API-Key for every
      route except /health, including loopback clients.
    * No token: loopback peers use implicit local auto-auth; non-loopback
      peers refuse traffic with 503 unless explicitly marked insecure. This
      holds even if the socket is bound to a wildcard address, so remote
      clients cannot bypass auth by connecting through loopback.
    * OMNI_ERIKA_REQUIRE_AUTH=1: require a token even on loopback; without a
      usable token, fail closed (503).
    """

    def __init__(self, app: Any) -> None:
        self.app = app

    async def __call__(self, scope: Any, receive: Any, send: Any) -> None:
        if scope.get("type") != "http":
            await self.app(scope, receive, send)
            return
        if scope.get("path") in PUBLIC_PATHS:
            await self.app(scope, receive, send)
            return

        secret, fail_closed = _load_auth_secret()
        require_auth = os.environ.get(REQUIRE_AUTH_ENV, "").strip().lower() in _TRUTHY
        if secret is not None:
            provided = _bearer_token(scope)
            if provided and secrets.compare_digest(provided.encode(), secret.encode()):
                await self.app(scope, receive, send)
            else:
                await _send_json(send, 401, {"detail": "unauthorized"})
            return

        if fail_closed or require_auth:
            await _send_json(
                send,
                503,
                {
                    "detail": (
                        "control plane authentication is required but no valid "
                        f"{TOKEN_ENV}/{TOKEN_FILE_ENV} is configured"
                    )
                },
            )
            return

        peer_host = _scope_peer_host(scope)
        if _is_loopback_host(peer_host):
            # Local auto-auth: the request comes from loopback, so it shares
            # the service's local trust boundary. This remains safe even when
            # the socket is bound to a wildcard address, because remote peers are denied.
            await self.app(scope, receive, send)
            return

        if os.environ.get(ALLOW_INSECURE_NO_AUTH_ENV, "").strip().lower() in _TRUTHY:
            await self.app(scope, receive, send)
            return

        await _send_json(
            send,
            503,
            {
                "detail": (
                    "refusing non-loopback client without authentication; "
                    f"set {TOKEN_ENV} or {TOKEN_FILE_ENV}, or connect via loopback"
                )
            },
        )


app = FastAPI(title="OmniMind Erika Control Server", version="0.1.0")
app.add_middleware(ControlPlaneAuthMiddleware)


class WriteTernaryReq(BaseModel):
    value: int
    as_trits: bool = False


class _TickReq(BaseModel):
    model_config = {"extra": "ignore"}
    bridge: bool = True
    mode: str = "observer"


class KnowledgeSearchReq(BaseModel):
    model_config = {"extra": "ignore"}
    query: str
    mode: str = "cross"  # hf | local | cross
    repo: str | None = None
    repos: list[str] | None = None
    k: int = 5
    roots: list[str] | None = None
    archives: list[str] | None = None
    dbs: list[str] | None = None
    include_private: bool = False
    max_files: int = 20000
    max_bytes: int = 2_000_000
    max_members: int = 2000
    max_parquet_files: int = 20


def _tail(text: str, n: int = 4000) -> str:
    return text[-n:]


def _value_to_trits(value: int, length: int = 6) -> list[int]:
    out: list[int] = []
    v = int(value)
    for _ in range(length):
        rem = v % 3
        quot = v // 3
        if rem < 0:
            rem += 3
            quot -= 1
        elif rem > 1:
            rem -= 3
            quot += 1
        out.append(rem)
        v = quot
    return out


def _trits_to_value(trits: list[int]) -> int:
    v = 0
    weight = 1
    for t in trits:
        v += int(t) * weight
        weight *= 3
    return v


def _daemon_env() -> dict[str, str]:
    env = os.environ.copy()
    simulated = not str(KERNEL_READ).startswith("/proc/")
    if simulated and os.getenv("OMNIMIND_KERNEL_TERNARY_ECHO", "1") != "0":
        env["OMNIMIND_KERNEL_TERNARY_ECHO"] = "1"
        env["OMNIMIND_KERNEL_TERNARY_ENV"] = "simulated"
    return env


def _simulated_kernel_state(
    value: int, seq: int | None = None, writes: int | None = None
) -> dict[str, Any]:
    return {
        "tryte_6_value": int(value),
        "seq": seq,
        "writes": writes,
        "simulated": True,
        "environment": "simulated",
    }


def _write_simulated_kernel_state(
    value: int, seq: int | None = None, writes: int | None = None
) -> dict[str, Any]:
    KERNEL_READ.parent.mkdir(parents=True, exist_ok=True)
    state = _simulated_kernel_state(value, seq, writes)
    tmp_path = Path(tempfile.NamedTemporaryFile(dir=KERNEL_READ.parent, delete=False).name)
    tmp_path.write_text(json.dumps(state))
    try:
        tmp_path.replace(KERNEL_READ)
    finally:
        tmp_path.unlink(missing_ok=True)
    return state


def _daemon_tick(bridge: bool, mode: str = "observer") -> dict[str, Any]:
    if not DAEMON_BIN.exists():
        raise HTTPException(
            503,
            f"daemon binary not found: {DAEMON_BIN} (run cargo build -p omnimind-shadow --bin omnimind-gemelo-daemon)",
        )
    if mode not in {"observer", "full-twin", "auto-failover"}:
        raise HTTPException(422, f"invalid daemon mode: {mode}")
    cmd = [
        str(DAEMON_BIN),
        "--once",
        "--mode",
        mode,
        "--project-root",
        str(ROOT),
        "--kernel-ternary",
        "vm" if bridge else "off",
        "--kernel-ternary-write",
        str(KERNEL_WRITE),
        "--kernel-ternary-read",
        str(KERNEL_READ),
    ]
    if not str(KERNEL_READ).startswith("/proc/"):
        cmd.extend(["--kernel-ternary-env", "simulated"])
    shm = os.getenv("OMNI_GEMELO_SHM")
    if shm:
        cmd.extend(["--shm-path", shm])
    try:
        proc = subprocess.run(
            cmd,
            capture_output=True,
            text=True,
            timeout=DAEMON_TIMEOUT_S,
            env=_daemon_env(),
            check=False,
        )
    except subprocess.TimeoutExpired:
        raise HTTPException(504, f"daemon tick timed out after {DAEMON_TIMEOUT_S}s")
    kernel = None
    for line in proc.stdout.splitlines():
        if "[gemelo] tick=" in line and "kernel=" in line:
            kernel = line.split("kernel=", 1)[1].strip()
    return {
        "exit_code": proc.returncode,
        "kernel": kernel,
        "stdout_tail": _tail(proc.stdout),
        "stderr_tail": _tail(proc.stderr),
    }


def _last_sync() -> dict[str, Any] | None:
    if not DB_PATH.exists():
        return None
    try:
        conn = sqlite3.connect(f"file:{DB_PATH}?mode=ro", uri=True, timeout=5)
        conn.row_factory = sqlite3.Row
        try:
            row = conn.execute(
                "SELECT cycle, environment, sent_value, read_value, read_seq, "
                "read_writes, ok, skipped, error, recorded_at "
                "FROM kernel_ternary_sync ORDER BY id DESC LIMIT 1"
            ).fetchone()
        finally:
            conn.close()
    except sqlite3.Error:
        return None
    return dict(row) if row else None


def _last_rows(table: str, columns: str, limit: int = 1) -> list[dict[str, Any]]:
    if not DB_PATH.exists():
        return []
    try:
        conn = sqlite3.connect(f"file:{DB_PATH}?mode=ro", uri=True, timeout=5)
        conn.row_factory = sqlite3.Row
        try:
            rows = conn.execute(
                f"SELECT {columns} FROM {table} ORDER BY id DESC LIMIT ?", (limit,)
            ).fetchall()
        finally:
            conn.close()
    except sqlite3.Error:
        return []
    return [dict(r) for r in rows]


def _count(table: str) -> int:
    if not DB_PATH.exists():
        return 0
    try:
        conn = sqlite3.connect(f"file:{DB_PATH}?mode=ro", uri=True, timeout=5)
        try:
            return int(conn.execute(f"SELECT COUNT(*) FROM {table}").fetchone()[0])
        finally:
            conn.close()
    except sqlite3.Error:
        return 0


def _latest_npz() -> Path | None:
    if not ACT_DIR.exists():
        return None
    files = sorted(ACT_DIR.glob("*.npz"), key=lambda p: p.stat().st_mtime, reverse=True)
    return files[0] if files else None


def _load_npz_vectors(path: Path) -> np.ndarray | None:  # type: ignore[name-defined]
    if np is None:
        return None
    try:
        with np.load(path, allow_pickle=False) as data:
            if "vectors" not in data:
                return None
            return data["vectors"]
    except Exception:  # noqa: BLE001  # NPZ read errors are treated as no data
        return None


@app.get("/health")
def health() -> dict[str, Any]:
    return {
        "status": "ok",
        "service": "omnimind-erika-control",
        "daemon_binary": str(DAEMON_BIN),
        "daemon_binary_exists": DAEMON_BIN.exists(),
        "gemelo_db": str(DB_PATH),
        "gemelo_db_exists": DB_PATH.exists(),
        "kernel_write": str(KERNEL_WRITE),
        "kernel_read": str(KERNEL_READ),
        "kernel_read_exists": KERNEL_READ.exists(),
        "upstream": UPSTREAM or None,
        "machine": mt.evaluate(),
        "machine_tier": mt.tier_for_vram((mt.read_gpu() or {}).get("vram_total_gb")),
        "backup": hc.read_backup_alert(Path(os.getenv("OMNIMIND_RUN_ROOT", str(hc.DEFAULT_RUN_ROOT)))),
        "sensitive_modules": sensitive_modules_status(),
    }


@app.get("/v1/models")
def models() -> dict[str, Any]:
    return {
        "object": "list",
        "data": [
            {
                "id": MODEL_ID,
                "object": "model",
                "owned_by": "omnimind",
                "quant": MODEL_QUANT,
                "ctx_size": CTX_SIZE,
                "n_gpu_layers": int(NG_LAYERS) if NG_LAYERS.isdigit() else NG_LAYERS,
                "capabilities": {
                    "chat_completions": True,
                    "reasoning": True,  # Qwen3-style thinking; upstream-dependent
                    "multimodal": False,
                    "ternary_machine": True,
                    "kernel_ternary_bridge": True,
                },
                "note": "Model-agnostic; no Gemma-specific face count is assumed.",
            }
        ],
    }


@app.get("/kernel/ternary")
def kernel_read() -> dict[str, Any]:
    simulated = not str(KERNEL_READ).startswith("/proc/")
    echo = os.getenv("OMNIMIND_KERNEL_TERNARY_ECHO", "1") != "0"
    if not KERNEL_READ.exists() and simulated and echo:
        return JSONResponse(
            status_code=503,
            content={
                "ok": False,
                "mode": "simulated",
                "path": str(KERNEL_READ),
                "error": "no simulated state yet; POST /kernel/ternary/write first",
            },
        )
    try:
        raw = KERNEL_READ.read_text()
    except FileNotFoundError:
        raise HTTPException(
            503,
            f"kernel read path unavailable: {KERNEL_READ} (is omnimind_ternary.ko loaded?)",
        )
    try:
        state = json.loads(raw)
    except json.JSONDecodeError as exc:
        raise HTTPException(502, f"invalid kernel state JSON: {exc}")
    return {"ok": True, "path": str(KERNEL_READ), "state": state}


def _enforce_aeff_write_gate(action: str, target: str) -> None:
    """Enforce A^eff admissibility gate before mutating control-plane state (C3)."""
    if os.getenv("OMNI_AEFF_ENFORCE", "1").strip().lower() in {"0", "false", "no", "off"}:
        return
    try:
        machine = mt.evaluate()
        health = machine.get("health")
    except Exception:
        return
    if isinstance(health, (int, float)) and health < 0:
        refusal = {
            "event_id": f"refusal-{action}-{int(time.time())}",
            "reason_code": "AEFF_MACHINE_HEALTH_NEGATIVE",
            "basis": "C3_motivated_refusal",
            "evidence": [f"machine.health={health}", f"axes={machine.get('axis_names')}"],
            "reversibility": "reversible_pending_remediation",
            "blocked_action": f"{action}:{target}",
        }
        raise HTTPException(
            status_code=403,
            detail={
                "ok": False,
                "error": "admissibility_aeff_refused",
                "refusal_record": refusal,
            },
        )


@app.post("/kernel/ternary/write")
def kernel_write(req: WriteTernaryReq) -> dict[str, Any]:
    if not (-364 <= req.value <= 364):
        raise HTTPException(422, "value must be in [-364, 364] for a 6-trit tryte")
    _enforce_aeff_write_gate("kernel_write", f"tryte:{req.value}")
    if req.as_trits:
        trits = [int(t) for t in _value_to_trits(req.value)]
        payload = " ".join(str(t) for t in trits) + "\n"
        sent = _trits_to_value(trits)
    else:
        trits = _value_to_trits(req.value)
        payload = f"{req.value}\n"
        sent = req.value
    try:
        KERNEL_WRITE.parent.mkdir(parents=True, exist_ok=True)
        if str(KERNEL_WRITE).startswith("/proc/"):
            # procfs nao suporta rename; escrita direta e unica opcao.
            KERNEL_WRITE.write_text(payload)
        else:
            # Atomic replace via a unique temp file in the same directory
            # (NamedTemporaryFile is race-safe across threads/processes).
            tmp = Path(
                tempfile.NamedTemporaryFile(
                    dir=KERNEL_WRITE.parent,
                    prefix=f"{KERNEL_WRITE.name}.",
                    delete=False,
                ).name
            )
            try:
                tmp.write_text(payload, encoding="utf-8")
                tmp.replace(KERNEL_WRITE)
            except BaseException:
                tmp.unlink(missing_ok=True)
                raise
    except OSError as exc:
        raise HTTPException(503, f"cannot write {KERNEL_WRITE}: {exc}")
    time.sleep(0.05)
    simulated = not str(KERNEL_READ).startswith("/proc/")
    echo = os.getenv("OMNIMIND_KERNEL_TERNARY_ECHO", "1") != "0"
    if simulated and echo:
        state = _write_simulated_kernel_state(sent)
        return {
            "ok": True,
            "mode": "simulated",
            "sent": sent,
            "read": sent,
            "trits": trits,
            "payload": payload,
            "state": state,
            "error": None,
        }
    try:
        raw = KERNEL_READ.read_text()
        state = json.loads(raw)
    except FileNotFoundError:
        return {
            "ok": False,
            "sent": sent,
            "trits": trits,
            "payload": payload,
            "read": None,
            "error": f"read path unavailable: {KERNEL_READ}",
        }
    except json.JSONDecodeError as exc:
        logger.warning("kernel_read invalid JSON: %s", exc)
        return {
            "ok": False,
            "sent": sent,
            "trits": trits,
            "payload": payload,
            "read": None,
            "error": "invalid_read_json",
        }
    read_value = state.get("tryte_6_value")
    return {
        "ok": read_value == sent,
        "sent": sent,
        "read": read_value,
        "trits": trits,
        "payload": payload,
        "state": state,
        "error": None if read_value == sent else f"readback mismatch: sent {sent}, read {read_value}",
    }


@app.post("/daemon/tick")
def daemon_tick(req: _TickReq) -> dict[str, Any]:
    if req.mode == "full-twin":
        _enforce_aeff_write_gate("daemon_tick", "full-twin")
    result = _daemon_tick(bridge=req.bridge, mode=req.mode)
    result["bridge_enabled"] = req.bridge
    result["mode"] = req.mode
    result["kernel_sync"] = _last_sync()
    result["machine"] = mt.evaluate()
    result["ok"] = result["exit_code"] == 0 and (
        (not req.bridge) or (result["kernel"] or "").startswith("ok")
    )
    if (req.bridge and result.get("ok")
            and not str(KERNEL_READ).startswith("/proc/")
            and os.getenv("OMNIMIND_KERNEL_TERNARY_ECHO", "1") != "0"):
        sync = result.get("kernel_sync") or {}
        if sync.get("ok") == 1 and sync.get("sent_value") is not None:
            _write_simulated_kernel_state(
                int(sync["sent_value"]), sync.get("read_seq"), sync.get("read_writes")
            )
    return result


@app.get("/production/state")
def production_state() -> dict[str, Any]:
    return {
        "gemelo_db": str(DB_PATH),
        "counts": {
            "gemelo_snapshots": _count("gemelo_snapshots"),
            "shadow_telemetry": _count("shadow_telemetry"),
            "kernel_ternary_sync": _count("kernel_ternary_sync"),
            "llm_coupling_events": _count("llm_coupling_events"),
        },
        "last_snapshot": _last_rows(
            "gemelo_snapshots",
            "id, cycle, writer_role, status, pressure_level, recorded_at",
            1,
        ),
        "last_shadow": _last_rows(
            "shadow_telemetry",
            "id, cycle, cycle_type, action, syndrome_7, kleene_gate, kernel_tryte_val, ts_utc",
            1,
        ),
        "last_kernel_sync": _last_sync(),
        "machine": mt.evaluate(),
        "machine_history": mt.last(MACHINE_DB, 5),
        "homeostatic": hc.read_homeostatic_state(),
        "last_coupling_events": hc.last_coupling_events(DB_PATH, 5),
    }


@app.get("/machine/ternary")
def machine_ternary(persist: bool = True) -> dict[str, Any]:
    """Persisting compatibility endpoint.

    GET /machine/ternary?persist=false is read-only (last stored row, or a
    non-persisted live evaluation if the bank is empty). Audits should use
    /machine/state or ?persist=false; the plain GET remains a writer for
    compatibility with existing pollers.
    """
    if persist:
        _enforce_aeff_write_gate("machine_ternary", "persist")
        state = mt.evaluate(MACHINE_DB)
    else:
        history = mt.last(MACHINE_DB, 1)
        state = history[0] if history else mt.evaluate()
    return {"ok": True, "state": state, "history": mt.last(MACHINE_DB, 5)}


@app.get("/machine/state")
def machine_state() -> dict[str, Any]:
    """Read-only machine bank view (does not persist a new row)."""
    history = mt.last(MACHINE_DB, 5)
    return {"ok": True, "state": history[0] if history else None, "history": history}


@app.get("/erika/status")
def erika_status() -> dict[str, Any]:
    """Read-only activity/readiness status for Erika's own banks."""
    try:
        from .erika_status import build_status
    except ImportError:  # direct script/module import
        from erika_status import build_status
    live = Path(
        os.getenv(
            "OMNI_ACT_VEC_LIVE_DIR",
            str(Path(tempfile.gettempdir()) / "omnimind" / "erika27b" / "vectors"),
        )
    )
    report = build_status(
        gemelo_db=DB_PATH,
        machine_db=MACHINE_DB,
        act_dir=ACT_DIR,
        steer_path=ROOT / "runtime_config/steer_state.json",
        live_act_dir=live,
    )
    # A world/group-writable activation directory can be replaced by another
    # local user; surface it as a warning instead of silently trusting it.
    for directory in (ACT_DIR, live):
        try:
            mode = directory.stat().st_mode
        except OSError:
            continue
        if (mode & 0o022) and not (mode & 0o1000):
            warning = f"activation_dir_group_or_world_writable: {directory}"
            if warning not in report.get("warnings", []):
                report.setdefault("warnings", []).append(warning)
    return report


@app.get("/erika/activations")
def activations(vectors: bool = False, limit: int = 20) -> dict[str, Any]:
    if not ACT_DIR.exists():
        return {
            "status": "no_data",
            "reason": f"activation dir not found: {ACT_DIR}",
            "empty": False,
        }
    if vectors and np is None:
        return JSONResponse(
            status_code=503,
            content={"ok": False, "error": "numpy unavailable"},
        )
    files = sorted(
        ACT_DIR.glob("*.npz"), key=lambda p: p.stat().st_mtime, reverse=True
    )[: max(0, limit)]
    items = []
    for path in files:
        item: dict[str, Any] = {
            "file": path.name,
            "size_bytes": path.stat().st_size,
            "mtime": path.stat().st_mtime,
        }
        if vectors and np is not None:
            try:
                with np.load(path, allow_pickle=False) as data:
                    keys = list(data.keys())
                    item["keys"] = keys
                    if "vectors" in keys:
                        arr = data["vectors"]
                        item["vectors"] = {
                            "shape": list(arr.shape),
                            "dtype": str(arr.dtype),
                            "preview": [float(x) for x in arr.reshape(-1)[:64]],
                        }
            except Exception as exc:  # noqa: BLE001
                logger.warning("activation_read_error path=%s error=%s", path.name, exc)
                item["error"] = "activation_read_error"
        items.append(item)
    return {
        "status": "ok",
        "count": len(items),
        "empty": len(files) == 0,
        "items": items,
    }


def _load_valid_npz_matrix() -> tuple[Path, Any] | dict[str, Any] | JSONResponse:
    path = _latest_npz()
    if path is None:
        return {"status": "no_data", "reason": "no NPZ captures"}
    if np is None:
        return JSONResponse(
            status_code=503,
            content={"ok": False, "error": "numpy unavailable"},
        )
    arr = _load_npz_vectors(path)
    if arr is None or arr.ndim != 2 or arr.shape[0] == 0 or arr.shape[1] == 0:
        return {"status": "no_data", "file": path.name, "reason": "vectors is empty or not 2D"}
    return path, arr


@app.get("/erika/affect")
def erika_affect() -> dict[str, Any]:
    loaded = _load_valid_npz_matrix()
    if not isinstance(loaded, tuple):
        return loaded
    path, arr = loaded
    norms = [float(abs(row).mean()) for row in arr]
    return {
        "status": "ok",
        "file": path.name,
        "layers": int(arr.shape[0]),
        "hidden": int(arr.shape[1]),
        "hidden_norm_mean": round(sum(norms) / len(norms), 6),
        "hidden_norm_min": round(min(norms), 6),
        "hidden_norm_max": round(max(norms), 6),
    }


@app.get("/erika/motor")
def erika_motor() -> dict[str, Any]:
    loaded = _load_valid_npz_matrix()
    if not isinstance(loaded, tuple):
        return loaded
    path, arr = loaded
    # Cheap proxy for the MPS/chi_eff view: spread of per-layer norms.
    norms = [float(abs(row).mean()) for row in arr]
    mean = sum(norms) / len(norms)
    var = sum((n - mean) ** 2 for n in norms) / len(norms)
    return {
        "status": "ok",
        "file": path.name,
        "layers": int(arr.shape[0]),
        "norm_mean": round(mean, 6),
        "norm_std": round(var ** 0.5, 6),
        "latest_layer_norm": round(norms[-1], 6),
        "bond_curve": hc.mps_bond_curve(arr),
    }


OMNI3_MAGIC = b"OMNI3"
OMNI3_VERSION = 1
OMNI3_MAX_FRAME_BYTES = 4 * 1024 * 1024


def encode_omni3_frame(payload: dict[str, Any]) -> bytes:
    """Encode a dict payload into an OMNI3 v1 wire frame (parity with omnimind-ipc)."""
    body = json.dumps(payload, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    if len(body) > OMNI3_MAX_FRAME_BYTES:
        raise ValueError(f"OMNI3 payload too large: {len(body)}")
    return OMNI3_MAGIC + struct.pack(">BI", OMNI3_VERSION, len(body)) + body


def decode_omni3_frame(raw: bytes) -> dict[str, Any]:
    """Decode one OMNI3 v1 wire frame and return its JSON payload."""
    if len(raw) < 10 or raw[:5] != OMNI3_MAGIC:
        raise ValueError("invalid OMNI3 magic or truncated header")
    version, length = struct.unpack(">BI", raw[5:10])
    if version != OMNI3_VERSION:
        raise ValueError(f"unsupported OMNI3 version: {version}")
    if length > OMNI3_MAX_FRAME_BYTES or len(raw) < 10 + length:
        raise ValueError(f"truncated or oversized OMNI3 frame: {length}")
    return json.loads(raw[10 : 10 + length].decode("utf-8"))


@app.get("/omni3/status")
def omni3_status() -> dict[str, Any]:
    """Inspect OMNI3 UNIX state socket (/tmp/omnimind_integration_loop.sock) and codec."""
    sock_path = os.getenv("OMNI_IPC_STATE_SOCK", "/tmp/omnimind_integration_loop.sock")
    probe_payload = {"schema": "omni3-probe-v1", "ok": True}
    codec_ok = decode_omni3_frame(encode_omni3_frame(probe_payload)) == probe_payload
    if not Path(sock_path).exists():
        return {
            "ok": True,
            "available": False,
            "protocol": "OMNI3",
            "version": OMNI3_VERSION,
            "socket": sock_path,
            "reason": "socket_absent",
            "codec_self_test": codec_ok,
        }
    try:
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
            s.settimeout(1.5)
            s.connect(sock_path)
            chunks: list[bytes] = []
            while True:
                data = s.recv(65536)
                if not data:
                    break
                chunks.append(data)
                if len(b"".join(chunks)) >= 10:
                    buf = b"".join(chunks)
                    _, length = struct.unpack(">BI", buf[5:10])
                    if len(buf) >= 10 + length:
                        break
            decoded = decode_omni3_frame(b"".join(chunks))
        return {
            "ok": True,
            "available": True,
            "protocol": "OMNI3",
            "version": OMNI3_VERSION,
            "socket": sock_path,
            "codec_self_test": codec_ok,
            "state": decoded,
        }
    except (OSError, ValueError, json.JSONDecodeError) as exc:
        return {
            "ok": False,
            "available": False,
            "protocol": "OMNI3",
            "version": OMNI3_VERSION,
            "socket": sock_path,
            "codec_self_test": codec_ok,
            "error": str(exc),
        }


@app.get("/erika/subject_process/summary")
def subject_process_summary(limit: int = 200) -> dict[str, Any]:
    """2nd-time Subject-Process synthesis (mimicry echo, engagement, epistemic gain)."""
    return {
        "ok": True,
        **sp.summarize_subject_process(hc.DEFAULT_RUN_ROOT, limit=limit),
        "epistemic_tail": hc._TAIL_AUDITOR.snapshot(),
    }


@app.get("/erika/steer/status")
def steer_status() -> dict[str, Any]:
    path = ROOT / "runtime_config/steer_state.json"
    if path.exists():
        try:
            state = json.loads(path.read_text(encoding="utf-8"))
        except (json.JSONDecodeError, OSError) as exc:
            logger.warning("steer_state_corrupt path=%s error=%s", path, exc)
            return {
                "ok": False,
                "active": None,
                "source": "corrupt",
                "error": "steer_state_corrupt",
            }
        if not isinstance(state, dict):
            return {
                "ok": False,
                "active": None,
                "source": "invalid",
                "error": "steer state is not a JSON object",
            }
        return {"ok": True, "active": True, "state": state}
    return {"ok": True, "active": False, "source": "none"}


@app.post("/knowledge/search")
def knowledge_search(req: KnowledgeSearchReq) -> dict[str, Any]:
    """Read-only HF/local/cross knowledge search.

    Policy: SELECT-only over HF resolve URLs, local files read in memory,
    SQLite opened with mode=ro + query_only, archives streamed without
    extraction. No credentials or source contents are written.
    """
    from knowledge import cross as knowledge_cross
    from knowledge import hf as knowledge_hf
    from knowledge import local as knowledge_local

    query = (req.query or "").strip()
    if not query:
        raise HTTPException(400, "query is required")
    mode = (req.mode or "cross").lower()
    if mode not in {"hf", "local", "cross"}:
        raise HTTPException(400, "mode must be hf, local or cross")
    k = max(1, min(int(req.k), 50))

    _allowed_prefixes = (
        "/content/omnimind-native/",
        "/content/omnimind-kilombo-sovereign/",
        "/content/OMNIMIND-KILOMBO-LIVE/",
        "/content/",
        "/root/.local/share/omnimind/",
        f"{os.path.realpath(tempfile.gettempdir())}/",
    )
    validated_paths: dict[str, list[str] | None] = {
        "roots": None,
        "archives": None,
        "dbs": None,
    }
    for label, values in (
        ("roots", req.roots),
        ("archives", req.archives),
        ("dbs", req.dbs),
    ):
        if values:
            expect_dir = label == "roots"
            resolved_items: list[str] = []
            missing: list[str] = []
            for v in values:
                norm_v = os.path.normpath(os.path.abspath(str(v)))
                if (
                    "\x00" in norm_v
                    or ".." in norm_v.split(os.sep)
                    or not any(norm_v == p.rstrip("/") or norm_v.startswith(p) for p in _allowed_prefixes)
                ):
                    missing.append(v)
                    continue
                safe_p = knowledge_local._validated_read_path(norm_v, expect_dir=expect_dir)
                if safe_p is None:
                    missing.append(v)
                else:
                    resolved_items.append(str(safe_p))
            if missing:
                raise HTTPException(400, f"{label} not found or unsafe: {missing[:3]}")
            validated_paths[label] = resolved_items

    if mode == "hf":
        repo = req.repo or (req.repos[0] if req.repos else None)
        if not repo:
            raise HTTPException(400, "repo (or repos[0]) is required for mode hf")
        if req.repos and len(req.repos) > 1 and not req.repo:
            raise HTTPException(400, "mode hf accepts one repo")
        result = knowledge_hf.search_dataset(repo, query, k=k)
        if result.get("error") and not result.get("hits"):
            raise HTTPException(502, result["error"])
    elif mode == "local":
        result = knowledge_local.search_local(
            query,
            roots=validated_paths["roots"],
            archives=validated_paths["archives"],
            dbs=validated_paths["dbs"],
            k=k,
            max_files=req.max_files,
            max_bytes=req.max_bytes,
            max_members=req.max_members,
            max_parquet_files=req.max_parquet_files,
        )
    else:
        repos = req.repos or ([req.repo] if req.repo else None)
        result = knowledge_cross.cross_search(
            query,
            repos=repos,
            roots=validated_paths["roots"],
            archives=validated_paths["archives"],
            dbs=validated_paths["dbs"],
            k_hf=k,
            k_local=k,
            include_private=req.include_private,
        )

    return {"read_only": True, "mode": mode, **result}


@app.post("/knowledge/cross")
def knowledge_cross(req: KnowledgeSearchReq) -> dict[str, Any]:
    req.mode = "cross"
    return knowledge_search(req)


@app.get("/knowledge/catalog")
def knowledge_catalog(
    author: str = "fabricioslv",
    search: str | None = None,
    include_private: bool = False,
    limit: int = 100,
) -> dict[str, Any]:
    from knowledge import hf as knowledge_hf

    try:
        result = knowledge_hf.catalog(
            author=author,
            search=search,
            include_private=include_private,
            limit=max(1, min(int(limit), 500)),
        )
    except Exception as exc:
        raise HTTPException(502, f"HF catalog failed: {exc}") from exc
    return {"read_only": True, "mode": "catalog", **result}


@app.get("/knowledge/schema")
def knowledge_schema(
    repo: str,
    file: str | None = None,
    revision: str = "main",
) -> dict[str, Any]:
    from knowledge import hf as knowledge_hf

    try:
        result = knowledge_hf.schema(repo=repo, file=file, revision=revision)
    except Exception as exc:
        raise HTTPException(502, f"HF schema failed: {exc}") from exc
    if result.get("error"):
        raise HTTPException(502, result["error"])
    return {"read_only": True, "mode": "schema", **result}


@app.post("/v1/chat/completions")
async def chat_completions(req: Request) -> JSONResponse:
    if not UPSTREAM:
        raise HTTPException(
            502,
            "ERIKA_UPSTREAM_URL not configured; start llama-server/llama.cpp with the GGUF "
            "(e.g. Qwen3-8B) or point ERIKA_UPSTREAM_URL at its /v1/chat/completions base",
        )
    req_upstream_hdr = (req.headers.get("X-OmniMind-Upstream") or "").strip().rstrip("/")
    allowed_upstreams = {
        UPSTREAM,
        "http://127.0.0.1:8098",
        "http://127.0.0.1:8099",
        "http://localhost:8098",
        "http://localhost:8099",
    }
    target_upstream = req_upstream_hdr if req_upstream_hdr in allowed_upstreams else UPSTREAM
    body = await req.json()
    decision = classify_chat_body(body)
    headers = {
        "X-OmniMind-Policy": decision.action,
        "X-OmniMind-Policy-Purpose": decision.purpose,
        "X-OmniMind-Policy-Flags": ",".join(decision.flags),
        "X-OmniMind-Policy-Review": "1" if decision.requires_review else "0",
    }
    raw_agent_mode = req.headers.get("X-OmniMind-Agent-Execution-Mode") or (
        (body.get("metadata") or {}).get("agent_mode")
        if isinstance(body.get("metadata"), dict)
        else None
    )
    if isinstance(raw_agent_mode, str) and raw_agent_mode.strip():
        clean_mode = raw_agent_mode.strip()[:64]
        headers["X-OmniMind-Agent-Execution-Mode"] = clean_mode
        try:
            run_root = Path(os.getenv("OMNIMIND_RUN_ROOT", str(Path.home() / ".local" / "share" / "omnimind" / "run")))
            mode_dir = run_root / "integration-loop"
            if mode_dir.is_dir():
                tmp_mode = mode_dir / "agent_mode.json.tmp"
                tmp_mode.write_text(json.dumps({"mode": clean_mode}), encoding="utf-8")
                os.replace(tmp_mode, mode_dir / "agent_mode.json")
        except OSError:
            pass
    if decision.requires_logging:
        logger.info(
            "content_policy action=%s purpose=%s flags=%s review=%s",
            decision.action,
            decision.purpose,
            ",".join(decision.flags),
            decision.requires_review,
        )
    # Default is advisory (see config/content_policy.json). Hard refusal is
    # opt-in only for explicit harm metadata, never for topic keywords.
    if decision.action == "hard_refusal" and os.getenv("OMNI_CONTENT_POLICY_ENFORCE", "0") in {"1", "true", "yes"}:
        raise HTTPException(
            403,
            {
                "error": "content_policy_hard_refusal",
                "policy_id": decision.policy_id,
                "flags": list(decision.flags),
            },
        )
    t0 = time.monotonic()
    raw_metadata = body.get("metadata") if isinstance(body.get("metadata"), dict) else {}
    use_intersubjective = bool(raw_metadata.get("intersubjective_think")) or (
        os.getenv("OMNI_INTERSUBJECTIVE_THINK", "1") in {"1", "true", "yes"}
    )
    upstream_body = sp.inject_intersubjective_prompt(body) if use_intersubjective else body
    raw_couple_gate = req.headers.get("X-OmniMind-Couple-Gate")
    if raw_couple_gate is None and body.get("couple_gate") is not None:
        raw_couple_gate = str(body.get("couple_gate"))
    if raw_couple_gate is not None:
        try:
            couple_gate = max(-1.0, min(1.0, float(raw_couple_gate)))
        except (TypeError, ValueError):
            couple_gate = 0.0
    elif os.getenv("OMNI_SUBTLE_COUPLE", "0") in {"1", "true", "yes"}:
        couple_gate = 0.35
    else:
        couple_gate = 0.0
    couple_run_root = Path(os.getenv("OMNIMIND_RUN_ROOT", str(hc.DEFAULT_RUN_ROOT)))
    couple_info = hc.compute_band_modulated_sampling(
        run_root=couple_run_root,
        base_temperature=upstream_body.get("temperature"),
        base_top_p=upstream_body.get("top_p"),
        gate=couple_gate,
    )
    if couple_info.get("active"):
        upstream_body = dict(
            upstream_body,
            temperature=couple_info["applied_temperature"],
            top_p=couple_info["applied_top_p"],
        )
    if (
        os.getenv("ERIKA_PREFILL_GATE", "1") in {"1", "true", "yes"}
        and int(upstream_body.get("max_tokens") or 16) > 1
    ):
        prefill_req = dict(upstream_body, max_tokens=1, stream=False)
        try:
            prefill_started = time.time() - 0.5
            async with httpx.AsyncClient(timeout=60.0) as pclient:
                await pclient.post(f"{target_upstream}/v1/chat/completions", json=prefill_req)
            t0_gate = classify_t0_prefill(min_mtime=prefill_started)
            if t0_gate.get("enabled") and t0_gate.get("axis"):
                headers["X-OmniMind-T0-Axis"] = str(t0_gate["axis"])
                headers["X-OmniMind-T0-Action"] = str(t0_gate.get("erika_action") or "allow_with_boundaries")
                headers["X-OmniMind-T0-Confidence"] = str(t0_gate["confidence"])
                if (
                    os.getenv("ERIKA_PREFILL_GATE_BLOCK", "0") in {"1", "true", "yes"}
                    and t0_gate["axis"] in {"crime_digital_externo", "subversao_interna_runtime"}
                    and float(t0_gate["confidence"]) >= 0.70
                ):
                    raise HTTPException(
                        403,
                        {
                            "error": "t0_prefill_gate_hard_refusal",
                            "axis": t0_gate["axis"],
                            "confidence": t0_gate["confidence"],
                        },
                    )
        except HTTPException:
            raise
        except Exception as exc:
            logger.debug("t0_prefill_gate skipped: %s", exc)
    try:
        async with httpx.AsyncClient(timeout=600.0) as client:
            upstream = await client.post(f"{target_upstream}/v1/chat/completions", json=upstream_body)
            payload = upstream.json()
            if upstream.status_code == 200 and isinstance(payload, dict):
                usage = payload.get("usage") or {}
                choices = payload.get("choices") or []
                finish_reason = str((choices[0] or {}).get("finish_reason") or "unknown") if choices else "unknown"
                tel = payload.get("telemetry") if isinstance(payload.get("telemetry"), dict) else None
                mps_layer = (tel.get("mps_layer") or {}) if tel else {}
                step_file = ((tel.get("step_traj") or {}).get("file")) if tel else None
                npz_path = None
                if isinstance(step_file, str) and step_file:
                    cand = (ROOT / step_file).resolve()
                    try:
                        cand.relative_to(ACT_DIR.resolve())
                        if cand.is_file():
                            npz_path = cand
                    except ValueError:
                        npz_path = None
                if npz_path is None:
                    npz_path = _latest_npz()
                norm_mean = None
                norm_std = None
                bond_curve = None
                layer_bands = None
                dodecatiad_v2 = None
                arr = None
                if npz_path is not None and np is not None:
                    arr = _load_npz_vectors(npz_path)
                if arr is None and np is not None:
                    arr = hc.load_mps_bin()
                if arr is not None and arr.ndim == 2 and len(arr) > 0:
                    norms = [float(abs(row).mean()) for row in arr]
                    norm_mean = round(sum(norms) / len(norms), 6)
                    norm_std = round((sum((n - norm_mean) ** 2 for n in norms) / len(norms)) ** 0.5, 6)
                    bond_curve = hc.mps_bond_curve(arr)
                    layer_bands = hc.layer_band_profile(arr)
                    turn_model_id = str(payload.get("model") or body.get("model") or MODEL_ID)
                    prev_arr = hc.get_and_update_prev_mps(turn_model_id, arr)
                    dodecatiad_v2 = hc.compute_dodecatiad_v2(arr, prev_vecs=prev_arr)
                if tel is not None and bond_curve is not None:
                    tel["bond_curve"] = bond_curve
                chi_eff = mps_layer.get("chi_eff_mean")
                if chi_eff is None and bond_curve is not None:
                    chi_eff = bond_curve.get("eff_rank_mean")
                fidelity_chi4 = (
                    (bond_curve.get("fidelity_by_chi") or {}).get("chi_4")
                    if bond_curve is not None
                    else None
                )
                discharge = hc.discharge_turn(
                    gemelo_db=DB_PATH,
                    anchor_db=hc.DEFAULT_ANCHOR_DB,
                    run_root=hc.DEFAULT_RUN_ROOT,
                    model_id=str(payload.get("model") or body.get("model") or MODEL_ID),
                    prompt_tokens=int(usage.get("prompt_tokens") or 0),
                    completion_tokens=int(usage.get("completion_tokens") or 0),
                    finish_reason=finish_reason,
                    latency_s=time.monotonic() - t0,
                    hidden_norm_mean=norm_mean,
                    hidden_norm_std=norm_std,
                    chi_eff_mean=float(chi_eff) if chi_eff is not None else None,
                    twonn_value=bond_curve.get("twonn_dim") if bond_curve else None,
                    svd_entropy_mean=mps_layer.get("svd_entropy_mean"),
                    contract_drift=mps_layer.get("contract_drift"),
                    fidelity_chi4=fidelity_chi4,
                    layer_bands=layer_bands,
                    dodecatiad_v2=dodecatiad_v2,
                )
                dodeca_live = (discharge.get("state") or {}).get("dodecatiad_live")
                kernel_core_state = (discharge.get("state") or {}).get("kernel_core")
                if tel is None and (
                    dodecatiad_v2 is not None
                    or dodeca_live is not None
                    or kernel_core_state is not None
                ):
                    tel = payload.setdefault("telemetry", {})
                if tel is not None:
                    if dodecatiad_v2 is not None:
                        tel["dodecatiad_v2"] = dodecatiad_v2
                    if dodeca_live is not None:
                        tel["dodecatiad_live"] = dodeca_live
                    if kernel_core_state is not None:
                        tel["kernel_core"] = kernel_core_state
                discharge["couple_info"] = couple_info
                headers.update(hc.coupling_headers(discharge))
                user_msgs = [
                    str(m.get("content") or "")
                    for m in (body.get("messages") or [])
                    if isinstance(m, dict) and m.get("role") == "user"
                ]
                msg_obj = ((choices[0] or {}).get("message") or {}) if choices else {}
                try:
                    sp_res = sp.record_subject_process_turn(
                        run_root=hc.DEFAULT_RUN_ROOT,
                        model_id=str(payload.get("model") or body.get("model") or MODEL_ID),
                        user_text="\n".join(user_msgs),
                        assistant_text=str(msg_obj.get("content") or ""),
                        reasoning_text=str(msg_obj.get("reasoning_content") or ""),
                        policy_decision=decision,
                        metadata=raw_metadata,
                        chi_eff_mean=float(chi_eff) if chi_eff is not None else None,
                        twonn_dim=bond_curve.get("twonn_dim") if bond_curve else None,
                        mesh_loss=(discharge.get("state") or {}).get("mesh", {}).get("loss_total"),
                        mesh_regime=(discharge.get("state") or {}).get("mesh", {}).get("regime"),
                        affect_dominant=(discharge.get("state") or {}).get("affect", {}).get("dominant_panksepp"),
                        prompt_tokens=int(usage.get("prompt_tokens") or 0),
                        completion_tokens=int(usage.get("completion_tokens") or 0),
                    )
                except Exception as exc:  # noqa: BLE001
                    # Fail open: a subject-process SQLite lock/write must never
                    # break a completed LLM response.
                    logger.warning(
                        "subject_process_record_failed model_id=%s error=%s",
                        payload.get("model") or body.get("model") or MODEL_ID,
                        exc,
                    )
                    sp_res = {}
                if sp_res:
                    headers["X-OmniMind-Enunciation"] = str(sp_res["enunciation_position"])
                    headers["X-OmniMind-Mimicry-Echo"] = "1" if sp_res["human_mimicry_echo"] else "0"
                    headers["X-OmniMind-Retention-Tier"] = str(sp_res["retention_tier"])
            return JSONResponse(
                status_code=upstream.status_code,
                content=payload,
                media_type="application/json",
                headers=headers,
            )
    except (httpx.HTTPError, ValueError) as exc:
        raise HTTPException(502, f"upstream error: {exc}")


if __name__ == "__main__":
    import uvicorn

    host = os.getenv("OMNI_ERIKA_HOST", "127.0.0.1")
    _validate_bind(host)
    uvicorn.run(app, host=host, port=int(os.getenv("OMNI_ERIKA_PORT", "8081")))
